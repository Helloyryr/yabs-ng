use crate::arch::{
    sha256::{ShaKernel, MESSAGE_BYTES},
    DotKernel,
};
use crate::prng::ChaCha8Rng;
use std::hint::black_box;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::{Duration, Instant};
use yabs_core::bench_model::{Confidence, CpuBenchResult, CpuMethod};
use yabs_core::envelope::IsolationMode;
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::model::{PreflightPlan, SystemFingerprint};
use yabs_core::rating::{CpuPsiBasis, ScoreScale};
use yabs_telemetry::sampler::{start_isolated_sampler, CpuPsiWindow, SamplerConfig, SAMPLE_INTERVAL};
use yabs_telemetry::stats::{interpolated_quantile, TelemetryReport};

/// Native Index scale divisor shared by every architecture (honestly reported as "Native Index", never "GB6-eq")
pub const NATIVE_OPS_PER_INDEX_PT: f64 = 24.0;
const QUICK_WARMUP_MS: u64 = 300;
const FULL_WARMUP_MS: u64 = 800;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct CpuBenchConfig {
    pub seed: u64,
    pub full: bool,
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
    dot_kernel: DotKernel,
    sha_kernel: ShaKernel,
    crypto_block: [u8; MESSAGE_BYTES],
    /// Unified 1 MiB table across full and lite modes so single-core scores share one identical scale
    cache_table: Vec<u64>,
    fp_a: [f64; 512],
    fp_b: [f64; 512],
}

impl Scratchpad {
    fn new(seed: u64, thread_id: u64, dot_kernel: DotKernel) -> Self {
        let mut rng = ChaCha8Rng::new(seed, 0xC0DE_0002 ^ thread_id);
        let mut crypto_block = [0u8; MESSAGE_BYTES];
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
            dot_kernel,
            sha_kernel: ShaKernel::detect(),
            crypto_block,
            cache_table,
            fp_a,
            fp_b,
        }
    }

    #[inline(never)]
    fn run_one_op(&mut self, state: &mut u64) {
        self.crypto_block[0..8].copy_from_slice(&state.to_le_bytes());
        let digest = self.sha_kernel.digest(&self.crypto_block);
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
        let fp_sum = self.dot_kernel.run(&self.fp_a, &self.fp_b, seed_f);

        *state = acc ^ fp_sum.to_bits();
    }
}

pub struct CpuPlacement {
    pub harness_cpu: Option<usize>,
    pub workload_cpus: Vec<usize>,
    pub threads: usize,
}

pub fn resolve_cpu_topology(
    fp: &SystemFingerprint,
    plan: &PreflightPlan,
    isolation: &IsolationMode,
) -> CpuPlacement {
    let (harness_cpu, workload_cpus, threads) = match isolation {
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
    };
    CpuPlacement { harness_cpu, workload_cpus, threads }
}

fn run_multicore_window(
    seed: u64,
    dot_kernel: DotKernel,
    multi_secs: u64,
    warmup_ms: u64,
    fp: &SystemFingerprint,
    isolation: &IsolationMode,
    placement: &CpuPlacement,
) -> (TelemetryReport, u64) {
    let CpuPlacement { harness_cpu, workload_cpus, threads: multi_threads } = placement;
    let multi_threads = *multi_threads;
    let stop_flag = Arc::new(AtomicBool::new(false));
    let ops_counter = Arc::new(AtomicU64::new(0));
    let pin_failed = Arc::new(AtomicBool::new(false));
    let ready_barrier = Arc::new(Barrier::new(multi_threads + 1));
    let warmup_barrier = Arc::new(Barrier::new(multi_threads + 1));
    let start_barrier = Arc::new(Barrier::new(multi_threads + 1));

    let mut workers = Vec::with_capacity(multi_threads);
    for tid in 0..multi_threads {
        let stop_c = Arc::clone(&stop_flag);
        let ops_c = Arc::clone(&ops_counter);
        let ready_c = Arc::clone(&ready_barrier);
        let pin_failed_c = Arc::clone(&pin_failed);
        let warmed_c = Arc::clone(&warmup_barrier);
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
                    if !yabs_pal::affinity::pin_current_thread_to_cpu(cpu_id).unwrap_or(false) {
                        pin_failed_c.store(true, Ordering::Relaxed);
                    }
                }
                let mut pad = Scratchpad::new(seed, tid as u64 + 1, dot_kernel);
                let mut state = seed.wrapping_add(tid as u64);
                let mut local_batch = 0u64;

                // 所有工作线程就绪后统一热身 400ms，消除冷启动调度抖动导致的 Burst 倒挂
                ready_c.wait();
                let warmup_end = Instant::now() + Duration::from_millis(warmup_ms);
                while Instant::now() < warmup_end && !crate::cmd::is_aborted() {
                    pad.run_one_op(&mut state);
                }
                warmed_c.wait();
                start_c.wait();

                while !stop_c.load(Ordering::Relaxed) {
                    pad.run_one_op(&mut state);
                    local_batch += 1;
                    if local_batch >= 8 {
                        ops_c.fetch_add(local_batch, Ordering::Relaxed);
                        local_batch = 0;
                    }
                }
                black_box(state);
                if local_batch > 0 {
                    ops_c.fetch_add(local_batch, Ordering::Relaxed);
                }
            })
            .expect("failed to spawn cpu worker");
        workers.push(handle);
    }

    ready_barrier.wait();
    warmup_barrier.wait();
    let sampler = start_isolated_sampler(
        SamplerConfig {
            harness_cpu: *harness_cpu,
            cgroup_v2_dir: fp.cgroup_v2_path.as_ref().map(PathBuf::from),
            cpu_quota_unlimited: fp.virt.cpu_quota_unlimited(),
            monitor_cpus: fp.cpu.available_cpus.clone(),
            expected_secs: multi_secs as usize,
            balloon_or_ksm_detected: !fp.virt.oversell_signals.is_empty(),
        },
        Some(Arc::clone(&ops_counter)),
    );

    let start = Instant::now();
    start_barrier.wait();
    let _ = crate::cmd::interruptible_sleep(Duration::from_secs(multi_secs));
    let elapsed = start.elapsed();
    stop_flag.store(true, Ordering::Release);
    let mut tel_report = sampler.stop_and_collect();

    for w in workers {
        let _ = w.join();
    }

    tel_report.affinity_applied &= !pin_failed.load(Ordering::Relaxed);
    (tel_report, elapsed.as_millis() as u64)
}

pub fn run_cpu_benchmark(
    cfg: &CpuBenchConfig,
    fp: &SystemFingerprint,
    plan: &PreflightPlan,
    isolation: &IsolationMode,
) -> (CpuBenchResult, TelemetryReport) {
    run_cpu_with_updates(cfg, fp, plan, isolation, |_, _| {})
}

pub fn run_cpu_with_updates(
    cfg: &CpuBenchConfig,
    fp: &SystemFingerprint,
    plan: &PreflightPlan,
    isolation: &IsolationMode,
    mut update: impl FnMut(CpuBenchResult, TelemetryReport),
) -> (CpuBenchResult, TelemetryReport) {
    let dot_kernel = DotKernel::detect();
    let placement = resolve_cpu_topology(fp, plan, isolation);
    let workload_cpus = &placement.workload_cpus;
    let multi_threads = placement.threads;

    let warmup_ms = if cfg.full {
        FULL_WARMUP_MS
    } else {
        QUICK_WARMUP_MS
    };
    let single_pin = matches!(isolation, IsolationMode::StrictPinned { .. })
        .then(|| workload_cpus.first().copied())
        .flatten();
    let idle_window = CpuPsiWindow::start();
    if idle_window.has_counter() {
        let _ = crate::cmd::interruptible_sleep(Duration::from_millis(500));
    }
    let idle_psi = idle_window.finish();
    let (single_rates, single_affinity_applied, single_window_ms, single_psi) = run_single_core_window(
        cfg.seed,
        dot_kernel,
        single_pin,
        Duration::from_secs(cfg.single_core_secs.max(1)),
        warmup_ms,
        SAMPLE_INTERVAL,
    );

    let single = SliceStats::new(&single_rates);
    let single_score = round1(single.median / NATIVE_OPS_PER_INDEX_PT);
    let isa_tag = dot_kernel.kind.as_str();
    let mut method = CpuMethod {
        native_kernel: Some(dot_kernel.kind),
        optimization_level: Some(env!("YABS_ENGINE_OPT_LEVEL").into()),
        sha256_kernel: Some(ShaKernel::detect().name.into()),
        single_warmup_ms: warmup_ms,
        multi_warmup_ms: 0,
        single_window_ms,
        multi_window_ms: 0,
        multi_throughput_cv_pct: Metric::default(),
        single_slice_scores: single_rates.iter().map(|rate| rate / NATIVE_OPS_PER_INDEX_PT).collect(),
        multi_slice_scores: Vec::new(),
    };
    let result = CpuBenchResult {
        engine: format!("{} (chacha8-sha256-l3-{})", plan.cpu_engine, isa_tag.to_ascii_lowercase()),
        score_label: format!("Native Index · {isa_tag}"),
        score_scale: Some(ScoreScale::NativeIndex),
        threads_used: multi_threads,
        single_core_ops_per_sec: round1(single.median),
        single_core_score: single_score,
        sc_cv_pct: single.cv,
        sc_iqr_pct: single.iqr,
        confidence: single.cv.map(Confidence::from_cv),
        duration_secs: single_window_ms.div_ceil(1000),
        ..Default::default()
    };
    let capped = crate::cmd::is_aborted();
    if capped || !single_rates.is_empty() {
        let mut telemetry = yabs_telemetry::stats::summarize(
            Vec::new(), false, Metric::default(), single_affinity_applied,
        );
        telemetry.summary.idle_cpu_psi_pct = Some(idle_psi);
        telemetry.summary.single_core_cpu_psi_pct = Some(single_psi);
        let partial = CpuBenchResult {
            method: Some(method.clone()),
            ..result.clone()
        };
        if capped {
            return (partial, telemetry);
        }
        update(partial, telemetry);
    }

    let multi_secs = cfg.multi_core_secs.max(2);
    let (mut tel_report, multi_window_ms) = run_multicore_window(
        cfg.seed,
        dot_kernel,
        multi_secs,
        warmup_ms,
        fp,
        isolation,
        &placement,
    );

    tel_report.affinity_applied &= single_affinity_applied;
    let multi_rates = multi_slice_rates(&tel_report);
    let multi = SliceStats::new(&multi_rates);
    let summary = &mut tel_report.summary;
    summary.idle_cpu_psi_pct = Some(idle_psi);
    summary.single_core_cpu_psi_pct = Some(single_psi);
    summary.multi_core_cpu_psi_pct = Some(if summary.cpu_psi_basis == Some(CpuPsiBasis::Avg10) {
        Metric::Unavailable(UnavailReason::KernelUnexposed)
    } else {
        summary.psi_cpu_some_pct
    });
    let eligible_cpus = if tel_report.affinity_applied && matches!(isolation, IsolationMode::StrictPinned { .. }) {
        workload_cpus.len()
    } else {
        fp.cpu.available_cpus.len()
    };
    summary.cpu_psi_capacity = effective_cpu_capacity(eligible_cpus, fp.cgroup_cpu_quota);
    summary.self_induced_cpu_psi = summary.assess_cpu_psi(multi_threads, multi.cv);
    let multi_score = round1(multi.median / NATIVE_OPS_PER_INDEX_PT);
    let confidence = [single.cv, multi.cv]
        .into_iter()
        .flatten()
        .reduce(f64::max)
        .map(Confidence::from_cv);
    if confidence == Some(Confidence::Noisy) && tel_report.burst_ops_avg.value().is_some() {
        summary.burst_to_sustained_decay_pct = Metric::Unavailable(UnavailReason::NotApplicable);
    }
    method.multi_warmup_ms = warmup_ms;
    method.multi_window_ms = multi_window_ms;
    method.multi_throughput_cv_pct = multi.cv.map_or(Metric::default(), Metric::Measured);
    method.multi_slice_scores = multi_rates.iter().map(|rate| rate / NATIVE_OPS_PER_INDEX_PT).collect();
    let result = CpuBenchResult {
        multi_core_ops_per_sec: round1(multi.median),
        multi_core_score: multi_score,
        scaling_ratio: (multi_threads > 1)
            .then(|| CpuBenchResult::score_ratio(single_score, multi_score))
            .flatten(),
        mc_cv_pct: multi.cv,
        mc_iqr_pct: multi.iqr,
        confidence,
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
        method: Some(method),
        ..result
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
    let dot_kernel = DotKernel::detect();
    let placement = resolve_cpu_topology(fp, plan, isolation);
    let secs = duration_secs.max(8);

    let (tel_report, _window_ms) = run_multicore_window(
        seed,
        dot_kernel,
        secs,
        QUICK_WARMUP_MS,
        fp,
        isolation,
        &placement,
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

fn effective_cpu_capacity(eligible_cpus: usize, quota: Option<f64>) -> Option<f64> {
    (eligible_cpus > 0).then(|| {
        let capacity = eligible_cpus as f64;
        quota.filter(|v| v.is_finite() && *v > 0.0).map_or(capacity, |v| v.min(capacity))
    })
}

fn run_single_core_window(
    seed: u64,
    dot_kernel: DotKernel,
    pin_cpu: Option<usize>,
    duration: Duration,
    warmup_ms: u64,
    slice_len: Duration,
) -> (Vec<f64>, bool, u64, Metric<f64>) {
    let handle = thread::Builder::new()
        .name("yabs-cpu-sc".to_string())
        .spawn(move || {
            let affinity_applied = pin_cpu.is_none_or(|cpu_id| {
                yabs_pal::affinity::pin_current_thread_to_cpu(cpu_id).unwrap_or(false)
            });
            let mut pad = Scratchpad::new(seed, 0, dot_kernel);
            let mut state = seed;

            let warmup_end = Instant::now() + Duration::from_millis(warmup_ms);
            while Instant::now() < warmup_end && !crate::cmd::is_aborted() {
                pad.run_one_op(&mut state);
            }

            let pressure = CpuPsiWindow::start();
            let measurement_start = Instant::now();
            let total_deadline = measurement_start + duration;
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
                if elapsed >= slice_len.as_secs_f64() * 0.5 {
                    slice_rates.push(ops as f64 / elapsed);
                }
            }
            black_box(state);
            (
                slice_rates,
                affinity_applied,
                measurement_start.elapsed().as_millis() as u64,
                pressure.finish(),
            )
        })
        .expect("failed to spawn single-core cpu worker");

    handle.join().unwrap_or_default()
}

fn multi_slice_rates(report: &TelemetryReport) -> Vec<f64> {
    report
        .samples
        .iter()
        .filter_map(|sample| sample.scored_ops_per_sec().value())
        .collect()
}

#[derive(Default)]
struct SliceStats {
    median: f64,
    cv: Option<f64>,
    iqr: Option<f64>,
}

impl SliceStats {
    fn new(values: &[f64]) -> Self {
        if values.is_empty() {
            return Self::default();
        }
        let mut sorted = values.to_vec();
        sorted.sort_by(f64::total_cmp);
        let quantile = |q| interpolated_quantile(&sorted, q);
        let median = quantile(0.5);
        if sorted.len() < 4 || median == 0.0 {
            return Self {
                median,
                ..Self::default()
            };
        }
        let mean = sorted.iter().sum::<f64>() / sorted.len() as f64;
        let variance =
            sorted.iter().map(|rate| (rate - mean).powi(2)).sum::<f64>() / sorted.len() as f64;
        Self {
            median,
            cv: Some(variance.sqrt() / mean * 100.0),
            iqr: Some((quantile(0.75) - quantile(0.25)) / median * 100.0),
        }
    }
}

pub fn active_native_isa_tag() -> &'static str {
    DotKernel::detect().kind.as_str()
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use yabs_telemetry::stats::{summarize, TelemetrySample};

    #[test]
    fn multi_slice_rates_keep_eight_nominal_slices_and_filter_short_intervals() {
        assert_eq!(SAMPLE_INTERVAL, Duration::from_millis(250));
        let mut report = summarize(
            (1..=8)
                .map(|slice| TelemetrySample {
                    elapsed_ms: slice * 250,
                    interval_us: 250_000,
                    ops_delta: Metric::Measured(slice * 250),
                    ..Default::default()
                })
                .collect(),
            false,
            Metric::default(),
            false,
        );
        assert_eq!(
            multi_slice_rates(&report),
            [1000.0, 2000.0, 3000.0, 4000.0, 5000.0, 6000.0, 7000.0, 8000.0]
        );
        assert_eq!(report.sustained_ops_p50, Metric::Measured(4500.0));

        // A delayed tick can leave a short following interval even in a 2 s window.
        report.samples[6].elapsed_ms += 26;
        report.samples[6].interval_us += 26_000;
        report.samples[6].ops_delta = Metric::Measured(1932);
        report.samples[7].interval_us -= 26_000;
        let report = summarize(report.samples, false, Metric::default(), false);
        assert_eq!(
            multi_slice_rates(&report),
            [1000.0, 2000.0, 3000.0, 4000.0, 5000.0, 6000.0, 7000.0]
        );
        assert_eq!(report.samples.len(), 8);
        assert_eq!(report.sustained_ops_p50, Metric::Measured(4000.0));
        assert_eq!(report.sustained_ops_p05, Metric::default());
    }

    #[test]
    fn slice_dispersion_confidence_uses_real_throughput_spread() {
        for (values, expected_cv, expected_confidence) in [
            ([99.5, 100.5, 99.5, 100.5], 0.5, Confidence::High),
            ([91.8, 108.2, 91.8, 108.2], 8.2, Confidence::Noisy),
        ] {
            let stats = SliceStats::new(&values);
            assert!((stats.cv.unwrap() - expected_cv).abs() < 1e-10);
            assert_eq!(Confidence::from_cv(stats.cv.unwrap()), expected_confidence);
            assert_eq!(stats.median, 100.0);
            assert!(stats.iqr.unwrap() > 0.0);
        }
    }

    #[test]
    fn scratchpad_checksum_matches_scalar_and_reference_sha() {
        let seed = 0x5941_4253;
        let mut reference = Scratchpad::new(seed, 0, DotKernel::scalar());
        reference.sha_kernel = ShaKernel::reference();
        let mut accelerated = Scratchpad::new(seed, 0, DotKernel::detect());
        let (mut scalar, mut native) = (12345u64, 12345u64);
        let mut checksum = 0u64;
        for _ in 0..64 {
            reference.run_one_op(&mut scalar);
            accelerated.run_one_op(&mut native);
            assert_eq!(scalar, native);
            checksum = checksum.rotate_left(1) ^ native;
        }
        assert_eq!(checksum, 0x2613466e67284c78);
    }

    #[test]
    fn single_worker_scalar_window_produces_valid_throughput_slices() {
        let placement = CpuPlacement { harness_cpu: None, workload_cpus: Vec::new(), threads: 1 };
        let isolation = IsolationMode::SharedLightweight { reason: "scalar test".into() };
        let (report, elapsed) = run_multicore_window(
            0x5941_4253, DotKernel::scalar(), 2, 0, &SystemFingerprint::default(), &isolation, &placement,
        );
        let rates = multi_slice_rates(&report);
        assert!(elapsed >= 2000 && !rates.is_empty());
        assert!(rates.iter().all(|rate| rate.is_finite() && *rate > 0.0));
    }
}
