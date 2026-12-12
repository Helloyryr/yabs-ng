import contextlib
import copy
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from render_full_matrix_summary import ARTIFACT_PREFIX, LIVE_CASES, plan, summarize


FIXTURE = Path(__file__).resolve().parents[1] / "schema/fixtures/linux-kvm.json"


class FullMatrixPlanTest(unittest.TestCase):
    def test_default_matrix_is_offline_with_eleven_distinct_scenarios(self):
        cases = plan()
        self.assertEqual(len({case["scenario"] for case in cases}), 11)
        self.assertEqual(len(cases), 11)
        self.assertFalse(any(case["live_net"] for case in cases))
        arm = [case for case in cases if case["runner"] == "ubuntu-24.04-arm"]
        self.assertEqual({(case["arch"], case["package"]) for case in arm}, {("aarch64", "deb"), ("aarch64", "apk")})
        narrow = next(case for case in cases if case["variant"] == "nonroot-narrow")
        self.assertEqual((narrow["width"], narrow["uid"]), (50, 1000))

    def test_inputs_extend_the_matrix_and_only_two_cases_use_public_network(self):
        cases = plan(include_live_net=True, include_extended_distros=True)
        self.assertEqual(len(cases), 17)
        self.assertEqual({case["scenario"] for case in cases if case["live_net"]}, LIVE_CASES)
        self.assertTrue(all(not case["live_net"] for case in plan(include_extended_distros=True)))


class FullMatrixSummaryTest(unittest.TestCase):
    def setUp(self):
        scratch = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.source = scratch / "results"
        self.bundle = scratch / "bundle"
        self.step_summary = scratch / "step-summary"
        self.case = next(case for case in plan() if case["scenario"] == "ubuntu-2404-mixed")
        self.path = self.source / f"{ARTIFACT_PREFIX}{self.case['scenario']}"
        self.path.mkdir(parents=True)
        self.report = json.loads(FIXTURE.read_text(encoding="utf-8"))
        self.report.update(schema_version="1.4.0", suite_revision=10)
        self.report["system"]["arch"] = self.report["envelope"]["arch"] = "x86_64"
        self.report["cpu"]["method"].update(optimization_level="3", native_kernel="avx2_fma")
        self.report["network"].update(offline_skipped=True, nodes=[], iperf3_used=False)
        self.report["envelope"]["external_tools"] = [
            dict(name="fio", source="local-path", sha256="a" * 64, verified=True)
        ]
        for block in self.report["disk"]["blocks"]:
            block["access_pattern"] = "random"
        self.write_report()
        self.write("meta.json", json.dumps({**self.case, "exit_code": 0, "phase": "complete"}))
        self.write("uid.txt", "0\n")
        self.write("terminal.txt", "External Bins : fio (verified)\nLine with </pre><script>\nFinal line\n")
        self.write("report.html", "<html><body><svg></svg></body></html>\n")
        self.write("report.md", "# Audit report\n")

    def write(self, filename, text):
        (self.path / filename).write_text(text, encoding="utf-8")

    def write_report(self):
        self.write("report.json", json.dumps(self.report))

    def run_summary(self, cases=None):
        with patch.dict(os.environ, GITHUB_STEP_SUMMARY=str(self.step_summary)):
            with contextlib.redirect_stdout(io.StringIO()) as stdout:
                status = summarize(self.source, self.bundle, cases or [self.case])
        summary = self.step_summary.read_text(encoding="utf-8")
        self.assertEqual(summary, (self.bundle / "summary.md").read_text(encoding="utf-8"))
        return status, summary, stdout.getvalue()

    def test_valid_report_prints_the_table_and_bundles_full_escaped_terminal(self):
        status, summary, output = self.run_summary()
        self.assertEqual(status, 0, summary)
        self.assertIn("| Scenario | Image | Arch | Engine | SC | MC |", output)
        self.assertIn("1/1 scenarios passed", summary)
        self.assertIn("51800 / 51800 IOPS", output)
        self.assertIn("36.80 GB/s", output)
        self.assertIn("&lt;/pre&gt;&lt;script&gt;\nFinal line", summary)
        self.assertNotIn("<script>", summary)
        self.assertIn("<details>", summary)
        self.assertEqual((self.bundle / self.case["scenario"] / "report.html").read_bytes(),
                         (self.path / "report.html").read_bytes())

    def test_schema_and_missing_workloads_fail_the_gate_but_show_other_rows(self):
        del self.report["cpu"]["single_core_score"]
        self.write_report()
        missing = plan()[0]
        status, summary, output = self.run_summary([self.case, missing])
        self.assertEqual(status, 1)
        self.assertIn("Schema violation", summary)
        self.assertIn("single_core_score", summary)
        self.assertIn("MISSING", output)
        self.assertIn("No scenario artifact was uploaded", summary)
        self.assertIn("0/2 scenarios passed", summary)

    def test_wrong_version_invalid_html_and_unexecuted_fio_fail(self):
        valid = copy.deepcopy(self.report)
        for reason in ("expected Schema 1.4.0", "report.html is incomplete", "missing fio"):
            with self.subTest(reason=reason):
                self.report = copy.deepcopy(valid)
                self.write("report.html", "<html><body><svg></svg></body></html>")
                if reason == "expected Schema 1.4.0":
                    self.report["schema_version"] = "1.3.0"
                elif reason == "report.html is incomplete":
                    self.write("report.html", "<html><svg>")
                else:
                    self.report["envelope"]["external_tools"] = []
                self.write_report()
                status, summary, _ = self.run_summary()
                self.assertEqual(status, 1)
                self.assertIn(reason, summary)
                self.step_summary.unlink()

    def test_nonzero_case_keeps_terminal_and_fails_before_report_validation(self):
        self.write("meta.json", json.dumps({**self.case, "exit_code": 137, "phase": "benchmark"}))
        (self.path / "report.json").unlink()
        status, summary, output = self.run_summary()
        self.assertEqual(status, 1)
        self.assertIn("benchmark did not finish successfully (exit code 137)", summary)
        self.assertIn("Final line", summary)
        self.assertIn("FAIL", output)

    def test_missing_current_file_cannot_be_satisfied_by_the_previous_bundle(self):
        status, summary, _ = self.run_summary()
        self.assertEqual(status, 0, summary)
        self.step_summary.unlink()
        (self.path / "report.html").unlink()
        status, summary, _ = self.run_summary()
        self.assertEqual(status, 1)
        self.assertIn("missing report files: report.html", summary)


if __name__ == "__main__":
    unittest.main()
