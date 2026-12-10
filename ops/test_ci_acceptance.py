import unittest

from net_health import assess, endpoint_key, render_summary
from verify_linux_e2e import check_html


class OfflineReportTest(unittest.TestCase):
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
        self.assertIn("| Region | Provider | Protocol | TCP RTT | Send | Recv | Status |", preview)
        self.assertIn("50.0 Mbps", preview)
        self.assertIn("busy on retry", preview)
        retry[endpoint_key(self.regional[3])] = self.down
        self.assertIn("More than 60%", assess(self.catalog, first, retry)[-1][0])

    def test_unavailable_http_and_untested_mirrors_are_visible(self):
        first = {endpoint_key(self.http): self.busy}
        report = render_summary(assess(self.catalog, first, {}))
        self.assertIn("All built-in HTTP(S) endpoints were unavailable.", report)
        self.assertIn("5 endpoints did not produce all required observations.", report)
        self.assertIn("not tested", report)


if __name__ == "__main__":
    unittest.main()
