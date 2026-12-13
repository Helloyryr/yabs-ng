#!/usr/bin/env python3
"""Calibrate Native Index v3 from optimized reports and independent reference scores."""
import argparse
import json
import math
from pathlib import Path
from statistics import fmean

from calibrate_cpu_v2 import BASE_SCORE, KERNEL_IDS as V2_KERNEL_IDS

KERNEL_IDS = (*V2_KERNEL_IDS, "ai_int8_gemm", "vec_img_conv")
KERNEL_CATEGORIES = ("integer",) * 4 + ("floating_point",) * 2 + ("ai_simd",) * 2
WEIGHTS = (0.50 / 4,) * 4 + (0.30 / 2,) * 2 + (0.20 / 2,) * 2


def valid(values):
    return all(math.isfinite(value) and value > 0 for value in values)


def read_rates(report):
    cpu = report["cpu"]
    if (report["suite_revision"] != 11 or cpu.get("score_scale") != "native_index"
            or cpu.get("engine") != "native-v3-separate-task"):
        raise ValueError("expected a Native Index v3 report with suite revision 11")
    if cpu["method"].get("optimization_level") not in ("2", "3"):
        raise ValueError("use an optimized Native Index v3 report")
    kernels = cpu["kernels"]
    if [item["id"] for item in kernels] != list(KERNEL_IDS):
        raise ValueError("expected all eight kernels in suite order")
    rates = tuple(float(item["single_ops_per_sec"]) for item in kernels)
    if not valid(rates):
        raise ValueError("all eight single-core throughputs must be positive and finite")
    return rates


def weighted_mean(values):
    return math.fsum(weight * value for weight, value in zip(WEIGHTS, values, strict=True))


def balance_kernels(rows):
    """Find the smallest worst within-host log score spread.

    Each pair of kernels supplies a difference constraint on their reference
    log offsets. For a given spread all constraints are feasible exactly
    when their graph has no negative cycle. The final offsets are centered
    so the weighted reference scale stays fixed.
    """
    count = len(KERNEL_IDS)
    pairs = [[min(row[i] - row[j] for row in rows) for j in range(count)]
             for i in range(count)]

    def offsets_for(spread):
        # A virtual source with a zero-weight edge to each kernel fixes a
        # starting point for Bellman–Ford. Only relative offsets matter.
        offsets = [0.0] * count
        for _ in range(count):
            next_offsets = [
                min(offsets[i], min(offset + spread + limit
                                    for offset, limit in zip(offsets, pairs[i], strict=True)))
                for i in range(count)
            ]
            if max(old - new for old, new in zip(offsets, next_offsets, strict=True)) <= 1e-12:
                return next_offsets
            offsets = next_offsets
        return None

    low, high = 0.0, max(max(row) - min(row) for row in rows)
    best = [0.0] * count
    for _ in range(48):
        spread = (low + high) / 2
        offsets = offsets_for(spread)
        if offsets is None:
            low = spread
        else:
            high, best = spread, offsets
    center = weighted_mean(best)
    return [offset - center for offset in best]


def fit(observations):
    """Fit one scale against host totals and minimize within-host imbalance.

    The product of the references changes only the common composite scale,
    so hosts cannot independently be made to match their target totals.
    Center the largest signed log errors on zero, then balance the individual
    anchors without moving that scale.
    """
    if not observations:
        raise ValueError("supply at least one measured machine")
    for rates, target in observations:
        if len(rates) != len(KERNEL_IDS) or not valid((*rates, target)):
            raise ValueError("expected eight positive finite throughputs and a positive finite target")
    logs = [[math.log(rate) for rate in rates] for rates, _ in observations]
    errors = [weighted_mean(row) - math.log(target)
              for row, (_, target) in zip(logs, observations, strict=True)]
    common = math.log(BASE_SCORE) + (min(errors) + max(errors)) / 2
    means = [fmean(column) for column in zip(*logs, strict=True)]
    center = weighted_mean(means)
    residuals = [[rate - mean for rate, mean in zip(row, means, strict=True)] for row in logs]
    offsets = balance_kernels(residuals)
    return tuple(math.exp(common + mean - center + offset)
                 for mean, offset in zip(means, offsets, strict=True))


def predict_scores(rates, anchors):
    logs = [math.log(rate) - math.log(anchor) for rate, anchor in zip(rates, anchors, strict=True)]
    total = BASE_SCORE * math.exp(weighted_mean(logs))
    return total, *(BASE_SCORE * math.exp(fmean(group)) for group in (logs[:4], logs[4:6], logs[6:]))


def read_samples(path):
    document = json.loads(Path(path).read_text(encoding="utf-8"))
    if document["kernel_ids"] != list(KERNEL_IDS):
        raise ValueError("sample kernel_ids must match Native v3 suite order")
    return [(sample["name"], tuple(map(float, sample["single_ops_per_sec"])), float(sample["target_sc"]))
            for sample in document["samples"]]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sample", nargs=2, action="append", default=[],
                        metavar=("REPORT_JSON", "REFERENCE_SCORE"),
                        help="repeat for each independent single-core reference")
    parser.add_argument("--samples-json", type=Path,
                        help="load an archived set of per-kernel observations and reference scores")
    args = parser.parse_args()
    try:
        samples = read_samples(args.samples_json) if args.samples_json else []
        samples.extend((path, read_rates(json.loads(Path(path).read_text(encoding="utf-8"))), float(target))
                       for path, target in args.sample)
        observations = [(rates, target) for _, rates, target in samples]
        anchors = tuple(float(format(value, ".9g")) for value in fit(observations))
        print("REF_OPS_V3 = [" + ", ".join(str(value) for value in anchors) + "]")
        for name, rates, target in samples:
            total, integer, floating, ai = predict_scores(rates, anchors)
            kernel_scores = [BASE_SCORE * rate / ref for rate, ref in zip(rates, anchors, strict=True)]
            spread = max(kernel_scores) / min(kernel_scores)
            print(f"{name}: ref {target:.1f}, total {total:.1f}, Int {integer:.1f}, FP {floating:.1f}, "
                  f"AI {ai:.1f}, error {(total / target - 1) * 100:+.2f}%, kernel span {spread:.2f}x")
    except (OSError, AttributeError, KeyError, TypeError, ValueError, OverflowError) as exc:
        parser.exit(2, f"calibration failed: {exc}\n")


if __name__ == "__main__":
    main()
