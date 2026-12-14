"""Offline protocol, streak and manifest CLI tests."""
import contextlib
import io
import json
from pathlib import Path
import socket
import tempfile
import threading
import unittest
from unittest.mock import patch

import manifest_health as health


def node(host):
    return dict(region="US-West", provider="Test", host=host, protocol="iperf3",
                port=5201, port_max=5202)


class ManifestHealthTest(unittest.TestCase):
    def test_control_reply_requires_more_than_tcp_connect(self):
        for reply, expected in [(b"\x09", "ok"), (b"\xff", "busy"), (b"X", "bad_handshake"),
                                (b"", "bad_handshake")]:
            with socket.socket() as server:
                server.bind(("127.0.0.1", 0))
                server.listen()
                server.settimeout(3)
                received = []

                def respond():
                    with server.accept()[0] as peer:
                        peer.settimeout(2)
                        received.append(peer.makefile("rb").read(37))
                        peer.sendall(reply)

                thread = threading.Thread(target=respond)
                thread.start()
                result = health.handshake(*server.getsockname())
                thread.join()
                self.assertRegex(received[0], rb"^[a-f0-9]{36}\x00$")
                self.assertTrue(result["tcp"])
                self.assertEqual(result["status"], expected)

    def test_probe_each_stack_and_port_pin_only_public_addresses(self):
        def resolve(host, port, family, kind):
            ip = "8.8.8.8" if family == socket.AF_INET else "2606:4700:4700::1111"
            return [(family, kind, 0, "", (ip, 0))]

        with patch.object(socket, "getaddrinfo", side_effect=resolve), \
             patch.object(health, "handshake", return_value={"status": "ok"}) as probe:
            rows = health.inspect_node(node("a.example"))
            self.assertEqual([r["family"] for r in rows], ["ipv4", "ipv4", "ipv6", "ipv6"])
            self.assertEqual([c.args[1] for c in probe.call_args_list], [5201, 5202] * 2)
            self.assertEqual(str(probe.call_args.args[0]), "2606:4700:4700::1111")
        with patch.object(socket, "getaddrinfo", return_value=[(0, 0, 0, "", ("127.0.0.1", 0))]), \
             patch.object(health, "handshake") as probe:
            result = health.inspect_node(dict(node("blocked.example"), ipv6=False))
            self.assertEqual(result, [{"family": "ipv4", "status": "non_public"}])
            probe.assert_not_called()

    def test_mixed_catalog_ignores_non_iperf_targets(self):
        http = dict(protocol="https", url="https://example.org", region="Global", provider="Test")
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "catalog"
            path.write_text(json.dumps(dict(version=1, nodes=[http, node("a.example")])))
            self.assertEqual(health.read_manifest(str(path))["nodes"], [node("a.example")])
            path.write_text(json.dumps(dict(version=1, nodes=[http])))
            with self.assertRaisesRegex(ValueError, "no iperf3"):
                health.read_manifest(str(path))

    def test_cli_streak_recovery_busy_rate_and_region_guard(self):
        data = dict(version=1, nodes=[node("a.example"), node("b.example")])
        observations = {"a.example": ["timeout"], "b.example": ["busy", "ok"]}

        def inspect(n):
            return [dict(family="ipv4", status=s) for s in observations[n["host"]]]

        with tempfile.TemporaryDirectory() as root, patch.object(health, "inspect_node", side_effect=inspect) as probe:
            source, output, filtered = [Path(root) / f for f in ("manifest", "report", "candidate")]
            source.write_text(json.dumps(data))

            def run(*extra):
                args = ["audit", "--manifest", str(source), "--json-out", str(output),
                        "--filtered-out", str(filtered), *extra]
                with patch("sys.argv", args), contextlib.redirect_stdout(io.StringIO()) as stdout:
                    health.main()
                return stdout.getvalue()

            run("--dry-run")
            probe.assert_not_called()
            self.assertFalse(filtered.exists())
            self.assertNotIn("WARNING", run())
            self.assertEqual(json.loads(output.read_text())["results"][1]["busy_pct"], 50)
            self.assertEqual(json.loads(filtered.read_text())["nodes"], data["nodes"][1:])
            observations["b.example"] = ["busy"]
            self.assertIn("WARNING", run("--previous", str(output)))
            self.assertEqual(json.loads(output.read_text())["results"][1]["failures"], 0)
            observations["b.example"] = ["bad_handshake"]
            run("--previous", str(output))
            self.assertEqual(json.loads(filtered.read_text()), data)
            observations["a.example"] = ["ok"]
            observations["b.example"] = ["ENETUNREACH"]
            self.assertNotIn("WARNING", run("--previous", str(output)))
            rows = json.loads(output.read_text())["results"]
            self.assertEqual([r["failures"] for r in rows], [0, 1])
            self.assertEqual(json.loads(source.read_text()), data)
            for changes in ({"port_max": 5200}, {"port_max": 65535}, {"host": "localhost"}):
                data["nodes"][0] = dict(node("a.example"), **changes)
                source.write_text(json.dumps(data))
                with self.assertRaises(ValueError):
                    run("--dry-run")
