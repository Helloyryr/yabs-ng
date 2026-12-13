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
WEIGHTS = (0.40 / 4,) * 4 + (0.25 / 2,) * 2 + (0.35 / 2,) * 2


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


def fit(observations):
    """Minimize squared log error against host targets for each kernel.

    Only the weighted product of the constants is identifiable from overall
    targets. Minimizing each kernel's log error determines the individual
    constants as well. The runtime compares measured rates to these same
    constants on every ISA.
    """
    if not observations:
        raise ValueError("supply at least one measured machine")
    for rates, target in observations:
        if len(rates) != len(KERNEL_IDS) or not valid((*rates, target)):
            raise ValueError("expected eight positive finite throughputs and a positive finite target")
    return tuple(
        math.exp(fmean(math.log(rates[i]) + math.log(BASE_SCORE) - math.log(target)
                       for rates, target in observations))
        for i in range(len(KERNEL_IDS))
    )


def predict_scores(rates, anchors):
    logs = [math.log(rate) - math.log(anchor) for rate, anchor in zip(rates, anchors, strict=True)]
    total = BASE_SCORE * math.exp(sum(weight * value for weight, value in zip(WEIGHTS, logs, strict=True)))
    return total, *(BASE_SCORE * math.exp(fmean(group)) for group in (logs[:4], logs[4:6], logs[6:]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sample", nargs=2, action="append", required=True,
                        metavar=("REPORT_JSON", "REFERENCE_SCORE"),
                        help="repeat for each independent single-core reference")
    args = parser.parse_args()
    try:
        observations = [(read_rates(json.loads(Path(path).read_text(encoding="utf-8"))), float(target))
                        for path, target in args.sample]
        anchors = tuple(float(format(value, ".9g")) for value in fit(observations))
        print("REF_OPS_V3 = [" + ", ".join(str(value) for value in anchors) + "]")
        for (path, _), (rates, target) in zip(args.sample, observations, strict=True):
            total, integer, floating, ai = predict_scores(rates, anchors)
            print(f"{path}: ref {target:.1f}, total {total:.1f}, Int {integer:.1f}, FP {floating:.1f}, "
                  f"AI {ai:.1f}, error {(total / target - 1) * 100:+.2f}%")
    except (OSError, AttributeError, KeyError, TypeError, ValueError, OverflowError) as exc:
        parser.exit(2, f"calibration failed: {exc}\n")


if __name__ == "__main__":
    main()
