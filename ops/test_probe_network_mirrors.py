"""Offline checks for mirror coverage and the regional alert gate."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from net_health import endpoint_key, probe as probe_batches
from probe_network_mirrors import assess, exit_code, healthy_manifest, main, manifest_changed, render_summary


def mirror(region, provider):
    return {
        "region": region,
        "provider": provider,
        "protocol": "iperf3",
        "host": provider.lower() + ".example.test",
        "port": 5201,
        "port_max": 5209,
    }


def result(status):
    measured = status in {"ok", "partial"}
    return {
        "status": status,
        "port": 5202,
        "rtt_ms": 15.5 if measured or status == "busy" else None,
        "send_mbps": 440.0 if measured else None,
        "recv_mbps": 420.0 if status == "ok" else None,
    }


class MirrorHealthTest(unittest.TestCase):
    def test_manifest_orders_by_health_and_keeps_down_regions(self):
        groups = [
            ("EU-West", ["busy", "partial", "ok"]),
            ("US-West", ["timeout", "unreachable", "failed"]),
            ("US-East", ["ok", "ok", "unreachable"]),
            ("AP-East", ["unreachable", "ok"]),
        ]
        catalog = []
        records = {}
        for region, statuses in groups:
            for index, status in enumerate(statuses):
                node = mirror(region, str(index))
                catalog.append(node)
                records[endpoint_key(node)] = result(status)
        manifest, degraded = healthy_manifest(catalog, assess(catalog, records))
        self.assertEqual(manifest["version"], 1)
        self.assertEqual(degraded, ["US-West"])
        self.assertEqual([(node["region"], node["provider"]) for node in manifest["nodes"]], [
            ("EU-West", "2"), ("EU-West", "1"), ("EU-West", "0"),
            ("US-West", "0"), ("US-West", "1"), ("US-West", "2"),
            ("US-East", "0"), ("US-East", "1"), ("AP-East", "1"),
        ])
        self.assertTrue(all(node["port"] == 5201 and "rtt_ms" not in node and "status" not in node
                            for node in manifest["nodes"]))
        missing = [node for node in catalog if node["region"] != "AP-East"]
        with self.assertRaisesRegex(ValueError, "four core regions"):
            healthy_manifest(missing, assess(missing, records))
        catalog[0]["port_max"] = 5100
        with self.assertRaisesRegex(ValueError, "invalid public"):
            healthy_manifest(catalog, assess(catalog, records))

    def test_publication_changes_only_for_node_data_or_order(self):
        nodes = [mirror("EU-West", "first"), mirror("EU-West", "second")]
        manifest = {"version": 1, "nodes": nodes}
        self.assertFalse(manifest_changed({"generated_at": "yesterday", **manifest}, manifest))
        self.assertTrue(manifest_changed(None, manifest))
        self.assertTrue(manifest_changed({**manifest, "nodes": nodes[::-1]}, manifest))
        self.assertTrue(manifest_changed({**manifest, "nodes": [{**nodes[0], "port": 5203}, nodes[1]]}, manifest))

    def test_emit_manifest_when_strict_health_reports_a_down_region(self):
        nodes = [mirror(region, region) for region in ("EU-West", "US-West", "US-East", "AP-East")]
        records = {endpoint_key(node): result("ok" if i else "timeout") for i, node in enumerate(nodes)}
        with TemporaryDirectory() as directory:
            out = Path(directory)
            published = out / "mirrors-v1.json"
            summary = out / "summary.md"
            argv = ["probe_network_mirrors.py", "yabs-ng", directory, str(summary), "--emit-manifest", str(published)]
            with patch("sys.argv", argv), patch("probe_network_mirrors.subprocess.check_output",
                    return_value=json.dumps({"version": 1, "nodes": nodes})), \
                    patch("probe_network_mirrors.probe", return_value=records), patch("builtins.print"):
                self.assertEqual(main(), 1)
            self.assertEqual(json.loads(published.read_text(encoding="utf-8"))["nodes"], nodes)
            self.assertIn("retaining the built-in pool", summary.read_text(encoding="utf-8"))

    def test_health_and_strict_gate(self):
        expected = [
            (["ok", "ok"], "HEALTHY", 0),
            (["busy", "ok"], "DEGRADED", 0),
            (["unreachable", "ok"], "DEGRADED", 0),
            (["partial", "timeout"], "DEGRADED", 0),
            (["busy", "busy"], "DEGRADED", 0),
            (["busy", "failed"], "DEGRADED", 0),
            (["timeout", "unreachable", "failed"], "DOWN", 1),
            (["ConnectionRefused", "NodeUnreachable"], "DOWN", 1),
        ]
        for statuses, verdict, strict_exit in expected:
            with self.subTest(statuses=statuses):
                nodes = [mirror("EU-West", f"Mirror{i}") for i in range(len(statuses))]
                observed = {endpoint_key(node): result(status) for node, status in zip(nodes, statuses)}
                assessment = assess(nodes, observed)
                self.assertEqual(assessment["regions"], {"EU-West": verdict})
                self.assertEqual(exit_code(assessment, strict=True), strict_exit)
                self.assertEqual(exit_code(assessment, strict=False), 0)

    def test_any_down_region_trips_the_gate_and_every_mirror_is_listed(self):
        a = mirror("US-East", "Ok")
        b = mirror("US-East", "Busy")
        c = mirror("US-West", "Missing")
        assessment = assess([a, b, c], {endpoint_key(a): result("ok"), endpoint_key(b): result("busy")})
        self.assertEqual(assessment["regions"], {"US-East": "DEGRADED", "US-West": "DOWN"})
        self.assertEqual(exit_code(assessment, strict=True), 1)
        summary = render_summary(assessment)
        self.assertIn("| US-East | Ok | ok.example.test | 5202 | ok | 15.5 ms | 440.0 Mbps | 420.0 Mbps | DEGRADED |", summary)
        self.assertIn("| US-West | Missing | missing.example.test | 5201 | failed |", summary)

    def test_summary_and_artifact_include_specific_failure_details(self):
        nodes = [mirror("EU-West", name) for name in ("Busy", "Reset", "Slow", "Refused", "Partial", "Both")]
        records = {}
        for node, status, diagnostic in zip(
            nodes, ["busy", "failed", "timeout", "unreachable", "partial", "ok"],
            [{"send": "busy"}, {"send": "reset"}, {"recv": "timeout"}, {"connect": "refused"},
             {"recv": "control"}, {}],
        ):
            records[endpoint_key(node)] = {
                **result(status), "iperf3_diagnostics": diagnostic, "stderr": "private raw error",
            }
        assessment = assess(nodes, records)
        expected = ["send: server busy", "send: connection reset", "recv: timed out",
                    "connect: connection refused", "recv: control message failed", None]
        self.assertEqual([node["detail"] for node in assessment["mirrors"]], expected)
        artifact = json.dumps(assessment)
        summary = render_summary(assessment)
        self.assertIn("| Detail |", summary)
        for detail in expected[:-1]:
            self.assertIn(detail, artifact)
            self.assertIn(detail, summary)
        self.assertNotIn("private raw error", artifact + summary)

    def test_batch_runner_reaches_backups_even_after_a_healthy_primary(self):
        nodes = [mirror("US-West", name) for name in ("Primary", "Backup", "LastBackup")]
        nodes.append(mirror("EU-West", "Europe"))
        batches = []

        def run(args, stdout, **_kwargs):
            manifest = Path(args[args.index("--net-manifest") + 1])
            batch = json.loads(manifest.read_text(encoding="utf-8"))["nodes"]
            batches.append([node["provider"] for node in batch])
            stdout.write(json.dumps({"network": {"nodes": [
                {**node, **result("ok")} for node in batch
            ]}}))

        with TemporaryDirectory() as directory, patch("net_health.subprocess.run", side_effect=run):
            observed = probe_batches(Path("yabs-ng"), Path(directory), "mirrors", nodes)
        self.assertEqual(batches, [["Primary", "Europe"], ["Backup"], ["LastBackup"]])
        self.assertEqual(set(observed), {endpoint_key(node) for node in nodes})

    def test_main_uses_every_iperf_mirror_and_writes_the_artifact(self):
        nodes = [mirror("EU-West", "One"), mirror("EU-West", "Two"), mirror("US-West", "Three")]
        http = {"region": "Global", "protocol": "https"}
        records = {endpoint_key(node): result(status) for node, status in zip(nodes, ["ok", "busy", "failed"])}
        with TemporaryDirectory() as directory:
            out = Path(directory)
            summary = out / "summary.md"
            argv = ["probe_network_mirrors.py", "yabs-ng", directory, str(summary)]
            with patch("sys.argv", argv), patch("probe_network_mirrors.subprocess.check_output",
                    return_value=json.dumps({"nodes": [http, *nodes]})) as catalog, \
                    patch("probe_network_mirrors.probe", return_value=records) as probe, patch("builtins.print"):
                self.assertEqual(main(), 1)
            self.assertEqual(catalog.call_args.args[0][-1], "net-catalog")
            self.assertEqual(probe.call_args.args[-1], nodes)
            data = json.loads((out / "mirror-health.json").read_text(encoding="utf-8"))
            self.assertEqual(data["regions"], {"EU-West": "DEGRADED", "US-West": "DOWN"})
            self.assertEqual(len(data["mirrors"]), 3)
            self.assertIn("Three", summary.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
