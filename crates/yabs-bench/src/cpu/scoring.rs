use super::{round1, KERNELS, SLICES_PER_ROUND};
use yabs_core::metric::{Metric, UnavailReason};
use yabs_telemetry::stats::{interpolated_quantile, CpuScoreSample};

pub const BASE_SCORE: f64 = 2500.0;
// Completed work units per second, in kernel order. See ops/calibrate_cpu_v2.py.
// Provisional Apple M4 Pro anchor (3,750 SC), rounded to physical work units/s.
// Across-machine calibration can update the roster without changing the formula.
pub const REF_OPS: [f64; 6] = [6_111.0, 60_369.0, 12_473.0, 16_617.0, 10_374.0, 8_140.0];

#[derive(Clone, Copy)]
pub(super) struct Slice {
    pub ops: u64,
    pub interval_us: u64,
    pub elapsed_ms: u64,
}

pub(super) struct PhaseScore {
    pub raw_rate: f64,
    pub rates: [f64; KERNELS],
    pub scores: [f64; KERNELS],
    pub int: f64,
    pub fp: f64,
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

fn composite(rates: [f64; KERNELS]) -> ([f64; KERNELS], f64, f64, f64) {
    let scores = std::array::from_fn(|i| BASE_SCORE * (rates[i] / REF_OPS[i]));
    let root = |values: &[f64]| {
        let scale = values[0];
        scale * (values.iter().map(|v| (v / scale).ln()).sum::<f64>() / values.len() as f64).exp()
    };
    let int = root(&scores[..4]);
    let fp = root(&scores[4..]);
    (scores, int, fp, int * (fp / int).powf(0.35))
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
        let mut rounds = Vec::with_capacity(complete_rounds.len());
        for round in complete_rounds {
            let rates = std::array::from_fn(|kernel| {
                let a = round[2 * kernel];
                let b = round[2 * kernel + 1];
                let (ops, micros) = (a.ops + b.ops, a.interval_us + b.interval_us);
                totals[kernel].0 += ops;
                totals[kernel].1 += micros;
                rate(ops, micros)
            });
            rounds.push(rates);
        }
        // Omit phases that could not complete a first-round unit for every kernel.
        if rounds[0].iter().any(|&v| !v.is_finite() || v <= 0.0) {
            return None;
        }
        let rates = totals.map(|(ops, micros)| rate(ops, micros));
        let raw_rate = rate(
            totals.iter().map(|v| v.0).sum(),
            totals.iter().map(|v| v.1).sum(),
        );
        let (scores, int, fp, total) = composite(rates);
        let normalized: Vec<_> = slices
            .iter()
            .enumerate()
            .map(|(i, slice)| {
                rate(slice.ops, slice.interval_us) / rounds[0][(i / 2) % KERNELS] * total
            })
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
            let window = 2 * SLICES_PER_ROUND;
            let early = mean(&normalized[..window]);
            let late = mean(&normalized[normalized.len() - window..]);
            (
                Metric::Measured(early),
                Metric::Measured(((early - late) / early * 100.0).max(0.0)),
            )
        } else {
            (
                Metric::Unavailable(UnavailReason::InsufficientSamples),
                Metric::Unavailable(UnavailReason::InsufficientSamples),
            )
        };
        Some(Self {
            raw_rate,
            rates,
            scores,
            int,
            fp,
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

    #[test]
    fn public_anchor_and_per_kernel_weights() {
        let (_, int, fp, score) = composite(REF_OPS);
        assert_eq!([int, fp, score], [BASE_SCORE; 3]);
        for kernel in 0..KERNELS {
            let mut rates = REF_OPS;
            rates[kernel] *= 4.0;
            let (_, _, _, score) = composite(rates);
            let weight = if kernel < 4 { 0.65 / 4.0 } else { 0.35 / 2.0 };
            assert!((score / BASE_SCORE - 4.0_f64.powf(weight)).abs() < 1e-12);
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
                    Slice {
                        ops: (i / 2 % KERNELS + 1).pow(6) as u64 * multiplier,
                        interval_us: 250_000,
                        elapsed_ms: (i + 1) as u64 * 250,
                    }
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
}
