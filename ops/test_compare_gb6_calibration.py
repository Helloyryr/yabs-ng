import json
from pathlib import Path
import tempfile
import unittest

from compare_gb6_calibration import KERNELS_BY_REVISION, calibration_row, collect, markdown, read_geekbench


def fixture(revision, arch, model):
    return {
        "suite_revision": revision, "envelope": {"arch": arch},
        "system": {"cpu": {"model_name": model}},
        "cpu": {
            "score_scale": "native_index",
            "score_label": f"Native v{revision - 8} · {'NEON' if arch == 'aarch64' else 'AVX2+FMA'}",
            "method": {"native_kernel": "neon" if arch == "aarch64" else "avx2_fma"},
            "single_core_score": 1500.0, "multi_core_score": 4800.0,
            "subscores": {"int_single": 1400, "int_multi": 4600, "fp_single": 1600, "fp_multi": 5000,
                          **({"ai_single": 1730, "ai_multi": 5400} if revision == 11 else {})},
            "kernels": [{"id": name, "single_ops_per_sec": 200.0 + i}
                        for i, name in enumerate(KERNELS_BY_REVISION[revision])],
        },
        "verdict": {"final_title": "Stable", "scorecard": {"cpu": {"grade": "A", "health": "pass"}}},
    }


class CalibrationTest(unittest.TestCase):
    def test_three_platforms_combine_v2_and_v3_with_optional_geekbench(self):
        cases = [
            ("linux-x86_64", 10, "x86_64", "AMD EPYC", True),
            ("linux-aarch64", 11, "aarch64", "Neoverse", True),
            ("macos-arm64", 11, "aarch64", "Apple <M4> | Pro", False),
        ]
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for platform, revision, arch, model, gb6 in cases:
                artifact = root / f"calibration-{platform}"
                artifact.mkdir()
                (artifact / "native.json").write_text(json.dumps(fixture(revision, arch, model)))
                if gb6:
                    (artifact / "gb6.txt").write_text(
                        "Geekbench 6.7.1 Tryout\nBenchmark Summary\n"
                        "  Single-Core Score                2000\n"
                        "  Multi-Core Score:                6000\n"
                    )
            rows = collect(root)
        self.assertEqual([row["platform"] for row in rows], sorted(case[0] for case in cases))
        self.assertEqual([len(row["kernels"]) for row in rows], [8, 6, 8])
        self.assertEqual(rows[0]["native_over_gb6"], {"single": 0.75, "multi": 0.8})
        self.assertIsNone(rows[-1]["native_over_gb6"])
        self.assertIsNone(rows[-1]["geekbench6"])
        text = markdown(rows, ["linux-other"])
        self.assertIn("0.750×", text)
        self.assertIn("0.800×", text)
        self.assertIn("Apple &lt;M4&gt; &#124; Pro", text)
        self.assertIn("| ai_int8_gemm | 206.0 | — | 206.0 |", text)
        self.assertIn("| vec_img_conv | 207.0 | — | 207.0 |", text)
        self.assertEqual(text.count("1730.0 / 5400.0"), 2)
        self.assertNotIn("ai_single", rows[1]["subscores"])
        self.assertEqual(rows[0]["subscores"]["ai_multi"], 5400)
        self.assertIn("Missing native reports for linux-other.", text)

    def test_native_only_summary_has_explicit_missing_scores(self):
        report = fixture(10, "aarch64", "Apple M4")
        del report["cpu"]["subscores"]
        row = calibration_row("macos-arm64", report)
        self.assertEqual(row["isa"], "neon")
        text = markdown([row])
        self.assertIn("| 1500.0 | 4800.0 | — | — | — | — | A · pass |", text)
        self.assertNotIn("ai_int8_gemm", text)
        self.assertIn("| macos-arm64 | — | — | — |", text)

    def test_rejects_incomplete_geekbench_and_unmeasured_native(self):
        report = fixture(11, "x86_64", "EPYC")
        report["cpu"]["subscores"].pop("ai_multi")
        with self.assertRaisesRegex(ValueError, "ai_multi"):
            calibration_row("linux-x86_64", report)
        with self.assertRaisesRegex(ValueError, "complete CPU score pair"):
            read_geekbench("Single-Core Score 15")
        report = fixture(11, "aarch64", "Apple M4")
        report["cpu"]["kernels"].pop()
        with self.assertRaisesRegex(ValueError, "complete Native"):
            calibration_row("macos-arm64", report)
        report = fixture(10, "x86_64", "AMD EPYC")
        report["cpu"]["multi_core_score"] = float("nan")
        with self.assertRaisesRegex(ValueError, "positive and finite"):
            calibration_row("linux-x86_64", report)


if __name__ == "__main__":
    unittest.main()
