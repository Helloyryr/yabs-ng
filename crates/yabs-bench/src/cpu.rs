mod compress;
mod gemm;
mod graph;
mod img;
mod int8;
mod parse;
mod query;
mod ray;
mod scoring;

use crate::prng::ChaCha8Rng;
use scoring::{PhaseScore, Slice};
pub use scoring::{BASE_SCORE, REF_OPS_V3};
use std::hint::black_box;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::{Duration, Instant};
use yabs_core::bench_model::{
    Confidence, CpuBenchResult, CpuKernelCategory, CpuKernelResult, CpuMethod, CpuSubscores,
    NativeCpuKernel,
};
use yabs_core::envelope::IsolationMode;
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::model::{PreflightPlan, SystemFingerprint};
use yabs_core::rating::{CpuPsiBasis, ScoreScale};
use yabs_telemetry::sampler::{sample_idle_cpu, start_isolated_sampler, CpuPsiWindow, SamplerConfig};
use yabs_telemetry::stats::{summarize, TelemetryReport};

const IDS: [&str; 8] = [
    "int_compress",
    "int_parse",
    "int_graph",
    "int_query",
    "fp_gemm_filter",
    "fp_raytrace",
    "ai_int8_gemm",
    "vec_img_conv",
];
const KERNELS: usize = IDS.len();
pub const SLICES_PER_ROUND: usize = KERNELS * 2;
// Subdivide accounting only. Neither the 16-slice schedule nor the worker
// barriers change, so the stability series retains its original time base.
const BINS: usize = 4;
const ROUND: Duration = Duration::from_secs(3);
const MIN_SLICE: Duration = Duration::from_millis(90);
const WARMUP_PER_KERNEL: Duration = Duration::from_millis(6);

#[derive(Clone, Copy)]
struct Dispatch {
    fp: gemm::Dispatch,
    int8: int8::Dispatch,
}

impl Dispatch {
    fn detect() -> Self {
        Self { fp: gemm::Dispatch::detect(), int8: int8::Dispatch::detect() }
    }

    fn tag(self) -> &'static str {
        match (
            reported_kernel(self.fp.kind(), self.int8.isa),
            self.int8.isa,
        ) {
            (NativeCpuKernel::Neon, Some("DotProd")) => "NEON+DotProd",
            (NativeCpuKernel::Scalar, Some("AVX2")) => "AVX2 INT8",
            (kind, _) => isa_tag(kind),
        }
    }

    #[cfg(test)]
    fn scalar() -> Self {
        Self {
            fp: gemm::Dispatch::scalar(),
            int8: int8::Dispatch::scalar(),
        }
    }
}

fn reported_kernel(fp: NativeCpuKernel, int8_isa: Option<&str>) -> NativeCpuKernel {
    match (fp, int8_isa) {
        (NativeCpuKernel::Avx2Fma, Some("VNNI")) => NativeCpuKernel::Avx2FmaVnni,
        (_, Some("VNNI")) => NativeCpuKernel::Avx512Vnni,
        (fp, _) => fp,
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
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

fn mix(state: u64, value: u64) -> u64 {
    (state.rotate_left(7) ^ value).wrapping_mul(0x9e37_79b1_85eb_ca87)
}

fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    })
}

struct Dataset {
    compress: Vec<u8>,
    parse: parse::Source,
    graph: graph::Graph,
    query: query::Data,
    images: gemm::Images,
    scene: ray::Scene,
    int8: int8::Input,
    image_conv: img::Input,
}

impl Dataset {
    fn new(seed: u64) -> Self {
        Self {
            compress: compress::input(seed),
            parse: parse::input(seed),
            graph: graph::input(seed),
            query: query::input(seed),
            images: gemm::input(seed),
            scene: ray::input(seed),
            int8: int8::input(seed),
            image_conv: img::input(seed),
        }
    }
}

struct Scratch {
    compress: compress::Scratch,
    parse: parse::Scratch,
    graph: graph::Scratch,
    query: query::Scratch,
    gemm: gemm::Scratch,
    int8: int8::Scratch,
    image_conv: img::Scratch,
}

impl Scratch {
    fn new() -> Self {
        Self {
            compress: compress::Scratch::new(),
            parse: parse::Scratch::new(),
            graph: graph::Scratch::new(),
            query: query::Scratch::new(),
            gemm: gemm::Scratch::new(),
            int8: int8::Scratch::new(),
            image_conv: img::Scratch::new(),
        }
    }

    #[inline(never)]
    fn run(&mut self, data: &Dataset, dispatch: Dispatch, kernel: usize, unit: usize) -> u64 {
        let data = black_box(data);
        let unit = black_box(unit);
        let digest = match kernel {
            0 => self.compress.run(&data.compress, unit),
            1 => self.parse.run(&data.parse, unit),
            2 => self.graph.run(&data.graph, unit),
            3 => self.query.run(&data.query, unit),
            4 => self.gemm.run(dispatch.fp, &data.images, unit),
            5 => data.scene.run(unit),
            6 => { self.int8.run(dispatch.int8, &data.int8, unit); 0 }
            7 => { self.image_conv.run(dispatch.fp, &data.image_conv, unit); 0 }
            _ => unreachable!(),
        };
        black_box(digest)
    }

    // Full verification of fixed units happens outside timed slices. Timed AI
    // units retain the whole output without charging it for a serial hash.
    fn digest(&mut self, data: &Dataset, dispatch: Dispatch, kernel: usize, unit: usize) -> u64 {
        let legacy = self.run(data, dispatch, kernel, unit);
        match kernel {
            6 => self.int8.digest(),
            7 => self.image_conv.digest(),
            _ => legacy,
        }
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
    CpuPlacement {
        harness_cpu,
        workload_cpus,
        threads,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Schedule {
    rounds: usize,
    slice: Duration,
}

impl Schedule {
    fn new(requested: Duration, available: Duration) -> Self {
        let wall = requested.min(available);
        let rounds = (wall.as_millis().div_ceil(ROUND.as_millis()) as usize)
            .min(wall.as_millis() as usize / (SLICES_PER_ROUND * MIN_SLICE.as_millis() as usize));
        let slice = if rounds == 0 {
            Duration::ZERO
        } else {
            wall / (rounds * SLICES_PER_ROUND) as u32
        };
        Self { rounds, slice }
    }

    fn slices(self) -> usize {
        self.rounds * SLICES_PER_ROUND
    }
}

struct Phase {
    slices: Vec<Slice>,
    checksums: [u64; KERNELS],
    warmup_ms: u64,
    window_ms: u64,
    affinity: bool,
}

struct Pool {
    crossing: Barrier,
    stop: AtomicBool,
    pin_failed: AtomicBool,
    deadline_us: AtomicU64,
    counts: Vec<[AtomicU64; BINS]>,
}

fn phase(
    data: &Arc<Dataset>,
    dispatch: Dispatch,
    pins: &[Option<usize>],
    schedule: Schedule,
    on_start: impl FnOnce(),
) -> Phase {
    let pool = Pool {
        crossing: Barrier::new(pins.len() + 1),
        stop: AtomicBool::new(false),
        pin_failed: AtomicBool::new(false),
        deadline_us: AtomicU64::new(0),
        counts: pins.iter().map(|_| Default::default()).collect(),
    };
    let epoch = Instant::now();
    let micros = || epoch.elapsed().as_micros() as u64;
    let slice_us = schedule.slice.as_micros() as u64;
    let bin_us = slice_us / BINS as u64;
    let mut slices = Vec::with_capacity(schedule.slices());
    let mut checksums = [0; KERNELS];
    let mut warmup_ms = 0;
    let mut window_ms = 0;
    thread::scope(|scope| {
        let mut workers = Vec::with_capacity(pins.len());
        for (id, &pin) in pins.iter().enumerate() {
            let data = Arc::clone(data);
            let pool = &pool;
            workers.push(
                thread::Builder::new()
                    .name(if pins.len() == 1 {
                        "yabs-cpu-sc".into()
                    } else {
                        format!("yabs-cpu-w{id}")
                    })
                    .spawn_scoped(scope, move || {
                        if pin.is_some_and(|cpu| {
                            !yabs_pal::affinity::pin_current_thread_to_cpu(cpu).unwrap_or(false)
                        }) {
                            pool.pin_failed.store(true, Ordering::Relaxed);
                        }
                        let mut scratch = Scratch::new();
                        let mut reference = [0; KERNELS];
                        let mut units =
                            std::array::from_fn::<_, KERNELS, _>(|kernel| id * 17 + kernel * 13);
                        pool.crossing.wait();
                        for kernel in 0..KERNELS {
                            if crate::cmd::is_aborted() {
                                break;
                            }
                            let until = Instant::now() + WARMUP_PER_KERNEL;
                            // Worker 0 records one fixed set of units, independent of timed iteration counts.
                            if id == 0 {
                                reference[kernel] =
                                    [0, 17, 29].into_iter().fold(0, |digest, unit| {
                                        mix(digest, scratch.digest(&data, dispatch, kernel, unit))
                                    });
                            }
                            while Instant::now() < until && !crate::cmd::is_aborted() {
                                scratch.run(&data, dispatch, kernel, units[kernel]);
                                units[kernel] = units[kernel].wrapping_add(1);
                            }
                        }
                        pool.crossing.wait();
                        for i in 0..schedule.slices() {
                            pool.crossing.wait();
                            if pool.stop.load(Ordering::Relaxed) {
                                break;
                            }
                            let kernel = i / 2 % KERNELS;
                            let until = pool.deadline_us.load(Ordering::Relaxed);
                            for (bin, counter) in pool.counts[id].iter().enumerate() {
                                let end = if bin + 1 == BINS {
                                    until
                                } else {
                                    until - slice_us + (bin as u64 + 1) * bin_us
                                };
                                let mut count = 0;
                                while micros() < end && !crate::cmd::is_aborted() {
                                    scratch.run(&data, dispatch, kernel, units[kernel]);
                                    units[kernel] = units[kernel].wrapping_add(1);
                                    count += 1;
                                }
                                counter.store(count, Ordering::Relaxed);
                            }
                            pool.crossing.wait();
                        }
                        reference
                    })
                    .expect("failed to spawn CPU worker"),
            );
        }
        pool.crossing.wait();
        let warmup_start = micros();
        pool.crossing.wait();
        warmup_ms = (micros() - warmup_start).div_ceil(1_000);
        on_start();
        let start = micros();
        for _ in 0..schedule.slices() {
            let t0 = micros();
            let stop = crate::cmd::is_aborted();
            pool.stop.store(stop, Ordering::Relaxed);
            pool.deadline_us
                .store(t0 + slice_us, Ordering::Relaxed);
            pool.crossing.wait();
            if stop {
                break;
            }
            pool.crossing.wait();
            let now = micros();
            if crate::cmd::is_aborted() {
                continue;
            }
            let counts = std::array::from_fn(|bin| {
                pool.counts.iter().map(|worker| worker[bin].load(Ordering::Relaxed)).sum()
            });
            slices.push(Slice::measured(counts, bin_us, (now - t0).max(1), (now - start).div_ceil(1_000)));
        }
        window_ms = (micros() - start).div_ceil(1_000);
        for (id, worker) in workers.into_iter().enumerate() {
            let reference = worker.join().expect("CPU worker panicked");
            if id == 0 {
                checksums = reference;
            }
        }
    });
    Phase {
        slices,
        checksums,
        warmup_ms,
        window_ms,
        affinity: !pool.pin_failed.load(Ordering::Relaxed),
    }
}

fn multicore(
    data: &Arc<Dataset>,
    dispatch: Dispatch,
    schedule: Schedule,
    fp: &SystemFingerprint,
    isolation: &IsolationMode,
    placement: &CpuPlacement,
) -> (Phase, TelemetryReport) {
    let pins: Vec<_> = (0..placement.threads)
        .map(|tid| {
            if matches!(isolation, IsolationMode::StrictPinned { .. }) {
                placement.workload_cpus.get(tid).copied()
            } else {
                None
            }
        })
        .collect();
    let mut sampler = None;
    let phase = phase(data, dispatch, &pins, schedule, || {
        sampler = Some(start_isolated_sampler(
            SamplerConfig {
                harness_cpu: placement.harness_cpu,
                cgroup_v2_dir: fp.cgroup_v2_path.as_ref().map(PathBuf::from),
                cpu_quota_unlimited: fp.virt.cpu_quota_unlimited(),
                monitor_cpus: fp.cpu.available_cpus.clone(),
                expected_secs: (schedule.slice * schedule.slices() as u32).as_secs() as usize,
                balloon_or_ksm_detected: !fp.virt.oversell_signals.is_empty(),
            },
            None,
        ));
    });
    let mut report = sampler.expect("sampler started").stop_and_collect();
    report.affinity_applied &= phase.affinity;
    (phase, report)
}

fn worker_limit(placement: &mut CpuPlacement, fp: &SystemFingerprint) {
    if let Some(available) = fp.memory.effective_available_bytes {
        // Leave 32 MiB for the shared dataset, runtime and telemetry. Budget each
        // worker conservatively even though scratch storage uses less than 1 MiB.
        let max_threads = (available.saturating_sub(32 << 20) / (4 << 20)).max(1);
        placement.threads = placement.threads.min(max_threads as usize);
    }
}

fn effective_cpu_capacity(eligible: usize, quota: Option<f64>) -> Option<f64> {
    (eligible > 0).then(|| {
        let capacity = eligible as f64;
        quota
            .filter(|v| v.is_finite() && *v > 0.0)
            .map_or(capacity, |v| v.min(capacity))
    })
}

fn apply_normalized(telemetry: &mut TelemetryReport, score: &PhaseScore) {
    telemetry.cpu_score_samples.clone_from(&score.samples);
    telemetry.summary.burst_to_sustained_decay_pct = score.decay;
    telemetry.summary.sustained_p95_floor_drop_pct = score.floor_drop;
    telemetry.summary.sustained_jitter_bad_samples = score.bad_samples;
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn initial_schedules(
    single: Duration,
    multi: Duration,
    available: Duration,
) -> (Schedule, Duration) {
    const MIN_PHASE: Duration =
        Duration::from_millis(MIN_SLICE.as_millis() as u64 * SLICES_PER_ROUND as u64);
    if single + multi <= available {
        (Schedule::new(single, single), multi)
    } else if available < MIN_PHASE * 2 {
        (Schedule::new(single, available), Duration::ZERO)
    } else {
        let sc = available
            .mul_f64(single.as_secs_f64() / (single + multi).as_secs_f64())
            .clamp(MIN_PHASE, available - MIN_PHASE);
        (Schedule::new(single, sc), multi.min(available - sc))
    }
}

pub fn run_cpu_benchmark(
    cfg: &CpuBenchConfig,
    fp: &SystemFingerprint,
    plan: &PreflightPlan,
    isolation: &IsolationMode,
) -> (CpuBenchResult, TelemetryReport) {
    let (cpu, telemetry, _) = run_cpu_with_updates(cfg, fp, plan, isolation, |_, _| {});
    (cpu, telemetry)
}

pub fn run_cpu_with_updates(
    cfg: &CpuBenchConfig,
    fp: &SystemFingerprint,
    plan: &PreflightPlan,
    isolation: &IsolationMode,
    mut update: impl FnMut(CpuBenchResult, TelemetryReport),
) -> (CpuBenchResult, TelemetryReport, bool) {
    let dispatch = Dispatch::detect();
    let mut placement = resolve_cpu_topology(fp, plan, isolation);
    worker_limit(&mut placement, fp);
    let pin = matches!(isolation, IsolationMode::StrictPinned { .. })
        .then(|| placement.workload_cpus.first().copied())
        .flatten();
    let data = Arc::new(Dataset::new(cfg.seed));
    let (idle_psi, idle_busy) = sample_idle_cpu(|window| {
        crate::cmd::worker_time_remaining().is_none_or(|remaining| remaining >= window)
            && crate::cmd::interruptible_sleep(window)
    });
    let single_duration = Duration::from_secs(cfg.single_core_secs.max(2));
    let multi_duration = Duration::from_secs(cfg.multi_core_secs.max(2));
    let remaining = crate::cmd::worker_time_remaining().unwrap_or(Duration::MAX);
    let (schedule, planned_multi) = initial_schedules(
        single_duration,
        multi_duration,
        remaining.saturating_sub(Duration::from_millis(450)),
    );
    let mut single_psi = None;
    let sc_phase = phase(&data, dispatch, &[pin], schedule, || {
        single_psi = Some(CpuPsiWindow::start())
    });
    let mut telemetry = summarize(Vec::new(), false, Metric::default(), sc_phase.affinity);
    let single_psi = single_psi.map(CpuPsiWindow::finish);
    telemetry.summary.idle_cpu_psi_pct = Some(idle_psi);
    telemetry.summary.idle_cpu_busy_pct = idle_busy;
    telemetry.summary.single_core_cpu_psi_pct = single_psi;
    let mut result = CpuBenchResult {
        engine: "native-v3-separate-task".into(),
        score_label: format!("Native v3 · 50/30/20 · {}", dispatch.tag()),
        score_scale: Some(ScoreScale::NativeIndex),
        threads_used: placement.threads,
        duration_secs: (sc_phase.window_ms + 500) / 1_000,
        method: Some(CpuMethod {
            native_kernel: Some(reported_kernel(dispatch.fp.kind(), dispatch.int8.isa)),
            optimization_level: Some(env!("YABS_ENGINE_OPT_LEVEL").into()),
            single_warmup_ms: sc_phase.warmup_ms,
            single_window_ms: sc_phase.window_ms,
            ..Default::default()
        }),
        ..Default::default()
    };
    let Some(single) = PhaseScore::new(&sc_phase.slices) else {
        return (
            result,
            telemetry,
            schedule.rounds == 0 || crate::cmd::is_aborted(),
        );
    };
    result.single_core_ops_per_sec = round1(single.estimated_rate);
    result.single_core_score = round1(single.total);
    result.sc_cv_pct = single.cv;
    result.sc_iqr_pct = single.iqr;
    result.confidence = single.cv.map(Confidence::from_cv);
    result.subscores = Some(CpuSubscores {
        int_single: round1(single.int),
        fp_single: round1(single.fp),
        ai_single: Some(round1(single.ai)),
        int_multi: None,
        fp_multi: None,
        ai_multi: None,
    });
    result.kernels = IDS
        .iter()
        .enumerate()
        .map(|(i, &id)| CpuKernelResult {
            id: id.into(),
            category: match i {
                0..4 => CpuKernelCategory::Integer,
                4..6 => CpuKernelCategory::FloatingPoint,
                _ => CpuKernelCategory::AiSimd,
            },
            single_ops_per_sec: round1(single.rates[i]),
            single_score: round1(single.scores[i]),
            multi_ops_per_sec: None,
            multi_score: None,
            checksum: format!("{:016x}", sc_phase.checksums[i]),
            single_round_ops_per_sec: single.rounds.iter().map(|round| round1(round[i])).collect(),
            multi_round_ops_per_sec: Vec::new(),
        })
        .collect();
    if let Some(method) = &mut result.method {
        method.single_slice_scores = single.samples.iter().map(|sample| sample.score).collect();
        method.single_window_ms = single.samples.last().unwrap().elapsed_ms;
    }
    let remaining = crate::cmd::worker_time_remaining().unwrap_or(Duration::MAX);
    let schedule = Schedule::new(
        planned_multi,
        remaining.saturating_sub(Duration::from_millis(300)),
    );
    if schedule.rounds == 0 || crate::cmd::is_aborted() {
        return (result, telemetry, true);
    }
    update(result.clone(), telemetry.clone());
    let (mc_phase, mut telemetry) = multicore(&data, dispatch, schedule, fp, isolation, &placement);
    telemetry.summary.idle_cpu_psi_pct = Some(idle_psi);
    telemetry.summary.idle_cpu_busy_pct = idle_busy;
    telemetry.summary.single_core_cpu_psi_pct = single_psi;
    telemetry.summary.multi_core_cpu_psi_pct = Some(
        if telemetry.summary.cpu_psi_basis == Some(CpuPsiBasis::Avg10) {
            Metric::Unavailable(UnavailReason::KernelUnexposed)
        } else {
            telemetry.summary.psi_cpu_some_pct
        },
    );
    telemetry.affinity_applied &= sc_phase.affinity;
    let Some(multi) = PhaseScore::new(&mc_phase.slices) else {
        return (result, telemetry, crate::cmd::is_aborted());
    };
    let eligible =
        if telemetry.affinity_applied && matches!(isolation, IsolationMode::StrictPinned { .. }) {
            placement.workload_cpus.len()
        } else {
            fp.cpu.available_cpus.len()
        };
    telemetry.summary.cpu_psi_capacity = effective_cpu_capacity(eligible, fp.cgroup_cpu_quota);
    telemetry.summary.self_induced_cpu_psi = telemetry
        .summary
        .assess_cpu_psi(placement.threads, multi.cv);
    apply_normalized(&mut telemetry, &multi);
    result.multi_core_ops_per_sec = round1(multi.estimated_rate);
    result.multi_core_score = round1(multi.total);
    result.scaling_ratio = (placement.threads > 1)
        .then(|| CpuBenchResult::score_ratio(single.total, multi.total))
        .flatten();
    result.mc_cv_pct = multi.cv;
    result.mc_iqr_pct = multi.iqr;
    result.confidence = result.measurement_confidence(multi.floor_drop.value());
    result.burst_score = multi.burst.map(round1);
    result.sustained_p50_score = multi.p50.map(round1);
    result.sustained_p95_floor_score = multi.floor.map(round1);
    result.burst_to_sustained_decay_pct = multi.decay.map(round1);
    result.duration_secs = (sc_phase.window_ms + mc_phase.window_ms + 500) / 1_000;
    result.telemetry_samples = multi.samples.len();
    if let Some(method) = &mut result.method {
        method.multi_slice_scores = multi.samples.iter().map(|sample| sample.score).collect();
        method.multi_window_ms = multi.samples.last().unwrap().elapsed_ms;
        method.multi_warmup_ms = mc_phase.warmup_ms;
        method.multi_throughput_cv_pct = multi.cv.map_or(Metric::default(), Metric::Measured);
    }
    if let Some(subscores) = &mut result.subscores {
        subscores.int_multi = Some(round1(multi.int));
        subscores.fp_multi = Some(round1(multi.fp));
        subscores.ai_multi = Some(round1(multi.ai));
    }
    for (i, kernel) in result.kernels.iter_mut().enumerate() {
        kernel.multi_ops_per_sec = Some(round1(multi.rates[i]));
        kernel.multi_score = Some(round1(multi.scores[i]));
        kernel.multi_round_ops_per_sec =
            multi.rounds.iter().map(|round| round1(round[i])).collect();
    }
    (result, telemetry, crate::cmd::is_aborted())
}

/// Independent native stability probe used after the official Geekbench run.
pub fn run_jitter_probe(
    seed: u64,
    duration_secs: u64,
    fp: &SystemFingerprint,
    plan: &PreflightPlan,
    isolation: &IsolationMode,
) -> JitterProbeResult {
    let mut placement = resolve_cpu_topology(fp, plan, isolation);
    worker_limit(&mut placement, fp);
    let duration = Duration::from_secs(duration_secs.max(8));
    let (phase, mut telemetry) = multicore(
        &Arc::new(Dataset::new(seed)),
        Dispatch::detect(),
        Schedule::new(duration, duration),
        fp,
        isolation,
        &placement,
    );
    let score = PhaseScore::new(&phase.slices);
    if let Some(score) = &score {
        apply_normalized(&mut telemetry, score);
    }
    JitterProbeResult {
        burst_score: score
            .as_ref()
            .map_or(Metric::default(), |s| s.burst.map(round1)),
        sustained_p50_score: score
            .as_ref()
            .map_or(Metric::default(), |s| s.p50.map(round1)),
        sustained_p95_floor_score: score
            .as_ref()
            .map_or(Metric::default(), |s| s.floor.map(round1)),
        burst_to_sustained_decay_pct: score
            .as_ref()
            .map_or(Metric::default(), |s| s.decay.map(round1)),
        telemetry,
    }
}

fn isa_tag(kind: NativeCpuKernel) -> &'static str {
    match kind {
        NativeCpuKernel::Avx2Fma => "AVX2+FMA",
        other => other.as_str(),
    }
}

pub fn active_native_isa_tag() -> &'static str {
    Dispatch::detect().tag()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vnni_provenance_preserves_the_fp32_backend() {
        use NativeCpuKernel::*;

        for (fp, int8, expected, wire) in [
            (Avx2Fma, Some("VNNI"), Avx2FmaVnni, "avx2_fma_vnni"),
            (Scalar, Some("VNNI"), Avx512Vnni, "avx512_vnni"),
            (Avx2Fma, Some("AVX2"), Avx2Fma, "avx2_fma"),
            (Neon, Some("DotProd"), Neon, "neon"),
            (Scalar, None, Scalar, "scalar"),
        ] {
            let kind = reported_kernel(fp, int8);
            assert_eq!(kind, expected);
            assert_eq!(serde_json::to_value(kind).unwrap(), wire);
        }
    }

    #[test]
    fn each_kernel_digest_depends_only_on_input_and_unit() {
        let a = Dataset::new(123);
        let b = Dataset::new(123);
        let another = Dataset::new(124);
        let mut scratch = Scratch::new();
        let dispatch = Dispatch::detect();
        for (kernel, name) in IDS.iter().enumerate() {
            let first = scratch.digest(&a, dispatch, kernel, 17);
            assert_ne!(first, scratch.digest(&another, dispatch, kernel, 17), "{name}");
            assert_eq!(first, scratch.digest(&b, dispatch, kernel, 17), "{name}");
        }
    }

    #[test]
    fn fixed_seed_matches_all_eight_reference_checksums() {
        let data = Dataset::new(0x5941_4253);
        let mut scratch = Scratch::new();
        let expected = [
            0x095d_935b_3e33_f451, 0xd501_2310_8184_da60, 0x18d6_1b09_260d_a50c,
            0x95fa_c0cc_eaa4_81b6, 0xea75_93fe_8a4c_655c, 0xd680_2dd0_d063_b52e,
            0xfb34_a8d0_60b4_e296, 0x936e_9b6c_b3e4_0999,
        ];
        for dispatch in [Dispatch::scalar(), Dispatch::detect()] {
            for (kernel, (&name, &expected)) in IDS.iter().zip(&expected).enumerate() {
                let digest = [0, 17, 29].into_iter().fold(0, |digest, unit| {
                    mix(digest, scratch.digest(&data, dispatch, kernel, unit))
                });
                assert_eq!(digest, expected, "{name} ({})", dispatch.tag());
            }
        }
    }

    #[test]
    #[ignore = "manual Release microbenchmark, run with --ignored --nocapture --test-threads=1"]
    fn release_kernel_throughput() {
        assert_ne!(env!("YABS_ENGINE_OPT_LEVEL"), "0", "use cargo test --release");
        let data = Dataset::new(0x5941_4253);
        let mut scratch = Scratch::new();
        let baseline = Dispatch::scalar();
        let native = Dispatch::detect();
        let mut trial = |kernel, dispatch, duration| {
            let start = Instant::now();
            let mut units = 0;
            while start.elapsed() < duration {
                scratch.run(&data, dispatch, kernel, units);
                units += 1;
            }
            units as f64 / start.elapsed().as_secs_f64()
        };
        println!("kernel,scalar_ops_per_sec,native_ops_per_sec,speedup,path");
        for (kernel, name) in IDS.iter().enumerate() {
            trial(kernel, baseline, Duration::from_millis(25));
            trial(kernel, native, Duration::from_millis(25));
            let mut scalar = [0.; 3];
            let mut simd = [0.; 3];
            for (scalar, simd) in scalar.iter_mut().zip(&mut simd) {
                *scalar = trial(kernel, baseline, Duration::from_millis(200));
                *simd = trial(kernel, native, Duration::from_millis(200));
            }
            scalar.sort_by(f64::total_cmp);
            simd.sort_by(f64::total_cmp);
            let path = match kernel {
                4 | 7 => isa_tag(native.fp.kind()),
                6 => native.int8.isa.unwrap_or("Scalar"),
                _ => "shared implementation",
            };
            println!("{name},{:.1},{:.1},{:.3},{path}", scalar[1], simd[1], simd[1] / scalar[1]);
        }
    }

    #[test]
    fn schedules_keep_all_eight_kernels_when_scaled() {
        for (seconds, rounds) in [(3, 1), (6, 2), (24, 8), (120, 40)] {
            let duration = Duration::from_secs(seconds);
            let schedule = Schedule::new(duration, duration);
            assert_eq!(
                schedule,
                Schedule {
                    rounds,
                    slice: Duration::from_micros(187_500)
                }
            );
        }
        let (single, multi) = initial_schedules(ROUND, ROUND * 2, Duration::from_secs(4));
        assert_eq!(single.rounds, 1);
        assert_eq!(Schedule::new(multi, multi).rounds, 1);
        let total = single.slice * SLICES_PER_ROUND as u32 + multi;
        assert!(total.abs_diff(Duration::from_secs(4)) < Duration::from_micros(1));
        let (single, multi) = initial_schedules(ROUND, ROUND * 2, Duration::from_millis(1900));
        assert_eq!(single.rounds, 1);
        assert_eq!(multi, Duration::ZERO);
    }

    #[test]
    fn parallel_workers_submit_a_complete_short_round() {
        let data = Arc::new(Dataset::new(741));
        let phase = phase(
            &data,
            Dispatch::detect(),
            &[None, None],
            Schedule {
                rounds: 1,
                slice: MIN_SLICE,
            },
            || {},
        );
        assert_eq!(phase.slices.len(), SLICES_PER_ROUND);
        let stats = PhaseScore::new(&phase.slices).unwrap();
        assert!(stats.rates.iter().all(|&rate| rate > 0.0));
        assert!(phase.checksums.iter().all(|&digest| digest != 0));
    }
}
