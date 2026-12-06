const SUB_BITS: u32 = 6;
const SUB_BUCKETS: usize = 1 << SUB_BITS; // 64 sub-buckets per power-of-2 octave (~1.5% max error)
const MAX_OCTAVES: usize = 22; // covers up to 2^(6 + 22) us ~= 268 seconds
const NUM_BUCKETS: usize = SUB_BUCKETS + MAX_OCTAVES * SUB_BUCKETS + 1;

/// 固定内存占用的对数线性延迟直方图（~11.8 KiB）：
/// 100% 覆盖高速 NVMe 全程百万级 I/O 尾延迟，零堆扩容抖动且支持多线程 O(1) 合并。
#[derive(Debug, Clone)]
pub struct LatencyHistogram {
    buckets: Vec<u64>,
    total: u64,
}

impl Default for LatencyHistogram {
    fn default() -> Self {
        Self::new()
    }
}

impl LatencyHistogram {
    pub fn new() -> Self {
        Self {
            buckets: vec![0u64; NUM_BUCKETS],
            total: 0,
        }
    }

    #[inline]
    pub fn record(&mut self, value_us: u64) {
        let idx = value_to_bucket(value_us);
        self.buckets[idx] += 1;
        self.total += 1;
    }

    pub fn merge(&mut self, other: &Self) {
        for (dst, &src) in self.buckets.iter_mut().zip(other.buckets.iter()) {
            *dst += src;
        }
        self.total += other.total;
    }

    pub fn count(&self) -> u64 {
        self.total
    }

    pub fn percentile_us(&self, p: f64) -> f64 {
        if self.total == 0 {
            return 0.0;
        }
        let target = ((self.total as f64) * p.clamp(0.0, 1.0)).ceil().max(1.0) as u64;
        let mut acc = 0u64;
        for (idx, &cnt) in self.buckets.iter().enumerate() {
            if cnt == 0 {
                continue;
            }
            acc += cnt;
            if acc >= target {
                return bucket_to_us(idx);
            }
        }
        bucket_to_us(NUM_BUCKETS - 1)
    }

    pub fn percentile_ms(&self, p: f64) -> f64 {
        ((self.percentile_us(p) / 1000.0) * 100.0).round() / 100.0
    }
}

#[inline]
fn value_to_bucket(v: u64) -> usize {
    if v < SUB_BUCKETS as u64 {
        return v as usize;
    }
    let msb = 63 - v.leading_zeros();
    let octave = (msb - SUB_BITS) as usize;
    if octave >= MAX_OCTAVES {
        return NUM_BUCKETS - 1;
    }
    let shift = msb - SUB_BITS;
    let sub = ((v >> shift) & ((SUB_BUCKETS as u64) - 1)) as usize;
    SUB_BUCKETS + octave * SUB_BUCKETS + sub
}

#[inline]
fn bucket_to_us(idx: usize) -> f64 {
    if idx < SUB_BUCKETS {
        return idx as f64;
    }
    if idx >= NUM_BUCKETS - 1 {
        return (1u64 << (SUB_BITS + MAX_OCTAVES as u32)) as f64;
    }
    let rel = idx - SUB_BUCKETS;
    let octave = rel / SUB_BUCKETS;
    let sub = rel % SUB_BUCKETS;
    let base = ((SUB_BUCKETS + sub) as u64) << octave;
    if octave == 0 {
        base as f64
    } else {
        base as f64 + ((1u64 << octave) as f64) * 0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_low_latency_and_bounded_high_latency_error() {
        let mut h = LatencyHistogram::new();
        for v in [10u64, 50, 120, 1_000, 10_000, 500_000] {
            h.record(v);
        }
        assert_eq!(h.count(), 6);
        assert_eq!(h.percentile_us(0.15), 10.0);
        let p99 = h.percentile_us(0.99);
        assert!((p99 - 500_000.0).abs() / 500_000.0 < 0.02, "p99={p99}");
    }

    #[test]
    fn preserves_late_tail_spikes_across_one_million_samples_and_merges() {
        let mut h1 = LatencyHistogram::new();
        let mut h2 = LatencyHistogram::new();
        for _ in 0..500_000 {
            h1.record(100);
        }
        for i in 0..500_000 {
            // Late flush stall in the final 1.5% of samples must never be dropped
            h2.record(if i >= 485_000 { 420_000 } else { 100 });
        }
        h1.merge(&h2);
        assert_eq!(h1.count(), 1_000_000);
        assert!((h1.percentile_ms(0.50) - 0.10).abs() <= 0.02);
        assert!(
            h1.percentile_ms(0.99) >= 410.0,
            "late P99 spike must be preserved: {}",
            h1.percentile_ms(0.99)
        );
    }
}
