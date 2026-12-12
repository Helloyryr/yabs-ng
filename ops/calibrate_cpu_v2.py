#!/usr/bin/env python3
"""Calibrate the six Native Index v2 REF_OPS constants from offline reports."""
import argparse
import json
import math
from pathlib import Path
from statistics import fmean

BASE_SCORE = 2500.0
KERNEL_IDS = (
    "int_compress", "int_parse", "int_graph", "int_query",
    "fp_gemm_filter", "fp_raytrace",
)
WEIGHTS = (0.65 / 4,) * 4 + (0.35 / 2,) * 2


def read_rates(report):
    cpu = report["cpu"]
    if report["suite_revision"] != 10 or cpu.get("score_scale") != "native_index":
        raise ValueError("expected a Native Index v2 report (suite revision 10)")
    if cpu["method"].get("optimization_level") not in ("2", "3"):
        raise ValueError("use an optimized Native Index v2 report")
    kernels = cpu["kernels"]
    if [item["id"] for item in kernels] != list(KERNEL_IDS):
        raise ValueError("expected all six kernels in suite order")
    rates = tuple(float(item["single_ops_per_sec"]) for item in kernels)
    if any(not math.isfinite(rate) or rate <= 0 for rate in rates):
        raise ValueError("all six single-core throughputs must be positive and finite")
    return rates


def fit(observations):
    """Minimize log subscore error against each machine's target score.

    Overall scores alone identify only one weighted product of the constants.
    To fix the other degrees of freedom, give each kernel its own geometric
    mean of target-adjusted throughputs. This minimizes per-kernel log error
    and also minimizes overall log score error.
    """
    if not observations:
        raise ValueError("supply at least one measured machine")
    if any(not math.isfinite(target) or target <= 0 for _, target in observations):
        raise ValueError("reference scores must be positive and finite")
    return tuple(math.exp(fmean(
        math.log(rates[i]) + math.log(BASE_SCORE) - math.log(target)
        for rates, target in observations
    )) for i in range(len(KERNEL_IDS)))


def predict(rates, anchors):
    return BASE_SCORE * math.exp(sum(
        weight * math.log(rate / anchor)
        for weight, rate, anchor in zip(WEIGHTS, rates, anchors)
    ))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--sample", nargs=2, action="append", required=True,
        metavar=("REPORT_JSON", "REFERENCE_SCORE"),
        help="repeat for each measured machine, using its independently observed single-core reference",
    )
    args = parser.parse_args()
    try:
        observations = [
            (read_rates(json.loads(Path(path).read_text(encoding="utf-8"))), float(score))
            for path, score in args.sample
        ]
        # Print exactly the values used for the predictions so the output is reproducible.
        anchors = tuple(float(format(value, ".8g")) for value in fit(observations))
        print("REF_OPS = [" + ", ".join(str(value) for value in anchors) + "]")
        print()
        for (path, _), (rates, target) in zip(args.sample, observations):
            predicted = predict(rates, anchors)
            print(f"{path}: reference {target:.1f}, predicted {predicted:.1f}, error {(predicted / target - 1) * 100:+.2f}%")
    except (OSError, AttributeError, KeyError, TypeError, ValueError, OverflowError) as exc:
        parser.exit(2, f"calibration failed: {exc}\n")


if __name__ == "__main__":
    main()
