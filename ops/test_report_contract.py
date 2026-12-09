"""Regression checks for writer-only field declaration enforcement."""
import copy
import unittest
from pathlib import Path

from jsonschema import Draft7Validator
from verify_report_contract import check_declared_fields, read_json

ROOT = Path(__file__).resolve().parents[1]


class WriterContractTest(unittest.TestCase):
    def setUp(self):
        self.schema = read_json(ROOT / "schema/yabs-report-1.schema.json")
        self.report = read_json(ROOT / "schema/fixtures/macos-arm64.json")

    def test_readers_accept_extensions_but_writers_require_declarations(self):
        for key, parent in [
            ("experimental", lambda report: report),
            ("bonus_score", lambda report: report["cpu"]),
            ("cpu_trial_id", lambda report: report["cpu"]["method"]),
            ("extra_note", lambda report: report["stability"]["freq_drop_pct"]),
        ]:
            with self.subTest(key=key):
                report = copy.deepcopy(self.report)
                parent(report)[key] = "field from a future writer"
                Draft7Validator(self.schema).validate(report)
                with self.assertRaisesRegex(ValueError, key):
                    check_declared_fields(report, self.schema)


if __name__ == "__main__":
    unittest.main()
