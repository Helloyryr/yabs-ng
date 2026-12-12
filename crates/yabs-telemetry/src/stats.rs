use crate::sampler::SAMPLE_INTERVAL;
use serde::{Deserialize, Serialize};
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::rating::StabilityTelemetry;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct TelemetrySample {
    pub elapsed_ms: u64,
    pub interval_us: u64,
    pub steal_pct: Metric<f64>,
    pub cgroup_throttled_us: Metric<u64>,
    pub psi_cpu_some_us: Metric<u64>,
    pub psi_mem_some_us: Metric<u64>,
    pub psi_io_some_us: Metric<u64>,
    pub avg_freq_mhz: Metric<u32>,
    pub ops_delta: Metric<u64>,
}

impl TelemetrySample {
    pub fn ops_per_sec(&self) -> Metric<f64> {
        self.ops_delta.and_then(|ops| {
            if self.interval_us == 0 {
                return Metric::Unavailable(UnavailReason::InvalidData);
            }
            Metric::Measured(ops as f64 * 1_000_000.0 / self.interval_us as f64)
        })
    }

    /// Throughput eligible for multicore scoring and sustained statistics.
    pub fn scored_ops_per_sec(&self) -> Metric<f64> {
        let min_interval_us = SAMPLE_INTERVAL.as_micros() as u64 * 9 / 10;
        self.ops_per_sec().and_then(|rate| {
            if self.interval_us < min_interval_us {
                Metric::Unavailable(UnavailReason::InsufficientSamples)
            } else {
                Metric::Measured(rate)
            }
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuScoreSample {
    pub elapsed_ms: u64,
    pub interval_us: u64,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryReport {
    pub samples: Vec<TelemetrySample>,
    pub summary: StabilityTelemetry,
    pub burst_ops_avg: Metric<f64>,
    pub sustained_ops_p50: Metric<f64>,
    pub sustained_ops_p05: Metric<f64>,
    pub observer_cpu_overhead_pct: Metric<f64>,
    pub affinity_applied: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cpu_score_samples: Vec<CpuScoreSample>,
}

fn percentile(values: &[f64], p: f64) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    nearest_rank(&sorted, p)
}

fn nearest_rank(sorted: &[f64], p: f64) -> f64 {
    let index = ((sorted.len() as f64 * p).ceil() as usize).saturating_sub(1);
    sorted[index]
}

/// Linearly interpolate a quantile of a nonempty ascending sample with `p` in [0, 1].
pub fn interpolated_quantile(sorted: &[f64], p: f64) -> f64 {
    let index = p * (sorted.len() - 1) as f64;
    let lower = sorted[index.floor() as usize];
    lower + (sorted[index.ceil() as usize] - lower) * index.fract()
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

fn observations<T, R>(
    samples: &[TelemetrySample],
    mut select: impl FnMut(&TelemetrySample) -> Metric<T>,
    summarize: impl FnOnce(&[(T, u64)]) -> Metric<R>,
) -> Metric<R> {
    let mut measured = Vec::new();
    let mut missing = Metric::default();
    for sample in samples.iter().filter(|s| s.interval_us > 0) {
        match select(sample) {
            Metric::Measured(value) => measured.push((value, sample.interval_us)),
            Metric::PermissionDenied => missing = Metric::PermissionDenied,
            Metric::Unavailable(reason) if !matches!(missing, Metric::PermissionDenied) => {
                missing = Metric::Unavailable(reason);
            }
            _ => {}
        }
    }
    if measured.is_empty() {
        missing
    } else {
        summarize(&measured)
    }
}

fn time_pct(
    samples: &[TelemetrySample],
    counter: impl Fn(&TelemetrySample) -> Metric<u64>,
) -> Metric<f64> {
    observations(samples, counter, |values| {
        let delta_us: f64 = values.iter().map(|&(v, _)| v as f64).sum();
        let wall_us: f64 = values.iter().map(|&(_, us)| us as f64).sum();
        Metric::Measured(delta_us / wall_us * 100.0)
    })
}

#[derive(Clone, Copy)]
struct StealStats {
    avg: f64,
    p95: f64,
    peak: f64,
    over_5_pct: f64,
    over_5_secs: usize,
}

pub fn summarize(
    samples: Vec<TelemetrySample>,
    balloon_or_ksm_detected: bool,
    observer_cpu_overhead_pct: Metric<f64>,
    affinity_applied: bool,
) -> TelemetryReport {
    let steals = observations(
        &samples,
        |s| s.steal_pct,
        |values| {
            let elapsed_us: u64 = values.iter().map(|&(_, us)| us).sum();
            let over_5_us: u64 = values
                .iter()
                .filter(|&&(v, _)| v > 5.0)
                .map(|&(_, us)| us)
                .sum();
            let percentages: Vec<f64> = values.iter().map(|&(v, _)| v).collect();
            Metric::Measured(StealStats {
                avg: values.iter().map(|&(v, us)| v * us as f64).sum::<f64>() / elapsed_us as f64,
                p95: percentile(&percentages, 0.95),
                peak: percentages.into_iter().fold(0.0, f64::max),
                over_5_pct: over_5_us as f64 / elapsed_us as f64 * 100.0,
                over_5_secs: (over_5_us / 1_000_000) as usize,
            })
        },
    );

    let freq_drop_pct = observations(
        &samples,
        |s| s.avg_freq_mhz,
        |values| {
            if values.len() < 2 {
                return Metric::Unavailable(UnavailReason::InsufficientSamples);
            }
            let baseline = values[..values.len().div_ceil(4)]
                .iter()
                .map(|&(mhz, _)| mhz)
                .max()
                .unwrap_or(0);
            if baseline == 0 {
                return Metric::Unavailable(UnavailReason::InvalidData);
            }
            // The final half retains a sustained dip even if the last slice recovers.
            let mut tail: Vec<_> = values[values.len() / 2..]
                .iter()
                .map(|&(mhz, _)| f64::from(mhz))
                .collect();
            tail.sort_by(f64::total_cmp);
            let current = interpolated_quantile(&tail, 0.50);
            Metric::Measured((1.0 - current / f64::from(baseline)).max(0.0) * 100.0)
        },
    );

    let throughput = observations(&samples, TelemetrySample::scored_ops_per_sec, |values| {
        Metric::Measured(values.iter().map(|&(rate, _)| rate).collect::<Vec<_>>())
    });
    let mut burst_ops_avg = Metric::default();
    let mut decay_pct = Metric::default();
    let sustained_ops_p50;
    let mut sustained_ops_p05 = Metric::default();
    let mut floor_drop_pct = Metric::default();
    let mut jitter_bad_samples = 0;

    if let Metric::Measured(ops) = throughput {
        // Short intervals are ineligible for scoring but still occupy wall time.
        let window_us: u64 = samples
            .iter()
            .filter(|sample| sample.ops_delta.value().is_some())
            .map(|sample| sample.interval_us)
            .sum();
        let sustained = if ops.len() >= 18 && window_us >= 17_500_000 {
            let burst_len = (ops.len() * (window_us / 5).clamp(4_000_000, 6_000_000) as usize
                / window_us as usize)
                .clamp(1, ops.len() - 1);
            let (burst, sustained) = ops.split_at(burst_len);
            let early_avg = mean(burst);
            burst_ops_avg = Metric::Measured(early_avg);
            let sustained_avg = mean(sustained);
            decay_pct = if early_avg > 0.0 && early_avg >= sustained_avg {
                Metric::Measured((1.0 - sustained_avg / early_avg) * 100.0)
            } else {
                Metric::Unavailable(UnavailReason::NotApplicable)
            };
            sustained
        } else {
            &ops
        };

        let mut sorted = sustained.to_vec();
        sorted.sort_by(f64::total_cmp);
        let p50 = interpolated_quantile(&sorted, 0.50);
        sustained_ops_p50 = Metric::Measured(p50);
        // Nearest-rank P05 is a conservative floor estimate for short runs.
        if sustained.len() >= 8 {
            let p05 = nearest_rank(&sorted, 0.05);
            sustained_ops_p05 = Metric::Measured(p05);
            if p50 > 0.0 {
                floor_drop_pct = Metric::Measured((1.0 - p05 / p50) * 100.0);
            }
            // The upper quartile detects recovery after a sustained slowdown
            // while ignoring an isolated fast slice.
            let p75 = interpolated_quantile(&sorted, 0.75);
            if p75 > 0.0 {
                jitter_bad_samples = sorted.iter().take_while(|&&v| v <= p75 * 0.85).count();
            }
        }
    } else {
        let missing = match throughput {
            Metric::PermissionDenied => Metric::PermissionDenied,
            Metric::Unavailable(reason) => Metric::Unavailable(reason),
            Metric::Measured(_) => unreachable!(),
        };
        burst_ops_avg = missing;
        decay_pct = missing;
        sustained_ops_p50 = missing;
        sustained_ops_p05 = missing;
        floor_drop_pct = missing;
    }

    TelemetryReport {
        summary: StabilityTelemetry {
            avg_steal_pct: steals.map(|s| s.avg),
            p95_steal_pct: steals.map(|s| s.p95),
            max_steal_pct: steals.map(|s| s.peak),
            steal_over_5_time_pct: steals.map(|s| s.over_5_pct),
            steal_over_5_secs: steals.value().map_or(0, |s| s.over_5_secs),
            cgroup_throttled_pct: time_pct(&samples, |s| s.cgroup_throttled_us),
            psi_cpu_some_pct: time_pct(&samples, |s| s.psi_cpu_some_us),
            cpu_psi_basis: None,
            psi_mem_some_pct: time_pct(&samples, |s| s.psi_mem_some_us),
            psi_io_some_pct: time_pct(&samples, |s| s.psi_io_some_us),
            freq_drop_pct,
            burst_to_sustained_decay_pct: decay_pct,
            sustained_p95_floor_drop_pct: floor_drop_pct,
            sustained_jitter_bad_samples: jitter_bad_samples,
            balloon_or_ksm_detected,
            ..Default::default()
        },
        samples,
        burst_ops_avg,
        sustained_ops_p50,
        sustained_ops_p05,
        observer_cpu_overhead_pct,
        affinity_applied,
        cpu_score_samples: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(ops: u64) -> TelemetrySample {
        TelemetrySample {
            interval_us: 1_000_000,
            steal_pct: Metric::Measured(0.0),
            ops_delta: Metric::Measured(ops),
            ..Default::default()
        }
    }

    #[test]
    fn measures_burst_decay_against_sustained_mean() {
        let samples = (0..20)
            .map(|i| sample(if i < 4 { 1000 } else { 600 }))
            .collect();
        let report = summarize(samples, false, Metric::Measured(0.0), false);
        assert_eq!(
            report.summary.burst_to_sustained_decay_pct,
            Metric::Measured(40.0)
        );
        assert_eq!(report.sustained_ops_p50, Metric::Measured(600.0));
    }

    #[test]
    fn a_slower_early_phase_has_no_measurable_decay() {
        let samples = (0..20)
            .map(|i| sample(if i < 4 { 600 } else { 1000 }))
            .collect();
        let report = summarize(samples, false, Metric::default(), false);
        assert_eq!(report.burst_ops_avg, Metric::Measured(600.0));
        assert_eq!(report.summary.burst_to_sustained_decay_pct, Metric::Unavailable(UnavailReason::NotApplicable));
    }

    #[test]
    fn keeps_zero_throughput_and_distinguishes_floor_from_decay() {
        let samples = (0..8)
            .map(|i| sample(if i == 3 || i == 4 { 0 } else { 1000 }))
            .collect();
        let report = summarize(samples, false, Metric::Measured(0.0), false);
        assert_eq!(report.sustained_ops_p05, Metric::Measured(0.0));
        assert_eq!(
            report.summary.sustained_p95_floor_drop_pct,
            Metric::Measured(100.0)
        );
        assert_eq!(report.summary.sustained_jitter_bad_samples, 2);
        assert_eq!(
            report.summary.burst_to_sustained_decay_pct,
            Metric::default()
        );
    }

    #[test]
    fn sustained_floor_is_measured_for_eight_quarter_second_slices() {
        let samples = (0..8)
            .map(|i| TelemetrySample {
                interval_us: 250_000,
                ..sample(if i == 0 { 100 } else { 250 })
            })
            .collect();
        let report = summarize(samples, false, Metric::default(), false);
        assert_eq!(report.sustained_ops_p05, Metric::Measured(400.0));
        assert_eq!(report.sustained_ops_p50, Metric::Measured(1000.0));
    }

    #[test]
    fn sustained_statistics_detect_both_recovery_patterns_from_release_ci() {
        // Throughput from AlmaLinux 10 and Ubuntu 26.04, in tenths of score points.
        for (rates, median, floor_drop, degraded_slices) in [
            (
                [67396, 68107, 68680, 70640, 83720, 84293, 84840, 84601],
                77180.0,
                12.68,
                4,
            ),
            (
                [70377, 68370, 70889, 67474, 69520, 83867, 83971, 83533],
                70633.0,
                4.47,
                5,
            ),
        ] {
            let samples = rates.into_iter().map(sample).collect();
            let report = summarize(samples, false, Metric::default(), false);
            assert_eq!(report.sustained_ops_p50, Metric::Measured(median));
            assert_eq!(
                report.sustained_ops_p05,
                Metric::Measured(*rates.iter().min().unwrap() as f64)
            );
            let drop = report.summary.sustained_p95_floor_drop_pct.value().unwrap();
            assert!((drop - floor_drop).abs() < 0.005, "{drop}");
            assert_eq!(report.summary.sustained_jitter_bad_samples, degraded_slices);
        }
    }

    #[test]
    fn sustained_jitter_ignores_an_isolated_fast_slice() {
        let samples = [1000, 984, 1001, 992, 2000, 988, 1015, 1008]
            .into_iter()
            .map(sample)
            .collect();
        let report = summarize(samples, false, Metric::default(), false);
        assert_eq!(report.sustained_ops_p50, Metric::Measured(1000.5));
        assert_eq!(report.summary.sustained_jitter_bad_samples, 0);
    }

    #[test]
    fn uses_elapsed_time_and_distinguishes_missing_from_zero() {
        let samples = vec![
            TelemetrySample {
                interval_us: 500_000,
                psi_cpu_some_us: Metric::Measured(0),
                psi_mem_some_us: Metric::PermissionDenied,
                cgroup_throttled_us: Metric::Unavailable(UnavailReason::KernelUnexposed),
                ..sample(500)
            },
            TelemetrySample {
                interval_us: 1_500_000,
                psi_cpu_some_us: Metric::Measured(200_000),
                psi_mem_some_us: Metric::PermissionDenied,
                cgroup_throttled_us: Metric::Unavailable(UnavailReason::KernelUnexposed),
                ..sample(1500)
            },
        ];
        let report = summarize(samples, false, Metric::Measured(0.0), false);
        assert_eq!(report.summary.psi_cpu_some_pct, Metric::Measured(10.0));
        assert_eq!(report.summary.psi_mem_some_pct, Metric::PermissionDenied);
        assert_eq!(
            report.summary.cgroup_throttled_pct,
            Metric::Unavailable(UnavailReason::KernelUnexposed)
        );
        assert_eq!(report.summary.avg_steal_pct, Metric::Measured(0.0));
        assert_eq!(report.sustained_ops_p50, Metric::Measured(1000.0));
        assert_eq!(report.sustained_ops_p05, Metric::default());
    }

    #[test]
    fn missing_or_denied_psi_and_proc_stat_remain_unmeasured_after_aggregation() {
        for reason in [Metric::Unavailable(UnavailReason::KernelUnexposed), Metric::PermissionDenied] {
            let samples = (0..8).map(|_| TelemetrySample {
                psi_cpu_some_us: reason,
                psi_mem_some_us: reason,
                psi_io_some_us: reason,
                steal_pct: reason.map(|value| value as f64),
                ..sample(1000)
            }).collect();
            let report = summarize(samples, false, Metric::default(), false);
            let absent = reason.map(|value| value as f64);
            assert_eq!(report.summary.psi_cpu_some_pct, absent);
            assert_eq!(report.summary.psi_mem_some_pct, absent);
            assert_eq!(report.summary.psi_io_some_pct, absent);
            assert_eq!(report.summary.avg_steal_pct, absent);
            assert!(report.sustained_ops_p50.value().is_some());
        }
    }
}

#[cfg(test)]
mod frequency_regression {
    use super::*;

    #[test]
    fn debian_11_frequency_drop_uses_measured_peak_and_even_tail_median() {
        let rates = [4100, 4078, 4099, 4099, 4099, 3699, 3599, 4099];
        let telemetry = rates
            .iter()
            .map(|&mhz| TelemetrySample {
                interval_us: 250_000,
                avg_freq_mhz: Metric::Measured(mhz),
                ..Default::default()
            })
            .collect();
        let actual = summarize(telemetry, false, Metric::default(), false)
            .summary
            .freq_drop_pct
            .value()
            .unwrap();
        let expected = (1.0 - 3899.0 / 4100.0) * 100.0;
        assert!((actual - expected).abs() < 1e-10);
        println!("Debian 11: measured peak 4100 MHz, tail median 3899 MHz, drop {actual:.2}%");
    }
}
