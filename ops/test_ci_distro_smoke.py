from collections import Counter
from contextlib import redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

from ci_distro_smoke import DISTROS, INSTALL, legacy_command, run_group, slug_for
import ci_summary


class DistroSmokeTest(unittest.TestCase):
    def test_inventory_groups_are_balanced_and_output_paths_are_unique(self):
        self.assertEqual(Counter(group for _, _, group in DISTROS), {
            "deb": 5, "rpm-el": 5, "rpm-other": 5, "apk-arch": 4, "legacy-eol": 3,
        })
        self.assertEqual(len({slug_for(image) for image, _, _ in DISTROS}), 22)
        self.assertEqual(Counter(package for _, package, _ in DISTROS),
                         {"deb": 8, "rpm": 12, "apk": 1, "arch": 1})

    def test_legacy_uses_offline_packages_posix_bootstrap_and_blocks_uring(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / "yabs-ng-x86_64-unknown-linux-musl"
            binary.write_bytes(b"fixture")
            for package, install in (("rpm", "rpm -ivh --nodeps"), ("deb", "dpkg -i")):
                binary.chmod(0o644)
                options, script = legacy_command(package, root, root)
                self.assertEqual(binary.stat().st_mode & 0o777, 0o755)
                self.assertIn(install, script)
                self.assertIn('/bin/sh /run.sh --offline-bin "$STATIC_BINARY" --sha256', script)
                self.assertIn('test "${installed%% *}" = "$STATIC_SHA256"', script)
                self.assertIn("--width 88", script)
                self.assertIn("if command -v fio >/dev/null; then exit 1; fi", script)
                self.assertIn(f"seccomp={root / 'seccomp.json'}", options)
                blocked = json.loads((root / "seccomp.json").read_text())["syscalls"][0]
                self.assertEqual(blocked["action"], "SCMP_ACT_ERRNO")
                self.assertIn("io_uring_setup", blocked["names"])

    def test_group_continues_after_pull_and_container_failures(self):
        def stub_run(command, log):
            log.write_text("mock command log\n", encoding="utf-8")
            if command[0] != "docker":
                return 125 if command[-1] == "ubuntu:22.04" else 0
            self.assertIn(INSTALL["deb"], command[-3])
            return 9 if command[-1] == "ubuntu:24.04" else 0

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            with patch("ci_distro_smoke.logged_run", side_effect=stub_run) as run, redirect_stdout(io.StringIO()):
                self.assertEqual(run_group("deb", root / "dist", root / "group"), 1)
            self.assertEqual(run.call_count, 9)
            metadata = {
                meta["image"]: meta
                for path in (root / "group").rglob("meta.json")
                for meta in [json.loads(path.read_text())]
            }
            self.assertEqual(len(metadata), 5)
            self.assertEqual(metadata["ubuntu:22.04"]["failed_stage"], "image_pull")
            self.assertEqual(metadata["ubuntu:24.04"]["failed_stage"], "container")
            self.assertEqual(metadata["debian:12"]["exit_code"], 0)
            self.assertIn("--audit --offline", run.call_args_list[2].args[0][-3])

    def test_nested_artifacts_keep_all_rows_and_raw_reports(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            raw = {"marker": "untouched raw report", "cpu": {"single_core_score": 345.6}}
            for image, package, group in DISTROS:
                out = root / "input" / f"ci-result-{group}" / slug_for(image)
                out.mkdir(parents=True)
                (out / "meta.json").write_text(json.dumps({"image": image, "pkg": package, "exit_code": 0}))
                (out / "report.json").write_text(json.dumps(raw))
                (out / "terminal.txt").write_text(f"Terminal output for {image}\n")
                if image == "ubuntu:24.04":
                    (out / "audit.txt").write_text("Ubuntu Audit output\n")

            argv = ["ci_summary.py", "--input-dir", str(root / "input"), "--out-dir", str(root / "out"),
                    "--version", "0.9.2", "--ref-name", "main", "--sha", "0123456789", "--require-all"]
            with patch.object(sys, "argv", argv):
                ci_summary.main()
            summary = (root / "out" / "summary.md").read_text()
            result = json.loads((root / "out" / "results.json").read_text())
            images = [image for image, _, _ in DISTROS]
            self.assertEqual([row["image"] for row in result["summary_rows"]], images)
            self.assertEqual([report["report"] for report in result["reports"]], [raw] * 22)
            self.assertEqual(summary.count("<details>"), 22)
            self.assertIn("Ubuntu Audit output", summary)
            self.assertIn("`22/22`", summary)
            self.assertIn("centos:7", summary)

            (root / "input" / "ci-result-deb" / "debian-12" / "meta.json").unlink()
            with patch.object(sys, "argv", argv), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as fail:
                ci_summary.main()
            self.assertEqual(fail.exception.code, 1)
            summary = (root / "out" / "summary.md").read_text()
            self.assertEqual(summary.count("<details>"), 22)
            self.assertIn("| MISSING | `debian:12`", summary)


if __name__ == "__main__":
    unittest.main()
