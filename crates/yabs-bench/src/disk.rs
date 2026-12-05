use crate::prng::ChaCha8Rng;
use std::alloc::{alloc, dealloc, handle_alloc_error, Layout};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::ops::{Deref, DerefMut};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use yabs_core::bench_model::{DiskBenchResult, DiskBlockResult};

#[cfg(target_os = "linux")]
use std::os::unix::fs::OpenOptionsExt;
#[cfg(target_os = "macos")]
use std::os::unix::io::AsRawFd;

const ALIGNMENT: usize = 4096;

/// 4096 字节页对齐缓冲区，满足 Linux O_DIRECT 硬性内存对齐要求，Drop 时自动释放
struct AlignedBuf {
    ptr: *mut u8,
    layout: Layout,
}

impl AlignedBuf {
    fn new(size: usize) -> Self {
        assert!(size > 0 && size % ALIGNMENT == 0);
        let layout = Layout::from_size_align(size, ALIGNMENT).expect("invalid aligned layout");
        // SAFETY: layout size is non-zero and aligned to 4096; handle_alloc_error guards null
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
        // SAFETY: ptr is valid for layout.size() bytes for the lifetime of self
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
        // SAFETY: ptr and layout match the allocation made in AlignedBuf::new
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
    pub secs_per_block_size: u64,
}

pub fn run_disk_benchmark(cfg: &DiskBenchConfig) -> DiskBenchResult {
    let file_size_mb = cfg.file_size_mb.max(4);
    let file_bytes = file_size_mb * 1024 * 1024;

    let test_path = cfg.workdir.join(format!(
        ".yabs-ng-disk-{}-{}.bin",
        std::process::id(),
        cfg.seed & 0xffff
    ));
    let _guard = TempFileGuard(test_path.clone());

    // 1) 生成不可压缩高熵 4 MiB 随机块池并写入测试文件，封堵 ZFS/Btrfs/NVMe 压缩作弊
    let mut pool = AlignedBuf::new(4 * 1024 * 1024);
    let mut rng = ChaCha8Rng::new(cfg.seed, 0xD15C_0001);
    rng.fill_bytes(&mut pool);

    match create_incompressible_file(&test_path, file_bytes, &pool) {
        Ok(()) => {}
        Err(e) => {
            return DiskBenchResult {
                engine: "native-direct-rw".to_string(),
                test_file_size_mb: file_size_mb,
                direct_io_requested: true,
                direct_io_effective: false,
                skipped_reason: Some(format!("failed to create disk test file: {e}")),
                blocks: Vec::new(),
            };
        }
    }

    // 2) 优先启用无缓存直写 (Linux O_DIRECT / macOS F_NOCACHE)，失败则优雅回退并如实披露
    let (file, direct_effective) = match open_direct_rw(&test_path) {
        Ok(pair) => pair,
        Err(e) => {
            return DiskBenchResult {
                engine: "native-direct-rw".to_string(),
                test_file_size_mb: file_size_mb,
                direct_io_requested: true,
                direct_io_effective: false,
                skipped_reason: Some(format!("failed to open disk test file: {e}")),
                blocks: Vec::new(),
            };
        }
    };

    let mut blocks = Vec::new();
    let specs: &[(&str, usize)] = &[("4K", 4096), ("64K", 65_536), ("1M", 1_048_576)];
    let dur = Duration::from_secs(cfg.secs_per_block_size.max(1));

    for &(label, bs) in specs {
        if (bs as u64) > file_bytes {
            continue;
        }
        if let Some(res) = run_mixed_random_rw(&file, file_bytes, bs, label, cfg.seed, &pool, dur) {
            blocks.push(res);
        }
    }

    DiskBenchResult {
        engine: "native-direct-rw (incompressible-chacha8)".to_string(),
        test_file_size_mb: file_size_mb,
        direct_io_requested: true,
        direct_io_effective: direct_effective,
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
        // 旋转偏移避免整文件出现周期性重复块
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
            // 部分文件系统 (如 tmpfs/overlayfs) 拒绝 O_DIRECT，优雅降级并明确标记 false
            let f = OpenOptions::new().read(true).write(true).open(path)?;
            Ok((f, false))
        }
    }
}

#[cfg(target_os = "macos")]
fn open_direct_rw(path: &Path) -> std::io::Result<(File, bool)> {
    let f = OpenOptions::new().read(true).write(true).open(path)?;
    // SAFETY: f.as_raw_fd() is a valid open file descriptor; F_NOCACHE bypasses macOS buffer cache
    let rc = unsafe { libc::fcntl(f.as_raw_fd(), libc::F_NOCACHE, 1) };
    Ok((f, rc == 0))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn open_direct_rw(path: &Path) -> std::io::Result<(File, bool)> {
    let f = OpenOptions::new().read(true).write(true).open(path)?;
    Ok((f, false))
}

fn run_mixed_random_rw(
    file: &File,
    file_bytes: u64,
    bs: usize,
    label: &str,
    seed: u64,
    pool: &[u8],
    duration: Duration,
) -> Option<DiskBlockResult> {
    let num_blocks = file_bytes / bs as u64;
    if num_blocks == 0 {
        return None;
    }

    let mut io_buf = AlignedBuf::new(bs);
    io_buf.copy_from_slice(&pool[..bs]);

    let mut rng = ChaCha8Rng::new(seed, 0xD15C_1000 ^ bs as u64);
    let mut latencies_us: Vec<u64> = Vec::with_capacity(8192);

    let mut reads = 0u64;
    let mut writes = 0u64;
    let start = Instant::now();
    let deadline = start + duration;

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
        let lat_us = op_t0.elapsed().as_micros() as u64;
        if latencies_us.len() < 100_000 {
            latencies_us.push(lat_us);
        }
        if is_read {
            reads += 1;
        } else {
            writes += 1;
        }
    }

    let _ = file.sync_data();
    let elapsed_s = start.elapsed().as_secs_f64().max(0.001);
    let mb_per_op = bs as f64 / 1_000_000.0;

    latencies_us.sort_unstable();
    let p50_ms = pick_pct_ms(&latencies_us, 0.50);
    let p99_ms = pick_pct_ms(&latencies_us, 0.99);

    Some(DiskBlockResult {
        block_size: label.to_string(),
        read_bw_mbps: round2(reads as f64 * mb_per_op / elapsed_s),
        write_bw_mbps: round2(writes as f64 * mb_per_op / elapsed_s),
        read_iops: round1(reads as f64 / elapsed_s),
        write_iops: round1(writes as f64 / elapsed_s),
        latency_p50_ms: p50_ms,
        latency_p99_ms: p99_ms,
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

fn pick_pct_ms(sorted_us: &[u64], p: f64) -> f64 {
    if sorted_us.is_empty() {
        return 0.0;
    }
    let idx = ((sorted_us.len() - 1) as f64 * p).round() as usize;
    round2(sorted_us[idx] as f64 / 1000.0)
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
    fn aligned_disk_smoke_test_cleans_up() {
        let dir = std::env::temp_dir();
        let res = run_disk_benchmark(&DiskBenchConfig {
            workdir: dir,
            seed: 0x5941_4253,
            file_size_mb: 8,
            secs_per_block_size: 1,
        });
        assert!(res.skipped_reason.is_none());
        assert_eq!(res.blocks.len(), 3);
        assert!(res.blocks[0].read_iops + res.blocks[0].write_iops > 0.0);
    }
}
