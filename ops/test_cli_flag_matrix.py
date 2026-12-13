#!/usr/bin/env python3
"""Exercise one CLI group against a built binary. Run B/C with only loopback available."""

import argparse
from collections import Counter
from contextlib import contextmanager, suppress
import gzip
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import socket
import struct
import subprocess
import tempfile
from threading import Thread
import time

from check_bootstrap_http import serve_release
from verify_report_contract import (
    Draft7Validator, check_declared_fields, calibrated_v3_contract, read_json, require, terminal_contract,
)

ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-unknown-linux-musl"
CPU_ONLY = ("--skip-disk", "--skip-mem")
NETWORK = ("--net", "--no-auto-install", "--max-duration", "55", *CPU_ONLY, "--cpu-secs", "2")
SHARE_ID = "MockShare01"
DELETE_TOKEN = "matrix-delete-secret".ljust(43, "_")
CORE_REGIONS = ("EU-West", "US-East", "AP-East", "US-West")


class Matrix:
    def __init__(self, binary, out):
        self.binary = binary
        self.out = out
        self.out.mkdir(parents=True, exist_ok=True)
        self.schema = read_json(ROOT / "schema/yabs-report-1.schema.json")
        self.validator = Draft7Validator(self.schema)
        self.env = {
            key: value for key, value in os.environ.items()
            if not key.startswith("YABS_") and not key.lower().endswith("_proxy")
        }
        self.env.update(LC_ALL="C.UTF-8", NO_PROXY="*")

    def invoke(self, command, cwd, env, timeout):
        result = subprocess.run(command, cwd=cwd, env=self.env | env, capture_output=True,
                                text=True, encoding="utf-8", timeout=timeout, check=False)
        (cwd / "stdout.txt").write_text(result.stdout, encoding="utf-8")
        (cwd / "stderr.txt").write_text(result.stderr, encoding="utf-8")
        print(f"{cwd.name}: exit {result.returncode}", flush=True)
        return result

    def export_reports(self, out):
        for case in self.out.iterdir():
            if case.is_symlink() or not case.is_dir() or not (case / "stdout.txt").exists():
                continue
            destination = out / case.name
            destination.mkdir()
            for name in ("stdout.txt", "stderr.txt", "report.json"):
                source = case / name
                if name == "report.json" and not source.exists():
                    continue
                require(source.is_file() and not source.is_symlink(), f"invalid artifact: {source}")
                data = source.read_bytes()
                require(DELETE_TOKEN.encode() not in data, f"token leaked into {source}")
                (destination / name).write_bytes(data)

    def validate(self, report):
        self.validator.validate(report)
        check_declared_fields(report, self.schema)
        calibrated_v3_contract(report)
        require(report["schema_version"] == "1.4.0", "unexpected writer schema")
        return report

    def run(self, case, flags, *, width=88, env=None, bootstrap=False):
        cwd = self.out / case
        cwd.mkdir()
        command = ["sh", str(ROOT / "run.sh")] if bootstrap else [str(self.binary), "run"]
        result = self.invoke(
            [*command, *flags, "--color", "never", "--width", str(width), "--json-out", "report.json"],
            cwd, env or {}, 85,
        )
        require(result.returncode == 0, f"{case}: expected exit 0, got {result.returncode}\n{result.stderr}")
        terminal_contract(cwd / "stdout.txt", width)
        return self.validate(read_json(cwd / "report.json")), result, cwd

    def rejected(self, case, command, expected, env=None):
        cwd = self.out / case
        cwd.mkdir()
        result = self.invoke(command, cwd, env or {}, 8)
        require(result.returncode != 0 and not result.stdout
                and all(fragment in result.stderr for fragment in expected),
                f"{case}: unexpected output, exit {result.returncode}\n{result.stderr}")


def mode(report, prefix):
    require(report["envelope"]["run_profile"].startswith(prefix), f"missing {prefix} profile")


def offline(report):
    require(report["network"]["offline_skipped"] and not report["network"]["nodes"],
            "offline benchmark ran network probes")
    require("manifest_source" not in report["network"], "offline benchmark selected a regional manifest")


def group_a(matrix):
    report, result, cwd = matrix.run(
        "quick-50", ("--quick", "--audit", "--offline", "--no-upload", *CPU_ONLY),
        width=50, env={"YABS_WIDTH": "88"},
    )
    mode(report, "Quick")
    offline(report)
    require("─" * 50 in result.stdout.splitlines(), "50-column compact banner missing")
    require(not report["disk"]["blocks"] and report["memory"] is None, "skip flags ignored")
    require(not list(cwd.glob("yabs-ng-*")), "Quick produced automatic artifacts")

    report, result, cwd = matrix.run(
        "full-disk-88",
        ("--full", "--cpu-secs", "4", "--offline", "--no-upload", "--skip-mem",
         "--force-native-disk", "--disk-mb", "32", "--disk-dir", ".", "--audit"),
    )
    mode(report, "Full")
    offline(report)
    require(4000 <= report["cpu"]["method"]["multi_window_ms"] < 6000, "Full CPU override ignored")
    require("Total (IOPS)" in result.stdout, "88-column disk totals missing")
    disk = report["disk"]
    require([block["block_size"] for block in disk["blocks"]] == ["4K", "64K", "512K", "1M"]
            and disk["engine"].startswith("native-"), "native disk did not measure all blocks")
    require(len(list(cwd.glob("yabs-ng-*.html"))) == 1 and len(list(cwd.glob("yabs-ng-*.md"))) == 1,
            "Full did not generate HTML and Markdown")
    html = next(cwd.glob("yabs-ng-*.html")).read_text()
    require("Total (IOPS)" in html, "HTML disk totals missing")
    require(all(kernel["id"] in html for kernel in report["cpu"]["kernels"])
            and " · AI " in html, "HTML missing Native v3 kernels or AI subscores")
    require(not any(p.is_dir() for p in cwd.iterdir()), "disk workload files were left behind")

    report, result, _ = matrix.run(
        "soak-window", ("--soak", "--offline", "--no-upload", "--skip-disk", "--skip-mem", "--cpu-secs", "6"),
    )
    mode(report, "Soak")
    offline(report)
    window = report["cpu"]["method"]["multi_window_ms"]
    require("[Soak]" in result.stdout and "CPU Windows" in result.stdout
            and f"measured {window / 1000:.1f}s" in result.stdout and 6000 <= window < 10000,
            "Soak badge or actual observation window missing")


@contextmanager
def iperf_server():
    iperf = shutil.which("iperf3")
    require(iperf, "group B needs a real iperf3 server")
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    server = subprocess.Popen([iperf, "-s", "-B", "127.0.0.1", "-p", str(port)],
                              stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    try:
        for _ in range(100):
            if server.poll() is not None:
                raise RuntimeError(f"iperf3 server exited: {server.stderr.read().decode()}")
            with suppress(OSError), socket.create_connection(("127.0.0.1", port), 0.1):
                break
            time.sleep(0.02)
        else:
            raise RuntimeError("local iperf3 server did not start")
        yield Path(iperf), port
    finally:
        if server.poll() is None:
            server.terminate()
        try:
            server.communicate(timeout=5)
        except subprocess.TimeoutExpired:
            server.kill()
            server.communicate()


def iperf_node(host, port, region="Loopback"):
    return {"region": region, "provider": "Matrix", "protocol": "iperf3", "host": host, "port": port}


class Loopback(ThreadingHTTPServer):
    def __init__(self):
        self.requests = Counter()
        self.routes = {}
        self.uploads = []
        super().__init__(("127.0.0.1", 0), Handler)
        self.url = f"http://127.0.0.1:{self.server_port}"

    def manifest(self, path, nodes):
        self.routes[path] = (200, json.dumps({"version": 1, "nodes": nodes}).encode())


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def respond(self, status, body=b""):
        with suppress(BrokenPipeError, ConnectionResetError):
            self.send_response(status)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    def do_GET(self):
        self.server.requests[self.path] += 1
        if self.path == "/slow-manifest":
            time.sleep(2.5)
            self.respond(*self.server.routes["/remote"])
        else:
            self.respond(*self.server.routes.get(self.path, (404, b"")))

    def do_POST(self):
        self.server.requests[self.path] += 1
        body = self.rfile.read(int(self.headers["Content-Length"]))
        if self.path == "/http-up":
            self.respond(200 if body else 400)
        elif self.path == "/api/v1/reports" and self.headers.get("Content-Encoding") == "gzip":
            self.server.uploads.append(json.loads(gzip.decompress(body)))
            self.respond(201, json.dumps({"id": SHARE_ID, "url": f"{self.server.url}/s/{SHARE_ID}",
                                          "delete_token": DELETE_TOKEN}).encode())
        else:
            self.respond(400)


@contextmanager
def loopback_http():
    with Loopback() as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield server
        finally:
            server.shutdown()
            thread.join()


def assert_transfer(report, engine):
    nodes = [node for node in report["network"]["nodes"] if node["engine"] == engine]
    require(len(nodes) == 1, f"expected one {engine} transfer: {report['network']}")
    node = nodes[0]
    require(node["status"] == "ok" and node["ip_family"] == "ipv4"
            and node["send_mbps"] > 0 and node["recv_mbps"] > 0, f"bad loopback transfer: {node}")
    return node


def group_b(matrix):
    system_dirs = ("/usr/sbin", "/usr/bin", "/sbin", "/bin", "/usr/local/bin", "/opt/homebrew/bin")
    require(not any((Path(path) / "iperf3").is_file() for path in system_dirs),
            "group B needs iperf3 on PATH outside system bin directories to simulate a missing tool")
    with iperf_server() as (iperf, port), loopback_http() as mock:
        url = mock.url
        tools = matrix.out / "tools"
        tools.mkdir()
        (tools / "iperf3").symlink_to(iperf)
        matrix.env["YABS_SHARE_ENDPOINT"] = url
        empty = matrix.out / "empty-tools"
        empty.mkdir()
        mock.routes["/http-down"] = (200, bytes(512 * 1024))
        custom = (iperf_node("127.0.0.1", port),
                  {"region": "Local", "provider": "Matrix", "protocol": "http",
                   "url": url + "/http-down", "upload_url": url + "/http-up"})
        mock.manifest("/custom", custom)
        mock.manifest("/http-only", custom[1:])
        mock.manifest("/remote", [iperf_node(f"{region.lower()}.matrix.example.test", port, region)
                                   for region in CORE_REGIONS])

        report, result, cwd = matrix.run(
            "share-custom", (*NETWORK, "--net-manifest", url + "/custom", "--share-endpoint", url,
                             "--html-out", "report.html", "--md-out", "report.md"),
            env={"PATH": str(tools)}, width=50,
        )
        require(mock.requests["/custom"] == 1, "explicit HTTP manifest not fetched")
        require(report["network"]["manifest_source"] == "custom", "custom source missing")
        assert_transfer(report, "iperf3")
        assert_transfer(report, "http")
        require(len(mock.uploads) == 1, "expected one gzip share upload")
        matrix.validate(mock.uploads[0]["report"])
        require(mock.uploads[0]["terminal_view"]["width"] == 88, "shared view width changed")
        require(DELETE_TOKEN not in json.dumps(mock.uploads[0]), "token present in shared report")
        for path in ("stdout.txt", "stderr.txt", "report.json", "report.html", "report.md"):
            require(DELETE_TOKEN not in (cwd / path).read_text(), f"token leaked into {path}")
        tokens = list(cwd.glob("*.delete-token"))
        require(len(tokens) == 1 and tokens[0].read_text() == DELETE_TOKEN + "\n"
                and tokens[0].stat().st_mode & 0o777 == 0o600, "token missing or not private")
        require("Share URL" in result.stdout and "Delete token" in result.stdout
                and tokens[0].name in result.stdout, "share status missing")

        for name, path, flags, extra, count, source in (
            ("accepted", "/remote", (), {}, 1, "remote"),
            ("404", "/missing", (), {}, 1, "builtin"),
            ("timeout", "/slow-manifest", (), {}, 1, "builtin"),
            ("disabled-flag", "/remote", ("--no-remote-manifest",), {}, 0, "builtin"),
            ("disabled-env", "/remote", (), {"YABS_NO_REMOTE_MANIFEST": "1"}, 0, "builtin"),
            ("http-only", "/remote", (), {"PATH": str(empty)}, 0, None),
        ):
            before = mock.requests[path]
            report, result, _ = matrix.run(
                f"remote-{name}", (*NETWORK, "--no-upload", "--audit", *flags),
                env={"PATH": str(tools), "YABS_NET_MANIFEST_URL": url + path, **extra},
            )
            require(mock.requests[path] - before == count, f"{name}: wrong manifest request count")
            network = report["network"]
            require(network.get("manifest_source") == source, f"{name}: unexpected manifest source")
            if source == "remote":
                require([node["region"] for node in network["nodes"] if node["engine"] == "iperf3"]
                        == list(CORE_REGIONS), "remote mirror order was not applied")
            if source is None:
                require("Regional tests skipped" in network["note"] and "Manifest " not in result.stdout,
                        "missing iperf3 run reported a regional manifest")

        before = mock.requests["/remote"]
        report, result, _ = matrix.run(
            "http-only-loopback",
            (*NETWORK, "--no-upload", "--audit", "--net-manifest", url + "/http-only"),
            env={"PATH": str(empty), "YABS_NET_MANIFEST_URL": url + "/remote"},
        )
        assert_transfer(report, "http")
        require(mock.requests["/remote"] == before and "manifest_source" not in report["network"]
                and "Net-HTTP(S)" in result.stdout and "Manifest " not in result.stdout,
                "pure HTTP selected or reported a regional manifest")

        # Hide the real tool from PATH. The downloaded ELF fixture can only
        # pass the measurement if --version and both transfers actually run.
        artifact = matrix.out / "mock-static-iperf3"
        subprocess.run(["cc", "-O2", "-static", "-o", str(artifact),
                        str(ROOT / "crates/yabs-cli/tests/fixtures/mock_iperf3.c")],
                       check=True, timeout=30)
        payload = artifact.read_bytes()
        digest = sha256(payload).hexdigest()
        mock.routes["/iperf3"] = (200, payload)
        mock.manifest("/static-regions", custom[:1])
        tmp = matrix.out / "private-downloads"
        tmp.mkdir()
        marker = matrix.out / "static-executed.txt"
        report, _, _ = matrix.run(
            "fetch-tools", (*NETWORK, "--no-upload", "--fetch-tools", "--net-manifest", url + "/static-regions"),
            env={"PATH": str(empty), "TMPDIR": str(tmp), "YABS_TEST_IPERF3_MARKER": str(marker),
                 "YABS_IPERF3_URL": url + "/iperf3", "YABS_IPERF3_SHA256": digest},
        )
        require(mock.requests["/iperf3"] == 1, "static tool download missing")
        require(report["envelope"]["external_tools"] == [
            {"name": "iperf3", "source": "fetched-static", "verified": True, "sha256": digest},
        ], "static tool provenance missing")
        node = assert_transfer(report, "iperf3")
        fetched, permissions, _ = marker.read_text().splitlines()
        require(node["send_mbps"] == node["recv_mbps"] == 420
                and permissions == "700" and Path(fetched).is_relative_to(tmp)
                and not any(tmp.iterdir()), "static fixture did not execute privately and clean up")
        require(mock.requests["/api/v1/reports"] == 1, "--no-upload sent another share request")


def group_c(matrix):
    for name, flags, errors in (
        ("quick-full", ["--quick", "--full"], ["--quick", "--full", "cannot be used"]),
        ("quick-soak", ["--quick", "--soak"], ["--quick", "--soak", "cannot be used"]),
        ("full-soak", ["--full", "--soak"], ["--full", "--soak", "cannot be used"]),
        ("zero-cpu", ["--cpu-secs", "0"], ["--cpu-secs", "invalid value"]),
        ("narrow-width", ["--width", "10"], ["--width", "invalid value"]),
    ):
        matrix.rejected(name, [str(matrix.binary), "run", *flags], errors)

    with tempfile.TemporaryDirectory(prefix="yabs-bootstrap-fixture-") as directory, loopback_http() as mock:
        root = Path(directory)
        serve_release(root, matrix.binary, TARGET)
        for path in root.rglob("*"):
            if path.is_file():
                # uris from the POSIX bootstrap contain the literal https://
                # release prefix, and the fixture builder normalizes that slash.
                url_path = "/" + path.relative_to(root).as_posix().replace("https:/", "https://")
                mock.routes[url_path] = (200, path.read_bytes())
        tmp = matrix.out / "bootstrap-tmp"
        tmp.mkdir()
        env = {"YABS_TMPDIR": str(tmp), "YABS_MIRROR": mock.url + "/good",
               "YABS_SHARE_ENDPOINT": mock.url}
        for flags, name in ((("--quick",), "Quick"), (("--soak", "--cpu-secs", "2"), "Soak")):
            report, _, _ = matrix.run(f"bootstrap-{name.lower()}",
                                      (*flags, "--offline", "--no-upload", *CPU_ONLY),
                                      bootstrap=True, env=env)
            mode(report, name)
            offline(report)
        matrix.rejected("bootstrap-bad-sha", ["sh", str(ROOT / "run.sh"), "--version"],
                        ["SHA256 mismatch"], env | {"YABS_MIRROR": mock.url + "/bad"})
        require(not mock.uploads and not any(tmp.iterdir()), "bootstrap uploaded or left temporary files")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--group", required=True, choices=("a", "b", "c"))
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if args.group in ("b", "c"):
        # Some kernels create dormant tunnel devices even in a fresh network
        # namespace. Only loopback may be administratively up.
        from fcntl import ioctl

        with socket.socket() as control:
            up = {
                name for _, name in socket.if_nameindex()
                if struct.unpack_from("=H", ioctl(control, 0x8913, struct.pack("16s24x", os.fsencode(name))), 16)[0] & 1
            }
        require(up == {"lo"},
                "run this group in an isolated Linux network namespace (loopback only)")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    # Keep tools, bootstrap files and private delete tokens outside the artifact tree.
    with tempfile.TemporaryDirectory(dir=out.parent, prefix="cli-private-") as work:
        matrix = Matrix(args.binary.resolve(), Path(work))
        try:
            {"a": group_a, "b": group_b, "c": group_c}[args.group](matrix)
        finally:
            matrix.export_reports(out)


if __name__ == "__main__":
    main()
