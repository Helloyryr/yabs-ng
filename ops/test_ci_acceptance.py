from contextlib import redirect_stdout
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from net_health import assess, configured_key, endpoint_key, main, needs_retry, render_summary
from verify_linux_e2e import check_html


class OfflineReportTest(unittest.TestCase):
    def test_apt_updates_remove_only_microsoft_sources_first(self):
        workflow = Path(__file__).resolve().parents[1] / ".github/workflows/ci.yml"
        lines = [line.strip() for line in workflow.read_text().splitlines()]
        updates = [i for i, line in enumerate(lines) if "sudo apt-get update" in line]
        self.assertTrue(updates)
        expected = "sudo rm -f /etc/apt/sources.list.d/microsoft*.list /etc/apt/sources.list.d/microsoft*.sources"
        for index in updates:
            self.assertEqual(lines[index - 1], expected, f"unprotected apt update at line {index + 1}")

    def test_html_requires_inline_svg_and_no_external_resources(self):
        check_html('<svg><use href="#plot"></use></svg>')
        for page in (
            "<html>missing chart</html>",
            '<svg><use href="https://example.invalid/plot.svg"></use></svg>',
            '<svg></svg><img src="//example.invalid/pixel">',
            '<svg></svg><style>@import "//example.invalid/style.css";</style>',
        ):
            with self.subTest(page=page), self.assertRaises(ValueError):
                check_html(page)


class NetworkHealthTest(unittest.TestCase):
    def setUp(self):
        self.http = {"region": "Global", "provider": "HTTPS", "protocol": "https",
                     "url": "https://example.invalid/download"}
        self.regional = [{"region": f"R{index}", "provider": f"Mirror {index}", "protocol": "iperf3",
                          "host": f"r{index}.example.invalid", "port": 5201} for index in range(5)]
        self.catalog = [self.http, *self.regional]
        self.down = {"rtt_ms": None, "status": "Timeout"}
        self.busy = {"rtt_ms": 12.0, "status": "Busy"}

    def test_threshold_requires_two_failures_and_more_than_sixty_percent(self):
        first = {endpoint_key(self.http): {"status": "ok (download-only)", "recv_mbps": 50.0, "rtt_ms": 8.0}}
        first.update({endpoint_key(node): self.down for node in self.regional})
        retry = {endpoint_key(node): self.down if index < 3 else self.busy
                 for index, node in enumerate(self.regional)}
        assessment = assess(self.catalog, first, retry)
        self.assertEqual(assessment[:4], (1, 1, 3, 5))
        self.assertFalse(assessment[-1])
        preview = render_summary(assessment)
        self.assertIn("| Region | Provider | Endpoint | Protocol | TCP RTT | Send | Recv | Status | Detail |", preview)
        self.assertIn("50.0 Mbps", preview)
        self.assertIn("busy on retry", preview)
        self.assertIn("TCP probe timed out", preview)
        retry[endpoint_key(self.regional[3])] = self.down
        self.assertIn("More than 60%", assess(self.catalog, first, retry)[-1][0])

    def test_unavailable_http_and_untested_mirrors_are_visible(self):
        first = {endpoint_key(self.http): self.busy}
        report = render_summary(assess(self.catalog, first, {}))
        self.assertIn("All built-in HTTP(S) endpoints were unavailable.", report)
        self.assertIn("5 endpoints did not produce all required observations.", report)
        self.assertIn("not tested", report)

    def test_same_provider_endpoints_and_direction_failures_remain_distinct(self):
        singapore, hong_kong = [
            {"region": "AP-East", "provider": "Leaseweb", "protocol": "iperf3", "host": host, "port": 5201}
            for host in ("speedtest.sin1.sg.leaseweb.net", "speedtest.hkg12.hk.leaseweb.net")
        ]
        partial = {"status": "partial", "rtt_ms": 9.0, "recv_mbps": 120.0, "send_failure": "failed"}
        failed = {"status": "NodeUnreachable", "rtt_ms": 42.2, "recv_failure": "timeout", "send_failure": "failed"}
        self.assertFalse(needs_retry(partial))
        self.assertTrue(needs_retry(failed))
        self.assertFalse(needs_retry(self.busy))
        first = {endpoint_key(singapore): partial, endpoint_key(hong_kong): failed}
        assessment = assess([singapore, hong_kong], first, {endpoint_key(hong_kong): failed})
        self.assertEqual(assessment[2:4], (1, 2))
        preview = render_summary(assessment)
        self.assertIn("| Leaseweb | speedtest.sin1.sg.leaseweb.net:5201 |", preview)
        self.assertIn("| Leaseweb | speedtest.hkg12.hk.leaseweb.net:5201 |", preview)
        self.assertIn("| partial | send failed |", preview)
        self.assertIn("| failed twice | send failed; recv timeout |", preview)

    def test_refused_connection_has_explicit_detail(self):
        configured = self.regional[0]
        refusal = {"status": "ConnectionRefused", "rtt_ms": None}
        self.assertTrue(needs_retry(refusal))
        results = {endpoint_key(configured): refusal}
        preview = render_summary(assess([configured], results, results))
        self.assertIn("| unreachable twice | connection refused |", preview)

    def test_rotated_port_is_matched_to_pool_and_displayed(self):
        configured = dict(self.regional[0], port=5200, port_max=5209)
        tested = dict(configured, port=5207, status="ok", send_mbps=10, recv_mbps=25)
        key = configured_key(tested, [configured])
        self.assertEqual(key, endpoint_key(configured))
        self.assertIsNone(configured_key(dict(tested, port=5210), [configured]))
        preview = render_summary(assess([configured], {key: tested}, {}))
        self.assertIn("| r0.example.invalid:5207 | iperf3 |", preview)

    def test_main_publishes_the_same_summary_to_stdout_and_step_summary(self):
        with tempfile.TemporaryDirectory() as directory:
            out = Path(directory)
            summary = out / "step-summary.md"
            args = ["net_health.py", "yabs-ng", directory, str(summary)]
            good = {endpoint_key(self.http): {"status": "ok", "rtt_ms": 10.0, "recv_mbps": 1.0}}
            with patch("sys.argv", args), patch("net_health.subprocess.check_output",
                    return_value=json.dumps({"nodes": [self.http]})), patch("net_health.probe",
                    side_effect=[good, {}, {}]), redirect_stdout(io.StringIO()) as stdout:
                self.assertEqual(main(), 0)
            self.assertEqual(stdout.getvalue(), summary.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
