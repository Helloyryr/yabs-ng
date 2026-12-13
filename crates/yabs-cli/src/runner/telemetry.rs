use yabs_bench::cpu::SLICES_PER_ROUND;
use yabs_core::bench_model::TelemetryPoint;
use yabs_core::metric::Metric;
use yabs_telemetry::stats::{TelemetryReport, TelemetrySample};

const MAX_DISPLAY_POINTS: usize = 120;

fn from_system(sample: &TelemetrySample) -> TelemetryPoint {
    TelemetryPoint {
        elapsed_ms: sample.elapsed_ms,
        interval_us: sample.interval_us,
        steal_pct: sample.steal_pct.map(round_steal),
        ops_score: Metric::default(),
        avg_freq_mhz: sample.avg_freq_mhz,
        cgroup_throttled_ms: sample
            .cgroup_throttled_us
            .map(|us| round_ms(us as f64 / 1000.0)),
        ..Default::default()
    }
}

fn round_steal(pct: f64) -> f64 {
    (pct * 10.0).round() / 10.0
}

fn round_ms(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

#[derive(Default)]
struct WeightedObservation {
    sum: f64,
    coverage_us: u64,
    missing: Metric<f64>,
}

impl WeightedObservation {
    fn add(&mut self, value: Metric<f64>, overlap_us: u64) {
        if let Some(value) = value.value() {
            self.sum += value * overlap_us as f64;
            self.coverage_us += overlap_us;
        } else {
            self.missing = self.missing.max(value);
        }
    }

    fn total(&self) -> Metric<f64> {
        if self.coverage_us > 0 {
            Metric::Measured(self.sum)
        } else {
            self.missing
        }
    }

    fn average(&self) -> Metric<f64> {
        self.total().map(|sum| sum / self.coverage_us as f64)
    }
}

pub(super) fn cpu_telemetry_points(report: &TelemetryReport) -> Vec<TelemetryPoint> {
    let Some(first) = report.cpu_score_samples.first() else {
        return compact_points(report.samples.iter().map(from_system).collect());
    };
    let start = (first.elapsed_ms * 1000).saturating_sub(first.interval_us);
    // Official Geekbench has an initial system-only phase before the native jitter probe.
    let prefix = report
        .samples
        .partition_point(|sample| sample.elapsed_ms * 1000 <= start);
    let mut points = Vec::with_capacity(prefix + report.cpu_score_samples.len());
    points.extend(report.samples[..prefix].iter().map(from_system));

    let compact = prefix + report.cpu_score_samples.len() > MAX_DISPLAY_POINTS;
    let mut cursor = prefix;
    let mut previous_end = start;
    for slice in &report.cpu_score_samples {
        let end = slice.elapsed_ms * 1000;
        // Use adjacent published end stamps for the display grid. The score
        // still keeps the exact duration measured by the benchmark worker.
        let start = previous_end;
        previous_end = end;
        while report
            .samples
            .get(cursor)
            .is_some_and(|sample| sample.elapsed_ms * 1000 <= start)
        {
            cursor += 1;
        }
        let mut steal = WeightedObservation::default();
        let mut peak_steal = Metric::<f64>::default();
        let mut frequency = WeightedObservation::default();
        let mut throttling = WeightedObservation::default();
        for (i, sample) in report.samples.iter().enumerate().skip(cursor) {
            let sample_end = sample.elapsed_ms * 1000;
            // End stamps are rounded to milliseconds. Clamp adjacent windows
            // so an interval cannot contribute twice at a rounded boundary.
            let sample_start = sample_end.saturating_sub(sample.interval_us).max(
                i.checked_sub(1)
                    .map_or(0, |prev| report.samples[prev].elapsed_ms * 1000),
            );
            if sample_start >= end {
                break;
            }
            let overlap = end.min(sample_end).saturating_sub(start.max(sample_start));
            if overlap == 0 {
                continue;
            }
            steal.add(sample.steal_pct, overlap);
            if compact {
                peak_steal = peak_steal.max(sample.steal_pct);
            }
            frequency.add(sample.avg_freq_mhz.map(f64::from), overlap);
            // This field is a counter delta. Distribute its time across the
            // overlapping slices instead of copying the whole delta into each.
            throttling.add(
                sample
                    .cgroup_throttled_us
                    .map(|us| us as f64 / sample.interval_us as f64),
                overlap,
            );
        }
        points.push(TelemetryPoint {
            elapsed_ms: slice.elapsed_ms,
            interval_us: slice.interval_us,
            steal_pct: steal.average().map(round_steal),
            ops_score: Metric::Measured(slice.score),
            avg_freq_mhz: frequency.average().map(|mhz| mhz.round() as u32),
            cgroup_throttled_ms: throttling.total().map(|us| round_ms(us / 1000.0)),
            peak_steal_pct: peak_steal.value().map(round_steal),
            ..Default::default()
        });
    }
    compact_points(points)
}

/// Compact only the report display. Full-rate statistics and per-kernel
/// score series are finalized by the benchmark before this step.
fn compact_points(points: Vec<TelemetryPoint>) -> Vec<TelemetryPoint> {
    if points.len() <= MAX_DISPLAY_POINTS {
        return points;
    }
    // Multiples of a round avoid cutting the kernel cycle.
    let bucket_len =
        points.len().div_ceil(MAX_DISPLAY_POINTS * SLICES_PER_ROUND) * SLICES_PER_ROUND;
    points
        .chunks(bucket_len)
        .map(|bucket| {
            let mut steal = WeightedObservation::default();
            let mut frequency = WeightedObservation::default();
            let mut throughput = WeightedObservation::default();
            let mut throttling = WeightedObservation::default();
            let mut interval_us = 0;
            for point in bucket {
                let duration = point.interval_us;
                steal.add(point.steal_pct, duration);
                frequency.add(point.avg_freq_mhz.map(f64::from), duration);
                throughput.add(point.ops_score, duration);
                throttling.add(point.cgroup_throttled_ms, 1);
                interval_us += duration;
            }
            TelemetryPoint {
                elapsed_ms: bucket.last().unwrap().elapsed_ms,
                interval_us,
                steal_pct: steal.average().map(round_steal),
                ops_score: throughput.average().map(round_steal),
                avg_freq_mhz: frequency.average().map(|mhz| mhz.round() as u32),
                cgroup_throttled_ms: throttling.total().map(round_ms),
                sample_count: Some(bucket.len()),
                peak_steal_pct: bucket
                    .iter()
                    .filter_map(TelemetryPoint::peak_steal)
                    .reduce(f64::max),
                ops_score_floor: bucket
                    .iter()
                    .filter_map(|point| point.ops_score.value())
                    .reduce(f64::min),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use yabs_core::bench_model::ReportV1;
    use yabs_core::metric::UnavailReason;
    use yabs_report::terminal::{render_terminal_with_options, RenderOptions, TerminalView};
    use yabs_telemetry::stats::{summarize, CpuScoreSample};

    fn host_samples() -> Vec<TelemetrySample> {
        (1..=8)
            .map(|i| TelemetrySample {
                elapsed_ms: i * 250,
                interval_us: 250_000,
                steal_pct: Metric::Measured(0.0),
                avg_freq_mhz: Metric::Measured(3000),
                cgroup_throttled_us: Metric::Measured(25_000),
                ..Default::default()
            })
            .collect()
    }

    fn score_samples(count: u64) -> Vec<CpuScoreSample> {
        (0..count)
            .map(|i| {
                let start = i * 2_000_000 / count;
                let end = (i + 1) * 2_000_000 / count;
                CpuScoreSample {
                    elapsed_ms: end.div_ceil(1000),
                    interval_us: end - start,
                    score: 1000.0 + i as f64,
                }
            })
            .collect()
    }

    #[test]
    fn fast_and_default_cpu_slices_keep_host_steal_visible_in_audit() {
        for count in [16, 12, 8] {
            let mut report = summarize(host_samples(), false, Metric::default(), false);
            report.cpu_score_samples = score_samples(count);
            let mut output: ReportV1 =
                serde_json::from_str(include_str!("../../../../schema/fixtures/linux-kvm.json"))
                    .unwrap();
            output.stability = report.summary.clone();
            output.telemetry_series = cpu_telemetry_points(&report);
            assert_eq!(output.telemetry_series.len(), count as usize);
            for (p, slice) in output
                .telemetry_series
                .iter()
                .zip(&report.cpu_score_samples)
            {
                assert_eq!(p.elapsed_ms, slice.elapsed_ms);
                assert_eq!(p.ops_score, Metric::Measured(slice.score));
                assert_eq!(p.steal_pct, Metric::Measured(0.0));
                assert_eq!(p.avg_freq_mhz, Metric::Measured(3000));
            }
            let total: f64 = output
                .telemetry_series
                .iter()
                .map(|p| p.cgroup_throttled_ms.value().unwrap())
                .sum();
            assert!((total - 200.0).abs() < 0.05, "{total}");
            let terminal = render_terminal_with_options(
                &output,
                &[],
                RenderOptions {
                    view: TerminalView::Audit,
                    width: 88,
                    ..RenderOptions::plain_default()
                },
            );
            let line = terminal
                .lines()
                .find(|line| line.contains("Host steal"))
                .unwrap();
            assert!(line.contains(&"▁".repeat(count as usize)), "{line}");
            assert!(line.contains(&format!("{count} samples")), "{line}");
            eprintln!("{line}");
        }
    }

    #[test]
    fn split_windows_weight_the_gauges_and_preserve_unavailable_state() {
        let mut samples = host_samples();
        samples[1].steal_pct = Metric::Measured(4.0);
        samples[1].avg_freq_mhz = Metric::Measured(4000);
        for sample in &mut samples {
            sample.cgroup_throttled_us = Metric::Unavailable(UnavailReason::NoCpuQuota);
        }
        let mut report = summarize(samples, false, Metric::default(), false);
        report.cpu_score_samples = score_samples(12);
        let points = cpu_telemetry_points(&report);
        assert_eq!(points[1].steal_pct, Metric::Measured(2.0));
        assert_eq!(points[1].avg_freq_mhz, Metric::Measured(3503));
        assert_eq!(
            points[1].cgroup_throttled_ms,
            Metric::Unavailable(UnavailReason::NoCpuQuota)
        );
    }

    #[test]
    fn system_only_phase_remains_and_no_gauges_are_invented() {
        let mut report = summarize(host_samples(), false, Metric::default(), false);
        assert_eq!(cpu_telemetry_points(&report).len(), 8);
        let mut slices = score_samples(8);
        for slice in &mut slices {
            slice.elapsed_ms += 1000;
        }
        report.cpu_score_samples = slices;
        let points = cpu_telemetry_points(&report);
        assert_eq!(points.len(), 4 + 8);
        assert_eq!(points[3].elapsed_ms, 1000);
        assert!(points[3].ops_score.value().is_none());
        assert_eq!(points[4].ops_score, Metric::Measured(1000.0));
        assert!(points[4].steal_pct.value().is_some());
        assert!(points.last().unwrap().steal_pct.value().is_none());
    }

    #[test]
    fn soak_report_buckets_preserve_averages_and_worst_samples() {
        let ticks = (1..=480)
            .map(|i| TelemetrySample {
                elapsed_ms: i * 250,
                interval_us: 250_000,
                steal_pct: Metric::Measured(if i == 103 { 24.0 } else { 0.0 }),
                cgroup_throttled_us: Metric::Measured(1250),
                ..Default::default()
            })
            .collect();
        let mut telemetry = summarize(ticks, false, Metric::default(), false);
        telemetry.cpu_score_samples = (1_u64..=640)
            .map(|i| CpuScoreSample {
                elapsed_ms: (i * 187_500).div_ceil(1_000),
                interval_us: 187_500,
                score: if i <= 240 {
                    1000.0
                } else if i == 255 {
                    500.0
                } else {
                    650.0
                },
            })
            .collect();
        let points = cpu_telemetry_points(&telemetry);
        assert_eq!(points.len(), 40);
        assert_eq!(telemetry.cpu_score_samples.len(), 640);
        assert_eq!(
            points
                .iter()
                .map(|p| p.sample_count.unwrap())
                .sum::<usize>(),
            640
        );
        assert_eq!(points.last().unwrap().elapsed_ms, 120_000);
        assert_eq!(points[8].steal_pct, Metric::Measured(2.0));
        assert_eq!(points[8].peak_steal(), Some(24.0));
        assert_eq!(points[15].ops_score_floor, Some(500.0));
        assert_eq!(points[15].ops_score, Metric::Measured(640.6));
        assert!((points[15].cgroup_throttled_ms.value().unwrap() - 15.0).abs() < 0.1);
        assert_eq!(points.last().unwrap().ops_score, Metric::Measured(650.0));
    }
}
