#![allow(dead_code)]

use yabs_core::bench_model::DiskBlockResult;
use std::time::Duration;

pub(crate) const MIN_DRAIN_GRACE: Duration = Duration::from_secs(6);
pub(crate) const MAX_DRAIN_GRACE: Duration = Duration::from_secs(10);

pub(crate) fn fallback_reserve(workload: Duration) -> Duration {
    // Leave room for a new file and the two base synchronous workloads.
    workload * 2 + Duration::from_secs(4)
}

fn drain_grace(tail: Duration, remaining: Option<Duration>, reserve: Duration) -> Duration {
    let grace = (tail * 4).clamp(MIN_DRAIN_GRACE, MAX_DRAIN_GRACE);
    remaining.map_or(grace, |left| grace.min(left.saturating_sub(reserve)))
}

fn drain_until(
    mut outstanding: usize,
    deadline: std::time::Instant,
    mut now: impl FnMut() -> std::time::Instant,
    mut complete: impl FnMut(&mut usize) -> bool,
) -> usize {
    while outstanding > 0 && now() < deadline && complete(&mut outstanding) {}
    outstanding
}

pub enum UringOutcome {
    Completed(DiskBlockResult),
    Failed(UringFailure),
    /// The ring has been closed, but the kernel may still hold the old file
    /// and request buffers. Any fallback must use a fresh inode.
    TeardownPending,
}

pub enum UringFailure {
    ProbeSkipped(&'static str),
    Initialization(std::io::Error),
    RunFailed(&'static str),
}

impl std::fmt::Display for UringFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ProbeSkipped(reason) => f.write_str(reason),
            Self::Initialization(err) => {
                let errno = match err.raw_os_error() {
                    Some(libc::EPERM) => "EPERM",
                    Some(libc::EACCES) => "EACCES",
                    Some(libc::ENOSYS) => "ENOSYS",
                    Some(libc::ENOMEM) => "ENOMEM",
                    Some(libc::EINVAL) => "EINVAL",
                    _ => return write!(f, "io_uring initialization failed: {err}"),
                };
                write!(f, "io_uring initialization failed: {errno}")
            }
            Self::RunFailed(reason) => write!(f, "io_uring workload failed: {reason}"),
        }
    }
}

pub use yabs_pal::uring_policy::should_skip_uring_probe;

#[repr(C)]
#[derive(Default)]
pub struct IoSqringOffsets {
    pub head: u32,
    pub tail: u32,
    pub ring_mask: u32,
    pub ring_entries: u32,
    pub flags: u32,
    pub dropped: u32,
    pub array: u32,
    pub resv1: u32,
    pub user_addr: u64,
}

#[repr(C)]
#[derive(Default)]
pub struct IoCqringOffsets {
    pub head: u32,
    pub tail: u32,
    pub ring_mask: u32,
    pub ring_entries: u32,
    pub overflow: u32,
    pub cqes: u32,
    pub flags: u32,
    pub resv1: u32,
    pub user_addr: u64,
}

#[repr(C)]
#[derive(Default)]
pub struct IoUringParams {
    pub sq_entries: u32,
    pub cq_entries: u32,
    pub flags: u32,
    pub sq_thread_cpu: u32,
    pub sq_thread_idle: u32,
    pub features: u32,
    pub wq_fd: u32,
    pub resv: [u32; 3],
    pub sq_off: IoSqringOffsets,
    pub cq_off: IoCqringOffsets,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct IoUringSqe {
    pub opcode: u8,
    pub flags: u8,
    pub ioprio: u16,
    pub fd: i32,
    pub off: u64,
    pub addr: u64,
    pub len: u32,
    pub rw_flags: i32,
    pub user_data: u64,
    pub buf_index: u16,
    pub personality: u16,
    pub splice_fd_in: i32,
    pub pad2: [u64; 2],
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct IoUringCqe {
    pub user_data: u64,
    pub res: i32,
    pub flags: u32,
}

// 编译期 ABI 结构体尺寸锁死（x86_64 / aarch64 / riscv64 Linux 内核 UAPI 完全一致）
const _: () = assert!(std::mem::size_of::<IoSqringOffsets>() == 40);
const _: () = assert!(std::mem::size_of::<IoCqringOffsets>() == 40);
const _: () = assert!(std::mem::size_of::<IoUringParams>() == 120);
const _: () = assert!(std::mem::size_of::<IoUringSqe>() == 64);
const _: () = assert!(std::mem::size_of::<IoUringCqe>() == 16);

#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "riscv64")))]
mod linux_impl {
    use super::*;
    use crate::disk::AlignedBuf;
    use crate::hist::LatencyHistogram;
    use crate::prng::ChaCha8Rng;
    use std::fs::File;
    use std::io;
    use std::os::unix::io::AsRawFd;
    use std::ptr;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{Duration, Instant};
    use yabs_core::bench_model::DiskEngineTier;

    const SYS_IO_URING_SETUP: libc::c_long = 425;
    const SYS_IO_URING_ENTER: libc::c_long = 426;

    const IORING_OFF_SQ_RING: libc::off_t = 0;
    const IORING_OFF_CQ_RING: libc::off_t = 0x8000_0000;
    const IORING_OFF_SQES: libc::off_t = 0x1000_0000;

    const IORING_ENTER_GETEVENTS: libc::c_uint = 1;
    const IORING_FEAT_SINGLE_MMAP: u32 = 1;

    const IORING_OP_READV: u8 = 1;
    const IORING_OP_WRITEV: u8 = 2;

    pub struct NativeIoUring {
        fd: i32,
        sq_ring_ptr: *mut u8,
        sq_ring_sz: usize,
        cq_ring_ptr: *mut u8,
        cq_ring_sz: usize,
        single_mmap: bool,
        sqes_ptr: *mut IoUringSqe,
        sqes_sz: usize,
        sq_head: *const AtomicU32,
        sq_tail: *const AtomicU32,
        sq_mask: u32,
        sq_array: *mut u32,
        cq_head: *const AtomicU32,
        cq_tail: *const AtomicU32,
        cq_mask: u32,
        cqes: *const IoUringCqe,
    }

    impl NativeIoUring {
        pub fn new(entries: u32) -> io::Result<Self> {
            let mut params = IoUringParams::default();
            // SAFETY: io_uring_setup syscall with properly zeroed IoUringParams
            let fd = unsafe {
                libc::syscall(
                    SYS_IO_URING_SETUP,
                    entries as libc::c_uint,
                    &mut params as *mut IoUringParams,
                ) as i32
            };
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }

            let mut sq_ring_sz =
                params.sq_off.array as usize + (params.sq_entries as usize) * std::mem::size_of::<u32>();
            let cq_ring_sz = params.cq_off.cqes as usize
                + (params.cq_entries as usize) * std::mem::size_of::<IoUringCqe>();
            let single_mmap = (params.features & IORING_FEAT_SINGLE_MMAP) != 0;
            if single_mmap && cq_ring_sz > sq_ring_sz {
                sq_ring_sz = cq_ring_sz;
            }

            // SAFETY: mmap SQ ring returned by io_uring_setup
            let sq_ring_ptr = unsafe {
                libc::mmap(
                    ptr::null_mut(),
                    sq_ring_sz,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED | libc::MAP_POPULATE,
                    fd,
                    IORING_OFF_SQ_RING,
                )
            };
            if sq_ring_ptr == libc::MAP_FAILED {
                let err = io::Error::last_os_error();
                unsafe { libc::close(fd) };
                return Err(err);
            }

            let cq_ring_ptr = if single_mmap {
                sq_ring_ptr
            } else {
                // SAFETY: mmap separate CQ ring when SINGLE_MMAP is absent
                let p = unsafe {
                    libc::mmap(
                        ptr::null_mut(),
                        cq_ring_sz,
                        libc::PROT_READ | libc::PROT_WRITE,
                        libc::MAP_SHARED | libc::MAP_POPULATE,
                        fd,
                        IORING_OFF_CQ_RING,
                    )
                };
                if p == libc::MAP_FAILED {
                    let err = io::Error::last_os_error();
                    unsafe {
                        libc::munmap(sq_ring_ptr, sq_ring_sz);
                        libc::close(fd);
                    }
                    return Err(err);
                }
                p
            };

            let sqes_sz = (params.sq_entries as usize) * std::mem::size_of::<IoUringSqe>();
            // SAFETY: mmap SQE array
            let sqes_ptr = unsafe {
                libc::mmap(
                    ptr::null_mut(),
                    sqes_sz,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED | libc::MAP_POPULATE,
                    fd,
                    IORING_OFF_SQES,
                )
            };
            if sqes_ptr == libc::MAP_FAILED {
                let err = io::Error::last_os_error();
                unsafe {
                    if !single_mmap {
                        libc::munmap(cq_ring_ptr, cq_ring_sz);
                    }
                    libc::munmap(sq_ring_ptr, sq_ring_sz);
                    libc::close(fd);
                }
                return Err(err);
            }

            let sq_u8 = sq_ring_ptr as *mut u8;
            let cq_u8 = cq_ring_ptr as *mut u8;
            // SAFETY: kernel-verified offsets within mapped ring regions
            unsafe {
                let sq_mask = *(sq_u8.add(params.sq_off.ring_mask as usize) as *const u32);
                let cq_mask = *(cq_u8.add(params.cq_off.ring_mask as usize) as *const u32);
                Ok(Self {
                    fd,
                    sq_ring_ptr: sq_u8,
                    sq_ring_sz,
                    cq_ring_ptr: cq_u8,
                    cq_ring_sz,
                    single_mmap,
                    sqes_ptr: sqes_ptr as *mut IoUringSqe,
                    sqes_sz,
                    sq_head: sq_u8.add(params.sq_off.head as usize) as *const AtomicU32,
                    sq_tail: sq_u8.add(params.sq_off.tail as usize) as *const AtomicU32,
                    sq_mask,
                    sq_array: sq_u8.add(params.sq_off.array as usize) as *mut u32,
                    cq_head: cq_u8.add(params.cq_off.head as usize) as *const AtomicU32,
                    cq_tail: cq_u8.add(params.cq_off.tail as usize) as *const AtomicU32,
                    cq_mask,
                    cqes: cq_u8.add(params.cq_off.cqes as usize) as *const IoUringCqe,
                })
            }
        }

        fn enter(&self, to_submit: u32, min_complete: u32, flags: u32) -> io::Result<u32> {
            loop {
                // SAFETY: valid ring fd and standard io_uring_enter ABI
                let rc = unsafe {
                    libc::syscall(
                        SYS_IO_URING_ENTER,
                        self.fd as libc::c_uint,
                        to_submit as libc::c_uint,
                        min_complete as libc::c_uint,
                        flags as libc::c_uint,
                        ptr::null::<libc::c_void>(),
                        0usize,
                    )
                };
                if rc >= 0 {
                    return Ok(rc as u32);
                }
                let err = io::Error::last_os_error();
                if err.kind() == io::ErrorKind::Interrupted && !crate::cmd::is_aborted() {
                    continue;
                }
                return Err(err);
            }
        }

        fn wait_for_completion(&self, deadline: Instant) -> io::Result<()> {
            let mut descriptor = libc::pollfd {
                fd: self.fd,
                events: libc::POLLIN,
                revents: 0,
            };
            while !crate::cmd::is_aborted() {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    return Ok(());
                }
                // Check cancellation periodically without busy-polling slow I/O.
                let ms = remaining.as_millis().clamp(1, 250) as libc::c_int;
                // SAFETY: poll reads and updates one initialized pollfd.
                match unsafe { libc::poll(&mut descriptor, 1, ms) } {
                    0 => continue,
                    n if n > 0 && descriptor.revents & libc::POLLIN != 0 => {
                        return self.enter(0, 0, IORING_ENTER_GETEVENTS).map(|_| ());
                    }
                    n if n > 0 => return Err(io::Error::other("io_uring completion poll failed")),
                    _ => {
                        let error = io::Error::last_os_error();
                        if error.kind() != io::ErrorKind::Interrupted {
                            return Err(error);
                        }
                    }
                }
            }
            Err(io::ErrorKind::Interrupted.into())
        }
    }

    impl Drop for NativeIoUring {
        fn drop(&mut self) {
            // SAFETY: pointers and lengths match original mmap calls
            unsafe {
                libc::munmap(self.sqes_ptr as *mut libc::c_void, self.sqes_sz);
                if !self.single_mmap {
                    libc::munmap(self.cq_ring_ptr as *mut libc::c_void, self.cq_ring_sz);
                }
                libc::munmap(self.sq_ring_ptr as *mut libc::c_void, self.sq_ring_sz);
                libc::close(self.fd);
            }
        }
    }

    pub fn probe() -> Result<(), UringFailure> {
        if let Some(reason) = yabs_pal::uring_policy::probe_skip_reason() {
            return Err(UringFailure::ProbeSkipped(reason));
        }
        NativeIoUring::new(8).map(drop).map_err(UringFailure::Initialization)
    }

    struct SlotState {
        start: Instant,
        is_read: bool,
    }

    /// 使用原生 Linux io_uring 执行 50/50 随机读写。
    pub fn run_uring_mixed_random_rw(
        file: &File,
        file_bytes: u64,
        workload: (&str, usize),
        seed: u64,
        pool: &[u8],
        qd: usize,
        duration: Duration,
    ) -> UringOutcome {
        let (label, bs) = workload;
        let num_blocks = file_bytes / bs as u64;
        if num_blocks == 0 {
            return UringOutcome::Failed(UringFailure::RunFailed("no aligned blocks"));
        }

        let max_qd_by_mem = (32 * 1024 * 1024 / bs).clamp(1, 32);
        let eff_qd = qd.clamp(1, max_qd_by_mem);
        let ring_entries = (eff_qd.next_power_of_two() as u32).clamp(16, 128);
        let ring = match NativeIoUring::new(ring_entries) {
            Ok(ring) => ring,
            Err(err) => return UringOutcome::Failed(UringFailure::Initialization(err)),
        };

        let mut bufs: Vec<AlignedBuf> = Vec::with_capacity(eff_qd);
        let mut iovecs: Vec<libc::iovec> = Vec::with_capacity(eff_qd);
        for i in 0..eff_qd {
            let mut b = AlignedBuf::new(bs);
            let shift = (i * 4096) % pool.len();
            let first = (pool.len() - shift).min(bs);
            b[..first].copy_from_slice(&pool[shift..shift + first]);
            if first < bs {
                b[first..bs].copy_from_slice(&pool[..bs - first]);
            }
            iovecs.push(libc::iovec {
                iov_base: b.as_mut_ptr() as *mut libc::c_void,
                iov_len: bs,
            });
            bufs.push(b);
        }

        let mut slots: Vec<SlotState> = (0..eff_qd)
            .map(|_| SlotState {
                start: Instant::now(),
                is_read: true,
            })
            .collect();
        let mut free_slots: Vec<usize> = (0..eff_qd).rev().collect();

        let raw_fd = file.as_raw_fd();
        let mut rng = ChaCha8Rng::new(seed, 0xD15C_3000 ^ bs as u64);
        let mut hist = LatencyHistogram::new();
        let mut reads = 0u64;
        let mut writes = 0u64;
        let mut in_flight = 0usize;
        let mut io_errors = 0u64;
        let mut pending = 0u32;
        let mut submission_failed = false;

        let start = Instant::now();
        let deadline = start + duration;

        // SAFETY: bufs and iovecs remain pinned in place until all in_flight CQEs are drained below
        let mut sq_tail = unsafe { (*ring.sq_tail).load(Ordering::Relaxed) };
        let mut cq_head = unsafe { (*ring.cq_head).load(Ordering::Relaxed) };

        let drain_cqes = |cq_head: &mut u32,
                          in_flight: &mut usize,
                          free_slots: &mut Vec<usize>,
                          reads: &mut u64,
                          writes: &mut u64,
                          io_errors: &mut u64,
                          hist: &mut LatencyHistogram,
                          slots: &[SlotState]| {
            let cq_tail = unsafe { (*ring.cq_tail).load(Ordering::Acquire) };
            while *cq_head != cq_tail {
                let cqe = unsafe { *ring.cqes.add((*cq_head & ring.cq_mask) as usize) };
                let slot_id = cqe.user_data as usize;
                if slot_id < slots.len() {
                    if cqe.res == bs as i32 {
                        let lat = slots[slot_id].start.elapsed().as_micros() as u64;
                        hist.record(lat);
                        if slots[slot_id].is_read {
                            *reads += 1;
                        } else {
                            *writes += 1;
                        }
                    } else {
                        *io_errors += 1;
                    }
                    free_slots.push(slot_id);
                }
                *in_flight = in_flight.saturating_sub(1);
                *cq_head = cq_head.wrapping_add(1);
            }
            unsafe { (*ring.cq_head).store(*cq_head, Ordering::Release) };
        };

        while Instant::now() < deadline && !crate::cmd::is_aborted() {
            let sq_head = unsafe { (*ring.sq_head).load(Ordering::Acquire) };
            let sq_space = (ring.sq_mask + 1).saturating_sub(sq_tail.wrapping_sub(sq_head)) as usize;
            let mut to_submit = 0u32;

            while !free_slots.is_empty() && (to_submit as usize) < sq_space {
                let slot_id = free_slots.pop().unwrap();
                let r = rng.next_u64();
                let blk_idx = (r >> 1) % num_blocks;
                let offset = blk_idx * bs as u64;
                let is_read = (r & 1) == 0;

                let sq_idx = sq_tail & ring.sq_mask;
                unsafe {
                    let sqe = &mut *ring.sqes_ptr.add(sq_idx as usize);
                    *sqe = IoUringSqe::default();
                    sqe.opcode = if is_read {
                        IORING_OP_READV
                    } else {
                        IORING_OP_WRITEV
                    };
                    sqe.fd = raw_fd;
                    sqe.off = offset;
                    sqe.addr = (&iovecs[slot_id] as *const libc::iovec) as u64;
                    sqe.len = 1;
                    sqe.user_data = slot_id as u64;
                    *ring.sq_array.add(sq_idx as usize) = sq_idx;
                }
                slots[slot_id] = SlotState {
                    start: Instant::now(),
                    is_read,
                };
                sq_tail = sq_tail.wrapping_add(1);
                in_flight += 1;
                to_submit += 1;
            }

            if to_submit > 0 {
                unsafe { (*ring.sq_tail).store(sq_tail, Ordering::Release) };
            }

            pending += to_submit;
            if pending > 0 {
                match ring.enter(pending, 0, 0) {
                    Ok(submitted) if submitted > 0 && submitted <= pending => pending -= submitted,
                    _ => {
                        submission_failed = true;
                        break;
                    }
                }
            } else if in_flight > 0 && ring.wait_for_completion(deadline).is_err() {
                submission_failed = true;
                break;
            }

            drain_cqes(
                &mut cq_head,
                &mut in_flight,
                &mut free_slots,
                &mut reads,
                &mut writes,
                &mut io_errors,
                &mut hist,
                &slots,
            );

            // 若首批请求全部报内核错误（例如不支持的底层文件系统），提前中止以触发多线程回退
            if io_errors >= 4 && reads == 0 && writes == 0 {
                break;
            }
        }

        // 退出前必须排空所有在途请求，确保内核不再引用 bufs / iovecs
        let now = Instant::now();
        let outstanding_age = slots.iter().enumerate()
            .filter(|(index, _)| !free_slots.contains(index))
            .map(|(_, slot)| now - slot.start)
            .max().unwrap_or_default();
        let observed_tail = Duration::from_micros(hist.percentile_us(1.0) as u64)
            .max(outstanding_age);
        let reserve = if matches!(label, "4K" | "64K") {
            super::fallback_reserve(duration)
        } else {
            Duration::from_secs(2)
        };
        let drain_deadline = now + super::drain_grace(observed_tail, crate::cmd::worker_time_remaining(), reserve);
        in_flight = super::drain_until(in_flight, drain_deadline, Instant::now, |outstanding| {
            if submission_failed || crate::cmd::is_aborted() {
                return false;
            }
            if pending > 0 {
                match ring.enter(pending, 0, 0) {
                    Ok(submitted) if submitted > 0 && submitted <= pending => pending -= submitted,
                    _ => return false,
                }
            } else if ring.wait_for_completion(drain_deadline).is_err() {
                return false;
            }
            drain_cqes(
                &mut cq_head,
                outstanding,
                &mut free_slots,
                &mut reads,
                &mut writes,
                &mut io_errors,
                &mut hist,
                &slots,
            );
            true
        });

        if in_flight > 0 {
            // Ring close can cancel requests asynchronously. Keep the bounded
            // allocations alive until process exit if completion is unconfirmed.
            drop(ring);
            std::mem::forget(bufs);
            std::mem::forget(iovecs);
            return UringOutcome::TeardownPending;
        }
        if reads + writes == 0 || io_errors > 0 || submission_failed || crate::cmd::is_aborted() {
            return UringOutcome::Failed(UringFailure::RunFailed("I/O did not complete successfully"));
        }

        let elapsed_s = start.elapsed().as_secs_f64().max(0.001);
        if file.sync_data().is_err() {
            return UringOutcome::Failed(UringFailure::RunFailed("data sync failed"));
        }
        let mb_per_op = bs as f64 / 1_000_000.0;
        UringOutcome::Completed(DiskBlockResult {
            block_size: label.to_string(),
            read_bw_mbps: ((reads as f64 * mb_per_op / elapsed_s) * 100.0).round() / 100.0,
            write_bw_mbps: ((writes as f64 * mb_per_op / elapsed_s) * 100.0).round() / 100.0,
            read_iops: ((reads as f64 / elapsed_s) * 10.0).round() / 10.0,
            write_iops: ((writes as f64 / elapsed_s) * 10.0).round() / 10.0,
            latency_p50_ms: hist.percentile_ms(0.50),
            latency_p99_ms: hist.percentile_ms(0.99),
            effective_iodepth: Some(eff_qd),
            engine_tier: Some(DiskEngineTier::NativeUring),
            access_pattern: Some(yabs_core::bench_model::DiskAccessPattern::Random),
        })
    }
}

#[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "riscv64")))]
pub use linux_impl::{probe, run_uring_mixed_random_rw};

#[cfg(all(
    target_os = "linux",
    not(any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "riscv64"))
))]
pub fn probe() -> Result<(), UringFailure> {
    Err(UringFailure::ProbeSkipped("io_uring probe unavailable on this architecture"))
}

#[cfg(all(
    target_os = "linux",
    not(any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "riscv64"))
))]
pub fn run_uring_mixed_random_rw(
    _file: &std::fs::File,
    _file_bytes: u64,
    _workload: (&str, usize),
    _seed: u64,
    _pool: &[u8],
    _qd: usize,
    _duration: std::time::Duration,
) -> UringOutcome {
    UringOutcome::Failed(UringFailure::RunFailed("unsupported architecture"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn io_uring_uapi_struct_sizes_match_linux_kernel_abi() {
        assert_eq!(std::mem::size_of::<IoSqringOffsets>(), 40);
        assert_eq!(std::mem::size_of::<IoCqringOffsets>(), 40);
        assert_eq!(std::mem::size_of::<IoUringParams>(), 120);
        assert_eq!(std::mem::size_of::<IoUringSqe>(), 64);
        assert_eq!(std::mem::size_of::<IoUringCqe>(), 16);
    }

    #[test]
    fn separates_probe_policy_from_permission_error() {
        let error = UringFailure::Initialization(std::io::Error::from_raw_os_error(libc::EPERM));
        assert_eq!(error.to_string(), "io_uring initialization failed: EPERM");
        let skipped = UringFailure::ProbeSkipped("io_uring probe skipped under container seccomp");
        assert_eq!(skipped.to_string(), "io_uring probe skipped under container seccomp");
    }

    #[test]
    fn skips_uring_probe_when_sysctl_disabled_or_container_seccomp_active() {
        assert!(should_skip_uring_probe(Some("2\n"), false, None));
        assert!(should_skip_uring_probe(Some("1"), false, None));
        assert!(!should_skip_uring_probe(Some("0\n"), false, Some("Seccomp:\t2\n")));
        assert!(should_skip_uring_probe(Some("0\n"), true, Some("Seccomp:\t2\n")));
        assert!(!should_skip_uring_probe(None, true, Some("Seccomp:\t0\n")));
    }
}

#[cfg(test)]
mod drain_tests {
    use super::*;

    #[test]
    fn accepts_slow_completions_and_reserves_time_for_fallback() {
        let tail = Duration::from_millis(1800);
        let reserve = fallback_reserve(Duration::from_secs(2));
        assert_eq!(drain_grace(Duration::from_millis(375), None, reserve), MIN_DRAIN_GRACE);
        assert_eq!(drain_grace(tail, None, reserve), Duration::from_millis(7200));
        assert_eq!(drain_grace(Duration::from_secs(4), None, reserve), MAX_DRAIN_GRACE);
        assert_eq!(drain_grace(tail, Some(Duration::from_secs(14)), reserve), Duration::from_secs(6));
        assert_eq!(drain_grace(tail, Some(reserve), reserve), Duration::ZERO);
    }

    #[test]
    fn delayed_completions_drain_within_one_deadline() {
        use std::cell::Cell;
        use std::time::Instant;

        let start = Instant::now();
        let step = Duration::from_secs(2);
        let now = Cell::new(start);
        let mut complete = |outstanding: &mut usize| {
            now.set(now.get() + step);
            *outstanding -= 1;
            true
        };
        assert_eq!(drain_until(3, start + MIN_DRAIN_GRACE, || now.get(), &mut complete), 0);
        now.set(start);
        assert_eq!(drain_until(4, start + MIN_DRAIN_GRACE, || now.get(), complete), 1);
    }
}
