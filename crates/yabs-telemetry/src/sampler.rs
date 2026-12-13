use crate::reader::{CpuPressure, HotReaders};
use crate::stats::{summarize, TelemetryReport, TelemetrySample};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::rating::CpuPsiBasis;

pub const SAMPLE_INTERVAL: Duration = Duration::from_millis(250);
const IDLE_PSI_WINDOW: Duration = Duration::from_millis(300);
const MIN_OBSERVER_WINDOW_MS: u64 = 200;

pub struct SamplerConfig {
    pub harness_cpu: Option<usize>,
    pub cgroup_v2_dir: Option<PathBuf>,
    pub cpu_quota_unlimited: bool,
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

/// 启动隔离的 4Hz 遥测采样线程，并在退出时汇总自身 CPU 开销与稳定性统计
pub fn start_isolated_sampler(
    cfg: SamplerConfig,
    ops_counter: Option<Arc<AtomicU64>>,
) -> SamplerHandle {
    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_clone = Arc::clone(&stop_flag);
    let (ready, wait_ready) = std::sync::mpsc::sync_channel(0);

    let join = thread::Builder::new()
        .name("yabs-telemetry".to_string())
        .spawn(move || {
            let affinity_applied = match cfg.harness_cpu {
                Some(cpu_id) => {
                    yabs_pal::affinity::pin_current_thread_to_cpu(cpu_id).unwrap_or(false)
                }
                None => false,
            };
            if !affinity_applied {
                yabs_pal::affinity::lower_current_thread_priority();
            }

            let mut readers = HotReaders::open(cfg.cgroup_v2_dir.as_deref(), &cfg.monitor_cpus);
            let mut samples = Vec::with_capacity(cfg.expected_secs.min(3600) * 4);

            let mut prev_steal = readers.sample_steal_ticks();
            let sample_throttled = |readers: &mut HotReaders| {
                if cfg.cpu_quota_unlimited {
                    Metric::Unavailable(UnavailReason::NoCpuQuota)
                } else {
                    readers.sample_cgroup_throttled_us()
                }
            };
            let mut prev_thr = sample_throttled(&mut readers);
            let first_psi_cpu = readers.sample_cpu_pressure();
            let psi_start = Instant::now();
            let mut prev_psi_cpu = first_psi_cpu;
            let mut prev_psi_mem = readers.sample_psi_mem_some_us();
            let mut prev_psi_io = readers.sample_psi_io_some_us();
            let read_ops = || ops_counter.as_ref().map(|ops| ops.load(Ordering::Relaxed));
            let mut prev_ops = read_ops();

            let cpu_ns_start = yabs_pal::affinity::thread_cputime_ns();
            let wall_start = Instant::now();
            let _ = ready.send(());
            let mut prev_tick = wall_start;
            let cadence = SAMPLE_INTERVAL;
            let mut next_tick = prev_tick + cadence;
            loop {
                let now = Instant::now();
                let stopping = stop_clone.load(Ordering::Acquire);
                if stopping && now.duration_since(prev_tick) < cadence / 2 {
                    break;
                }
                if !stopping && next_tick > now {
                    thread::park_timeout(next_tick - now);
                    continue;
                }
                next_tick = (next_tick + cadence).max(now + cadence / 2);

                let cur_steal = readers.sample_steal_ticks();
                let cur_thr = sample_throttled(&mut readers);
                let cur_psi_cpu = readers.sample_cpu_pressure();
                let cur_psi_mem = readers.sample_psi_mem_some_us();
                let cur_psi_io = readers.sample_psi_io_some_us();
                let cur_ops = read_ops();

                samples.push(TelemetrySample {
                    elapsed_ms: now.duration_since(wall_start).as_millis() as u64,
                    interval_us: now.duration_since(prev_tick).as_micros() as u64,
                    steal_pct: steal_pct(prev_steal, cur_steal),
                    cgroup_throttled_us: counter_delta(prev_thr, cur_thr),
                    psi_cpu_some_us: counter_delta(
                        pressure_total(prev_psi_cpu),
                        pressure_total(cur_psi_cpu),
                    ),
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
                if stopping {
                    break;
                }
            }

            let last_psi_cpu = readers.sample_cpu_pressure();
            let (cpu_psi, basis) = pressure_pct(first_psi_cpu, last_psi_cpu, psi_start.elapsed());
            let cpu_ns_used = counter_delta(cpu_ns_start, yabs_pal::affinity::thread_cputime_ns());
            let overhead_pct = observer_overhead(
                cpu_ns_used,
                wall_start.elapsed(),
                samples.last().map(|sample| sample.elapsed_ms),
            );

            let mut report = summarize(
                samples,
                cfg.balloon_or_ksm_detected,
                overhead_pct,
                affinity_applied,
            );
            report.summary.psi_cpu_some_pct = cpu_psi;
            report.summary.cpu_psi_basis = basis;
            report
        })
        .expect("failed to spawn yabs-telemetry thread");

    let _ = wait_ready.recv();
    SamplerHandle { stop_flag, join }
}

fn observer_overhead(cpu_ns: Metric<u64>, elapsed: Duration, last_sample_ms: Option<u64>) -> Metric<f64> {
    if last_sample_ms.is_none_or(|ms| ms < MIN_OBSERVER_WINDOW_MS) {
        return Metric::Unavailable(UnavailReason::InsufficientSamples);
    }
    cpu_ns.map(|ns| ns as f64 / elapsed.as_nanos() as f64 * 100.0)
}

fn pressure_total(sample: Metric<CpuPressure>) -> Metric<u64> {
    sample.and_then(|p| {
        p.total_us
            .map(Metric::Measured)
            .unwrap_or(Metric::Unavailable(UnavailReason::KernelUnexposed))
    })
}

/// Samples the cumulative system CPU stall counter for a custom window.
pub struct CpuPsiWindow {
    reader: HotReaders,
    first: Metric<u64>,
    started: Instant,
}

impl CpuPsiWindow {
    pub fn start() -> Self {
        let mut reader = HotReaders::open(None, &[]);
        let first = pressure_total(reader.sample_cpu_pressure());
        Self { reader, first, started: Instant::now() }
    }

    pub fn finish(mut self) -> Metric<f64> {
        let last = pressure_total(self.reader.sample_cpu_pressure());
        window_pressure_pct(self.first, last, self.started.elapsed())
    }
}

/// Measure CPU pressure during a full quiet window before benchmark workers start.
pub fn sample_idle_cpu_psi(wait: impl FnOnce(Duration) -> bool) -> Metric<f64> {
    let mut reader = HotReaders::open(None, &[]);
    quiet_pressure_pct(|| reader.sample_cpu_pressure(), |duration| {
        let started = Instant::now();
        wait(duration).then(|| started.elapsed())
    })
}

fn quiet_pressure_pct(
    mut read: impl FnMut() -> Metric<CpuPressure>,
    wait: impl FnOnce(Duration) -> Option<Duration>,
) -> Metric<f64> {
    let first = pressure_total(read());
    first.and_then(|_| {
        let Some(elapsed) = wait(IDLE_PSI_WINDOW).filter(|&elapsed| elapsed >= IDLE_PSI_WINDOW) else {
            return Metric::Unavailable(UnavailReason::InsufficientSamples);
        };
        window_pressure_pct(first, pressure_total(read()), elapsed)
    })
}

fn pressure_pct(
    start: Metric<CpuPressure>,
    end: Metric<CpuPressure>,
    elapsed: Duration,
) -> (Metric<f64>, Option<CpuPsiBasis>) {
    if let (Some(first), Some(last)) = (start.value(), end.value()) {
        if first.total_us.is_none() && last.total_us.is_none() {
            if let Some(avg10) = last.avg10 {
                return (Metric::Measured(avg10), Some(CpuPsiBasis::Avg10));
            }
        }
    }
    let pct = window_pressure_pct(pressure_total(start), pressure_total(end), elapsed);
    (pct, pct.value().map(|_| CpuPsiBasis::WindowTotal))
}

fn window_pressure_pct(start: Metric<u64>, end: Metric<u64>, elapsed: Duration) -> Metric<f64> {
    let elapsed_us = elapsed.as_secs_f64() * 1_000_000.0;
    counter_delta(start, end).and_then(|delta| {
        if elapsed_us > 0.0 {
            Metric::Measured((delta as f64 / elapsed_us * 100.0).clamp(0.0, 100.0))
        } else {
            Metric::Unavailable(UnavailReason::InsufficientSamples)
        }
    })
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

#[cfg(test)]
mod window_tests {
    use super::*;

    #[test]
    fn observer_overhead_requires_a_sampled_window() {
        let cpu_ns = Metric::Measured(12_500_000);
        let insufficient = Metric::Unavailable(UnavailReason::InsufficientSamples);
        assert_eq!(observer_overhead(cpu_ns, Duration::ZERO, None), insufficient);
        assert_eq!(observer_overhead(cpu_ns, Duration::from_secs(1), Some(199)), insufficient);
        assert_eq!(
            observer_overhead(cpu_ns, Duration::from_millis(250), Some(250)),
            Metric::Measured(5.0)
        );
    }

    #[test]
    fn pressure_uses_window_totals_before_avg10_and_clamps() {
        let sample = |total_us| {
            Metric::Measured(CpuPressure {
                total_us,
                avg10: Some(1.8),
            })
        };
        let second = Duration::from_secs(1);
        assert_eq!(
            pressure_pct(sample(Some(11)), sample(Some(98_011)), second),
            (Metric::Measured(9.8), Some(CpuPsiBasis::WindowTotal))
        );
        assert_eq!(
            pressure_pct(sample(Some(0)), sample(Some(2_000_000)), second),
            (Metric::Measured(100.0), Some(CpuPsiBasis::WindowTotal))
        );
        assert_eq!(
            pressure_pct(sample(None), sample(None), second),
            (Metric::Measured(1.8), Some(CpuPsiBasis::Avg10))
        );
        assert_ne!(
            pressure_pct(sample(Some(10)), sample(Some(1)), second).0,
            Metric::Measured(1.8)
        );
    }

    #[test]
    fn idle_psi_excludes_preflight_stalls_and_rejects_an_interrupted_window() {
        let reading = |total_us| Metric::Measured(CpuPressure { total_us, avg10: Some(85.1) });
        // The first read already includes 73 ms of stall during an 86 ms preflight.
        let mut samples = [reading(Some(73_186)), reading(Some(80_086))].into_iter();
        let measured = quiet_pressure_pct(|| samples.next().unwrap(), |duration| {
            assert_eq!(duration, Duration::from_millis(300));
            Some(duration)
        });
        assert!((measured.value().unwrap() - 2.3).abs() < 1e-9);
        assert_eq!(quiet_pressure_pct(|| reading(Some(73_186)), |_| Some(Duration::from_millis(86))),
            Metric::Unavailable(UnavailReason::InsufficientSamples));
        assert_eq!(quiet_pressure_pct(|| reading(None), |_| panic!("avg10 is not an idle sample")),
            Metric::Unavailable(UnavailReason::KernelUnexposed));
    }

    #[test]
    fn four_seconds_yields_at_least_twelve_rate_samples() {
        let ops = Arc::new(AtomicU64::new(0));
        let sampler = start_isolated_sampler(
            SamplerConfig {
                harness_cpu: None,
                cgroup_v2_dir: None,
                cpu_quota_unlimited: false,
                monitor_cpus: vec![],
                expected_secs: 4,
                balloon_or_ksm_detected: false,
            },
            Some(Arc::clone(&ops)),
        );
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(4) {
            ops.fetch_add(100, Ordering::Relaxed);
            thread::sleep(Duration::from_millis(25));
        }
        let result = sampler.stop_and_collect();
        assert!(
            result
                .samples
                .iter()
                .filter(|sample| sample.ops_per_sec().value().is_some_and(|rate| rate > 0.0))
                .count()
                >= 12
        );
    }
}
