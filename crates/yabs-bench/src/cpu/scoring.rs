use super::{round1, BINS, KERNELS, SLICES_PER_ROUND};
use yabs_core::bench_model::LONG_CPU_WINDOW_MS;
use yabs_core::metric::{Metric, UnavailReason};
use yabs_telemetry::stats::{interpolated_quantile, CpuScoreSample};

pub const BASE_SCORE: f64 = 2500.0;
// Completed work units per second in suite order. Reproduce the joint
// calibration with ops/calibrate_cpu_v3.py and ops/cpu_v3_phase2_samples.json.
pub const REF_OPS_V3: [f64; KERNELS] = [
    7_450.347_29,
    54_860.689_3,
    14_217.181_1,
    16_257.585_3,
    17_785.261_3,
    6_630.647_91,
    505_490.313,
    214_425.707,
];

#[derive(Clone, Copy)]
pub(super) struct Slice {
    pub ops: u64,
    pub interval_us: u64,
    pub elapsed_ms: u64,
    bin_rates: [f64; BINS],
}

impl Slice {
    pub fn measured(counts: [u64; BINS], bin_us: u64, interval_us: u64, elapsed_ms: u64) -> Self {
        // Any completion or synchronization overrun belongs to the last bin.
        let last_us = interval_us - (BINS - 1) as u64 * bin_us;
        let bin_rates = std::array::from_fn(|i| {
            rate(counts[i], if i + 1 == BINS { last_us } else { bin_us })
        });
        Self { ops: counts.iter().sum(), interval_us, elapsed_ms, bin_rates }
    }
}

// One Quick round has just two slices per kernel, whose median would be
// their mean. Trim both tails of the eight wall-time bins symmetrically.
// If stalls extend into the middle half, keep the actual duty cycle.
fn round_estimate(a: Slice, b: Slice, observed: f64) -> f64 {
    let mut bins = [0.0; 2 * BINS];
    bins[..BINS].copy_from_slice(&a.bin_rates);
    bins[BINS..].copy_from_slice(&b.bin_rates);
    bins.sort_by(f64::total_cmp);
    let middle = &bins[BINS / 2..3 * BINS / 2];
    if middle[0] == 0.0 {
        observed
    } else {
        mean(middle)
    }
}

pub(super) struct PhaseScore {
    pub estimated_rate: f64,
    pub rates: [f64; KERNELS],
    pub scores: [f64; KERNELS],
    pub int: f64,
    pub fp: f64,
    pub ai: f64,
    pub total: f64,
    pub rounds: Vec<[f64; KERNELS]>,
    pub samples: Vec<CpuScoreSample>,
    pub cv: Option<f64>,
    pub iqr: Option<f64>,
    pub burst: Metric<f64>,
    pub p50: Metric<f64>,
    pub floor: Metric<f64>,
    pub floor_drop: Metric<f64>,
    pub bad_samples: usize,
    pub decay: Metric<f64>,
}

fn composite(rates: [f64; KERNELS]) -> ([f64; KERNELS], f64, f64, f64, f64) {
    let scores = std::array::from_fn(|i| BASE_SCORE * (rates[i] / REF_OPS_V3[i]));
    let root = |values: &[f64]| {
        let scale = values[0];
        scale * (values.iter().map(|v| (v / scale).ln()).sum::<f64>() / values.len() as f64).exp()
    };
    let int = root(&scores[..4]);
    let fp = root(&scores[4..6]);
    let ai = root(&scores[6..]);
    // Equivalent to Int^0.50 × FP^0.30 × AI^0.20. Expressing the
    // other scales relative to Int also keeps an exact common anchor.
    (
        scores,
        int,
        fp,
        ai,
        int * (fp / int).powf(0.30) * (ai / int).powf(0.20),
    )
}

fn rate(ops: u64, interval_us: u64) -> f64 {
    ops as f64 * 1_000_000.0 / interval_us as f64
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

impl PhaseScore {
    pub fn new(slices: &[Slice]) -> Option<Self> {
        let (complete_rounds, _) = slices.as_chunks::<SLICES_PER_ROUND>();
        let slices = complete_rounds.as_flattened();
        if slices.is_empty() {
            return None;
        }
        let mut totals = [(0, 0); KERNELS];
        let mut estimates = [0.0; KERNELS];
        let mut rounds = Vec::with_capacity(complete_rounds.len());
        for round in complete_rounds {
            let rates = std::array::from_fn(|kernel| {
                let a = round[2 * kernel];
                let b = round[2 * kernel + 1];
                let (ops, micros) = (a.ops + b.ops, a.interval_us + b.interval_us);
                totals[kernel].0 += ops;
                totals[kernel].1 += micros;
                let observed = rate(ops, micros);
                estimates[kernel] += round_estimate(a, b, observed) * micros as f64;
                observed
            });
            rounds.push(rates);
        }
        let observed = totals.map(|(ops, micros)| rate(ops, micros));
        // Weight every complete round by its actual duration, including
        // extended stalls and long-term changes in sustained throughput.
        let rates = std::array::from_fn(|i| estimates[i] / totals[i].1 as f64);
        // Each kernel must complete some work across the measured rounds.
        if rates.iter().any(|&v| !v.is_finite() || v <= 0.0) {
            return None;
        }
        let estimated_rate = estimates.iter().sum::<f64>() / totals.iter().map(|v| v.1).sum::<u64>() as f64;
        let (scores, int, fp, ai, total) = composite(rates);
        // Never use the robust estimate to normalize raw telemetry. The
        // scale, denominators and all variability metrics stay unfiltered.
        let observed_total = composite(observed).4;
        let normalized: Vec<_> = slices
            .iter()
            .enumerate()
            .map(|(i, slice)| rate(slice.ops, slice.interval_us) / observed[(i / 2) % KERNELS] * observed_total)
            .collect();
        let samples = slices
            .iter()
            .zip(&normalized)
            .map(|(slice, &score)| CpuScoreSample {
                elapsed_ms: slice.elapsed_ms,
                interval_us: slice.interval_us,
                score: round1(score),
            })
            .collect();
        let mut sorted = normalized.clone();
        sorted.sort_by(f64::total_cmp);
        let quantile = |p| interpolated_quantile(&sorted, p);
        let median = quantile(0.5);
        let iqr = (median > 0.0).then(|| (quantile(0.75) - quantile(0.25)) / median * 100.0);
        let avg = mean(&normalized);
        let cv = (normalized.iter().map(|v| (v - avg).powi(2)).sum::<f64>()
            / normalized.len() as f64)
            .sqrt()
            / avg
            * 100.0;

        // Long runs exclude the first two rounds from the sustained floor.
        let steady_start = if rounds.len() >= 4 {
            2 * SLICES_PER_ROUND
        } else {
            0
        };
        let mut steady = normalized[steady_start..].to_vec();
        steady.sort_by(f64::total_cmp);
        let p50 = interpolated_quantile(&steady, 0.5);
        let p75 = interpolated_quantile(&steady, 0.75);
        let floor = steady[steady.len().div_ceil(20) - 1];
        let bad_samples = if p75 > 0.0 {
            steady
                .iter()
                .take_while(|&&score| score <= p75 * 0.85)
                .count()
        } else {
            0
        };
        let (burst, decay) = if rounds.len() >= 4 {
            let early_len = 2 * SLICES_PER_ROUND;
            let long_window = rounds.len() >= 6
                && slices
                    .last()
                    .is_some_and(|slice| slice.elapsed_ms >= LONG_CPU_WINDOW_MS);
            let late_len = if long_window {
                4 * SLICES_PER_ROUND
            } else {
                early_len
            };
            let early = mean(&normalized[..early_len]);
            let late = mean(&normalized[normalized.len() - late_len..]);
            let decay = if late < early {
                (early - late) / early * 100.0
            } else {
                0.0
            };
            (Metric::Measured(early), Metric::Measured(decay))
        } else {
            (
                Metric::Unavailable(UnavailReason::InsufficientSamples),
                Metric::Unavailable(UnavailReason::InsufficientSamples),
            )
        };
        Some(Self {
            estimated_rate,
            rates,
            scores,
            int,
            fp,
            ai,
            total,
            rounds,
            samples,
            cv: Some(cv),
            iqr,
            burst,
            p50: Metric::Measured(p50),
            floor: Metric::Measured(floor),
            floor_drop: if p50 > 0.0 {
                Metric::Measured((p50 - floor) / p50 * 100.0)
            } else {
                Metric::default()
            },
            bad_samples,
            decay,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLICE_US: u64 = 187_500;
    fn elapsed_ms(index: usize) -> u64 {
        ((index + 1) as u64 * SLICE_US).div_ceil(1_000)
    }

    fn uniform(ops: u64, interval_us: u64, elapsed_ms: u64) -> Slice {
        Slice { ops, interval_us, elapsed_ms, bin_rates: [rate(ops, interval_us); BINS] }
    }

    #[test]
    fn isolated_stall_changes_raw_floor_and_variance_but_not_capacity() {
        let mut slices = [uniform(400, SLICE_US, 0); SLICES_PER_ROUND];
        let clean = PhaseScore::new(&slices).unwrap();
        for counts in [[0, 0, 100, 100], [100, 100, 200, 200]] {
            slices[0] = Slice::measured(counts, SLICE_US / 4, SLICE_US, elapsed_ms(0));
            let score = PhaseScore::new(&slices).unwrap();
            assert_eq!(score.rates, clean.rates);
            assert_eq!(score.total, clean.total);
            assert_eq!(score.estimated_rate, clean.estimated_rate);
            // Same raw work and timing, but with no bin-level correction.
            slices[0] = uniform(counts.iter().sum(), SLICE_US, elapsed_ms(0));
            let raw = PhaseScore::new(&slices).unwrap();
            assert_ne!(score.total, raw.total);
            assert_eq!(score.rounds, raw.rounds);
            assert_eq!(score.cv, raw.cv);
            assert_eq!(score.iqr, raw.iqr);
            assert_eq!(score.floor, raw.floor);
            assert_eq!(score.floor_drop, raw.floor_drop);
            assert!(score.cv.unwrap() > 0.0);
            assert!(score.floor.value().unwrap() < score.p50.value().unwrap());
            for (actual, original) in score.samples.iter().zip(raw.samples) {
                assert_eq!(actual.score, original.score);
                assert_eq!(actual.interval_us, original.interval_us);
            }
        }
    }

    #[test]
    fn recurring_quota_stalls_retain_wall_time_throughput() {
        let slice = Slice::measured([0, 0, 50, 100], SLICE_US / 4, SLICE_US, 188);
        let score = PhaseScore::new(&[slice; SLICES_PER_ROUND]).unwrap();
        assert_eq!(score.rates, [rate(150, SLICE_US); KERNELS]);
    }

    #[test]
    fn public_anchor_and_per_kernel_weights() {
        let (_, int, fp, ai, score) = composite(REF_OPS_V3);
        assert_eq!([int, fp, ai, score], [BASE_SCORE; 4]);
        for kernel in 0..KERNELS {
            let mut rates = REF_OPS_V3;
            rates[kernel] *= 4.0;
            let (_, _, _, _, score) = composite(rates);
            let weight = match kernel {
                0..4 => 0.50 / 4.0,
                4..6 => 0.30 / 2.0,
                _ => 0.20 / 2.0,
            };
            assert!((score / BASE_SCORE - 4.0_f64.powf(weight)).abs() < 1e-12);
        }
    }

    #[test]
    fn phase_two_reference_matches_measured_calibration_hosts() {
        #[derive(serde::Deserialize)]
        struct Sample {
            name: String,
            target_sc: f64,
            single_ops_per_sec: [f64; KERNELS],
        }

        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../../../../ops/cpu_v3_phase2_samples.json"))
                .unwrap();
        let samples: [Sample; 4] = serde_json::from_value(fixture["samples"].clone()).unwrap();
        for sample in samples {
            let (kernels, _, _, _, total) = composite(sample.single_ops_per_sec);
            let error = (total / sample.target_sc - 1.0).abs();
            assert!(error < 0.05, "{}: score {total:.1}", sample.name);
            let min = kernels.iter().copied().fold(f64::INFINITY, f64::min);
            let max = kernels.iter().copied().fold(0.0, f64::max);
            assert!(
                max / min < 2.13,
                "{}: kernel scores {kernels:?}",
                sample.name
            );
        }
    }

    #[test]
    fn normalization_ignores_kernel_units_and_preserves_real_decay() {
        for loss in [0, 40] {
            let slices: Vec<_> = (0..8 * SLICES_PER_ROUND)
                .map(|i| {
                    let multiplier = if i < 4 * SLICES_PER_ROUND {
                        100
                    } else {
                        100 - loss
                    };
                    uniform((i / 2 % KERNELS + 1).pow(6) as u64 * multiplier, SLICE_US, elapsed_ms(i))
                })
                .collect();
            let stats = PhaseScore::new(&slices).unwrap();
            assert!((stats.decay.value().unwrap() - loss as f64).abs() < 1e-10);
            if loss == 0 {
                assert!(stats.cv.unwrap() < 1e-10);
                assert!(stats.iqr.unwrap() < 1e-10);
            } else {
                assert!(stats.cv.unwrap() > 6.0);
                assert!(stats.floor.value().unwrap() < stats.burst.value().unwrap());
            }
        }
    }

    #[test]
    fn soak_sustained_scores_stay_on_the_phase_scale_after_early_contention() {
        let slices: Vec<_> = (0..40 * SLICES_PER_ROUND)
            .map(|i| {
                let multiplier = if i < 2 * SLICES_PER_ROUND { 65 } else { 100 };
                uniform((i / 2 % KERNELS + 1).pow(4) as u64 * multiplier, SLICE_US, elapsed_ms(i))
            })
            .collect();
        let score = PhaseScore::new(&slices).unwrap();

        // The early loss lowers the full 40-round score by 2/40 × 35%.
        let phase_fraction = 1.0 - 2.0 / 40.0 * 0.35;
        let recovered = score.total / phase_fraction;
        assert!((score.p50.value().unwrap() - recovered).abs() < 1e-10);
        assert!((score.floor.value().unwrap() - recovered).abs() < 1e-10);
        assert!((score.burst.value().unwrap() / recovered - 0.65).abs() < 1e-10);
        assert_eq!(score.samples[0].score, round1(recovered * 0.65));
        assert_eq!(score.samples[2 * SLICES_PER_ROUND].score, round1(recovered));
        assert_eq!(score.decay, Metric::Measured(0.0));
    }

    #[test]
    fn normalization_uses_elapsed_time_even_when_early_slices_complete_no_work() {
        let mut elapsed_ms = 0;
        let slices: Vec<_> = (0..6 * SLICES_PER_ROUND)
            .map(|i| {
                let stalled = i < 2 * SLICES_PER_ROUND;
                let interval_us = if stalled { 500_000 } else { 250_000 };
                elapsed_ms += interval_us / 1_000;
                let ops = if stalled { 0 } else { 500 * (i / 2 % KERNELS + 1) as u64 };
                uniform(ops, interval_us, elapsed_ms)
            })
            .collect();
        let score = PhaseScore::new(&slices).unwrap();

        // The stalled slices take half the time despite being only a third of the slices.
        assert_eq!(
            score.samples[2 * SLICES_PER_ROUND].score,
            round1(2.0 * score.total)
        );
        assert_eq!(score.burst, Metric::Measured(0.0));
        assert_eq!(score.decay, Metric::Measured(0.0));
    }

    #[test]
    fn soak_compares_the_first_two_and_last_four_complete_rounds() {
        let mut slices: Vec<_> = (0..40 * SLICES_PER_ROUND)
            .map(|i| {
                let multiplier = if i < 15 * SLICES_PER_ROUND { 100 } else { 65 };
                uniform((i / 2 % KERNELS + 1).pow(4) as u64 * multiplier, SLICE_US, elapsed_ms(i))
            })
            .collect();
        let score = PhaseScore::new(&slices).unwrap();
        assert_eq!(score.rounds.len(), 40);
        assert_eq!(score.samples.len(), 640);
        assert!((score.decay.value().unwrap() - 35.0).abs() < 1e-10);
        assert!((score.floor.value().unwrap() / score.burst.value().unwrap() - 0.65).abs() < 1e-10);
        assert!(score.cv.unwrap() > 15.0);
        // The final two rounds recover. The tail still represents all four rounds.
        for slice in &mut slices[38 * SLICES_PER_ROUND..] {
            *slice = uniform(slice.ops / 65 * 100, slice.interval_us, slice.elapsed_ms);
        }
        let score = PhaseScore::new(&slices).unwrap();
        assert!((score.decay.value().unwrap() - 17.5).abs() < 1e-10);
    }
}
