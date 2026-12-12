import math
import unittest

from calibrate_cpu_v2 import KERNEL_IDS, apply_minimum, fit, predict, predict_scores, read_rates


class CalibrateCpuV2Test(unittest.TestCase):
    def test_fit_exact_throughput_scale(self):
        reference_rates = (128.0, 260.0, 196.0, 312.0, 512.0, 1024.0)
        measurements = [
            (tuple(rate * score / 2500 for rate in reference_rates), score)
            for score in (650, 1100, 1500, 2000, 2500, 3750)
        ]
        constants = fit(measurements)
        for actual, expected in zip(constants, reference_rates):
            self.assertAlmostEqual(actual, expected)
        for rates, score in measurements:
            self.assertAlmostEqual(predict(rates, constants), score)

    def test_fit_minimizes_aggregate_log_error(self):
        observations = [((30, 20, 10, 20, 50, 10), 800), ((90, 50, 10, 40, 96, 18), 3200)]
        constants = fit(observations)
        self.assertAlmostEqual(sum(math.log(predict(rates, constants) / score)
                                   for rates, score in observations), 0.0)

    def test_minimum_moves_only_the_common_scale(self):
        rates = (30, 20, 10, 20, 50, 10)
        anchors = fit([(rates, 2500)])
        recalibrated = apply_minimum(anchors, rates, 3600)
        self.assertEqual(anchors, apply_minimum(anchors, rates, 2000))
        for score in predict_scores(rates, recalibrated):
            self.assertAlmostEqual(score, 3600)
        for anchor, updated in zip(anchors, recalibrated):
            self.assertAlmostEqual(updated / anchor, 2500 / 3600)
        with self.assertRaisesRegex(ValueError, "positive"):
            apply_minimum(anchors, rates, -1)

    def test_reject_legacy_partial_and_unoptimized_reports(self):
        report = {"suite_revision": 10, "cpu": {
            "score_scale": "native_index", "method": {"optimization_level": "3"},
            "kernels": [{"id": kernel, "single_ops_per_sec": 100} for kernel in KERNEL_IDS],
        }}
        self.assertEqual(read_rates(report), (100,) * 6)
        report["cpu"]["kernels"].pop()
        with self.assertRaisesRegex(ValueError, "six kernels"):
            read_rates(report)
        report["cpu"]["method"]["optimization_level"] = "0"
        with self.assertRaisesRegex(ValueError, "optimized"):
            read_rates(report)
        report["suite_revision"] = 9
        with self.assertRaisesRegex(ValueError, "suite revision"):
            read_rates(report)
        with self.assertRaisesRegex(ValueError, "positive"):
            fit([((1,) * 6, 0)])
