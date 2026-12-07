use crate::prng::ChaCha8Rng;
use sha2::{Digest, Sha256};
use std::hint::black_box;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::{Duration, Instant};
use yabs_core::bench_model::CpuBenchResult;
use yabs_core::envelope::IsolationMode;
use yabs_core::model::{PreflightPlan, SystemFingerprint};
use yabs_telemetry::sampler::{start_isolated_sampler, SamplerConfig};
use yabs_telemetry::stats::TelemetryReport;

/// Native Index v2 scale divisor (honestly reported as "Native Index", never "GB6-eq")
pub const NATIVE_OPS_PER_INDEX_PT: f64 = 24.0;

pub struct CpuBenchConfig {
    pub seed: u64,
    pub single_core_secs: u64,
    pub multi_core_secs: u64,
}

pub struct JitterProbeResult {
    pub burst_score: f64,
    pub sustained_p50_score: f64,
    pub sustained_p95_floor_score: f64,
    pub burst_to_sustained_decay_pct: f64,
    pub telemetry: TelemetryReport,
}

struct Scratchpad {
    crypto_block: [u8; 4096],
    /// Unified 1 MiB table across full and lite modes so single-core scores share one identical scale
    cache_table: Vec<u64>,
    fp_a: [f64; 512],
    fp_b: [f64; 512],
}

impl Scratchpad {
    fn new(seed: u64, thread_id: u64, _lite_mode: bool) -> Self {
        let mut rng = ChaCha8Rng::new(seed, 0xC0DE_0002 ^ thread_id);
        let mut crypto_block = [0u8; 4096];
        rng.fill_bytes(&mut crypto_block);

        // Keep 1 MiB per-thread working set even in lite mode (1–2 MiB total) to preserve score parity
        let table_len = 131_072;
        let mut cache_table = Vec::with_capacity(table_len);
        for _ in 0..table_len {
            cache_table.push(rng.next_u64());
        }

        let mut fp_a = [0.0f64; 512];
        let mut fp_b = [0.0f64; 512];
        for i in 0..512 {
            fp_a[i] = ((rng.next_u64() & 0xffff) as f64) * 1e-4 + 0.5;
            fp_b[i] = ((rng.next_u64() & 0xffff) as f64) * 1e-4 + 0.25;
        }

        Self {
            crypto_block,
            cache_table,
            fp_a,
            fp_b,
        }
    }

    #[inline(never)]
    fn run_one_op(&mut self, state: &mut u64) {
        self.crypto_block[0..8].copy_from_slice(&state.to_le_bytes());
        let digest = Sha256::digest(&self.crypto_block);
        let h = u64::from_le_bytes(digest[0..8].try_into().unwrap());

        let mask = self.cache_table.len() - 1;
        let mut idx = (h as usize) & mask;
        let mut acc = h;
        for _ in 0..1024 {
            let v = self.cache_table[idx];
            acc = acc.rotate_left(7) ^ v.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            idx = (acc as usize) & mask;
        }

        let seed_f = (acc & 0xff) as f64 * 1e-4;
        let fp_sum = fp64_dot8(&self.fp_a, &self.fp_b, seed_f);

        *state = black_box(acc ^ fp_sum.to_bits());
    }
}

fn resolve_cpu_topology(
    fp: &SystemFingerprint,
    plan: &PreflightPlan,
    isolation: &IsolationMode,
) -> (Option<usize>, Vec<usize>, usize) {
    match isolation {
        IsolationMode::StrictPinned {
            harness_cpu,
            workload_cpus,
        } => {
            let threads = plan.cpu_threads.min(workload_cpus.len()).max(1);
            (Some(*harness_cpu), workload_cpus.clone(), threads)
        }
        IsolationMode::LogicalSeparated { harness_cpu } => {
            let mut work: Vec<usize> = fp
                .cpu
                .available_cpus
                .iter()
                .copied()
                .filter(|&c| c != *harness_cpu)
                .collect();
            if work.is_empty() {
                work = fp.cpu.available_cpus.clone();
            }
            (Some(*harness_cpu), work, plan.cpu_threads.max(1))
        }
        IsolationMode::SharedCoreBestEffort { .. } => {
            (None, fp.cpu.available_cpus.clone(), plan.cpu_threads.max(1))
        }
    }
}

fn run_multicore_window(
    seed: u64,
    lite_mode: bool,
    multi_secs: u64,
    fp: &SystemFingerprint,
    isolation: &IsolationMode,
    harness_cpu: Option<usize>,
    workload_cpus: &[usize],
    multi_threads: usize,
) -> (f64, TelemetryReport) {
    let stop_flag = Arc::new(AtomicBool::new(false));
    let ops_counter = Arc::new(AtomicU64::new(0));
    let ready_barrier = Arc::new(Barrier::new(multi_threads + 1));
    let start_barrier = Arc::new(Barrier::new(multi_threads + 1));

    let mut workers = Vec::with_capacity(multi_threads);
    for tid in 0..multi_threads {
        let stop_c = Arc::clone(&stop_flag);
        let ops_c = Arc::clone(&ops_counter);
        let ready_c = Arc::clone(&ready_barrier);
        let start_c = Arc::clone(&start_barrier);
        let pin_cpu = if matches!(isolation, IsolationMode::StrictPinned { .. }) {
            workload_cpus.get(tid % workload_cpus.len()).copied()
        } else {
            None
        };

        let handle = thread::Builder::new()
            .name(format!("yabs-cpu-w{tid}"))
            .spawn(move || {
                if let Some(cpu_id) = pin_cpu {
                    let _ = yabs_sys::affinity::pin_current_thread_to_cpu(cpu_id);
                }
                let mut pad = Scratchpad::new(seed, tid as u64 + 1, lite_mode);
                let mut state = seed.wrapping_add(tid as u64);
                let mut local_batch = 0u64;

                // 所有工作线程就绪后统一热身 400ms，消除冷启动调度抖动导致的 Burst 倒挂
                ready_c.wait();
                let warmup_end = Instant::now() + Duration::from_millis(400);
                while Instant::now() < warmup_end && !crate::cmd::is_aborted() {
                    pad.run_one_op(&mut state);
                }
                start_c.wait();

                while !stop_c.load(Ordering::Relaxed) {
                    pad.run_one_op(&mut state);
                    local_batch += 1;
                    if local_batch >= 8 {
                        ops_c.fetch_add(local_batch, Ordering::Relaxed);
                        local_batch = 0;
                    }
                }
                if local_batch > 0 {
                    ops_c.fetch_add(local_batch, Ordering::Relaxed);
                }
            })
            .expect("failed to spawn cpu worker");
        workers.push(handle);
    }

    ready_barrier.wait();
    start_barrier.wait();
    let ops_start = ops_counter.load(Ordering::Relaxed);
    let start = Instant::now();
    let sampler = start_isolated_sampler(
        SamplerConfig {
            harness_cpu,
            cgroup_v2_dir: fp.cgroup_v2_path.as_ref().map(PathBuf::from),
            monitor_cpus: fp.cpu.available_cpus.clone(),
            expected_secs: multi_secs as usize,
            balloon_or_ksm_detected: !fp.virt.oversell_signals.is_empty(),
        },
        Arc::clone(&ops_counter),
    );

    let _ = crate::cmd::interruptible_sleep(Duration::from_secs(multi_secs));
    let tel_report = sampler.stop_and_collect();
    let elapsed_s = start.elapsed().as_secs_f64().max(0.001);
    let total_multi_ops = ops_counter.load(Ordering::Relaxed).saturating_sub(ops_start);
    stop_flag.store(true, Ordering::Release);

    for w in workers {
        let _ = w.join();
    }

    (total_multi_ops as f64 / elapsed_s, tel_report)
}

pub fn run_cpu_benchmark(
    cfg: &CpuBenchConfig,
    fp: &SystemFingerprint,
    plan: &PreflightPlan,
    isolation: &IsolationMode,
) -> (CpuBenchResult, TelemetryReport) {
    let lite_mode = plan.cpu_engine == "native_lite";
    let (harness_cpu, workload_cpus, multi_threads) = resolve_cpu_topology(fp, plan, isolation);

    let single_pin = workload_cpus.first().copied();
    let single_ops_per_sec = run_single_core_window(
        cfg.seed,
        lite_mode,
        single_pin,
        Duration::from_secs(cfg.single_core_secs.max(1)),
    );

    let multi_secs = cfg.multi_core_secs.max(2);
    let (multi_ops_per_sec, tel_report) = run_multicore_window(
        cfg.seed,
        lite_mode,
        multi_secs,
        fp,
        isolation,
        harness_cpu,
        &workload_cpus,
        multi_threads,
    );

    let isa_tag = active_native_isa_tag();
    let result = CpuBenchResult {
        engine: format!(
            "{} (chacha8-sha256-l3-{})",
            plan.cpu_engine,
            isa_tag.to_ascii_lowercase()
        ),
        score_label: format!("Native Index · {isa_tag}"),
        threads_used: multi_threads,
        single_core_ops_per_sec: round1(single_ops_per_sec),
        multi_core_ops_per_sec: round1(multi_ops_per_sec),
        single_core_score: round1(single_ops_per_sec / NATIVE_OPS_PER_INDEX_PT),
        multi_core_score: round1(multi_ops_per_sec / NATIVE_OPS_PER_INDEX_PT),
        burst_score: round1(tel_report.burst_ops_avg / NATIVE_OPS_PER_INDEX_PT),
        sustained_p50_score: round1(tel_report.sustained_ops_p50 / NATIVE_OPS_PER_INDEX_PT),
        sustained_p95_floor_score: round1(tel_report.sustained_ops_p05 / NATIVE_OPS_PER_INDEX_PT),
        burst_to_sustained_decay_pct: round1(tel_report.summary.burst_to_sustained_decay_pct),
        duration_secs: cfg.single_core_secs.max(1) + multi_secs,
        telemetry_samples: tel_report.samples.len(),
        result_url: None,
    };

    (result, tel_report)
}

/// 轻量级多核抖动探针（默认 10s）：专供官方 Geekbench 6/7 模式补齐 Burst vs Sust 与 P95-Floor 稳定性诊断
pub fn run_jitter_probe(
    seed: u64,
    duration_secs: u64,
    fp: &SystemFingerprint,
    plan: &PreflightPlan,
    isolation: &IsolationMode,
) -> JitterProbeResult {
    let lite_mode = plan.cpu_engine == "native_lite";
    let (harness_cpu, workload_cpus, multi_threads) = resolve_cpu_topology(fp, plan, isolation);
    let secs = duration_secs.max(8);

    let (_ops, tel_report) = run_multicore_window(
        seed,
        lite_mode,
        secs,
        fp,
        isolation,
        harness_cpu,
        &workload_cpus,
        multi_threads,
    );

    JitterProbeResult {
        burst_score: round1(tel_report.burst_ops_avg / NATIVE_OPS_PER_INDEX_PT),
        sustained_p50_score: round1(tel_report.sustained_ops_p50 / NATIVE_OPS_PER_INDEX_PT),
        sustained_p95_floor_score: round1(tel_report.sustained_ops_p05 / NATIVE_OPS_PER_INDEX_PT),
        burst_to_sustained_decay_pct: round1(tel_report.summary.burst_to_sustained_decay_pct),
        telemetry: tel_report,
    }
}

fn run_single_core_window(
    seed: u64,
    lite_mode: bool,
    pin_cpu: Option<usize>,
    duration: Duration,
) -> f64 {
    let handle = thread::Builder::new()
        .name("yabs-cpu-sc".to_string())
        .spawn(move || {
            if let Some(cpu_id) = pin_cpu {
                let _ = yabs_sys::affinity::pin_current_thread_to_cpu(cpu_id);
            }
            let mut pad = Scratchpad::new(seed, 0, lite_mode);
            let mut state = seed;

            let warmup_end = Instant::now() + Duration::from_millis(300);
            while Instant::now() < warmup_end {
                pad.run_one_op(&mut state);
            }

            let total_deadline = Instant::now() + duration;
            let slice_len = Duration::from_millis(500);
            let mut slice_rates: Vec<f64> = Vec::new();
            while Instant::now() < total_deadline && !crate::cmd::is_aborted() {
                let slice_start = Instant::now();
                let slice_deadline = (slice_start + slice_len).min(total_deadline);
                let mut ops = 0u64;
                while Instant::now() < slice_deadline && !crate::cmd::is_aborted() {
                    for _ in 0..8 {
                        pad.run_one_op(&mut state);
                    }
                    ops += 8;
                }
                let elapsed = slice_start.elapsed().as_secs_f64();
                if ops > 0 && elapsed >= 0.05 {
                    slice_rates.push(ops as f64 / elapsed);
                }
            }
            if slice_rates.is_empty() {
                return 0.0;
            }
            slice_rates.sort_by(|a, b| a.total_cmp(b));
            let mid = slice_rates.len() / 2;
            if slice_rates.len() % 2 == 1 {
                slice_rates[mid]
            } else {
                (slice_rates[mid - 1] + slice_rates[mid]) / 2.0
            }
        })
        .expect("failed to spawn single-core cpu worker");

    handle.join().unwrap_or(0.0)
}

pub fn active_native_isa_tag() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2")
            && std::arch::is_x86_feature_detected!("fma")
        {
            return "AVX2";
        }
        return "Scalar";
    }
    #[cfg(target_arch = "aarch64")]
    {
        return "NEON";
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        "Scalar"
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

#[inline(always)]
fn fp64_dot8(a: &[f64; 512], b: &[f64; 512], seed_f: f64) -> f64 {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2")
            && std::arch::is_x86_feature_detected!("fma")
        {
            // SAFETY: AVX2 and FMA support verified at runtime before invoking target_feature fn
            return unsafe { fp64_dot8_avx2(a, b, seed_f) };
        }
    }
    fp64_dot8_scalar(a, b, seed_f)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2", enable = "fma")]
unsafe fn fp64_dot8_avx2(a: &[f64; 512], b: &[f64; 512], seed_f: f64) -> f64 {
    let mut lanes = [seed_f; 8];
    for chunk in 0..64 {
        let base = chunk * 8;
        for k in 0..8 {
            lanes[k] = a[base + k].mul_add(b[base + k], lanes[k]);
        }
    }
    (lanes[0] + lanes[1]) + (lanes[2] + lanes[3]) + (lanes[4] + lanes[5]) + (lanes[6] + lanes[7])
}

fn fp64_dot8_scalar(a: &[f64; 512], b: &[f64; 512], seed_f: f64) -> f64 {
    let mut lanes = [seed_f; 8];
    for chunk in 0..64 {
        let base = chunk * 8;
        for k in 0..8 {
            lanes[k] = a[base + k].mul_add(b[base + k], lanes[k]);
        }
    }
    (lanes[0] + lanes[1]) + (lanes[2] + lanes[3]) + (lanes[4] + lanes[5]) + (lanes[6] + lanes[7])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scratchpad_deterministic_execution() {
        let mut p1 = Scratchpad::new(0x5941_4253, 0, true);
        let mut p2 = Scratchpad::new(0x5941_4253, 0, true);
        let (mut s1, mut s2) = (12345u64, 12345u64);
        for _ in 0..5 {
            p1.run_one_op(&mut s1);
            p2.run_one_op(&mut s2);
        }
        assert_eq!(s1, s2);
    }
}
