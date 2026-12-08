use crate::prng::ChaCha8Rng;
use sha2::{Digest, Sha256};
use std::hint::black_box;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::{Duration, Instant};
use yabs_core::bench_model::{CpuBenchResult, CpuMethod};
use yabs_core::envelope::IsolationMode;
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::model::{PreflightPlan, SystemFingerprint};
use yabs_telemetry::sampler::{start_isolated_sampler, SamplerConfig};
use yabs_telemetry::stats::TelemetryReport;

/// Native Index v2 scale divisor (honestly reported as "Native Index", never "GB6-eq")
pub const NATIVE_OPS_PER_INDEX_PT: f64 = 24.0;
const SINGLE_WARMUP_MS: u64 = 300;
const MULTI_WARMUP_MS: u64 = 400;

pub struct CpuBenchConfig {
    pub seed: u64,
    pub single_core_secs: u64,
    pub multi_core_secs: u64,
}

pub struct JitterProbeResult {
    pub burst_score: Metric<f64>,
    pub sustained_p50_score: Metric<f64>,
    pub sustained_p95_floor_score: Metric<f64>,
    pub burst_to_sustained_decay_pct: Metric<f64>,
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

pub fn resolve_cpu_topology(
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
        IsolationMode::SharedCoreBestEffort { .. } | IsolationMode::SharedLightweight { .. } => {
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
) -> (f64, TelemetryReport, u64) {
    let stop_flag = Arc::new(AtomicBool::new(false));
    let ops_counter = Arc::new(AtomicU64::new(0));
    let pin_failed = Arc::new(AtomicBool::new(false));
    let ready_barrier = Arc::new(Barrier::new(multi_threads + 1));
    let start_barrier = Arc::new(Barrier::new(multi_threads + 1));

    let mut workers = Vec::with_capacity(multi_threads);
    for tid in 0..multi_threads {
        let stop_c = Arc::clone(&stop_flag);
        let ops_c = Arc::clone(&ops_counter);
        let ready_c = Arc::clone(&ready_barrier);
        let pin_failed_c = Arc::clone(&pin_failed);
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
                    if !yabs_sys::affinity::pin_current_thread_to_cpu(cpu_id).unwrap_or(false) {
                        pin_failed_c.store(true, Ordering::Relaxed);
                    }
                }
                let mut pad = Scratchpad::new(seed, tid as u64 + 1, lite_mode);
                let mut state = seed.wrapping_add(tid as u64);
                let mut local_batch = 0u64;

                // 所有工作线程就绪后统一热身 400ms，消除冷启动调度抖动导致的 Burst 倒挂
                ready_c.wait();
                let warmup_end = Instant::now() + Duration::from_millis(MULTI_WARMUP_MS);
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
        Some(Arc::clone(&ops_counter)),
    );

    let _ = crate::cmd::interruptible_sleep(Duration::from_secs(multi_secs));
    let mut tel_report = sampler.stop_and_collect();
    let elapsed = start.elapsed();
    let elapsed_s = elapsed.as_secs_f64().max(0.001);
    let total_multi_ops = ops_counter.load(Ordering::Relaxed).saturating_sub(ops_start);
    stop_flag.store(true, Ordering::Release);

    for w in workers {
        let _ = w.join();
    }

    tel_report.affinity_applied &= !pin_failed.load(Ordering::Relaxed);
    (total_multi_ops as f64 / elapsed_s, tel_report, elapsed.as_millis() as u64)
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
    let (single_ops_per_sec, single_affinity_applied, single_window_ms) = run_single_core_window(
        cfg.seed,
        lite_mode,
        single_pin,
        Duration::from_secs(cfg.single_core_secs.max(1)),
    );

    let multi_secs = cfg.multi_core_secs.max(2);
    let (multi_ops_per_sec, mut tel_report, multi_window_ms) = run_multicore_window(
        cfg.seed,
        lite_mode,
        multi_secs,
        fp,
        isolation,
        harness_cpu,
        &workload_cpus,
        multi_threads,
    );

    tel_report.affinity_applied &= single_affinity_applied;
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
        burst_score: tel_report
            .burst_ops_avg
            .map(|ops| round1(ops / NATIVE_OPS_PER_INDEX_PT)),
        sustained_p50_score: tel_report
            .sustained_ops_p50
            .map(|ops| round1(ops / NATIVE_OPS_PER_INDEX_PT)),
        sustained_p95_floor_score: tel_report
            .sustained_ops_p05
            .map(|ops| round1(ops / NATIVE_OPS_PER_INDEX_PT)),
        burst_to_sustained_decay_pct: tel_report.summary.burst_to_sustained_decay_pct.map(round1),
        duration_secs: cfg.single_core_secs.max(1) + multi_secs,
        telemetry_samples: tel_report.samples.len(),
        result_url: None,
        method: Some(CpuMethod {
            single_warmup_ms: SINGLE_WARMUP_MS,
            multi_warmup_ms: MULTI_WARMUP_MS,
            single_window_ms,
            multi_window_ms,
            multi_throughput_cv_pct: throughput_cv(&tel_report),
        }),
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

    let (_ops, tel_report, _window_ms) = run_multicore_window(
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
        burst_score: tel_report
            .burst_ops_avg
            .map(|ops| round1(ops / NATIVE_OPS_PER_INDEX_PT)),
        sustained_p50_score: tel_report
            .sustained_ops_p50
            .map(|ops| round1(ops / NATIVE_OPS_PER_INDEX_PT)),
        sustained_p95_floor_score: tel_report
            .sustained_ops_p05
            .map(|ops| round1(ops / NATIVE_OPS_PER_INDEX_PT)),
        burst_to_sustained_decay_pct: tel_report.summary.burst_to_sustained_decay_pct.map(round1),
        telemetry: tel_report,
    }
}

fn run_single_core_window(
    seed: u64,
    lite_mode: bool,
    pin_cpu: Option<usize>,
    duration: Duration,
) -> (f64, bool, u64) {
    let handle = thread::Builder::new()
        .name("yabs-cpu-sc".to_string())
        .spawn(move || {
            let affinity_applied = pin_cpu.is_none_or(|cpu_id| {
                yabs_sys::affinity::pin_current_thread_to_cpu(cpu_id).unwrap_or(false)
            });
            let mut pad = Scratchpad::new(seed, 0, lite_mode);
            let mut state = seed;

            let warmup_end = Instant::now() + Duration::from_millis(SINGLE_WARMUP_MS);
            while Instant::now() < warmup_end {
                pad.run_one_op(&mut state);
            }

            let measurement_start = Instant::now();
            let total_deadline = measurement_start + duration;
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
                return (0.0, affinity_applied, measurement_start.elapsed().as_millis() as u64);
            }
            slice_rates.sort_by(|a, b| a.total_cmp(b));
            let mid = slice_rates.len() / 2;
            let median = if slice_rates.len() % 2 == 1 {
                slice_rates[mid]
            } else {
                (slice_rates[mid - 1] + slice_rates[mid]) / 2.0
            };
            (median, affinity_applied, measurement_start.elapsed().as_millis() as u64)
        })
        .expect("failed to spawn single-core cpu worker");

    handle.join().unwrap_or((0.0, false, 0))
}

fn throughput_cv(report: &TelemetryReport) -> Metric<f64> {
    let rates: Vec<_> = report.samples.iter().filter_map(|sample| sample.ops_per_sec().value()).collect();
    if rates.len() < 5 {
        return Metric::Unavailable(UnavailReason::InsufficientSamples);
    }
    let mean = rates.iter().sum::<f64>() / rates.len() as f64;
    if mean == 0.0 {
        return Metric::Unavailable(UnavailReason::NotApplicable);
    }
    let variance = rates.iter().map(|rate| (rate - mean).powi(2)).sum::<f64>() / (rates.len() - 1) as f64;
    Metric::Measured(round1(variance.sqrt() / mean * 100.0))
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
        if std::arch::is_aarch64_feature_detected!("neon") {
            return "NEON";
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    "Scalar"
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
    #[cfg(target_arch = "aarch64")]
    if std::arch::is_aarch64_feature_detected!("neon") {
        // SAFETY: Runtime feature detection above enables the NEON implementation.
        return unsafe { fp64_dot8_neon(a, b, seed_f) };
    }
    fp64_dot8_scalar(a, b, seed_f)
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn fp64_dot8_neon(a: &[f64; 512], b: &[f64; 512], seed_f: f64) -> f64 {
    use std::arch::aarch64::{vaddvq_f64, vdupq_n_f64, vfmaq_f64, vld1q_f64};
    let mut acc = [vdupq_n_f64(seed_f); 4];
    for base in (0..512).step_by(8) {
        for (lane, sum) in acc.iter_mut().enumerate() {
            let offset = base + lane * 2;
            // SAFETY: Each offset covers two initialized elements within both arrays.
            unsafe {
                *sum = vfmaq_f64(
                    *sum,
                    vld1q_f64(a.as_ptr().add(offset)),
                    vld1q_f64(b.as_ptr().add(offset)),
                );
            }
        }
    }
    let [a, b, c, d] = acc.map(|lane| vaddvq_f64(lane));
    (a + b) + (c + d)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2", enable = "fma")]
unsafe fn fp64_dot8_avx2(a: &[f64; 512], b: &[f64; 512], seed_f: f64) -> f64 {
    use std::arch::x86_64::{_mm256_fmadd_pd, _mm256_loadu_pd, _mm256_set1_pd, _mm256_storeu_pd};
    let mut acc = [_mm256_set1_pd(seed_f); 2];
    for base in (0..512).step_by(8) {
        for (lane, sum) in acc.iter_mut().enumerate() {
            let offset = base + lane * 4;
            // SAFETY: Each unaligned load covers four elements within both arrays.
            unsafe {
                *sum = _mm256_fmadd_pd(
                    _mm256_loadu_pd(a.as_ptr().add(offset)),
                    _mm256_loadu_pd(b.as_ptr().add(offset)),
                    *sum,
                );
            }
        }
    }
    let mut lanes = [0.0; 8];
    // SAFETY: The two nonoverlapping stores cover exactly the eight output lanes.
    unsafe {
        _mm256_storeu_pd(lanes.as_mut_ptr(), acc[0]);
        _mm256_storeu_pd(lanes.as_mut_ptr().add(4), acc[1]);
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
