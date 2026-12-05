use crate::prng::ChaCha8Rng;
use sha2::{Digest, Sha256};
use std::hint::black_box;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use yabs_core::bench_model::CpuBenchResult;
use yabs_core::envelope::IsolationMode;
use yabs_core::model::{PreflightPlan, SystemFingerprint};
use yabs_telemetry::sampler::{start_isolated_sampler, SamplerConfig};
use yabs_telemetry::stats::TelemetryReport;

/// v0.1 离线混合算力基准参考标定系数（10.0 ops/s ~= 1.0 GB6-eq，后续将用主流宿主实测回归精调）
pub const OPS_PER_GB6_POINT: f64 = 21.0;

pub struct CpuBenchConfig {
    pub seed: u64,
    pub single_core_secs: u64,
    pub multi_core_secs: u64,
}

struct Scratchpad {
    crypto_block: [u8; 4096],
    l2_table: Vec<u64>,
    fp_a: [f64; 256],
    fp_b: [f64; 256],
}

impl Scratchpad {
    fn new(seed: u64, thread_id: u64, lite_mode: bool) -> Self {
        let mut rng = ChaCha8Rng::new(seed, 0xC0DE_0000 ^ thread_id);
        let mut crypto_block = [0u8; 4096];
        rng.fill_bytes(&mut crypto_block);

        // 标准模式 256 KiB (32768 x u64) 覆盖 L2 缓存；低内存轻量模式缩至 64 KiB
        let table_len = if lite_mode { 8_192 } else { 32_768 };
        let mut l2_table = Vec::with_capacity(table_len);
        for _ in 0..table_len {
            l2_table.push(rng.next_u64());
        }

        let mut fp_a = [0.0f64; 256];
        let mut fp_b = [0.0f64; 256];
        for i in 0..256 {
            fp_a[i] = ((rng.next_u64() & 0xffff) as f64) * 1e-4 + 0.5;
            fp_b[i] = ((rng.next_u64() & 0xffff) as f64) * 1e-4 + 0.25;
        }

        Self {
            crypto_block,
            l2_table,
            fp_a,
            fp_b,
        }
    }

    /// 执行一次确定性混合算力单元：SHA-256 加密 + L2 指针追逐整数运算 + FP64 累加
    #[inline(never)]
    fn run_one_op(&mut self, state: &mut u64) {
        // 1) Crypto: SHA-256 over 4 KiB
        self.crypto_block[0..8].copy_from_slice(&state.to_le_bytes());
        let digest = Sha256::digest(&self.crypto_block);
        let h = u64::from_le_bytes(digest[0..8].try_into().unwrap());

        // 2) Integer + L2 cache latency walk
        let mask = self.l2_table.len() - 1;
        let mut idx = (h as usize) & mask;
        let mut acc = h;
        for _ in 0..1024 {
            let v = self.l2_table[idx];
            acc = acc.rotate_left(7) ^ v.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            idx = (acc as usize) & mask;
        }

        // 3) FP64 FMA-friendly dot-product
        let mut fp_acc = (acc & 0xff) as f64 * 1e-3;
        for i in 0..256 {
            fp_acc = self.fp_a[i].mul_add(self.fp_b[i], fp_acc);
        }

        *state = black_box(acc ^ fp_acc.to_bits());
    }
}

/// 运行离线确定性 CPU 基准测试（单核 + 隔离遥测护航的多核持续压测）
pub fn run_cpu_benchmark(
    cfg: &CpuBenchConfig,
    fp: &SystemFingerprint,
    plan: &PreflightPlan,
    isolation: &IsolationMode,
) -> (CpuBenchResult, TelemetryReport) {
    let lite_mode = plan.cpu_engine == "native_lite";

    // 根据隔离级别分配控制面核与工作负载核：StrictPinned 下绝不让工作线程侵占 harness_cpu
    let (harness_cpu, workload_cpus, multi_threads) = match isolation {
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
    };

    // Phase 1: 单核基准测试（绑定至 workload_cpus[0]，与控制核错开）
    let single_pin = workload_cpus.first().copied();
    let single_ops_per_sec = run_single_core_window(
        cfg.seed,
        lite_mode,
        single_pin,
        Duration::from_secs(cfg.single_core_secs.max(1)),
    );

    // Phase 2: 多核持续压测 + 1Hz 物理隔离遥测
    let multi_secs = cfg.multi_core_secs.max(2);
    let stop_flag = Arc::new(AtomicBool::new(false));
    let ops_counter = Arc::new(AtomicU64::new(0));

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

    // 启动多核工作线程并等待到达测试窗口
    let start = Instant::now();
    let mut workers = Vec::with_capacity(multi_threads);
    for tid in 0..multi_threads {
        let stop_c = Arc::clone(&stop_flag);
        let ops_c = Arc::clone(&ops_counter);
        let pin_cpu = if matches!(isolation, IsolationMode::StrictPinned { .. }) {
            workload_cpus.get(tid % workload_cpus.len()).copied()
        } else {
            None
        };
        let seed = cfg.seed;

        let handle = thread::Builder::new()
            .name(format!("yabs-cpu-w{tid}"))
            .spawn(move || {
                if let Some(cpu_id) = pin_cpu {
                    let _ = yabs_sys::affinity::pin_current_thread_to_cpu(cpu_id);
                }
                let mut pad = Scratchpad::new(seed, tid as u64 + 1, lite_mode);
                let mut state = seed.wrapping_add(tid as u64);
                let mut local_batch = 0u64;

                while !stop_c.load(Ordering::Relaxed) {
                    pad.run_one_op(&mut state);
                    local_batch += 1;
                    if local_batch >= 32 {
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

    thread::sleep(Duration::from_secs(multi_secs));
    stop_flag.store(true, Ordering::Release);

    for w in workers {
        let _ = w.join();
    }
    let elapsed_s = start.elapsed().as_secs_f64().max(0.001);
    let tel_report = sampler.stop_and_collect();

    let total_multi_ops = ops_counter.load(Ordering::Relaxed);
    let multi_ops_per_sec = total_multi_ops as f64 / elapsed_s;

    let calibrated_single = round1(single_ops_per_sec / OPS_PER_GB6_POINT);
    let calibrated_multi = round1(multi_ops_per_sec / OPS_PER_GB6_POINT);
    let burst_score = round1(tel_report.burst_ops_avg / OPS_PER_GB6_POINT);
    let sustained_p50 = round1(tel_report.sustained_ops_p50 / OPS_PER_GB6_POINT);
    let sustained_p95 = round1(tel_report.sustained_ops_p95 / OPS_PER_GB6_POINT);

    let result = CpuBenchResult {
        engine: format!("{} (seeded-chacha8-sha256-l2-fp64)", plan.cpu_engine),
        threads_used: multi_threads,
        single_core_ops_per_sec: round1(single_ops_per_sec),
        multi_core_ops_per_sec: round1(multi_ops_per_sec),
        calibrated_single_score: calibrated_single,
        calibrated_multi_score: calibrated_multi,
        burst_score,
        sustained_p50_score: sustained_p50,
        sustained_p95_score: sustained_p95,
        burst_to_sustained_decay_pct: round1(tel_report.summary.burst_to_sustained_decay_pct),
        duration_secs: cfg.single_core_secs.max(1) + multi_secs,
        telemetry_samples: tel_report.samples.len(),
    };

    (result, tel_report)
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

            // 短暂预热（300ms）消除冷指令缓存与分支预测冷启动偏差
            let warmup_end = Instant::now() + Duration::from_millis(300);
            while Instant::now() < warmup_end {
                pad.run_one_op(&mut state);
            }

            let start = Instant::now();
            let deadline = start + duration;
            let mut ops = 0u64;
            while Instant::now() < deadline {
                for _ in 0..16 {
                    pad.run_one_op(&mut state);
                }
                ops += 16;
            }
            ops as f64 / start.elapsed().as_secs_f64().max(0.001)
        })
        .expect("failed to spawn single-core cpu worker");

    handle.join().unwrap_or(0.0)
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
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
