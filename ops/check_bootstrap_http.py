"""Serve a release fixture on an isolated Docker network and test the bootstrap."""

import argparse
from contextlib import ExitStack
from hashlib import sha256
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
from uuid import uuid4


CLIENT = r"""
command -v wget >/dev/null
if command -v curl >/dev/null; then
    echo "expected an image with wget and no curl" >&2
    exit 1
fi
export TMPDIR=/tmp YABS_TMPDIR=/tmp
export YABS_MIRROR=http://bootstrap-mock:8000/good
sh -x /run.sh --version > /var/tmp/version.log 2> /var/tmp/bootstrap.log
cat /var/tmp/version.log
grep -q 'yabs-ng ' /var/tmp/version.log
grep -q 'wget -qO' /var/tmp/bootstrap.log
grep -q 'workdir=/var/tmp/yabs-ng\.' /var/tmp/bootstrap.log
test -z "$(find /tmp /var/tmp -type d -name 'yabs-ng.*')"
echo 'PASS: noexec /tmp bypassed via /var/tmp; wget download and checksum verified'

export YABS_MIRROR=http://bootstrap-mock:8000/bad
if sh /run.sh --version > /var/tmp/version.log 2> /var/tmp/bootstrap.log; then
    echo "mismatched checksum was accepted" >&2
    exit 1
fi
grep -F 'SHA256 mismatch' /var/tmp/bootstrap.log
test ! -s /var/tmp/version.log
test -z "$(find /tmp /var/tmp -type d -name 'yabs-ng.*')"
echo 'PASS: SHA256 mismatch rejected; no downloaded files or directories remain'
"""


def docker(*args, **kwargs):
    return subprocess.run(["docker", *args], check=True, timeout=90, **kwargs)


def cleanup_docker(*args):
    subprocess.run(["docker", *args], check=False, timeout=20, stdout=subprocess.DEVNULL)


def serve_release(root, binary, target):
    name = f"yabs-ng-{target}"
    for case in ("good", "bad"):
        # YABS_MIRROR prefixes the original release URL.
        release = root / case / "https:" / "github.com/Helloyryr/yabs-ng/releases/latest/download"
        release.mkdir(parents=True)
        shutil.copyfile(binary, release / name)
        digest = sha256(binary.read_bytes()).hexdigest() if case == "good" else "0" * 64
        (release / "SHA256SUMS").write_text(f"{digest}  {name}\n", encoding="ascii")


def await_server(server):
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        probe = subprocess.run(
            ["docker", "exec", server, "python", "-c",
             "import socket; socket.create_connection(('127.0.0.1', 8000), 1).close()"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=5,
        )
        if probe.returncode == 0:
            return
        time.sleep(0.2)
    docker("logs", server)
    raise RuntimeError("mock release server did not start")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("target")
    parser.add_argument("images", nargs="+")
    args = parser.parse_args()
    bootstrap = Path(__file__).resolve().parents[1] / "run.sh"
    network = f"yabs-bootstrap-{uuid4().hex[:12]}"
    server = f"{network}-server"
    platform = "linux/amd64" if args.target.startswith("x86_64-") else "linux/arm64"
    with ExitStack() as stack:
        root = Path(stack.enter_context(tempfile.TemporaryDirectory(prefix="yabs-http-fixture-")))
        serve_release(root, args.binary, args.target)
        docker("network", "create", "--internal", network, stdout=subprocess.DEVNULL)
        stack.callback(cleanup_docker, "network", "rm", network)
        docker("run", "--detach", "--pull", "never", "--name", server,
               "--network", network, "--network-alias", "bootstrap-mock",
               "-v", f"{root}:/payload:ro", "python:3.12-alpine",
               "python", "-m", "http.server", "8000", "--directory", "/payload",
               stdout=subprocess.DEVNULL)
        stack.callback(cleanup_docker, "rm", "-f", server)
        await_server(server)
        for image in args.images:
            print(f"=== {image} ===", flush=True)
            docker("run", "--rm", "--pull", "never", "--platform", platform, "--network", network,
                   "--tmpfs", "/tmp:rw,noexec,nosuid,size=64m",
                   "--tmpfs", "/var/tmp:rw,exec,nosuid,size=64m",
                   "-v", f"{bootstrap}:/run.sh:ro", image, "sh", "-eu", "-c", CLIENT)


if __name__ == "__main__":
    main()
