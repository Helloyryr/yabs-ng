use crate::prng::ChaCha8Rng;
use std::hint::black_box;
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::{Duration, Instant};
use yabs_core::bench_model::MemoryBenchResult;

pub struct MemBenchConfig {
    pub seed: u64,
    pub threads: usize,
    pub lite_mode: bool,
}

#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct CacheLineNode {
    next: u64,
    _pad: [u64; 7],
}

const _: () = assert!(std::mem::size_of::<CacheLineNode>() == 64);

/// 构造单个全覆盖 Sattolo 循环置换（64 字节步长），防止硬件流预取器作弊
fn build_sattolo_ring(size_bytes: usize, seed: u64, stream_id: u64) -> Vec<CacheLineNode> {
    let n = (size_bytes / std::mem::size_of::<CacheLineNode>()).max(64);
    let mut order: Vec<usize> = (0..n).collect();
    let mut rng = ChaCha8Rng::new(seed, stream_id);

    for i in (1..n).rev() {
        let j = (rng.next_u64() as usize) % i;
        order.swap(i, j);
    }

    let mut nodes = vec![
        CacheLineNode {
            next: 0,
            _pad: [0; 7],
        };
        n
    ];
    for i in 0..n {
        nodes[i].next = order[i] as u64;
    }
    nodes
}

fn measure_pointer_chase_ns(
    size_bytes: usize,
    seed: u64,
    stream_id: u64,
    target_duration: Duration,
) -> f64 {
    let nodes = build_sattolo_ring(size_bytes, seed, stream_id);
    let n = nodes.len();
    let mut idx = 0usize;

    // 预热工作集，避免首次缺页中断污染延迟统计
    let warmup_hops = (n * 2).min(250_000);
    for _ in 0..warmup_hops {
        // SAFETY: Sattolo permutation guarantees every next index < n
        idx = unsafe { nodes.get_unchecked(idx).next as usize };
    }

    let start = Instant::now();
    let deadline = start + target_duration;
    let mut total_hops = 0u64;

    while Instant::now() < deadline || total_hops < 65_536 {
        // 8 路串行依赖展开，消除循环计数器分支开销同时保持严格数据依赖
        for _ in 0..512 {
            // SAFETY: every next index < n
            unsafe {
                idx = nodes.get_unchecked(idx).next as usize;
                idx = nodes.get_unchecked(idx).next as usize;
                idx = nodes.get_unchecked(idx).next as usize;
                idx = nodes.get_unchecked(idx).next as usize;
                idx = nodes.get_unchecked(idx).next as usize;
                idx = nodes.get_unchecked(idx).next as usize;
                idx = nodes.get_unchecked(idx).next as usize;
                idx = nodes.get_unchecked(idx).next as usize;
            }
        }
        total_hops += 4096;
    }
    black_box(idx);

    let elapsed_ns = start.elapsed().as_nanos().max(1) as f64;
    round2(elapsed_ns / total_hops as f64)
}

#[inline(never)]
fn read_pass_u64(slice: &[u64]) -> u64 {
    let mut a0 = 0u64;
    let mut a1 = 0u64;
    let mut a2 = 0u64;
    let mut a3 = 0u64;
    let mut a4 = 0u64;
    let mut a5 = 0u64;
    let mut a6 = 0u64;
    let mut a7 = 0u64;
    for chunk in slice.chunks_exact(8) {
        a0 = a0.wrapping_add(chunk[0]);
        a1 = a1.wrapping_add(chunk[1]);
        a2 = a2.wrapping_add(chunk[2]);
        a3 = a3.wrapping_add(chunk[3]);
        a4 = a4.wrapping_add(chunk[4]);
        a5 = a5.wrapping_add(chunk[5]);
        a6 = a6.wrapping_add(chunk[6]);
        a7 = a7.wrapping_add(chunk[7]);
    }
    (a0 ^ a1) ^ (a2 ^ a3) ^ (a4 ^ a5) ^ (a6 ^ a7)
}

fn measure_bandwidth_gbps(
    threads: usize,
    total_bytes_per_array: usize,
    seed: u64,
    phase_duration: Duration,
) -> (f64, f64, f64) {
    let n_threads = threads.clamp(1, 16);
    let words_per_thread = ((total_bytes_per_array / 8) / n_threads).max(4096);
    let aligned_words = (words_per_thread / 8) * 8;
    let bytes_per_thread = aligned_words * 8;

    let read_barrier = Arc::new(Barrier::new(n_threads));
    let write_barrier = Arc::new(Barrier::new(n_threads));
    let copy_barrier = Arc::new(Barrier::new(n_threads));

    let results: Vec<(f64, f64, f64)> = thread::scope(|s| {
        let mut handles = Vec::with_capacity(n_threads);
        for tid in 0..n_threads {
            let rb = Arc::clone(&read_barrier);
            let wb = Arc::clone(&write_barrier);
            let cb = Arc::clone(&copy_barrier);

            handles.push(s.spawn(move || {
                // 预先分配并写入非零数据以触发全部物理页映射（避开 Linux 零页 COW 失真）
                let init_val = seed.wrapping_add((tid as u64 + 1).wrapping_mul(0x9e37_79b9));
                let src = vec![init_val; aligned_words];
                let mut dst = vec![init_val ^ 0xA5A5_5A5A_A5A5_5A5Au64; aligned_words];
                black_box(dst[0]);

                // 1) Sequential Read
                rb.wait();
                let t0 = Instant::now();
                let deadline = t0 + phase_duration;
                let mut passes = 0u64;
                let mut sink = 0u64;
                while Instant::now() < deadline || passes < 2 {
                    sink ^= read_pass_u64(&src);
                    passes += 1;
                }
                black_box(sink);
                let read_gbps =
                    (passes as f64 * bytes_per_thread as f64) / t0.elapsed().as_secs_f64().max(1e-6) / 1e9;

                // 2) Sequential Write
                wb.wait();
                let t1 = Instant::now();
                let deadline = t1 + phase_duration;
                let mut w_passes = 0u64;
                while Instant::now() < deadline || w_passes < 2 {
                    let pat = init_val.wrapping_add(w_passes);
                    dst.fill(pat);
                    black_box(dst[aligned_words - 1]);
                    w_passes += 1;
                }
                let write_gbps =
                    (w_passes as f64 * bytes_per_thread as f64) / t1.elapsed().as_secs_f64().max(1e-6) / 1e9;

                // 3) Sequential Copy (STREAM convention: 2 * bytes_per_array moved on memory bus)
                cb.wait();
                let t2 = Instant::now();
                let deadline = t2 + phase_duration;
                let mut c_passes = 0u64;
                while Instant::now() < deadline || c_passes < 2 {
                    dst.copy_from_slice(&src);
                    black_box(dst[(c_passes as usize) & (aligned_words - 1)]);
                    c_passes += 1;
                }
                let copy_gbps = (c_passes as f64 * bytes_per_thread as f64 * 2.0)
                    / t2.elapsed().as_secs_f64().max(1e-6)
                    / 1e9;

                (read_gbps, write_gbps, copy_gbps)
            }));
        }
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or((0.0, 0.0, 0.0)))
            .collect()
    });

    let sum_r: f64 = results.iter().map(|r| r.0).sum();
    let sum_w: f64 = results.iter().map(|r| r.1).sum();
    let sum_c: f64 = results.iter().map(|r| r.2).sum();
    (round2(sum_r), round2(sum_w), round2(sum_c))
}

/// 执行内存吞吐（Seq Read / Write / Copy）与多级缓存/主存延迟（L1 / L2 / L3 / DRAM）基准测试
pub fn run_memory_benchmark(cfg: &MemBenchConfig) -> MemoryBenchResult {
    let threads = cfg.threads.clamp(1, 16);
    let (l3_bytes, dram_bytes, bw_mb) = if cfg.lite_mode {
        (4 * 1024 * 1024, 16 * 1024 * 1024, 8usize)
    } else {
        (8 * 1024 * 1024, 64 * 1024 * 1024, 32usize)
    };

    // 先测延迟并立即释放 64 MiB 指针环，再测大块顺序带宽，严格控制峰值内存占用
    let l1_lat_ns = measure_pointer_chase_ns(16 * 1024, cfg.seed, 0x4D45_0001, Duration::from_millis(50));
    let l2_lat_ns = measure_pointer_chase_ns(128 * 1024, cfg.seed, 0x4D45_0002, Duration::from_millis(60));
    let l3_lat_ns = measure_pointer_chase_ns(l3_bytes, cfg.seed, 0x4D45_0003, Duration::from_millis(80));
    let dram_lat_ns =
        measure_pointer_chase_ns(dram_bytes, cfg.seed, 0x4D45_0004, Duration::from_millis(120));

    let (seq_read_gbps, seq_write_gbps, seq_copy_gbps) = measure_bandwidth_gbps(
        threads,
        bw_mb * 1024 * 1024,
        cfg.seed,
        Duration::from_millis(250),
    );

    MemoryBenchResult {
        engine: "native-stream-chase (64B Sattolo)".to_string(),
        threads_used: threads,
        buffer_mb: bw_mb as u64,
        seq_read_gbps,
        seq_write_gbps,
        seq_copy_gbps,
        l1_lat_ns,
        l2_lat_ns,
        l3_lat_ns,
        dram_lat_ns,
        skipped_reason: None,
    }
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sattolo_ring_visits_every_node_in_a_single_cycle() {
        let nodes = build_sattolo_ring(64 * 128, 0x5941_4253, 1);
        assert_eq!(nodes.len(), 128);
        let mut visited = vec![false; nodes.len()];
        let mut cur = 0usize;
        for _ in 0..nodes.len() {
            assert!(!visited[cur], "cycle closed prematurely");
            visited[cur] = true;
            cur = nodes[cur].next as usize;
        }
        assert_eq!(cur, 0, "must return to start node after exactly N hops");
    }

    #[test]
    fn memory_benchmark_smoke_produces_positive_metrics() {
        let res = run_memory_benchmark(&MemBenchConfig {
            seed: 0x5941_4253,
            threads: 2,
            lite_mode: true,
        });
        assert!(res.skipped_reason.is_none());
        assert!(res.seq_read_gbps > 0.0);
        assert!(res.seq_write_gbps > 0.0);
        assert!(res.seq_copy_gbps > 0.0);
        assert!(res.l1_lat_ns > 0.0);
        assert!(res.dram_lat_ns > 0.0);
    }
}
