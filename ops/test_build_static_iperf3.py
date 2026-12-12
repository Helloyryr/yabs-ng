"""Offline checks for the static tool bundle's published metadata."""
import hashlib
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest


SCRIPT = Path(__file__).with_name("build_static_iperf3.sh")


class StaticToolBundleTest(unittest.TestCase):
    def test_manifest_and_sums_match_both_archives_and_are_reproducible(self):
        with TemporaryDirectory() as tmp:
            directory = Path(tmp)
            for arch in ("x86_64", "aarch64"):
                (directory / f"iperf3-{arch}-unknown-linux-musl").write_bytes(arch.encode())
            args = ["sh", str(SCRIPT), "manifest", tmp, "https://example.com/assets/"]
            subprocess.run(args, check=True)
            manifest = directory / "tools-manifest-v1.json"
            sums = directory / "SHA256SUMS"
            original = manifest.read_bytes(), sums.read_bytes()
            subprocess.run(args, check=True)
            self.assertEqual(original, (manifest.read_bytes(), sums.read_bytes()))
            payload = json.loads(original[0])
            self.assertEqual(payload["schema_version"], 1)
            self.assertEqual([entry["arch"] for entry in payload["components"]], ["x86_64", "aarch64"])
            for entry in payload["components"]:
                name = f"iperf3-{entry['arch']}-unknown-linux-musl"
                data = (directory / name).read_bytes()
                self.assertEqual(entry["url"], f"https://example.com/assets/{name}")
                self.assertEqual(entry["name"], "iperf3")
                self.assertEqual(entry["sha256"], hashlib.sha256(data).hexdigest())
                self.assertEqual(entry["size_bytes"], len(data))
                self.assertIn(f"{entry['sha256']}  {name}\n".encode(), original[1])

    def test_manifest_requires_a_complete_bundle_and_a_valid_https_base(self):
        with TemporaryDirectory() as tmp:
            directory = Path(tmp)
            (directory / "iperf3-x86_64-unknown-linux-musl").write_bytes(b"fixture")
            for base in ("http://example.com", "https://user@example.com", "https://example.com/?key=x"):
                result = subprocess.run(["sh", str(SCRIPT), "manifest", tmp, base], capture_output=True)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(b"asset base must be an HTTPS directory", result.stderr)
            result = subprocess.run(["sh", str(SCRIPT), "manifest", tmp, "https://example.com"], capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertFalse((directory / "tools-manifest-v1.json").exists())


if __name__ == "__main__":
    unittest.main()
