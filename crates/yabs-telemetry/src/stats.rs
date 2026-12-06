use serde::{Deserialize, Serialize};
use yabs_core::rating::StabilityTelemetry;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct TelemetrySample {
    pub elapsed_ms: u32,
    pub steal_pct: f32,
    pub cgroup_throttled_us: u64,
    pub psi_cpu_some_us: u64,
    pub psi_mem_some_us: u64,
    pub psi_io_some_us: u64,
    pub avg_freq_mhz: u32,
    pub ops_delta: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryReport {
    pub samples: Vec<TelemetrySample>,
    pub summary: StabilityTelemetry,
    pub burst_ops_avg: f64,
    pub sustained_ops_p50: f64,
    /// 5th percentile of throughput (95% stability floor: 95% of seconds stayed >= this value)
    pub sustained_ops_p05: f64,
    pub observer_cpu_overhead_pct: f64,
}

pub fn percentile(values: &[f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let idx = ((sorted.len() - 1) as f64 * p.clamp(0.0, 1.0)).round() as usize;
    sorted[idx]
}

pub fn summarize(
    samples: Vec<TelemetrySample>,
    balloon_or_ksm_detected: bool,
    observer_cpu_overhead_pct: f64,
) -> TelemetryReport {
    if samples.is_empty() {
        return TelemetryReport {
            samples,
            summary: StabilityTelemetry {
                balloon_or_ksm_detected,
                ..Default::default()
            },
            burst_ops_avg: 0.0,
            sustained_ops_p50: 0.0,
            sustained_ops_p05: 0.0,
            observer_cpu_overhead_pct,
        };
    }

    let n = samples.len() as f64;
    let steals: Vec<f64> = samples.iter().map(|s| s.steal_pct as f64).collect();
    let avg_steal_pct = steals.iter().sum::<f64>() / n;
    let p95_steal_pct = percentile(&steals, 0.95);
    let steal_over_5_time_pct =
        samples.iter().filter(|s| s.steal_pct > 5.0).count() as f64 / n * 100.0;

    let wall_us = n * 1_000_000.0;
    let total_thr_us: u64 = samples.iter().map(|s| s.cgroup_throttled_us).sum();
    let total_psi_cpu_us: u64 = samples.iter().map(|s| s.psi_cpu_some_us).sum();
    let total_psi_mem_us: u64 = samples.iter().map(|s| s.psi_mem_some_us).sum();
    let total_psi_io_us: u64 = samples.iter().map(|s| s.psi_io_some_us).sum();

    let freqs: Vec<u32> = samples
        .iter()
        .map(|s| s.avg_freq_mhz)
        .filter(|&f| f > 0)
        .collect();
    let freq_drop_pct = if freqs.len() >= 2 {
        let max_f = *freqs.iter().max().unwrap() as f64;
        let min_f = *freqs.iter().min().unwrap() as f64;
        if max_f > 0.0 {
            (max_f - min_f) / max_f * 100.0
        } else {
            0.0
        }
    } else {
        0.0
    };

    // Burst (first 5s) vs Sustained (from 6th second onwards):
    // Compute P50 median and P05 (95% stability floor), guaranteeing floor <= median
    let ops: Vec<f64> = samples
        .iter()
        .map(|s| s.ops_delta as f64)
        .filter(|&v| v > 0.0)
        .collect();
    let (burst_ops_avg, sustained_ops_p50, sustained_ops_p05, decay_pct) = if ops.len() >= 8 {
        let burst = &ops[..5];
        let sustained = &ops[5..];
        let b_avg = burst.iter().sum::<f64>() / burst.len() as f64;
        let s_p50 = percentile(sustained, 0.50);
        let s_p05 = percentile(sustained, 0.05);
        let decay = if b_avg > 0.0 && s_p50 < b_avg {
            (b_avg - s_p50) / b_avg * 100.0
        } else {
            0.0
        };
        (b_avg, s_p50, s_p05, decay)
    } else {
        let avg = if ops.is_empty() {
            0.0
        } else {
            ops.iter().sum::<f64>() / ops.len() as f64
        };
        let p50 = percentile(&ops, 0.50);
        let p05 = percentile(&ops, 0.05);
        (avg, p50, p05, 0.0)
    };

    let floor_drop_pct = if sustained_ops_p50 > 0.0 && sustained_ops_p05 < sustained_ops_p50 {
        (sustained_ops_p50 - sustained_ops_p05) / sustained_ops_p50 * 100.0
    } else {
        0.0
    };

    TelemetryReport {
        samples,
        summary: StabilityTelemetry {
            avg_steal_pct,
            p95_steal_pct,
            steal_over_5_time_pct,
            cgroup_throttled_pct: total_thr_us as f64 / wall_us * 100.0,
            psi_cpu_some_pct: total_psi_cpu_us as f64 / wall_us * 100.0,
            psi_mem_some_pct: total_psi_mem_us as f64 / wall_us * 100.0,
            psi_io_some_pct: total_psi_io_us as f64 / wall_us * 100.0,
            freq_drop_pct,
            burst_to_sustained_decay_pct: decay_pct,
            sustained_p95_floor_drop_pct: floor_drop_pct,
            balloon_or_ksm_detected,
        },
        burst_ops_avg,
        sustained_ops_p50,
        sustained_ops_p05,
        observer_cpu_overhead_pct,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_burst_to_sustained_decay_and_floor_never_exceeds_median() {
        let mut samples = Vec::new();
        for i in 0..10 {
            let ops = if i < 5 {
                1000
            } else if i == 9 {
                600
            } else {
                700
            };
            samples.push(TelemetrySample {
                elapsed_ms: (i + 1) * 1000,
                steal_pct: if i >= 5 { 8.0 } else { 1.0 },
                ops_delta: ops,
                ..Default::default()
            });
        }
        let rep = summarize(samples, false, 0.03);
        assert!((rep.summary.burst_to_sustained_decay_pct - 30.0).abs() < 0.01);
        assert!(rep.sustained_ops_p05 <= rep.sustained_ops_p50);
        assert!((rep.sustained_ops_p05 - 600.0).abs() < 0.01);
    }
}
