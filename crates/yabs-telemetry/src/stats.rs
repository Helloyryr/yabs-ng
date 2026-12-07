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

/// 标准最近秩百分位：高分位（p >= 0.5）向上取整防止小样本尖峰被抹平；低分位向下定位保证 floor <= median
pub fn percentile(values: &[f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    let p_clamped = p.clamp(0.0, 1.0);
    let idx = if p_clamped >= 0.5 {
        ((n as f64 * p_clamped).ceil() as usize)
            .saturating_sub(1)
            .min(n - 1)
    } else {
        ((n.saturating_sub(1)) as f64 * p_clamped).floor() as usize
    };
    sorted[idx]
}

pub fn summarize(
    samples: Vec<TelemetrySample>,
    balloon_or_ksm_detected: bool,
    observer_cpu_overhead_pct: f64,
    psi_avail: (bool, bool, bool),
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
    let max_steal_pct = steals.iter().copied().fold(0.0f64, f64::max);
    let steal_over_5_secs = samples.iter().filter(|s| s.steal_pct > 5.0).count();
    let steal_over_5_time_pct = steal_over_5_secs as f64 / n * 100.0;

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

    let ops: Vec<f64> = samples
        .iter()
        .map(|s| s.ops_delta as f64)
        .filter(|&v| v > 0.0)
        .collect();

    // 仅在长跑稳态窗口（>= 18s，如 --full 30s）计算 Burst -> Sustained 衰减；
    // 短跑（--quick 8s / 10s 探针）仅计算 Sustained P50 / P95-Floor，杜绝短窗口数据倒挂
    let (burst_ops_avg, sustained_ops_p50, sustained_ops_p05, decay_pct, jitter_bad_samples) =
        if ops.len() >= 18 {
            let burst_len = (ops.len() / 5).clamp(4, 6);
            let burst = &ops[..burst_len];
            let sustained = &ops[burst_len..];
            let b_avg = burst.iter().sum::<f64>() / burst.len() as f64;
            let s_p50 = percentile(sustained, 0.50);
            let s_p05 = percentile(sustained, 0.05);
            let decay = if b_avg > 0.0 && s_p50 < b_avg {
                (b_avg - s_p50) / b_avg * 100.0
            } else {
                0.0
            };
            let bad_cnt = sustained
                .iter()
                .filter(|&&v| s_p50 > 0.0 && v < s_p50 * 0.70)
                .count();
            (b_avg, s_p50, s_p05, decay, bad_cnt)
        } else if ops.len() >= 5 {
            let p50 = percentile(&ops, 0.50);
            let p05 = percentile(&ops, 0.05);
            let bad_cnt = ops
                .iter()
                .filter(|&&v| p50 > 0.0 && v < p50 * 0.70)
                .count();
            (0.0, p50, p05, 0.0, bad_cnt)
        } else {
            // 样本数 < 5 时（如 --cpu-secs 2），P95-Floor 在统计上会退化为与 P50 相同，置 0.0 显式标记窗口不足
            let p50 = percentile(&ops, 0.50);
            (0.0, p50, 0.0, 0.0, 0)
        };

    let floor_drop_pct = if sustained_ops_p50 > 0.0
        && sustained_ops_p05 > 0.0
        && sustained_ops_p05 < sustained_ops_p50
    {
        (sustained_ops_p50 - sustained_ops_p05) / sustained_ops_p50 * 100.0
    } else {
        0.0
    };

    TelemetryReport {
        samples,
        summary: StabilityTelemetry {
            avg_steal_pct,
            p95_steal_pct,
            max_steal_pct,
            steal_over_5_time_pct,
            steal_over_5_secs,
            cgroup_throttled_pct: total_thr_us as f64 / wall_us * 100.0,
            psi_cpu_some_pct: psi_avail.0.then(|| total_psi_cpu_us as f64 / wall_us * 100.0),
            psi_mem_some_pct: psi_avail.1.then(|| total_psi_mem_us as f64 / wall_us * 100.0),
            psi_io_some_pct: psi_avail.2.then(|| total_psi_io_us as f64 / wall_us * 100.0),
            freq_drop_pct,
            burst_to_sustained_decay_pct: decay_pct,
            sustained_p95_floor_drop_pct: floor_drop_pct,
            sustained_jitter_bad_samples: jitter_bad_samples,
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
    fn detects_burst_to_sustained_decay_on_long_run() {
        let mut samples = Vec::new();
        for i in 0..20 {
            let ops = if i < 4 {
                1000
            } else if i >= 18 {
                450
            } else {
                700
            };
            samples.push(TelemetrySample {
                elapsed_ms: (i + 1) * 1000,
                steal_pct: if i == 19 { 9.5 } else { 0.2 },
                ops_delta: ops,
                ..Default::default()
            });
        }
        let rep = summarize(samples, false, 0.03, (true, true, true));
        assert!((rep.summary.burst_to_sustained_decay_pct - 30.0).abs() < 0.01);
        assert!(rep.sustained_ops_p05 <= rep.sustained_ops_p50);
        assert_eq!(rep.summary.sustained_jitter_bad_samples, 2);
        assert!((rep.summary.p95_steal_pct - 0.2).abs() < 0.01);
        assert!((rep.summary.max_steal_pct - 9.5).abs() < 0.01);
        assert_eq!(rep.summary.steal_over_5_secs, 1);
        assert!(rep.summary.psi_cpu_some_pct.is_some());
    }

    #[test]
    fn short_run_omits_burst_decay_and_marks_missing_psi_none() {
        let samples: Vec<TelemetrySample> = (0..8)
            .map(|i| TelemetrySample {
                elapsed_ms: (i + 1) * 1000,
                ops_delta: 1000,
                ..Default::default()
            })
            .collect();
        let rep = summarize(samples, false, 0.02, (false, false, false));
        assert_eq!(rep.burst_ops_avg, 0.0);
        assert_eq!(rep.summary.burst_to_sustained_decay_pct, 0.0);
        assert_eq!(rep.sustained_ops_p50, 1000.0);
        assert!(rep.summary.psi_cpu_some_pct.is_none());
        assert!(rep.summary.psi_mem_some_pct.is_none());
        assert!(rep.summary.psi_io_some_pct.is_none());
    }

    #[test]
    fn ultra_short_window_under_5_samples_suppresses_degenerate_p95_floor() {
        let samples: Vec<TelemetrySample> = (0..2)
            .map(|i| TelemetrySample {
                elapsed_ms: (i + 1) * 1000,
                ops_delta: if i == 0 { 1200 } else { 1250 },
                ..Default::default()
            })
            .collect();
        let rep = summarize(samples, false, 0.02, (true, true, true));
        assert!(rep.sustained_ops_p50 > 0.0);
        assert_eq!(rep.sustained_ops_p05, 0.0);
        assert_eq!(rep.summary.sustained_p95_floor_drop_pct, 0.0);
        assert_eq!(rep.summary.sustained_jitter_bad_samples, 0);
    }
}
