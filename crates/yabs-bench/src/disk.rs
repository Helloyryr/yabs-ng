use crate::hist::LatencyHistogram;
use crate::prng::ChaCha8Rng;
use serde_json::Value;
use std::alloc::{alloc, dealloc, handle_alloc_error, Layout};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::ops::{Deref, DerefMut};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::{Duration, Instant};
use yabs_core::bench_model::{DiskBenchResult, DiskBlockResult};

#[cfg(target_os = "linux")]
use crate::cmd::{command_exists, run_with_timeout};
#[cfg(target_os = "linux")]
use crate::uring;
#[cfg(target_os = "linux")]
use std::os::unix::fs::OpenOptionsExt;
#[cfg(target_os = "macos")]
use std::os::unix::io::AsRawFd;

const ALIGNMENT: usize = 4096;

/// fio 引擎自动探测顺序：(引擎名称, 是否支持高并发异步队列深度)
pub const FIO_ENGINE_CANDIDATES: &[(&str, bool)] = &[
    ("io_uring", true),
    ("libaio", true),
    ("psync", false),
];

pub(crate) struct AlignedBuf {
    ptr: *mut u8,
    layout: Layout,
}

impl AlignedBuf {
    pub(crate) fn new(size: usize) -> Self {
        assert!(size > 0 && size % ALIGNMENT == 0);
        let layout = Layout::from_size_align(size, ALIGNMENT).expect("invalid aligned layout");
        // SAFETY: layout size is non-zero and 4096-byte aligned; handle_alloc_error guards null
        let ptr = unsafe { alloc(layout) };
        if ptr.is_null() {
            handle_alloc_error(layout);
        }
        Self { ptr, layout }
    }
}

impl Deref for AlignedBuf {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        // SAFETY: valid allocation for layout.size() bytes
        unsafe { std::slice::from_raw_parts(self.ptr, self.layout.size()) }
    }
}

impl DerefMut for AlignedBuf {
    fn deref_mut(&mut self) -> &mut [u8] {
        // SAFETY: exclusive mutable access to valid allocation
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.layout.size()) }
    }
}

impl Drop for AlignedBuf {
    fn drop(&mut self) {
        // SAFETY: ptr/layout match allocation
        unsafe { dealloc(self.ptr, self.layout) };
    }
}

struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub struct DiskBenchConfig {
    pub workdir: PathBuf,
    pub seed: u64,
    pub file_size_mb: u64,
    pub iodepth: usize,
    pub secs_per_block_size: u64,
    pub force_native: bool,
    pub fio_bin: Option<String>,
}

/// 三级磁盘基准调度：
/// 1) Linux 存在 fio 且未强制原生时优先调用 fio（io_uring -> libaio -> psync）；
/// 2) 否则在 Linux 5.1+ 优先使用零外部依赖原生 `io_uring` 高队列异步引擎（QD=64）；
/// 3) 在旧内核（如 Rocky 8 4.18）、禁用 io_uring 的容器或 macOS 上，无缝回退至多线程并发 O_DIRECT（QD=8）。
pub fn run_disk_benchmark(cfg: &DiskBenchConfig) -> DiskBenchResult {
    #[cfg(target_os = "linux")]
    if !cfg.force_native {
        let fio_cmd = cfg
            .fio_bin
            .as_deref()
            .filter(|s| !s.is_empty())
            .or_else(|| if command_exists("fio") { Some("fio") } else { None });
        if let Some(cmd) = fio_cmd {
            if let Some(fio_res) = run_fio_benchmark(cfg, cmd) {
                return fio_res;
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = &cfg.fio_bin;

    run_native_disk_benchmark(cfg)
}

#[cfg(target_os = "linux")]
fn select_fio_ioengine(fio_cmd: &str, path_str: &str) -> Option<(&'static str, bool)> {
    let file_arg = format!("--filename={path_str}");
    for &(engine, async_qd) in FIO_ENGINE_CANDIDATES {
        let eng_arg = format!("--ioengine={engine}");
        let probe_args = [
            "--name=yabs_probe",
            &eng_arg,
            "--rw=randread",
            "--bs=4k",
            "--iodepth=4",
            "--size=1M",
            "--io_size=64k",
            "--direct=1",
            &file_arg,
            "--output-format=json",
        ];
        if let Ok(out) = run_with_timeout(fio_cmd, &probe_args, Duration::from_secs(5)) {
            if out.success && parse_fio_json("4K", &out.stdout).is_some() {
                return Some((engine, async_qd));
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn run_fio_benchmark(cfg: &DiskBenchConfig, fio_cmd: &str) -> Option<DiskBenchResult> {
    let file_size_mb = cfg.file_size_mb.max(64);
    let runtime_s = cfg.secs_per_block_size.max(2);
    let test_path = cfg.workdir.join(format!(
        ".yabs-ng-fio-{}-{}.bin",
        std::process::id(),
        cfg.seed & 0xffff
    ));
    let _guard = TempFileGuard(test_path.clone());
    let path_str = test_path.to_string_lossy().into_owned();

    let (ioengine, async_qd) = select_fio_ioengine(fio_cmd, &path_str)?;
    let per_job_qd = if async_qd { (cfg.iodepth / 2).max(1) } else { 1 };
    let total_qd = per_job_qd * 2;

    let size_arg = format!("--size={file_size_mb}M");
    let depth_arg = format!("--iodepth={per_job_qd}");
    let rt_arg = format!("--runtime={runtime_s}");
    let file_arg = format!("--filename={path_str}");
    let seed_arg = format!("--randseed={}", cfg.seed & 0xffff_ffff);
    let eng_arg = format!("--ioengine={ioengine}");

    let specs = [("4K", "4k"), ("64K", "64k"), ("512K", "512k"), ("1M", "1m")];
    let mut blocks = Vec::new();

    let psi_start = read_psi_io_some_total_us();
    let wall_start = Instant::now();

    for (label, bs_val) in specs {
        let bs_arg = format!("--bs={bs_val}");
        let args = [
            "--name=yabs_randrw",
            &eng_arg,
            "--rw=randrw",
            "--rwmixread=50",
            &bs_arg,
            &depth_arg,
            "--numjobs=2",
            &size_arg,
            &rt_arg,
            "--time_based",
            "--direct=1",
            "--group_reporting",
            "--refill_buffers",
            "--scramble_buffers=1",
            "--buffer_compress_percentage=0",
            &seed_arg,
            &file_arg,
            "--output-format=json",
        ];

        let out = run_with_timeout(fio_cmd, &args, Duration::from_secs(runtime_s + 15)).ok()?;
        if !out.success {
            return None;
        }
        if let Some(blk) = parse_fio_json(label, &out.stdout) {
            blocks.push(blk);
        }
    }

    if blocks.is_empty() {
        return None;
    }

    let wall_us = wall_start.elapsed().as_micros().max(1) as f64;
    let psi_io_pct = compute_psi_io_pct(psi_start, read_psi_io_some_total_us(), wall_us);

    let qd_desc = if async_qd {
        format!("QD={per_job_qd} x 2 jobs (total {total_qd}, {ioengine})")
    } else {
        format!("QD=1 x 2 jobs ({ioengine} fallback)")
    };

    Some(DiskBenchResult {
        engine: "fio (YABS-compat, incompressible)".to_string(),
        queue_depth: qd_desc,
        effective_iodepth: if async_qd { total_qd } else { 2 },
        engine_tier: if async_qd {
            yabs_core::bench_model::DiskEngineTier::FioAsync
        } else {
            yabs_core::bench_model::DiskEngineTier::FioPsync
        },
        test_file_size_mb: file_size_mb,
        direct_io_requested: true,
        direct_io_effective: true,
        psi_io_some_pct: psi_io_pct,
        skipped_reason: None,
        blocks,
    })
}

pub fn parse_fio_json(label: &str, raw_json: &str) -> Option<DiskBlockResult> {
    let start = raw_json.find('{')?;
    let val: Value = serde_json::from_str(&raw_json[start..]).ok()?;
    let job = val.get("jobs")?.as_array()?.first()?;
    let read = job.get("read")?;
    let write = job.get("write")?;

    let read_bw_bytes = read
        .get("bw_bytes")
        .and_then(|v| v.as_f64())
        .or_else(|| read.get("bw").and_then(|v| v.as_f64()).map(|k| k * 1024.0))?;
    let write_bw_bytes = write
        .get("bw_bytes")
        .and_then(|v| v.as_f64())
        .or_else(|| write.get("bw").and_then(|v| v.as_f64()).map(|k| k * 1024.0))?;

    let read_iops = read.get("iops").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let write_iops = write.get("iops").and_then(|v| v.as_f64()).unwrap_or(0.0);

    let r_p50 = extract_fio_lat_ms(read, "50.000000");
    let w_p50 = extract_fio_lat_ms(write, "50.000000");
    let r_p99 = extract_fio_lat_ms(read, "99.000000");
    let w_p99 = extract_fio_lat_ms(write, "99.000000");

    let p50_ms = match (r_p50, w_p50) {
        (Some(a), Some(b)) => (a + b) / 2.0,
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => 0.0,
    };
    let p99_ms = r_p99.unwrap_or(0.0).max(w_p99.unwrap_or(0.0));

    Some(DiskBlockResult {
        block_size: label.to_string(),
        read_bw_mbps: round2(read_bw_bytes / 1_000_000.0),
        write_bw_mbps: round2(write_bw_bytes / 1_000_000.0),
        read_iops: round1(read_iops),
        write_iops: round1(write_iops),
        latency_p50_ms: round2(p50_ms),
        latency_p99_ms: round2(p99_ms),
    })
}

fn extract_fio_lat_ms(section: &Value, pct_key: &str) -> Option<f64> {
    if let Some(ns) = section
        .get("clat_ns")
        .and_then(|c| c.get("percentile"))
        .and_then(|p| p.get(pct_key))
        .and_then(|v| v.as_f64())
    {
        return Some(ns / 1_000_000.0);
    }
    section
        .get("clat")
        .and_then(|c| c.get("percentile"))
        .and_then(|p| p.get(pct_key))
        .and_then(|v| v.as_f64())
        .map(|us| us / 1_000.0)
}

fn read_psi_io_some_total_us() -> Option<u64> {
    let text = fs::read_to_string("/proc/pressure/io").ok()?;
    for line in text.lines() {
        if line.starts_with("some ") {
            if let Some(pos) = line.find("total=") {
                return line[pos + 6..]
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse::<u64>().ok());
            }
        }
    }
    None
}

fn compute_psi_io_pct(start: Option<u64>, end: Option<u64>, wall_us: f64) -> Option<f64> {
    match (start, end) {
        (Some(s), Some(e)) => Some(round1((e.saturating_sub(s) as f64 / wall_us) * 100.0)),
        _ => None,
    }
}

fn run_native_disk_benchmark(cfg: &DiskBenchConfig) -> DiskBenchResult {
    let file_size_mb = cfg.file_size_mb.max(4);
    let file_bytes = file_size_mb * 1024 * 1024;

    let test_path = cfg.workdir.join(format!(
        ".yabs-ng-disk-{}-{}.bin",
        std::process::id(),
        cfg.seed & 0xffff
    ));
    let _guard = TempFileGuard(test_path.clone());

    let mut pool = AlignedBuf::new(4 * 1024 * 1024);
    let mut rng = ChaCha8Rng::new(cfg.seed, 0xD15C_0001);
    rng.fill_bytes(&mut pool);

    if let Err(e) = create_incompressible_file(&test_path, file_bytes, &pool) {
        return DiskBenchResult {
            engine: "native-direct-mt".to_string(),
            queue_depth: "error".to_string(),
            effective_iodepth: 0,
            engine_tier: yabs_core::bench_model::DiskEngineTier::Unknown,
            test_file_size_mb: file_size_mb,
            direct_io_requested: true,
            direct_io_effective: false,
            psi_io_some_pct: None,
            skipped_reason: Some(format!("failed to create disk test file: {e}")),
            blocks: Vec::new(),
        };
    }

    let (file, direct_effective) = match open_direct_rw(&test_path) {
        Ok(pair) => pair,
        Err(e) => {
            return DiskBenchResult {
                engine: "native-direct-mt".to_string(),
                queue_depth: "error".to_string(),
                effective_iodepth: 0,
                engine_tier: yabs_core::bench_model::DiskEngineTier::Unknown,
                test_file_size_mb: file_size_mb,
                direct_io_requested: true,
                direct_io_effective: false,
                psi_io_some_pct: None,
                skipped_reason: Some(format!("failed to open disk test file: {e}")),
                blocks: Vec::new(),
            };
        }
    };

    let psi_start = read_psi_io_some_total_us();
    let wall_start = Instant::now();

    let specs: &[(&str, usize)] = &[
        ("4K", 4096),
        ("64K", 65_536),
        ("512K", 524_288),
        ("1M", 1_048_576),
    ];
    let dur = Duration::from_secs(cfg.secs_per_block_size.max(1));

    // 优先尝试 Linux 原生 io_uring 高队列引擎；不可用时无缝回退至多线程并发 pread/pwrite
    #[cfg(target_os = "linux")]
    let mut use_uring = uring::probe_supported();
    #[cfg(not(target_os = "linux"))]
    let use_uring = false;

    let mut blocks = Vec::new();
    let mt_threads = cfg.iodepth.clamp(1, 8);

    for &(label, bs) in specs {
        if (bs as u64) > file_bytes {
            continue;
        }
        #[cfg(target_os = "linux")]
        if use_uring {
            if let Some(res) = uring::run_uring_mixed_random_rw(
                &file,
                file_bytes,
                bs,
                label,
                cfg.seed,
                &pool,
                cfg.iodepth,
                dur,
            ) {
                blocks.push(res);
                continue;
            }
            // 若底层文件系统拒绝 io_uring，后续块全部回退至多线程并发引擎
            use_uring = false;
        }

        if let Some(res) = run_mt_mixed_random_rw(
            &file,
            file_bytes,
            bs,
            label,
            cfg.seed,
            &pool,
            mt_threads,
            dur,
        ) {
            blocks.push(res);
        }
    }

    let wall_us = wall_start.elapsed().as_micros().max(1) as f64;
    let psi_io_pct = compute_psi_io_pct(psi_start, read_psi_io_some_total_us(), wall_us);

    let (engine, queue_depth, effective_iodepth, engine_tier) = if use_uring {
        let qd = cfg.iodepth.clamp(4, 64);
        (
            "native-io_uring (incompressible-chacha8)".to_string(),
            format!("QD={qd} async (native io_uring)"),
            qd,
            yabs_core::bench_model::DiskEngineTier::NativeUring,
        )
    } else {
        (
            "native-direct-mt (incompressible-chacha8)".to_string(),
            format!("QD={mt_threads} sync-mt ({mt_threads} threads)"),
            mt_threads,
            yabs_core::bench_model::DiskEngineTier::NativeMt,
        )
    };

    DiskBenchResult {
        engine,
        queue_depth,
        effective_iodepth,
        engine_tier,
        test_file_size_mb: file_size_mb,
        direct_io_requested: true,
        direct_io_effective: direct_effective,
        psi_io_some_pct: psi_io_pct,
        skipped_reason: None,
        blocks,
    }
}

fn create_incompressible_file(path: &Path, total_bytes: u64, pool: &[u8]) -> std::io::Result<()> {
    let mut f = File::create(path)?;
    let mut written = 0u64;
    let mut chunk_idx = 0usize;
    while written < total_bytes {
        let remaining = (total_bytes - written) as usize;
        let to_write = remaining.min(pool.len());
        let shift = (chunk_idx * 4096) % pool.len();
        let first = (pool.len() - shift).min(to_write);
        f.write_all(&pool[shift..shift + first])?;
        if first < to_write {
            f.write_all(&pool[..to_write - first])?;
        }
        written += to_write as u64;
        chunk_idx += 1;
    }
    f.sync_data()?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn open_direct_rw(path: &Path) -> std::io::Result<(File, bool)> {
    let direct_attempt = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_DIRECT)
        .open(path);
    match direct_attempt {
        Ok(f) => Ok((f, true)),
        Err(_) => {
            let f = OpenOptions::new().read(true).write(true).open(path)?;
            Ok((f, false))
        }
    }
}

#[cfg(target_os = "macos")]
fn open_direct_rw(path: &Path) -> std::io::Result<(File, bool)> {
    let f = OpenOptions::new().read(true).write(true).open(path)?;
    // SAFETY: valid open fd; F_NOCACHE bypasses macOS buffer cache
    let rc = unsafe { libc::fcntl(f.as_raw_fd(), libc::F_NOCACHE, 1) };
    Ok((f, rc == 0))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn open_direct_rw(path: &Path) -> std::io::Result<(File, bool)> {
    let f = OpenOptions::new().read(true).write(true).open(path)?;
    Ok((f, false))
}

/// 跨平台多线程并发 pread/pwrite 引擎（在禁用 io_uring 的容器、旧内核或 macOS 上提供并发高吞吐）
fn run_mt_mixed_random_rw(
    file: &File,
    file_bytes: u64,
    bs: usize,
    label: &str,
    seed: u64,
    pool: &[u8],
    threads: usize,
    duration: Duration,
) -> Option<DiskBlockResult> {
    let num_blocks = file_bytes / bs as u64;
    if num_blocks == 0 {
        return None;
    }

    let n_threads = threads.clamp(1, 8);
    let barrier = Arc::new(Barrier::new(n_threads));

    let per_thread: Vec<(u64, u64, LatencyHistogram)> = thread::scope(|s| {
        let mut handles = Vec::with_capacity(n_threads);
        for tid in 0..n_threads {
            let bar = Arc::clone(&barrier);
            handles.push(s.spawn(move || {
                let mut io_buf = AlignedBuf::new(bs);
                let shift = (tid * 4096) % pool.len();
                let first = (pool.len() - shift).min(bs);
                io_buf[..first].copy_from_slice(&pool[shift..shift + first]);
                if first < bs {
                    io_buf[first..bs].copy_from_slice(&pool[..bs - first]);
                }

                let mut rng = ChaCha8Rng::new(seed, 0xD15C_2000 ^ (bs as u64) ^ ((tid as u64) << 24));
                let mut hist = LatencyHistogram::new();
                let mut reads = 0u64;
                let mut writes = 0u64;

                bar.wait();
                let deadline = Instant::now() + duration;

                while Instant::now() < deadline {
                    let r = rng.next_u64();
                    let blk_idx = r % num_blocks;
                    let offset = blk_idx * bs as u64;
                    let is_read = (r & 1) == 0;

                    let op_t0 = Instant::now();
                    let ok = if is_read {
                        read_exact_at(file, &mut io_buf, offset).is_ok()
                    } else {
                        write_all_at(file, &io_buf, offset).is_ok()
                    };
                    if !ok {
                        break;
                    }
                    hist.record(op_t0.elapsed().as_micros() as u64);
                    if is_read {
                        reads += 1;
                    } else {
                        writes += 1;
                    }
                }
                (reads, writes, hist)
            }));
        }
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or((0, 0, LatencyHistogram::new())))
            .collect()
    });

    let _ = file.sync_data();
    let mut total_reads = 0u64;
    let mut total_writes = 0u64;
    let mut merged_hist = LatencyHistogram::new();
    for (r, w, h) in per_thread {
        total_reads += r;
        total_writes += w;
        merged_hist.merge(&h);
    }

    if total_reads + total_writes == 0 {
        return None;
    }

    let elapsed_s = duration.as_secs_f64().max(0.001);
    let mb_per_op = bs as f64 / 1_000_000.0;

    Some(DiskBlockResult {
        block_size: label.to_string(),
        read_bw_mbps: round2(total_reads as f64 * mb_per_op / elapsed_s),
        write_bw_mbps: round2(total_writes as f64 * mb_per_op / elapsed_s),
        read_iops: round1(total_reads as f64 / elapsed_s),
        write_iops: round1(total_writes as f64 / elapsed_s),
        latency_p50_ms: merged_hist.percentile_ms(0.50),
        latency_p99_ms: merged_hist.percentile_ms(0.99),
    })
}

fn read_exact_at(file: &File, mut buf: &mut [u8], mut offset: u64) -> std::io::Result<()> {
    while !buf.is_empty() {
        let n = file.read_at(buf, offset)?;
        if n == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "short read_at",
            ));
        }
        buf = &mut buf[n..];
        offset += n as u64;
    }
    Ok(())
}

fn write_all_at(file: &File, mut buf: &[u8], mut offset: u64) -> std::io::Result<()> {
    while !buf.is_empty() {
        let n = file.write_at(buf, offset)?;
        if n == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::WriteZero,
                "short write_at",
            ));
        }
        buf = &buf[n..];
        offset += n as u64;
    }
    Ok(())
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fio_json_output_accurately() {
        let sample = r#"{
          "jobs": [{
            "read": {
              "bw_bytes": 142400000,
              "iops": 36400.5,
              "clat_ns": { "percentile": { "50.000000": 420000, "99.000000": 1820000 } }
            },
            "write": {
              "bw_bytes": 138100000,
              "iops": 35300.2,
              "clat_ns": { "percentile": { "50.000000": 460000, "99.000000": 1650000 } }
            }
          }]
        }"#;
        let blk = parse_fio_json("4K", sample).unwrap();
        assert_eq!(blk.read_bw_mbps, 142.4);
        assert_eq!(blk.write_bw_mbps, 138.1);
        assert_eq!(blk.latency_p50_ms, 0.44);
        assert_eq!(blk.latency_p99_ms, 1.82);
    }

    #[test]
    fn aligned_disk_smoke_test_cleans_up() {
        let dir = std::env::temp_dir();
        let res = run_disk_benchmark(&DiskBenchConfig {
            workdir: dir,
            seed: 0x5941_4253,
            file_size_mb: 8,
            iodepth: 16,
            secs_per_block_size: 1,
            force_native: true,
            fio_bin: None,
        });
        assert!(res.skipped_reason.is_none());
        assert_eq!(res.blocks.len(), 4);
        assert!(res.blocks[0].read_iops + res.blocks[0].write_iops > 0.0);
    }

    #[test]
    fn fio_engine_fallback_order_prefers_async_engines() {
        let names: Vec<&str> = FIO_ENGINE_CANDIDATES.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, vec!["io_uring", "libaio", "psync"]);
    }
}
