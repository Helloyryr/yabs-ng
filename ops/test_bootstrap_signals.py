"""Exercise wrapper traps with signals delivered to the wrapper process only."""
import hashlib
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]


class BootstrapSignals(unittest.TestCase):
    def test_wrapper_forwards_interrupt_and_terminates(self):
        for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
            with self.subTest(signal=sig), tempfile.TemporaryDirectory() as root:
                tmp = Path(root)
                work = tmp / "work"
                work.mkdir()
                binary = tmp / "yabs-ng"
                binary.write_text(
                    '#!/bin/sh\nprintf "ready\\n" > "$YABS_TMPDIR/../ready"\nexec sleep 600\n'
                )
                digest = hashlib.sha256(binary.read_bytes()).hexdigest()
                process = subprocess.Popen(
                    ["sh", str(ROOT / "run.sh"), "--offline-bin", str(binary), "--sha256", digest],
                    env=dict(os.environ, YABS_TMPDIR=str(work)),
                    start_new_session=True,
                )
                try:
                    deadline = time.monotonic() + 5
                    while not (tmp / "ready").is_file():
                        self.assertIsNone(process.poll())
                        self.assertLess(time.monotonic(), deadline)
                        time.sleep(0.02)
                    process.send_signal(sig)
                    self.assertEqual(process.wait(timeout=3), 128 + sig)
                    self.assertEqual(list(work.iterdir()), [])
                finally:
                    if process.poll() is None:
                        os.killpg(process.pid, signal.SIGKILL)
                        process.wait()


if __name__ == "__main__":
    unittest.main()
