use crate::reader::HotReaders;
use crate::stats::{summarize, TelemetryReport, TelemetrySample};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use yabs_core::metric::{Metric, UnavailReason};

pub struct SamplerConfig {
    pub harness_cpu: Option<usize>,
    pub cgroup_v2_dir: Option<PathBuf>,
    pub monitor_cpus: Vec<usize>,
    pub expected_secs: usize,
    pub balloon_or_ksm_detected: bool,
}

pub struct SamplerHandle {
    stop_flag: Arc<AtomicBool>,
    join: thread::JoinHandle<TelemetryReport>,
}

impl SamplerHandle {
    pub fn stop_and_collect(self) -> TelemetryReport {
        self.stop_flag.store(true, Ordering::Release);
        self.join.thread().unpark();
        self.join.join().expect("telemetry sampler thread panicked")
    }
}

/// 启动隔离的 1Hz 遥测采样线程，并在退出时汇总自身 CPU 开销与稳定性统计
pub fn start_isolated_sampler(
    cfg: SamplerConfig,
    ops_counter: Option<Arc<AtomicU64>>,
) -> SamplerHandle {
    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_clone = Arc::clone(&stop_flag);

    let join = thread::Builder::new()
        .name("yabs-telemetry".to_string())
        .spawn(move || {
            let affinity_applied = match cfg.harness_cpu {
                Some(cpu_id) => {
                    yabs_sys::affinity::pin_current_thread_to_cpu(cpu_id).unwrap_or(false)
                }
                None => false,
            };
            if !affinity_applied {
                yabs_sys::affinity::lower_current_thread_priority();
            }

            let mut readers = HotReaders::open(cfg.cgroup_v2_dir.as_deref(), &cfg.monitor_cpus);
            let mut samples = Vec::with_capacity(cfg.expected_secs.min(3600));

            let wall_start = Instant::now();
            let cpu_ns_start = yabs_sys::affinity::thread_cputime_ns();

            let mut prev_steal = readers.sample_steal_ticks();
            let mut prev_thr = readers.sample_cgroup_throttled_us();
            let mut prev_psi_cpu = readers.sample_psi_cpu_some_us();
            let mut prev_psi_mem = readers.sample_psi_mem_some_us();
            let mut prev_psi_io = readers.sample_psi_io_some_us();
            let read_ops = || ops_counter.as_ref().map(|ops| ops.load(Ordering::Relaxed));
            let mut prev_ops = read_ops();

            let mut prev_tick = wall_start;
            let cadence = Duration::from_secs(1);
            let mut next_tick = prev_tick + cadence;
            while !stop_clone.load(Ordering::Acquire) {
                let now = Instant::now();
                if next_tick > now {
                    thread::park_timeout(next_tick - now);
                    continue;
                }
                next_tick = (next_tick + cadence).max(now + cadence / 2);

                let cur_steal = readers.sample_steal_ticks();
                let cur_thr = readers.sample_cgroup_throttled_us();
                let cur_psi_cpu = readers.sample_psi_cpu_some_us();
                let cur_psi_mem = readers.sample_psi_mem_some_us();
                let cur_psi_io = readers.sample_psi_io_some_us();
                let cur_ops = read_ops();

                samples.push(TelemetrySample {
                    elapsed_ms: now.duration_since(wall_start).as_millis() as u64,
                    interval_us: now.duration_since(prev_tick).as_micros() as u64,
                    steal_pct: steal_pct(prev_steal, cur_steal),
                    cgroup_throttled_us: counter_delta(prev_thr, cur_thr),
                    psi_cpu_some_us: counter_delta(prev_psi_cpu, cur_psi_cpu),
                    psi_mem_some_us: counter_delta(prev_psi_mem, cur_psi_mem),
                    psi_io_some_us: counter_delta(prev_psi_io, cur_psi_io),
                    avg_freq_mhz: readers.sample_avg_freq_mhz(),
                    ops_delta: match (prev_ops, cur_ops) {
                        (Some(prev), Some(cur)) => checked_delta(prev, cur),
                        _ => Metric::Unavailable(UnavailReason::NotApplicable),
                    },
                });

                prev_tick = now;
                prev_steal = cur_steal;
                prev_thr = cur_thr;
                prev_psi_cpu = cur_psi_cpu;
                prev_psi_mem = cur_psi_mem;
                prev_psi_io = cur_psi_io;
                prev_ops = cur_ops;
            }

            let cpu_ns_used = counter_delta(cpu_ns_start, yabs_sys::affinity::thread_cputime_ns());
            let wall_ns = wall_start.elapsed().as_nanos().max(1) as f64;
            let overhead_pct = cpu_ns_used.map(|ns| ns as f64 / wall_ns * 100.0);

            summarize(
                samples,
                cfg.balloon_or_ksm_detected,
                overhead_pct,
                affinity_applied,
            )
        })
        .expect("failed to spawn yabs-telemetry thread");

    SamplerHandle { stop_flag, join }
}

fn checked_delta(prev: u64, cur: u64) -> Metric<u64> {
    cur.checked_sub(prev)
        .map(Metric::Measured)
        .unwrap_or(Metric::Unavailable(UnavailReason::CounterReset))
}

fn counter_delta(prev: Metric<u64>, cur: Metric<u64>) -> Metric<u64> {
    cur.and_then(|cur| prev.and_then(|prev| checked_delta(prev, cur)))
}

fn steal_pct(prev: Metric<(u64, u64)>, cur: Metric<(u64, u64)>) -> Metric<f64> {
    cur.and_then(|(cur_total, cur_steal)| {
        prev.and_then(|(prev_total, prev_steal)| {
            checked_delta(prev_total, cur_total).and_then(|total| {
                if total == 0 {
                    return Metric::Unavailable(UnavailReason::InvalidData);
                }
                checked_delta(prev_steal, cur_steal).and_then(|steal| {
                    if steal > total {
                        return Metric::Unavailable(UnavailReason::InvalidData);
                    }
                    Metric::Measured(steal as f64 / total as f64 * 100.0)
                })
            })
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_reset_counter_does_not_become_zero_or_a_spike() {
        let denied = Metric::PermissionDenied;
        assert_eq!(counter_delta(denied, Metric::Measured(1000)), denied);
        assert_eq!(
            checked_delta(1000, 0),
            Metric::Unavailable(UnavailReason::CounterReset)
        );
        assert_eq!(checked_delta(1000, 1000), Metric::Measured(0));
    }
}
