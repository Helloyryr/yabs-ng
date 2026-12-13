import math
from pathlib import Path
import re
import unittest

from calibrate_cpu_v3 import BASE_SCORE, KERNEL_IDS, WEIGHTS, fit, predict_scores, read_rates, read_samples

OPS = Path(__file__).resolve().parent


class NativeV3CalibrationTest(unittest.TestCase):
    def test_single_anchor_and_kernel_weights(self):
        self.assertEqual(WEIGHTS, (0.125,) * 4 + (0.15,) * 2 + (0.10,) * 2)
        rates = (5000., 10000., 15000., 20000., 25000., 30000., 35000., 40000.)
        anchors = fit([(rates, 3800.)])
        for score in predict_scores(rates, anchors):
            self.assertAlmostEqual(score, 3800.)
        for index, weight in enumerate(WEIGHTS):
            faster = list(rates)
            faster[index] *= 4
            self.assertAlmostEqual(predict_scores(faster, anchors)[0] / 3800., 4 ** weight)

    def test_fit_accepts_multiple_hosts_and_balances_log_residuals(self):
        slow = tuple(1000. * i for i in range(1, 9))
        fast = tuple(3 * value for value in slow)
        anchors = fit([(slow, 1200.), (fast, 2400.)])
        slow_prediction = predict_scores(slow, anchors)[0]
        fast_prediction = predict_scores(fast, anchors)[0]
        self.assertAlmostEqual(fast_prediction / slow_prediction, 3.)
        self.assertAlmostEqual(slow_prediction / 1200. * fast_prediction / 2400., 1.)
        with self.assertRaises(ValueError):
            fit([(slow, float("nan"))])

    def test_joint_fit_matches_writer_and_balances_the_four_measured_hosts(self):
        samples = read_samples(OPS / "cpu_v3_phase2_samples.json")
        self.assertEqual(len(samples), 4)
        writer = (OPS.parent / "crates/yabs-bench/src/cpu/scoring.rs").read_text()
        constants = re.search(r"pub const REF_OPS_V3: .*?= \[(.*?)\];", writer, re.S).group(1)
        actual = tuple(float(item.replace("_", "")) for item in constants.split(",") if item.strip())
        expected = fit([(rates, target) for _, rates, target in samples])
        self.assertEqual(actual, tuple(float(format(anchor, ".9g")) for anchor in expected))
        residuals = []
        spans = []
        for name, rates, target in samples:
            total, *_ = predict_scores(rates, actual)
            with self.subTest(name=name):
                residuals.append(math.log(total / target))
                self.assertLess(abs(total / target - 1), 0.07)
                scores = [BASE_SCORE * rate / ref for rate, ref in zip(rates, actual, strict=True)]
                spans.append(max(scores) / min(scores))
        self.assertAlmostEqual(min(residuals), -max(residuals), places=8)
        # A lower bound on the best possible span with any shared constants:
        # a ratio between two kernels can vary across hosts only due to rates.
        minimum_span = max(
            math.sqrt(max(ratios) / min(ratios))
            for i in range(len(KERNEL_IDS)) for j in range(i)
            for ratios in [[rates[i] / rates[j] for _, rates, _ in samples]]
        )
        self.assertAlmostEqual(max(spans), minimum_span, places=7)

    def test_only_complete_optimized_v3_reports_are_accepted(self):
        cpu = {"score_scale": "native_index", "engine": "native-v3-separate-task",
               "method": {"optimization_level": "3"},
               "kernels": [{"id": name, "single_ops_per_sec": 42} for name in KERNEL_IDS]}
        report = {"suite_revision": 11, "cpu": cpu}
        self.assertEqual(read_rates(report), (42.,) * 8)
        cpu["kernels"].reverse()
        with self.assertRaisesRegex(ValueError, "suite order"):
            read_rates(report)
        cpu["kernels"].reverse()
        cpu["kernels"][0]["single_ops_per_sec"] = 0
        with self.assertRaisesRegex(ValueError, "positive and finite"):
            read_rates(report)
        cpu["kernels"][0]["single_ops_per_sec"] = 42
        cpu["method"]["optimization_level"] = "0"
        with self.assertRaisesRegex(ValueError, "optimized"):
            read_rates(report)
        report["suite_revision"] = 10
        with self.assertRaisesRegex(ValueError, "suite revision 11"):
            read_rates(report)
