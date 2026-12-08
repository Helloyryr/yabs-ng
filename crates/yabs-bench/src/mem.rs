use crate::prng::ChaCha8Rng;
use std::fs;
use std::hint::black_box;
use std::path::Path;
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::{Duration, Instant};
use yabs_core::bench_model::MemoryBenchResult;

pub struct MemBenchConfig<'a> {
    pub seed: u64,
    pub threads: usize,
    pub workload_cpus: &'a [usize],
    pub lite_mode: bool,
    pub avail_mem_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemWorkingSets {
    pub l1_bytes: usize,
    pub l2_bytes: usize,
    pub l3_bytes: usize,
    pub dram_bytes: usize,
    pub bw_mb: usize,
}

#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct CacheLineNode {
    next: u64,
    _pad: [u64; 7],
}

const _: () = assert!(std::mem::size_of::<CacheLineNode>() == 64);

/// 解析 Linux sysfs 缓存尺寸字符串（如 "32K"、"256K"、"25600K"、"32M"、"1G"）
pub fn parse_sysfs_cache_size(raw: &str) -> Option<usize> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let (num_str, mult) = if let Some(n) = s.strip_suffix(['K', 'k']) {
        (n, 1024usize)
    } else if let Some(n) = s.strip_suffix(['M', 'm']) {
        (n, 1024 * 1024)
    } else if let Some(n) = s.strip_suffix(['G', 'g']) {
        (n, 1024 * 1024 * 1024)
    } else {
        (s, 1usize)
    };
    num_str.trim().parse::<usize>().ok()?.checked_mul(mult)
}

/// 解析 /proc/self/status 中的 Cpus_allowed_list 首个允许的 CPU 编号（如 "4-7" -> 4）
pub fn parse_first_allowed_cpu(proc_status: &str) -> Option<usize> {
    for line in proc_status.lines() {
        if let Some(rest) = line.strip_prefix("Cpus_allowed_list:") {
            let first = rest.trim().split(',').next()?.trim();
            let head = first.split('-').next()?.trim();
            return head.parse::<usize>().ok();
        }
    }
    None
}

fn find_active_cpu_cache_dir() -> Option<std::path::PathBuf> {
    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        if let Some(cpu_id) = parse_first_allowed_cpu(&status) {
            let p = Path::new("/sys/devices/system/cpu")
                .join(format!("cpu{cpu_id}"))
                .join("cache");
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    let cpu0 = Path::new("/sys/devices/system/cpu/cpu0/cache");
    if cpu0.is_dir() {
        return Some(cpu0.to_path_buf());
    }
    for id in 1..256usize {
        let p = Path::new("/sys/devices/system/cpu")
            .join(format!("cpu{id}"))
            .join("cache");
        if p.is_dir() {
            return Some(p);
        }
    }
    None
}

/// 从当前进程可用 CPU 的 sysfs cache 目录动态读取真实 L1d / L2 / L3 缓存容量（兼容非 cpu0 容器 cpuset）
pub fn detect_cache_sizes_bytes() -> (Option<usize>, Option<usize>, Option<usize>) {
    let Some(base) = find_active_cpu_cache_dir() else {
        return (None, None, None);
    };
    let (mut l1d, mut l2, mut l3) = (None, None, None);
    for idx in 0..8 {
        let dir = base.join(format!("index{idx}"));
        if !dir.is_dir() {
            continue;
        }
        let Ok(level_s) = fs::read_to_string(dir.join("level")) else {
            continue;
        };
        let Ok(kind_s) = fs::read_to_string(dir.join("type")) else {
            continue;
        };
        let Ok(size_s) = fs::read_to_string(dir.join("size")) else {
            continue;
        };
        let kind = kind_s.trim();
        if kind != "Data" && kind != "Unified" {
            continue;
        }
        let Some(sz) = parse_sysfs_cache_size(&size_s) else {
            continue;
        };
        match level_s.trim() {
            "1" => l1d = Some(sz),
            "2" => l2 = Some(sz),
            "3" => l3 = Some(sz),
            _ => {}
        }
    }
    (l1d, l2, l3)
}

/// 依据真实硬件缓存层级与可用内存动态规划指针追踪及带宽工作集
pub fn plan_mem_working_sets(
    l1d: Option<usize>,
    l2: Option<usize>,
    l3: Option<usize>,
    avail_mem_bytes: u64,
    lite_mode: bool,
) -> MemWorkingSets {
    let l1_bytes = l1d
        .map(|s| (s / 2).clamp(8 * 1024, 32 * 1024))
        .unwrap_or(16 * 1024);
    let l2_bytes = l2
        .map(|s| (s / 2).clamp(64 * 1024, 512 * 1024))
        .unwrap_or(128 * 1024);

    // L3 取检测容量的 50% 并限制在合理范围，避免跨 NUMA/大缓存时测偏或溢出到主存
    let l3_bytes = if lite_mode {
        l3.map(|s| (s / 2).clamp(1024 * 1024, 4 * 1024 * 1024))
            .unwrap_or(4 * 1024 * 1024)
    } else {
        l3.map(|s| (s / 2).clamp(2 * 1024 * 1024, 16 * 1024 * 1024))
            .unwrap_or(8 * 1024 * 1024)
    };

    // DRAM 目标为 max(64 MiB, L3 * 4) 以确保彻底击穿现代大 L3，同时严守可用内存预算防 OOM
    let avail_cap_dram = if avail_mem_bytes > 0 {
        ((avail_mem_bytes / 8) as usize).clamp(16 * 1024 * 1024, 256 * 1024 * 1024)
    } else {
        128 * 1024 * 1024
    };
    let dram_target = l3
        .map(|s| s.saturating_mul(4).max(64 * 1024 * 1024))
        .unwrap_or(64 * 1024 * 1024);
    let dram_bytes = if lite_mode {
        dram_target.min(24 * 1024 * 1024).min(avail_cap_dram)
    } else {
        dram_target.min(avail_cap_dram).max(l3_bytes * 2)
    };

    // 带宽数组（src + dst 共 2 份）：尽量超出 L3 缓存，且总占用不超过可用内存的 1/6
    let avail_cap_bw_mb = if avail_mem_bytes > 0 {
        ((avail_mem_bytes / (12 * 1024 * 1024)) as usize).clamp(8, 128)
    } else {
        64
    };
    let bw_target_mb = l3
        .map(|s| ((s * 2) / (1024 * 1024)).max(32))
        .unwrap_or(32);
    let bw_mb = if lite_mode {
        bw_target_mb.min(16).min(avail_cap_bw_mb)
    } else {
        bw_target_mb.min(avail_cap_bw_mb).max(16)
    };

    MemWorkingSets {
        l1_bytes,
        l2_bytes,
        l3_bytes,
        dram_bytes,
        bw_mb,
    }
}

#[cfg(target_os = "linux")]
fn advise_hugepage_best_effort<T>(buf: &mut [T]) {
    let byte_len = std::mem::size_of_val(buf);
    if byte_len >= 2 * 1024 * 1024 {
        // SAFETY: valid slice pointer/length; MADV_HUGEPAGE is an advisory hint on Linux
        unsafe {
            let _ = libc::madvise(
                buf.as_mut_ptr() as *mut libc::c_void,
                byte_len,
                libc::MADV_HUGEPAGE,
            );
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn advise_hugepage_best_effort<T>(_buf: &mut [T]) {}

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
    advise_hugepage_best_effort(&mut nodes);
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

    let warmup_hops = (n * 2).min(250_000);
    for _ in 0..warmup_hops {
        // SAFETY: Sattolo permutation guarantees every next index < n
        idx = unsafe { nodes.get_unchecked(idx).next as usize };
    }

    let start = Instant::now();
    let deadline = start + target_duration;
    let mut total_hops = 0u64;

    while Instant::now() < deadline || total_hops < 65_536 {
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
    workload_cpus: &[usize],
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

            let cpu = workload_cpus.get(tid).copied();
            handles.push(s.spawn(move || {
                if let Some(cpu) = cpu {
                    let _ = yabs_sys::affinity::pin_current_thread_to_cpu(cpu);
                }
                let init_val = seed.wrapping_add((tid as u64 + 1).wrapping_mul(0x9e37_79b9));
                let mut src = vec![init_val; aligned_words];
                let mut dst = vec![init_val ^ 0xA5A5_5A5A_A5A5_5A5Au64; aligned_words];
                advise_hugepage_best_effort(&mut src);
                advise_hugepage_best_effort(&mut dst);
                black_box(dst[0]);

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
                let read_gbps = (passes as f64 * bytes_per_thread as f64)
                    / t0.elapsed().as_secs_f64().max(1e-6)
                    / 1e9;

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
                let write_gbps = (w_passes as f64 * bytes_per_thread as f64)
                    / t1.elapsed().as_secs_f64().max(1e-6)
                    / 1e9;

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

pub fn run_memory_benchmark(cfg: &MemBenchConfig<'_>) -> MemoryBenchResult {
    let threads = cfg.threads.clamp(1, 16);
    let (l1d, l2, l3) = detect_cache_sizes_bytes();
    let ws = plan_mem_working_sets(l1d, l2, l3, cfg.avail_mem_bytes, cfg.lite_mode);

    let l1_lat_ns =
        measure_pointer_chase_ns(ws.l1_bytes, cfg.seed, 0x4D45_0001, Duration::from_millis(50));
    let l2_lat_ns =
        measure_pointer_chase_ns(ws.l2_bytes, cfg.seed, 0x4D45_0002, Duration::from_millis(60));
    let l3_lat_ns =
        measure_pointer_chase_ns(ws.l3_bytes, cfg.seed, 0x4D45_0003, Duration::from_millis(80));
    let dram_lat_ns =
        measure_pointer_chase_ns(ws.dram_bytes, cfg.seed, 0x4D45_0004, Duration::from_millis(120));

    let (seq_read_gbps, seq_write_gbps, seq_copy_gbps) = measure_bandwidth_gbps(
        threads,
        cfg.workload_cpus,
        ws.bw_mb * 1024 * 1024,
        cfg.seed,
        Duration::from_millis(250),
    );

    MemoryBenchResult {
        engine: "native-stream-chase (64B Sattolo)".to_string(),
        threads_used: threads,
        buffer_mb: ws.bw_mb as u64,
        seq_read_gbps,
        seq_write_gbps,
        seq_copy_gbps,
        l1_lat_ns,
        l2_lat_ns,
        l3_lat_ns,
        dram_lat_ns,
        l3_bypassed: l3
            .map(|l3_bytes| ws.bw_mb.saturating_mul(1024 * 1024) >= l3_bytes.saturating_mul(2))
            .or_else(|| if cfg.lite_mode && ws.bw_mb <= 16 { Some(false) } else { None }),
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
    fn parses_sysfs_cache_sizes_and_scales_working_sets() {
        assert_eq!(parse_sysfs_cache_size("32K\n"), Some(32 * 1024));
        assert_eq!(parse_sysfs_cache_size("25600K"), Some(25_600 * 1024));
        assert_eq!(parse_sysfs_cache_size("32M"), Some(32 * 1024 * 1024));

        // Large-L3 EPYC (32 MiB L3, 32 GiB RAM): DRAM must exceed 4x L3 = 128 MiB
        let epyc = plan_mem_working_sets(
            Some(32 * 1024),
            Some(1024 * 1024),
            Some(32 * 1024 * 1024),
            32 * 1024 * 1024 * 1024,
            false,
        );
        assert_eq!(epyc.l3_bytes, 16 * 1024 * 1024);
        assert_eq!(epyc.dram_bytes, 128 * 1024 * 1024);
        assert_eq!(epyc.bw_mb, 64);

        // Low-RAM VPS (1 GiB RAM, lite mode): safely bounded against OOM
        let low = plan_mem_working_sets(
            Some(32 * 1024),
            Some(256 * 1024),
            Some(16 * 1024 * 1024),
            1024 * 1024 * 1024,
            true,
        );
        assert!(low.dram_bytes <= 24 * 1024 * 1024);
        assert!(low.bw_mb <= 16);
    }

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
            workload_cpus: &[],
            lite_mode: true,
            avail_mem_bytes: 1024 * 1024 * 1024,
        });
        assert!(res.skipped_reason.is_none());
        assert!(res.seq_read_gbps > 0.0);
        assert!(res.seq_write_gbps > 0.0);
        assert!(res.seq_copy_gbps > 0.0);
        assert!(res.l1_lat_ns > 0.0);
        assert!(res.dram_lat_ns > 0.0);
    }

    #[test]
    fn parses_first_allowed_cpu_from_proc_status() {
        let sample = "Name:\tyabs-ng\nCpus_allowed_list:\t4-7,12\n";
        assert_eq!(parse_first_allowed_cpu(sample), Some(4));
        assert_eq!(parse_first_allowed_cpu("Cpus_allowed_list: 9\n"), Some(9));
        assert_eq!(parse_first_allowed_cpu("Name: x\n"), None);
    }
}
