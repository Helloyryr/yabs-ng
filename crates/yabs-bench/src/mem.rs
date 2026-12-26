use crate::cmd::is_aborted;
use crate::prng::ChaCha8Rng;
use std::hint::black_box;
use std::sync::{Barrier, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use yabs_core::bench_model::{
    CacheGeometry, MemoryBenchResult, MemoryLatencySample, MemoryMethod, MemoryRegion,
};
use yabs_pal::{cache, pages};

const MIB: usize = 1024 * 1024;
const MAX_ALLOCATION: usize = 2 * 1024 * MIB;
const UNKNOWN_MEMORY_BUDGET: usize = 16 * MIB;
const MIN_WORKING_SET: usize = 4096;
const WINDOWS: usize = 7;
const MIN_WINDOW_HOPS: usize = 65_536;
const HOP_BATCH: usize = 4096;
const BANDWIDTH_WINDOW: Duration = Duration::from_millis(95);
const LATENCY_LIMIT: Duration = Duration::from_millis(2_400);
const MEMORY_LIMIT: Duration = Duration::from_millis(5_500);

pub struct MemBenchConfig<'a> {
    pub seed: u64,
    pub threads: usize,
    pub workload_cpus: &'a [usize],
    pub available_cpus: &'a [usize],
    pub avail_mem_bytes: Option<u64>,
}

#[repr(C, align(64))]
#[derive(Clone, Copy, Default)]
struct CacheLineNode {
    next: u64,
    _pad: [u64; 7],
}

const _: () = assert!(std::mem::size_of::<CacheLineNode>() == 64);

fn memory_budget(available: Option<u64>, page: usize) -> usize {
    let budget = available
        .map(|bytes| (bytes / 4).min(MAX_ALLOCATION as u64) as usize)
        .unwrap_or(UNKNOWN_MEMORY_BUDGET);
    budget / page * page
}

// Latency and bandwidth run sequentially. Neither may exceed this shared cap.
// None also disables the PMD alignment and MADV_HUGEPAGE request.
fn working_set_plan(available: Option<u64>, page: usize, pmd: Option<usize>) -> (usize, Option<usize>) {
    let budget = memory_budget(available, page);
    if available.is_some_and(|bytes| bytes <= 384 * MIB as u64) {
        (budget.min(32 * MIB), None)
    } else {
        (budget, pmd)
    }
}

fn bandwidth_array_bytes(budget: usize, threads: usize, page: usize, target: Option<u64>) -> usize {
    // Each private array can straddle up to two boundary pages. Reserve those
    // pages before choosing the same whole-page payload for every worker.
    let per_worker_limit = (budget / 2 / threads).saturating_sub(2 * page);
    let target = target.unwrap_or(0).max(32 * MIB as u64);
    let target_pages = target.div_ceil(threads as u64).div_ceil(page as u64);
    let per_worker = ((per_worker_limit / page) as u64).min(target_pages) as usize * page;
    per_worker * threads
}

fn dram_target(cache: &CacheGeometry) -> u64 {
    cache
        .llc_bytes
        .unwrap_or(0)
        .saturating_mul(4)
        .max(64 * MIB as u64)
}

fn latency_working_sets(
    cache: &CacheGeometry,
    budget: usize,
    alignment: Option<usize>,
) -> Vec<(usize, Option<MemoryRegion>)> {
    let target = dram_target(cache);
    let alignment = alignment.map(|size| size as u64);
    let planned_target = alignment
        .filter(|&align| target >= align)
        .map_or(target, |align| {
            target.checked_next_multiple_of(align).unwrap_or(u64::MAX)
        });
    let largest = planned_target.min(budget as u64);
    let mut sizes = vec![
        16 * 1024,
        128 * 1024,
        2 * MIB as u64,
        16 * MIB as u64,
        largest,
    ];

    // Add a point inside each known tier, above the preceding data cache.
    let mut previous = 0;
    for size in [cache.l1d_bytes, cache.l2_bytes, cache.llc_bytes]
        .into_iter()
        .flatten()
    {
        if size > previous {
            let midpoint = previous + (size - previous) / 2;
            // Align synthetic intermediate points before sorting/deduplication.
            // Keep the measured budget endpoint and the DRAM target exact.
            let mib = MIB as u64;
            if midpoint >= 2 * mib {
                let down = midpoint / mib * mib;
                let aligned = if down > previous { down } else { down + mib };
                if aligned <= size {
                    sizes.push(aligned);
                }
            } else if midpoint < 2 * mib - mib / 20 {
                // A value just below 2 MiB would print as the fixed 2.0 MiB point.
                sizes.push(midpoint);
            }
            previous = size;
        }
    }
    let region_for = |bytes| {
        cache.cache_region(bytes).or_else(||
            (cache.llc_bytes.is_some() && bytes >= target).then_some(MemoryRegion::Dram)
        )
    };
    let mut work: Vec<_> = sizes.into_iter().filter_map(|bytes| {
        let bytes = bytes / 64 * 64;
        if !(MIN_WORKING_SET as u64..=largest).contains(&bytes) {
            return None;
        }
        let region = region_for(bytes);
        let bytes = if let Some(align) = alignment.filter(|&align| bytes >= align) {
            // Prefer rounding down to preserve the budget, and round up only inside this tier.
            [Some(bytes / align * align), bytes.checked_next_multiple_of(align)]
                .into_iter().flatten().find(|&candidate| candidate <= largest && region_for(candidate) == region)?
        } else {
            bytes
        };
        Some((bytes as usize, region))
    }).collect();
    work.sort_unstable_by_key(|&(bytes, _)| bytes);
    work.dedup_by_key(|point| point.0);
    work
}

// Four alternating Feistel rounds on the smallest power-of-two domain.
// Unequal halves allow odd bit widths (2 GiB has 2^25 cache lines).
struct RingPermutation {
    count: u32,
    low_bits: u32,
    low_mask: u32,
    high_mask: u32,
    keys: [u32; 4],
}

impl RingPermutation {
    fn new(count: u32, seed: u64, stream_id: u64) -> Self {
        let bits = u32::BITS - (count - 1).leading_zeros();
        let low_bits = bits.div_ceil(2);
        let mut rng = ChaCha8Rng::new(seed, stream_id);
        Self {
            count,
            low_bits,
            low_mask: (1 << low_bits) - 1,
            high_mask: (1 << (bits - low_bits)) - 1,
            keys: std::array::from_fn(|_| rng.next_u64() as u32),
        }
    }

    #[inline]
    fn round(value: u32, key: u32) -> u32 {
        let x = (value ^ key).wrapping_mul(0x7feb_352d);
        (x ^ (x >> 15)).wrapping_mul(0x846c_a68b) >> 16
    }

    #[inline]
    fn permute<const INVERSE: bool>(&self, mut index: u32) -> u32 {
        // Each XOR updates one half using only the other, so undo the
        // rounds in reverse order. Cycle-walk both ways to restrict to N.
        loop {
            let mut hi = index >> self.low_bits;
            let mut lo = index & self.low_mask;
            let [a, b, c, d] = self.keys;
            if INVERSE {
                lo ^= Self::round(hi, d) & self.low_mask;
                hi ^= Self::round(lo, c) & self.high_mask;
                lo ^= Self::round(hi, b) & self.low_mask;
                hi ^= Self::round(lo, a) & self.high_mask;
            } else {
                hi ^= Self::round(lo, a) & self.high_mask;
                lo ^= Self::round(hi, b) & self.low_mask;
                hi ^= Self::round(lo, c) & self.high_mask;
                lo ^= Self::round(hi, d) & self.low_mask;
            }
            index = (hi << self.low_bits) | lo;
            if index < self.count {
                return index;
            }
        }
    }

    #[inline]
    fn successor(&self, index: u32) -> u32 {
        // Relabel the single cycle 0 -> 1 -> ... -> N-1 -> 0 by perm.
        let next = self.permute::<true>(index) + 1;
        self.permute::<false>(if next == self.count { 0 } else { next })
    }
}

fn saturate_ring(nodes: &mut [CacheLineNode], seed: u64, stream_id: u64, end: Instant) -> bool {
    if nodes.is_empty() {
        return false;
    }
    let ring = RingPermutation::new(nodes.len() as u32, seed, stream_id);
    for (i, node) in nodes.iter_mut().enumerate() {
        if i % HOP_BATCH == 0 && (is_aborted() || Instant::now() >= end) {
            return false;
        }
        node.next = u64::from(ring.successor(i as u32)) * size_of::<CacheLineNode>() as u64;
    }
    true
}

fn ring_nodes(mapping: &mut [u8], bytes: usize) -> Option<&mut [CacheLineNode]> {
    let mapping = mapping.get_mut(..bytes)?;
    // SAFETY: every bit pattern is valid for a node and its layout has no
    // implicit padding. align_to_mut finds any unaligned prefix and suffix.
    let (prefix, nodes, suffix) = unsafe { mapping.align_to_mut::<CacheLineNode>() };
    (prefix.is_empty() && suffix.is_empty()).then_some(nodes)
}

fn sample_latency_points(
    mut plan: Vec<(usize, Option<MemoryRegion>)>,
    mut measure: impl FnMut(usize, Option<MemoryRegion>) -> Option<MemoryLatencySample>,
) -> Vec<MemoryLatencySample> {
    // Give a feasible DRAM ring first use of the chase budget, then take
    // the smallest cache anchors before any redundant intermediate points.
    // Keep the original ascending sweep for budget-limited and unknown caches.
    if matches!(plan.last(), Some((_, Some(MemoryRegion::Dram)))) {
        let first_llc = plan.iter().find(|p| p.1 == Some(MemoryRegion::Llc)).copied();
        let first = plan[0];
        plan.sort_by_key(|&point| match point {
            (_, Some(MemoryRegion::Dram)) => 0,
            _ if point == first => 1,
            _ if Some(point) == first_llc => 2,
            (bytes, _) if bytes == 128 * 1024 => 3, // latency_region reference
            _ => 4,
        });
    }
    let mut samples: Vec<_> = plan
        .into_iter()
        .filter_map(|(bytes, region)| measure(bytes, region))
        .collect();
    // Transitions and tier summaries consume adjacent points in size order.
    samples.sort_unstable_by_key(|sample| sample.working_set_bytes);
    samples
}

fn minimum_window_hops(nodes: usize) -> usize {
    // Bound the mandatory work to one 64 MiB cycle across all seven windows.
    // Larger rings stay fully shuffled. Following one continuous chain samples
    // distinct lines across the whole mapping until the cycle wraps.
    let max_cycle = 64 * MIB / size_of::<CacheLineNode>();
    nodes.min(max_cycle).div_ceil(WINDOWS).max(MIN_WINDOW_HOPS)
}

#[cfg(any(target_os = "linux", test))]
fn prefault_deadline(start: Instant, deadline: Instant, bytes: usize) -> Instant {
    // Leave at least two thirds of the remaining time for building and
    // traversing the ring, even if reclaim blocks without using CPU.
    let limit = Duration::from_millis(800.max(2 * bytes.div_ceil(MIB) as u64));
    start + limit.min(deadline.saturating_duration_since(start) / 3)
}

#[cfg(any(target_os = "linux", test))]
fn pmd_fault_stalled(
    mapping: &mut [u8],
    pmd: usize,
    deadline: Instant,
    mut now: impl FnMut() -> (Instant, Option<Duration>),
) -> bool {
    // Per-page wall time includes vCPU preemption. Only thread CPU time
    // counts toward compaction. If unavailable, keep the wall guard alone.
    let scale = pmd.div_ceil(2 * MIB) as u32;
    let mut slow_faults = 0;
    for offset in (0..mapping.len()).step_by(pmd) {
        let (start, cpu_start) = now();
        if is_aborted() {
            return false;
        }
        if start >= deadline {
            return offset != 0;
        }
        *black_box(&mut mapping[offset]) = 1;
        let (end, cpu_end) = now();
        let elapsed = cpu_start.zip(cpu_end)
            .and_then(|(before, after)| after.checked_sub(before))
            .unwrap_or_default();
        if elapsed > Duration::from_millis(5) * scale {
            slow_faults += 1;
        } else {
            slow_faults = 0;
        }
        if end >= deadline || elapsed > Duration::from_millis(20) * scale || slow_faults == 3 {
            return offset + pmd < mapping.len();
        }
    }
    false
}

#[cfg(target_os = "linux")]
fn prefault_dram(
    storage: &mut pages::AnonymousPages,
    pmd: usize,
    deadline: Instant,
    now: impl FnMut() -> (Instant, Option<Duration>),
) {
    let mapping = storage.as_mut_bytes();
    if pmd_fault_stalled(mapping, pmd, deadline, now) {
        // SAFETY: the entire page-aligned mapping is exclusively owned.
        let rc = unsafe {
            libc::madvise(mapping.as_mut_ptr().cast(), mapping.len(), libc::MADV_NOHUGEPAGE)
        };
        if rc == 0 {
            storage.advice = yabs_core::metric::Metric::Unavailable(
                yabs_core::metric::UnavailReason::BudgetExceeded,
            );
        }
    }
}

fn measure_latency(
    bytes: usize,
    region: Option<MemoryRegion>,
    seed: u64,
    pmd_size: Option<usize>,
    deadline: Instant,
) -> Option<MemoryLatencySample> {
    if Instant::now() >= deadline || is_aborted() {
        return None;
    }
    let mut storage = pages::AnonymousPages::allocate(bytes, pmd_size).ok()?;
    #[cfg(target_os = "linux")]
    if let (Some(MemoryRegion::Dram), Some(true), Some(pmd)) = (region, storage.advice.value(), pmd_size) {
        let limit = prefault_deadline(Instant::now(), deadline, bytes);
        prefault_dram(&mut storage, pmd, limit, || {
            let cpu = yabs_pal::affinity::thread_cputime_ns().value().map(Duration::from_nanos);
            (Instant::now(), cpu)
        });
    }
    if !saturate_ring(
        ring_nodes(storage.as_mut_bytes(), bytes)?,
        seed,
        0x4D45_0000 ^ bytes as u64,
        deadline,
    ) {
        return None;
    }
    let mut offset = 0;
    let nodes = ring_nodes(storage.as_mut_bytes(), bytes)?;
    for hop in 0..nodes.len().min(MIN_WINDOW_HOPS) {
        if hop % HOP_BATCH == 0 && (is_aborted() || Instant::now() >= deadline) {
            return None;
        }
        offset = nodes[offset / size_of::<CacheLineNode>()].next as usize;
    }
    let thp_pmd_bytes_before = storage.pmd_bytes();
    let nodes = ring_nodes(storage.as_mut_bytes(), bytes)?;
    let min_hops = minimum_window_hops(nodes.len());
    let duration = Duration::from_millis(if bytes >= 64 * MIB { 25 } else { 16 });
    // A slow DRAM probe can leave less than 7 x 16 ms for the cache
    // anchors. Shorten the time floor, keeping all seven hop minima.
    let remaining = deadline.saturating_duration_since(Instant::now());
    let duration = duration.min(remaining / (2 * WINDOWS as u32));
    let mut latencies = [0.0; WINDOWS];
    for window in &mut latencies {
        let start = Instant::now();
        let mut hops = 0;
        while start.elapsed() < duration || hops < min_hops {
            if is_aborted() || Instant::now() >= deadline {
                return None;
            }
            for _ in 0..HOP_BATCH / 8 {
                for _ in 0..8 {
                    // SAFETY: saturate_ring permutes only in-bounds, aligned
                    // byte offsets. Warmup and every load preserve that invariant.
                    offset = unsafe { (*nodes.as_ptr().byte_add(offset)).next as usize };
                }
            }
            hops += HOP_BATCH;
        }
        black_box(offset);
        *window = start.elapsed().as_nanos() as f64 / hops as f64;
    }
    let [min, median, max] = latency_stats(latencies);
    Some(MemoryLatencySample {
        working_set_bytes: bytes as u64,
        region,
        latency_ns: median,
        min_latency_ns: min,
        max_latency_ns: max,
        transition_ratio: None,
        thp_advice: if pmd_size.is_none() && pages::pmd_page_size().is_some() {
            yabs_core::metric::Metric::Unavailable(yabs_core::metric::UnavailReason::NotApplicable)
        } else {
            storage.advice
        },
        thp_pmd_bytes_before,
        thp_pmd_bytes: storage.pmd_bytes(),
    })
}

fn latency_stats(mut values: [f64; WINDOWS]) -> [f64; 3] {
    values.sort_by(f64::total_cmp);
    [values[0], values[WINDOWS / 2], values[WINDOWS - 1]].map(round2)
}

fn mark_latency_transitions(points: &mut [MemoryLatencySample]) {
    let backing = |point: &MemoryLatencySample| match point.stable_pmd_bytes()? {
        0 => Some(false),
        bytes if bytes >= point.working_set_bytes => Some(true),
        _ => None,
    };
    for i in 1..points.len() {
        let previous = &points[i - 1];
        let current = &points[i];
        let from = backing(previous);
        if from.is_some()
            && from == backing(current)
            && previous.latency_ns > 0.0
            && current.min_latency_ns >= previous.max_latency_ns * 1.25
        {
            points[i].transition_ratio = Some(round2(current.latency_ns / previous.latency_ns));
        }
    }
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
    let (chunks, tail) = slice.as_chunks::<8>();
    for &[d0, d1, d2, d3, d4, d5, d6, d7] in chunks {
        a0 = a0.wrapping_add(d0);
        a1 = a1.wrapping_add(d1);
        a2 = a2.wrapping_add(d2);
        a3 = a3.wrapping_add(d3);
        a4 = a4.wrapping_add(d4);
        a5 = a5.wrapping_add(d5);
        a6 = a6.wrapping_add(d6);
        a7 = a7.wrapping_add(d7);
    }
    tail.iter()
        .fold(a0 ^ a1 ^ a2 ^ a3 ^ a4 ^ a5 ^ a6 ^ a7, |checksum, &word| {
            checksum ^ word
        })
}

#[inline(never)]
fn write_pass_u64(dst: &mut [u64], value: u64) {
    for word in dst {
        *word = value;
    }
}

#[inline(never)]
fn copy_pass_u64(src: &[u64], dst: &mut [u64]) {
    debug_assert_eq!(src.len(), dst.len());
    for (output, input) in dst.iter_mut().zip(src) {
        *output = *input;
    }
}

struct BandwidthSample {
    start: Instant,
    end: Instant,
    passes: u64,
}

fn bandwidth_phase(barrier: &Barrier, deadline: Instant, mut pass: impl FnMut()) -> BandwidthSample {
    barrier.wait();
    let start = Instant::now();
    let cutoff = (start + BANDWIDTH_WINDOW).min(deadline);
    let mut passes = 0;
    while Instant::now() < cutoff && !is_aborted() {
        pass();
        passes += 1;
    }
    BandwidthSample {
        start,
        end: Instant::now(),
        passes,
    }
}

struct Bandwidth {
    gbps: [f64; 3],
    cv_pct: [f64; 3],
    affinity_applied: bool,
}

fn bandwidth_stats(samples: &mut [f64]) -> (f64, f64) {
    let avg = samples.iter().sum::<f64>() / samples.len() as f64;
    let variance = samples.iter().map(|x| (x - avg).powi(2)).sum::<f64>() / samples.len() as f64;
    samples.sort_by(f64::total_cmp);
    let median = yabs_telemetry::stats::interpolated_quantile(samples, 0.5);
    (round2(median), round2(100.0 * variance.sqrt() / avg))
}

fn measure_bandwidth(
    threads: usize,
    workload_cpus: &[usize],
    bytes_per_array: usize,
    seed: u64,
    deadline: Instant,
) -> std::io::Result<Bandwidth> {
    let words = bytes_per_array / threads / std::mem::size_of::<u64>();
    let per_thread_bytes = words * std::mem::size_of::<u64>();
    let barrier = Barrier::new(threads);
    let startup = (Mutex::new(None::<bool>), Condvar::new());

    let mut buffers = Vec::with_capacity(threads);
    for _ in 0..threads {
        let mut src = Vec::new();
        let mut dst = Vec::new();
        src.try_reserve_exact(words)
            .map_err(std::io::Error::other)?;
        dst.try_reserve_exact(words)
            .map_err(std::io::Error::other)?;
        buffers.push((src, dst));
    }

    let results = thread::scope(|scope| {
        let mut handles = Vec::with_capacity(threads);
        for (tid, (mut src, mut dst)) in buffers.into_iter().enumerate() {
            let barrier = &barrier;
            let (ready, notify) = &startup;
            let cpu = workload_cpus.get(tid).copied();
            let worker = thread::Builder::new().spawn_scoped(scope, move || {
                let start = notify
                    .wait_while(ready.lock().unwrap(), |state| state.is_none())
                    .unwrap();
                if *start != Some(true) {
                    return None;
                }
                drop(start);
                let affinity_applied = cpu.is_none_or(|cpu| {
                    yabs_pal::affinity::pin_current_thread_to_cpu(cpu).unwrap_or(false)
                });
                let init = seed.wrapping_add(tid as u64);
                src.resize(words, init);
                dst.resize(words, !init);
                // Warm all three paths once. Every worker crosses the same
                // barriers even if the deadline expires mid-round.
                let mut pattern = init;
                if !is_aborted() && Instant::now() < deadline {
                    black_box(read_pass_u64(black_box(&src)));
                    write_pass_u64(&mut dst, pattern);
                    black_box(&mut dst);
                    copy_pass_u64(black_box(&src), &mut dst);
                    black_box(&mut dst);
                }
                let rounds = std::array::from_fn::<_, WINDOWS, _>(|_| {
                    let read = bandwidth_phase(barrier, deadline, || {
                        black_box(read_pass_u64(black_box(&src)));
                    });
                    let write = bandwidth_phase(barrier, deadline, || {
                        write_pass_u64(&mut dst, pattern);
                        black_box(&mut dst);
                        pattern = pattern.wrapping_add(1);
                    });
                    let copy = bandwidth_phase(barrier, deadline, || {
                        copy_pass_u64(black_box(&src), &mut dst);
                        black_box(&mut dst);
                    });
                    [read, write, copy]
                });
                Some((rounds, affinity_applied))
            });
            match worker {
                Ok(handle) => handles.push(handle),
                Err(err) => {
                    *startup.0.lock().unwrap() = Some(false);
                    startup.1.notify_all();
                    return Err(err);
                }
            }
        }
        *startup.0.lock().unwrap() = Some(true);
        startup.1.notify_all();
        handles
            .into_iter()
            .map(|worker| {
                worker
                    .join()
                    .ok()
                    .flatten()
                    .ok_or_else(|| std::io::Error::other("memory worker stopped"))
            })
            .collect::<std::io::Result<Vec<_>>>()
    })?;

    // A round counts only when all workers finished a full pass of each
    // workload. Never report a small prefix of a large buffer as its speed.
    let completed = (0..WINDOWS)
        .take_while(|&i| {
            results.iter().all(|(rounds, _)| {
                rounds[i].iter().all(|sample| sample.passes > 0 && sample.end <= deadline)
            })
        })
        .count();
    if completed < 3 {
        return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "too few complete bandwidth rounds"));
    }
    let stats: [_; 3] = std::array::from_fn(|phase| {
        let mut samples = [0.0; WINDOWS];
        for (i, sample) in samples[..completed].iter_mut().enumerate() {
            let workers = results.iter().map(|(r, _)| &r[i][phase]);
            let start = workers.clone().map(|r| r.start).min().unwrap();
            let end = workers.clone().map(|r| r.end).max().unwrap();
            let passes: u64 = workers.map(|r| r.passes).sum();
            let bytes = passes as f64 * per_thread_bytes as f64 * if phase == 2 { 2.0 } else { 1.0 };
            *sample = bytes / end.duration_since(start).as_secs_f64().max(1e-6) / 1e9;
        }
        bandwidth_stats(&mut samples[..completed])
    });
    Ok(Bandwidth {
        gbps: stats.map(|s| s.0),
        cv_pct: stats.map(|s| s.1),
        affinity_applied: results.iter().all(|(_, applied)| *applied),
    })
}

fn large_dram_allowance(
    plan: &[(usize, Option<MemoryRegion>)],
    worker_left: Option<Duration>,
) -> Duration {
    // Allow 4 ms/MiB for first touch and streaming initialization only when
    // the planned endpoint is real DRAM. Keep the original bandwidth reserve.
    match plan.last() {
        Some(&(bytes, Some(MemoryRegion::Dram))) if bytes >= 512 * MIB => {
            let extra = Duration::from_millis(4 * (bytes / MIB) as u64);
            worker_left.map_or(extra, |left| extra.min(left.saturating_sub(MEMORY_LIMIT)))
        }
        _ => Duration::ZERO,
    }
}

pub fn run_memory_benchmark(cfg: &MemBenchConfig<'_>) -> MemoryBenchResult {
    run_memory_with_updates(cfg, |_| {})
}

pub fn run_memory_with_updates(
    cfg: &MemBenchConfig<'_>, mut update: impl FnMut(MemoryBenchResult),
) -> MemoryBenchResult {
    if cfg.avail_mem_bytes.is_some_and(|available| available < 128 * MIB as u64) {
        return MemoryBenchResult {
            unavailable_reason: Some(yabs_core::metric::UnavailReason::InsufficientMemory),
            skipped_reason: Some("Available memory is below 128 MiB".into()),
            ..Default::default()
        };
    }
    let page = pages::page_size();
    let (budget, pmd_size) = working_set_plan(cfg.avail_mem_bytes, page, pages::pmd_page_size());
    let threads = cfg.threads.max(1);
    let bandwidth_cpus = if cfg.workload_cpus.is_empty() {
        cfg.available_cpus
    } else {
        &cfg.workload_cpus[..threads.min(cfg.workload_cpus.len())]
    };
    let bandwidth_cache =
        cache::bandwidth_cache_plan(bandwidth_cpus, threads, cfg.workload_cpus.len() >= threads);
    let bandwidth_target = bandwidth_cache.as_ref().map(|plan| plan.target_array_bytes);
    let array_bytes = bandwidth_array_bytes(budget, threads, page, bandwidth_target);
    let mut result = MemoryBenchResult {
        engine: "native-stream-chase (64B Feistel)".into(),
        ..Default::default()
    };
    if array_bytes / threads < MIN_WORKING_SET {
        result.skipped_reason = Some(format!(
            "Memory budget cannot fit two buffers for each of {threads} workers"
        ));
        return result;
    }

    let started = Instant::now();
    let worker_left = crate::cmd::worker_time_remaining();
    let budget_left = worker_left.unwrap_or(MEMORY_LIMIT).min(MEMORY_LIMIT);
    // Pin only the scoped chase thread. Joining it leaves caller affinity intact.
    let requested_cpu = bandwidth_cpus.first().copied();
    let latency = thread::scope(|scope| {
        let worker = thread::Builder::new().spawn_scoped(scope, || {
            let cpu = requested_cpu
                .filter(|&cpu| yabs_pal::affinity::pin_current_thread_to_cpu(cpu).unwrap_or(false));
            let cache_cpu = cpu.or(match cfg.available_cpus {
                [only] => Some(*only),
                _ => None,
            });
            let geometry = cache::latency_cache_geometry(cache_cpu);
            let plan = latency_working_sets(&geometry, budget, pmd_size);
            let extra = large_dram_allowance(&plan, worker_left);
            let latency_deadline = started + LATENCY_LIMIT.min(budget_left / 2) + extra;
            let measurements = sample_latency_points(plan, |bytes, region| {
                measure_latency(bytes, region, cfg.seed, pmd_size, latency_deadline)
            });
            (cpu, geometry, measurements, extra)
        })?;
        worker
            .join()
            .map_err(|_| std::io::Error::other("memory latency worker stopped"))
    });

    let (latency_cpu, cache, mut latency, extra) = latency.unwrap_or_default();
    let deadline = started + budget_left + extra;
    mark_latency_transitions(&mut latency);
    let mut method = MemoryMethod {
        available_memory_bytes: cfg.avail_mem_bytes,
        allocation_budget_bytes: budget as u64,
        dram_target_bytes: dram_target(&cache),
        pmd_alignment_bytes: pmd_size.map(|size| size as u64),
        bytes_per_bandwidth_array: array_bytes as u64,
        bandwidth_cv_pct: None,
        bandwidth_llc_bytes: bandwidth_cache.map(|plan| plan.llc_bytes),
        bandwidth_target_array_bytes: bandwidth_target,
        latency_cpu,
        cache,
        latency,
    };
    for index in 0..method.latency.len() {
        method.latency[index].region = method.latency_region(&method.latency[index]);
    }
    let latency_at = |region| {
        method.latency
            .iter()
            .rev()
            .find(|p: &&MemoryLatencySample| p.region == Some(region))
            .map(|p| p.latency_ns)
    };
    result.l1_lat_ns = latency_at(MemoryRegion::L1);
    result.l2_lat_ns = latency_at(MemoryRegion::L2);
    if method.cache.llc_level == Some(3) {
        result.l3_lat_ns = latency_at(MemoryRegion::Llc);
    }
    result.dram_lat_ns = latency_at(MemoryRegion::Dram);
    result.method = Some(method);
    let mut partial = result.clone();
    partial.skipped_reason = Some(if partial.has_latency_samples() {
        "Memory bandwidth did not complete; latency samples retained"
    } else {
        "Memory bandwidth did not complete"
    }.into());
    update(partial);
    if !is_aborted() {
        match measure_bandwidth(threads, cfg.workload_cpus, array_bytes, cfg.seed, deadline) {
            Ok(Bandwidth { gbps: [read, write, copy], cv_pct, affinity_applied }) => {
                if let Some(method) = &mut result.method {
                    method.bandwidth_cv_pct = Some(cv_pct);
                }
                result.threads_used = threads;
                result.buffer_mb = (array_bytes / MIB) as u64;
                result.seq_read_gbps = read;
                result.seq_write_gbps = write;
                result.seq_copy_gbps = copy;
                if affinity_applied {
                    result.l3_bypassed = result.method.as_ref().and_then(MemoryMethod::bandwidth_cache_bypassed);
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::TimedOut => {
                result.unavailable_reason = Some(yabs_core::metric::UnavailReason::BudgetExceeded);
                result.skipped_reason = Some(result.budget_cap_reason().into());
            }
            Err(err) => {
                result.skipped_reason = Some(format!("Memory bandwidth unavailable: {err}"))
            }
        }
    } else {
        result.skipped_reason = Some(result.budget_cap_reason().into());
        result.unavailable_reason = Some(yabs_core::metric::UnavailReason::BudgetExceeded);
    }
    result
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bandwidth_uses_the_middle_round_and_retains_full_dispersion() {
        for mut rates in [[10., 5., 10., 10., 10., 4., 10.], [10., 10., 5., 10., 10., 10., 21.]] {
            let (median, cv) = bandwidth_stats(&mut rates);
            assert_eq!(median, 10.0);
            assert!(cv > 20.0);
        }
        assert_eq!(bandwidth_stats(&mut [10., 11., 12., 13.]).0, 11.5);
    }

    #[test]
    fn chase_keeps_preemption_in_range_without_forcing_tiers_into_order() {
        let small = latency_stats([121., 119., 450., 120., 118., 120., 122.]);
        let large = latency_stats([134., 136., 140., 134., 136., 139., 137.]);
        assert_eq!(small, [118., 120., 450.]);
        assert!(small[1] < large[1]);
        assert!(latency_stats([170.; WINDOWS])[1] > large[1]);
    }

    #[test]
    fn exhausted_budget_cannot_publish_incomplete_working_sets() {
        let end = Instant::now();
        assert!(measure_latency(16 * MIB, None, 7, None, end).is_none());
        assert!(matches!(measure_bandwidth(2, &[], 8192, 7, end),
            Err(err) if err.kind() == std::io::ErrorKind::TimedOut));
    }

    #[test]
    fn stream_passes_cover_every_word() {
        let input = std::array::from_fn::<u64, 19, _>(|i| (i as u64).pow(3) << 8);
        let mut dst = [0; 19];
        let expected = (0..8)
            .map(|lane| input.iter().skip(lane).step_by(8).take(2).sum::<u64>())
            .chain(input[16..].iter().copied())
            .fold(0, |a, b| a ^ b);
        assert_eq!(read_pass_u64(&input), expected);
        write_pass_u64(&mut dst, 11);
        assert_eq!(dst, [11; 19]);
        copy_pass_u64(&input, &mut dst);
        assert_eq!(dst, input);
    }

    fn geometry() -> CacheGeometry {
        CacheGeometry {
            l1d_bytes: Some(32 * 1024),
            l2_bytes: Some(MIB as u64),
            llc_bytes: Some(96 * MIB as u64),
            llc_level: Some(3),
        }
    }

    #[test]
    fn slow_intermediate_llc_cannot_starve_feasible_dram() {
        let budget = memory_budget(Some(16 * 1024 * MIB as u64), 4096);
        let plan = latency_working_sets(&geometry(), budget, Some(2 * MIB));
        let mut left = LATENCY_LIMIT;
        let mut timed_out = Vec::new();
        let samples = sample_latency_points(plan, |bytes, region| {
            // A complete DRAM probe fits by itself. The two larger LLC
            // probes would exhaust the budget in an ascending sweep.
            let millis = match region {
                Some(MemoryRegion::Dram) => 1_200,
                Some(MemoryRegion::Llc) if bytes > 2 * MIB => 1_100,
                _ => 120,
            };
            let cost = Duration::from_millis(millis);
            if cost > left {
                timed_out.push(bytes);
                left = Duration::ZERO;
                return None;
            }
            left -= cost;
            Some(MemoryLatencySample {
                working_set_bytes: bytes as u64,
                region,
                latency_ns: 100.0,
                min_latency_ns: 90.0,
                max_latency_ns: 110.0,
                transition_ratio: None,
                thp_advice: Default::default(),
                thp_pmd_bytes_before: Default::default(),
                thp_pmd_bytes: Default::default(),
            })
        });
        assert_eq!(timed_out, [16 * MIB, 48 * MIB]);
        assert!(samples.windows(2).all(|p| p[0].working_set_bytes < p[1].working_set_bytes));
        for region in [MemoryRegion::L1, MemoryRegion::L2, MemoryRegion::Llc] {
            assert!(samples.iter().any(|p| p.region == Some(region)));
        }
        let target = samples.last().unwrap();
        assert_eq!(target.region, Some(MemoryRegion::Dram));
        assert_eq!(target.working_set_bytes, dram_target(&geometry()));
    }

    #[test]
    fn large_rings_bound_mandatory_hops_across_seven_windows() {
        let lines = 64 * MIB / size_of::<CacheLineNode>();
        let hops = minimum_window_hops(lines).next_multiple_of(HOP_BATCH) * WINDOWS;
        assert!((lines..lines + WINDOWS * HOP_BATCH).contains(&hops));
        for scale in [2, 4, 8, 32] {
            assert_eq!(minimum_window_hops(scale * lines), minimum_window_hops(lines));
        }
    }

    #[test]
    fn feistel_round_trips_odd_widths_and_cycle_walked_domains() {
        for count in [1, 2, 3, 127, 256, 257, 8192, 8193, 32_749, 32_768] {
            let ring = RingPermutation::new(count, 7, 2);
            for i in 0..count {
                let permuted = ring.permute::<false>(i);
                assert!(permuted < count);
                assert_eq!(ring.permute::<true>(permuted), i);
            }
        }
        let prefix = |seed, stream| {
            let ring = RingPermutation::new(65_537, seed, stream);
            (0..128).map(|i| ring.successor(i)).collect::<Vec<_>>()
        };
        assert_eq!(prefix(7, 2), prefix(7, 2));
        assert_ne!(prefix(7, 2), prefix(8, 2));
        assert_ne!(prefix(7, 2), prefix(7, 3));
    }

    #[test]
    fn feistel_prefix_spans_pages_without_local_strides() {
        for count in [32_768, 32_749, 2016 * 16, 1920 * 16] {
            let ring = RingPermutation::new(count, 0x59414253, 2);
            let mut visits = vec![0; count.div_ceil(64) as usize];
            let mut index = 0;
            let mut local = 0;
            for _ in 0..8192 {
                let next = ring.successor(index);
                visits[(next / 64) as usize] += 1;
                local += usize::from(index / 64 == next / 64);
                index = next;
            }
            // About 16 hits per 4 KiB page. Reject clustering and page-local rings.
            assert!(visits.iter().all(|&hits| (1..=40).contains(&hits)));
            assert!(local < 82);
        }
    }

    #[test]
    fn only_feasible_large_dram_can_use_spare_worker_time() {
        let worker = Some(Duration::from_secs(44));
        for mib in [512, 1024, 1920, 2016, 2048] {
            let cache = CacheGeometry {
                llc_bytes: Some(mib * MIB as u64 / 4),
                ..geometry()
            };
            let plan = latency_working_sets(&cache, MAX_ALLOCATION, Some(2 * MIB));
            let extra = large_dram_allowance(&plan, worker);
            assert_eq!(extra, Duration::from_millis(4 * mib));
            assert_eq!(large_dram_allowance(&plan, Some(MEMORY_LIMIT)), Duration::ZERO);
            let spare = Duration::from_millis(150);
            assert_eq!(large_dram_allowance(&plan, Some(MEMORY_LIMIT + spare)), spare);
            for budget in [32 * MIB, 512 * MIB - 4096] {
                let capped = latency_working_sets(&cache, budget, None);
                assert_eq!(large_dram_allowance(&capped, worker), Duration::ZERO);
            }
        }
        assert_eq!(large_dram_allowance(&[(MAX_ALLOCATION, None)], worker), Duration::ZERO);
        assert_eq!(large_dram_allowance(&[(384 * MIB, Some(MemoryRegion::Dram))], worker), Duration::ZERO);
    }

    #[test]
    fn prefault_budget_scales_with_size_and_reserves_chase_time() {
        let start = Instant::now();
        let budget = |mib, remaining| {
            prefault_deadline(start, start + Duration::from_millis(remaining), mib * MIB) - start
        };
        assert_eq!(budget(64, 2400), Duration::from_millis(800));
        assert_eq!(budget(80, 2400), Duration::from_millis(800));
        assert_eq!(budget(1920, 12000), Duration::from_millis(3840));
        assert_eq!(budget(1920, 10080), Duration::from_millis(3360));
        assert_eq!(budget(80, 150), Duration::from_millis(50));
        assert_eq!(budget(80, 0), Duration::ZERO);
    }

    #[test]
    fn kvm_preemption_is_not_compaction_even_without_a_cpu_clock() {
        let start = Instant::now();
        for (mib, paused_page) in [(80, 3), (64, 26)] {
            let limit = prefault_deadline(start, start + LATENCY_LIMIT, mib * MIB);
            for cpu_available in [true, false] {
                let mut pages = vec![0; mib / 2];
                let mut tick = 0_u64;
                assert!(!pmd_fault_stalled(&mut pages, 1, limit, || {
                    let cpu = Duration::from_micros(tick * 250);
                    let pauses = tick.div_ceil(2).saturating_sub(paused_page).min(3);
                    let wall = start + cpu + Duration::from_millis(30 * pauses);
                    tick += 1;
                    (wall, cpu_available.then_some(cpu))
                }));
                assert!(pages.iter().all(|&byte| byte == 1));
            }
        }
    }

    #[test]
    fn prefault_wall_guard_catches_blocked_reclaim_without_thread_cpu() {
        let start = Instant::now();
        let limit = prefault_deadline(start, start + LATENCY_LIMIT, 80 * MIB);
        for cpu in [Some(Duration::ZERO), None] {
            let mut mapping = [0; 4];
            let mut times = [0, 400, 401, 800].into_iter();
            assert!(pmd_fault_stalled(&mut mapping, 1, limit, || {
                (start + Duration::from_millis(times.next().unwrap()), cpu)
            }));
            assert_eq!(mapping, [1, 1, 0, 0]);
        }
    }

    #[test]
    fn pmd_fault_limit_applies_per_page_and_respects_the_deadline() {
        // Simulate 1024 PMDs without allocating 2 GiB. Each pair of clock
        // reads represents a single fault, including a possible long tail.
        let start = Instant::now();
        let mut mapping = [0; 1024];
        let deadline = start + Duration::from_secs(3);
        let mut tick = 0;
        assert!(!pmd_fault_stalled(&mut mapping, 1, deadline, || {
            tick += 1;
            let elapsed = Duration::from_millis(tick);
            (start + elapsed, Some(elapsed))
        }));
        assert_eq!(mapping, [1; 1024]);
        mapping.fill(0);
        let mut times = [0, 1, 2, 23].into_iter();
        assert!(pmd_fault_stalled(&mut mapping, 1, deadline, || {
            let elapsed = Duration::from_millis(times.next().unwrap());
            (start + elapsed, Some(elapsed))
        }));
        assert_eq!(&mapping[..3], &[1, 1, 0]);
        mapping.fill(0);
        assert!(!pmd_fault_stalled(&mut mapping, 1, deadline, || (deadline, None)));
        assert_eq!(mapping, [0; 1024]);
    }

    #[test]
    fn consecutive_slow_pmd_faults_reset_after_a_fast_page() {
        let start = Instant::now();
        let mut mapping = [0; 8];
        let mut times = [0, 6, 6, 12, 12, 13, 13, 19, 19, 25, 25, 31].into_iter();
        assert!(pmd_fault_stalled(&mut mapping, 1, start + LATENCY_LIMIT, || {
            let elapsed = Duration::from_millis(times.next().unwrap());
            (start + elapsed, Some(elapsed))
        }));
        assert_eq!(mapping, [1, 1, 1, 1, 1, 1, 0, 0]);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_prefault_keeps_thp_on_steal_and_preserves_ring_on_fallback() {
        use yabs_core::metric::{Metric, UnavailReason};

        let pmd = 2 * MIB;
        for (wall_ms, cpu_us, withdraw) in [(30, 250, false), (6, 6000, true), (400, 250, true)] {
            let mut storage = pages::AnonymousPages::allocate(5 * pmd, Some(pmd)).unwrap();
            if storage.advice.value() != Some(true) {
                return; // The kernel did not accept MADV_HUGEPAGE.
            }
            let start = Instant::now();
            let limit = prefault_deadline(start, start + LATENCY_LIMIT, 5 * pmd);
            let mut tick = 0_u64;
            prefault_dram(&mut storage, pmd, limit, || {
                let faults = tick.div_ceil(2);
                tick += 1;
                (start + Duration::from_millis(faults * wall_ms), Some(Duration::from_micros(faults * cpu_us)))
            });
            let expected = if withdraw {
                Metric::Unavailable(UnavailReason::BudgetExceeded)
            } else {
                Metric::Measured(true)
            };
            assert_eq!(storage.advice, expected);
            let nodes = ring_nodes(storage.as_mut_bytes(), 5 * pmd).unwrap();
            assert_eq!(nodes.as_ptr() as usize % pmd, 0);
            assert!(saturate_ring(nodes, 7, 2, Instant::now() + LATENCY_LIMIT));
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn only_a_stalled_fault_with_pages_remaining_withdraws_thp() {
        let pmd = 2 * MIB;
        let mut storage = pages::AnonymousPages::allocate(2 * pmd, Some(pmd)).unwrap();
        if storage.advice.value() != Some(true) {
            return; // No THP support on this kernel.
        }
        let start = Instant::now();
        let deadline = start + LATENCY_LIMIT;
        let mut times = [0, 1, 500, 501].into_iter();
        prefault_dram(&mut storage, pmd, deadline, || {
            let elapsed = Duration::from_millis(times.next().unwrap());
            (start + elapsed, Some(elapsed))
        });
        assert_eq!(storage.advice.value(), Some(true));
        let mut times = [0, 21].into_iter();
        prefault_dram(&mut storage, pmd, deadline, || {
            let elapsed = Duration::from_millis(times.next().unwrap());
            (start + elapsed, Some(elapsed))
        });
        assert_eq!(
            storage.advice,
            yabs_core::metric::Metric::Unavailable(yabs_core::metric::UnavailReason::BudgetExceeded)
        );
        let nodes = ring_nodes(storage.as_mut_bytes(), 2 * pmd).unwrap();
        assert_eq!(nodes.as_ptr() as usize % pmd, 0);
        assert!(saturate_ring(nodes, 7, 2, deadline));
    }

    #[test]
    fn low_memory_chase_aligns_and_deduplicates_llc_points() {
        for l2 in [256 * 1024, 512 * 1024, MIB, 2 * MIB] {
            let cache = CacheGeometry {
                l2_bytes: Some(l2 as u64),
                llc_bytes: Some(16 * MIB as u64),
                ..geometry()
            };
            let points = latency_working_sets(&cache, 32 * MIB, None);
            assert!(points.windows(2).all(|p| p[0].0 < p[1].0));
            assert_eq!(points.last().unwrap().0, 32 * MIB);
            assert_eq!(points.iter().filter(|p| p.0 == 2 * MIB).count(), 1);
            assert!(points.iter().all(|p| p.0 < 2 * MIB || p.0 % MIB == 0));
            assert!(points.contains(&((if l2 == 2 * MIB { 9 } else { 8 }) * MIB, Some(MemoryRegion::Llc))));
        }
        for llc in [3 * MIB, 3 * MIB - 4096] {
            let cache = CacheGeometry { llc_bytes: Some(llc as u64), ..geometry() };
            let points = latency_working_sets(&cache, 32 * MIB, None);
            assert_eq!(points.iter().filter(|p| p.0.abs_diff(2 * MIB) < MIB / 20).count(), 1);
        }
    }

    #[test]
    fn ivy_bridge_pointer_chase_only_labels_measured_l2_capacity() {
        let cache = CacheGeometry {
            l1d_bytes: Some(32 * 1024),
            l2_bytes: Some(256 * 1024),
            llc_bytes: Some(16 * MIB as u64),
            llc_level: Some(3),
        };
        let points = latency_working_sets(&cache, 64 * MIB, None);
        assert!(points.contains(&(128 * 1024, Some(MemoryRegion::L2))));
        assert!(points.contains(&(2 * MIB, Some(MemoryRegion::Llc))));
        assert_eq!(cache.cache_region(10 * MIB as u64), Some(MemoryRegion::Llc));
        let unknown = CacheGeometry { l2_bytes: None, ..cache };
        assert_eq!(unknown.cache_region(2 * MIB as u64), None);
    }

    #[test]
    fn plans_four_times_llc_and_omits_dram_when_budget_cannot_fit_it() {
        let cache = geometry();
        assert_eq!(dram_target(&cache), 384 * MIB as u64);
        let small = latency_working_sets(&cache, memory_budget(Some(512 * MIB as u64), 4096), None);
        assert!(small
            .iter()
            .all(|&(bytes, region)| bytes <= 128 * MIB && region != Some(MemoryRegion::Dram)));
        let large = latency_working_sets(&cache, memory_budget(Some(2 * 1024 * MIB as u64), 4096), None);
        assert_eq!(large.last(), Some(&(384 * MIB, Some(MemoryRegion::Dram))));
        assert!(!latency_working_sets(&CacheGeometry::default(), 128 * MIB, None)
            .iter()
            .any(|&(_, tier)| tier.is_some()));
    }

    #[test]
    fn small_vps_page_rounding_keeps_bandwidth_coverage_with_a_measured_larger_working_set() {
        for (llc_mib, lower_available, upper_available) in [(16, 2557, 2567), (32, 5117, 5127)] {
            let llc = llc_mib * MIB as u64;
            let target = 2 * llc;
            for available_tenths in [lower_available, upper_available] {
                let available = available_tenths * MIB as u64 / 10;
                let budget = memory_budget(Some(available), 4096);
                let array = bandwidth_array_bytes(budget, 1, 4096, Some(target)) as u64;
                let cache = CacheGeometry { llc_bytes: Some(llc), ..geometry() };
                let (largest, region) = *latency_working_sets(&cache, budget, Some(2 * MIB)).last().unwrap();
                let mut method = MemoryMethod {
                    available_memory_bytes: Some(available),
                    allocation_budget_bytes: budget as u64,
                    dram_target_bytes: dram_target(&cache),
                    pmd_alignment_bytes: Some(2 * MIB as u64),
                    bytes_per_bandwidth_array: array,
                    bandwidth_cv_pct: None,
                    bandwidth_llc_bytes: Some(llc),
                    bandwidth_target_array_bytes: Some(target),
                    latency_cpu: Some(0),
                    cache,
                    latency: vec![MemoryLatencySample {
                        working_set_bytes: largest as u64,
                        region,
                        latency_ns: 100.0,
                        min_latency_ns: 99.0,
                        max_latency_ns: 101.0,
                        transition_ratio: None,
                        thp_advice: Default::default(),
                        thp_pmd_bytes_before: Default::default(),
                        thp_pmd_bytes: Default::default(),
                    }],
                };
                assert_eq!(array < target, available_tenths == lower_available);
                assert!(2 * array <= budget as u64);
                assert_eq!(method.bandwidth_cache_bypassed(), Some(true));
                if array < target {
                    method.latency[0].working_set_bytes = 2 * llc - 1;
                    assert_eq!(method.bandwidth_cache_bypassed(), Some(false));
                    method.latency[0].working_set_bytes = largest as u64;
                    method.bytes_per_bandwidth_array = target - target / 20 - 1;
                    assert_eq!(method.bandwidth_cache_bypassed(), Some(false));
                }
            }
        }
    }

    #[test]
    fn totals_stay_within_budget_even_for_many_threads_or_zero_headroom() {
        for page in [4096, 65536] {
            for available in [0u64, MIB as u64, 512 * MIB as u64, u64::MAX] {
                for threads in [1, 4, 128] {
                    let budget = memory_budget(Some(available), page);
                    let array = bandwidth_array_bytes(budget, threads, page, Some(64 * MIB as u64));
                    assert!(budget as u64 <= available / 4);
                    assert!(2 * array <= budget);
                    if array > 0 {
                        assert!(2 * (array + threads * 2 * page) <= budget);
                    }
                }
            }
        }
    }

    #[test]
    fn pmd_alignment_preserves_cache_tiers_and_memory_budget() {
        for pmd in [2 * MIB, 32 * MIB, 512 * MIB] {
            for llc in [8 * MIB, 16 * MIB, 33 * MIB / 2, 32 * MIB, 64 * MIB, 256 * MIB] {
                let cache = CacheGeometry { llc_bytes: Some(llc as u64), ..geometry() };
                for budget in [64 * MIB - 4096, 128 * MIB, MAX_ALLOCATION] {
                    let sets = latency_working_sets(&cache, budget, Some(pmd));
                    assert!(sets.iter().all(|&(bytes, region)| {
                        bytes <= budget && (bytes < pmd || bytes % pmd == 0)
                            && (region != Some(MemoryRegion::Llc) || bytes <= llc)
                    }));
                    let target = dram_target(&cache) as usize;
                    let expected = if target < pmd { target } else { target.next_multiple_of(pmd) };
                    let fits_dram = expected <= budget;
                    assert_eq!(sets.iter().any(|&(_, region)| region == Some(MemoryRegion::Dram)), fits_dram);
                    if fits_dram {
                        assert_eq!(sets.last(), Some(&(expected, Some(MemoryRegion::Dram))));
                    }
                }
            }
        }
    }

    #[test]
    fn feistel_ring_visits_every_node_in_one_cycle() {
        // Scale giant mappings by 1/1024, including CI's 1920 MiB endpoint.
        for count in [1, 2, 3, 512, 8193, 32_749, 32_768, 1920 * 16, 2016 * 16] {
            let mut nodes = vec![CacheLineNode::default(); count];
            assert!(saturate_ring(&mut nodes, 7, 2, Instant::now() + LATENCY_LIMIT));
            let mut visited = vec![false; count];
            let mut index = 0;
            for _ in 0..count {
                assert!(!visited[index]);
                visited[index] = true;
                assert_eq!(nodes[index].next % 64, 0);
                index = nodes[index].next as usize / 64;
            }
            assert_eq!(index, 0);
        }
    }

    #[test]
    fn latency_transition_uses_consistent_windows_and_page_backing() {
        use yabs_core::metric::Metric;
        let sample = |latency_ns, bytes, backing| MemoryLatencySample {
            working_set_bytes: bytes,
            region: None,
            latency_ns,
            min_latency_ns: latency_ns - 1.0,
            max_latency_ns: latency_ns + 1.0,
            transition_ratio: None,
            thp_advice: Metric::Measured(true),
            thp_pmd_bytes_before: backing,
            thp_pmd_bytes: backing,
        };
        let mut points = [
            sample(5.0, 4096, Metric::Measured(0)),
            sample(10.0, 8192, Metric::Measured(0)),
            sample(40.0, 2 << 20, Metric::Measured(2 << 20)),
            sample(100.0, 4 << 20, Metric::default()),
        ];
        mark_latency_transitions(&mut points);
        assert_eq!(points[1].transition_ratio, Some(2.0));
        assert_eq!(points[2].transition_ratio, None);
        assert_eq!(points[3].transition_ratio, None);

        let mut points = [
            sample(10.0, 2 << 20, Metric::Measured(2 << 20)),
            sample(40.0, 4 << 20, Metric::Measured(4 << 20)),
        ];
        points[1].thp_pmd_bytes_before = Metric::Measured(0);
        assert_eq!(points[1].stable_pmd_bytes(), None);
        mark_latency_transitions(&mut points);
        assert_eq!(points[1].transition_ratio, None);
    }

    #[test]
    fn extreme_memory_caps_both_phases_and_disables_hugepage_advice() {
        let limit = 384 * MIB as u64;
        let pmd = Some(2 * MIB);
        for page in [4096, 65536] {
            assert_eq!(working_set_plan(Some(limit), page, pmd), (32 * MIB, None));
            assert_eq!(working_set_plan(Some(limit + 1), page, pmd), (96 * MIB, pmd));
        }
        let result = run_memory_benchmark(&MemBenchConfig {
            seed: 42, threads: 2, workload_cpus: &[], available_cpus: &[],
            avail_mem_bytes: Some(limit),
        });
        let method = result.method.unwrap();
        assert_eq!(method.pmd_alignment_bytes, None);
        assert_eq!(method.allocation_budget_bytes, 32 * MIB as u64);
        assert!(method.bytes_per_bandwidth_array * 2 <= method.allocation_budget_bytes);
        assert!(!method.latency.is_empty());
        assert!(method.latency.iter().all(|s| s.working_set_bytes <= method.allocation_budget_bytes));
        assert!(method.latency.iter().all(|s| s.thp_advice.value() != Some(true)));
    }

    #[test]
    fn smoke_test_respects_worker_count_and_reports_actual_working_sets() {
        let result = run_memory_benchmark(&MemBenchConfig {
            seed: 42,
            threads: 2,
            workload_cpus: &[],
            available_cpus: &[],
            avail_mem_bytes: Some(128 * MIB as u64),
        });
        assert_eq!(result.threads_used, 2);
        assert!(result.seq_copy_gbps > 0.0);
        assert!(result.dram_lat_ns.is_none());
        let method = result.method.unwrap();
        assert!(method.bandwidth_cv_pct.unwrap().iter().all(|cv| cv.is_finite() && *cv >= 0.0));
        assert_eq!(method.allocation_budget_bytes, 32 * MIB as u64);
        assert!(!method.latency.is_empty());
        assert!(method.bytes_per_bandwidth_array * 2 <= method.allocation_budget_bytes);
    }

    #[test]
    fn low_memory_skips_before_allocating_a_working_set() {
        let result = run_memory_benchmark(&MemBenchConfig {
            seed: 1, threads: 1, workload_cpus: &[], available_cpus: &[],
            avail_mem_bytes: Some(96 * MIB as u64),
        });
        assert_eq!(result.unavailable_reason, Some(yabs_core::metric::UnavailReason::InsufficientMemory));
        assert!(result.method.is_none());
        assert_eq!(memory_budget(Some(512 * MIB as u64), 4096), 128 * MIB);
    }
}
