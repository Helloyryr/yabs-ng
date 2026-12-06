use crate::reader::HotReaders;
use crate::stats::{summarize, TelemetryReport, TelemetrySample};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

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
        self.join.join().expect("telemetry sampler thread panicked")
    }
}

/// 启动隔离的 1Hz 遥测采样线程，并在退出时汇总自身 CPU 开销与稳定性统计
pub fn start_isolated_sampler(
    cfg: SamplerConfig,
    ops_counter: Arc<AtomicU64>,
) -> SamplerHandle {
    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_clone = Arc::clone(&stop_flag);

    let join = thread::Builder::new()
        .name("yabs-telemetry".to_string())
        .spawn(move || {
            if let Some(cpu_id) = cfg.harness_cpu {
                let _ = yabs_sys::affinity::pin_current_thread_to_cpu(cpu_id);
            }

            let mut readers = HotReaders::open(cfg.cgroup_v2_dir.as_deref(), &cfg.monitor_cpus);
            let psi_avail = readers.psi_availability();
            let mut samples = Vec::with_capacity(cfg.expected_secs + 16);

            let wall_start = Instant::now();
            let cpu_ns_start = yabs_sys::affinity::thread_cputime_ns();

            let (mut prev_total, mut prev_steal) = readers.sample_steal_ticks();
            let mut prev_thr = readers.sample_cgroup_throttled_us();
            let mut prev_psi_cpu = readers.sample_psi_cpu_some_us();
            let mut prev_psi_mem = readers.sample_psi_mem_some_us();
            let mut prev_psi_io = readers.sample_psi_io_some_us();
            let mut prev_ops = ops_counter.load(Ordering::Relaxed);

            let mut next_tick = wall_start + Duration::from_secs(1);
            while !stop_clone.load(Ordering::Acquire) {
                let now = Instant::now();
                if next_tick > now {
                    // 按 50ms 切片检查 stop_flag，保证压测结束时毫秒级响应退出
                    let sleep_for = (next_tick - now).min(Duration::from_millis(50));
                    thread::sleep(sleep_for);
                    if Instant::now() < next_tick {
                        continue;
                    }
                }
                next_tick += Duration::from_secs(1);

                let (cur_total, cur_steal) = readers.sample_steal_ticks();
                let cur_thr = readers.sample_cgroup_throttled_us();
                let cur_psi_cpu = readers.sample_psi_cpu_some_us();
                let cur_psi_mem = readers.sample_psi_mem_some_us();
                let cur_psi_io = readers.sample_psi_io_some_us();
                let cur_ops = ops_counter.load(Ordering::Relaxed);

                let dt = cur_total.saturating_sub(prev_total);
                let steal_pct = if dt > 0 {
                    (cur_steal.saturating_sub(prev_steal) as f32 / dt as f32) * 100.0
                } else {
                    0.0
                };

                samples.push(TelemetrySample {
                    elapsed_ms: wall_start.elapsed().as_millis() as u32,
                    steal_pct,
                    cgroup_throttled_us: cur_thr.saturating_sub(prev_thr),
                    psi_cpu_some_us: cur_psi_cpu.saturating_sub(prev_psi_cpu),
                    psi_mem_some_us: cur_psi_mem.saturating_sub(prev_psi_mem),
                    psi_io_some_us: cur_psi_io.saturating_sub(prev_psi_io),
                    avg_freq_mhz: readers.sample_avg_freq_mhz(),
                    ops_delta: cur_ops.saturating_sub(prev_ops),
                });

                prev_total = cur_total;
                prev_steal = cur_steal;
                prev_thr = cur_thr;
                prev_psi_cpu = cur_psi_cpu;
                prev_psi_mem = cur_psi_mem;
                prev_psi_io = cur_psi_io;
                prev_ops = cur_ops;
            }

            let cpu_ns_used = yabs_sys::affinity::thread_cputime_ns().saturating_sub(cpu_ns_start);
            let wall_ns = wall_start.elapsed().as_nanos().max(1) as f64;
            let overhead_pct = (cpu_ns_used as f64 / wall_ns) * 100.0;

            summarize(samples, cfg.balloon_or_ksm_detected, overhead_pct, psi_avail)
        })
        .expect("failed to spawn yabs-telemetry thread");

    SamplerHandle { stop_flag, join }
}
