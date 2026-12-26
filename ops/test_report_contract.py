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

    def test_optional_idle_busy_and_bandwidth_cv_are_bounded_and_declared(self):
        validator = Draft7Validator(self.schema)
        validator.validate(self.report)
        stability = self.report["stability"]
        memory = self.report["memory"]["method"]
        stability["idle_cpu_busy_pct"] = 0.0
        memory["bandwidth_cv_pct"] = [0.0, 11.5, 120.0]
        validator.validate(self.report)
        check_declared_fields(self.report, self.schema)
        for parent, key, invalid in [
            (stability, "idle_cpu_busy_pct", -1),
            (stability, "idle_cpu_busy_pct", 101),
            (memory, "bandwidth_cv_pct", [1.0, 2.0]),
            (memory, "bandwidth_cv_pct", [1.0, 2.0, -0.1]),
        ]:
            with self.subTest(key=key, invalid=invalid):
                original = parent[key]
                parent[key] = invalid
                self.assertFalse(validator.is_valid(self.report))
                parent[key] = original

    def test_parity_observations_are_optional_and_declared(self):
        report = read_json(ROOT / "crates/yabs-core/tests/compat_fixtures/v092-http-no-iperf.json")
        validator = Draft7Validator(self.schema)
        validator.validate(report)
        system = report["system"]
        system["load_avg"] = [0.1, 0.2, 0.3]
        system["cpu"]["initial_freq_mhz"] = 2400
        system["storage"].update(workdir_total_bytes=20_000_000, workdir_fs_type="overlay")
        report["disk"]["idle_io_psi_pct"] = {"state": "measured", "value": 0.5}
        node = report["network"]["nodes"][0]
        for family in ("ipv4", "ipv6"):
            node["ip_family"] = family
            validator.validate(report)
            check_declared_fields(report, self.schema)
        for parent, key, invalid in [
            (node, "ip_family", "::1"),
            (system, "load_avg", [0.1, 0.2]),
            (system["storage"], "workdir_total_bytes", -1),
            (report["disk"]["idle_io_psi_pct"], "value", 101),
        ]:
            with self.subTest(key=key):
                original = parent[key]
                parent[key] = invalid
                self.assertFalse(validator.is_valid(report))
                parent[key] = original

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

    def test_dual_stack_http_rows_fit_schema_1_4(self):
        report = read_json(ROOT / "crates/yabs-core/tests/compat_fixtures/v092-http-no-iperf.json")
        network = report["network"]
        primary = network["nodes"][0]
        network["nodes"] = [
            dict(primary, ip_family="ipv4", reachable=False, rtt_ms=None, send_mbps=None,
                 recv_mbps=None, status="Timeout"),
            dict(primary, ip_family="ipv6", reachable=True, rtt_ms=12, send_mbps=300,
                 recv_mbps=850, status="ok"),
        ]
        network["local_stack"] = {
            "congestion_control": {"state": "measured", "value": "cubic"},
            "default_qdisc": {"state": "measured", "value": "fq"},
            "active_mtu": {"state": "measured", "value": []},
            "ipv4_route": {"state": "measured", "value": True},
            "ipv6_route": {"state": "measured", "value": True},
        }
        self.assertEqual(report["schema_version"], "1.4.0")
        Draft7Validator(self.schema).validate(report)
        check_declared_fields(report, self.schema)

    def test_native_v2_fields_and_complete_rounds(self):
        from calibrate_cpu_v2 import KERNEL_IDS
        from verify_report_contract import native_cpu_contract
        self.report["suite_revision"] = 10
        cpu = self.report["cpu"]
        cpu["method"].pop("sha256_kernel", None)
        cpu["method"]["single_slice_scores"] = [2500] * 12
        cpu["method"]["multi_slice_scores"] = [5000] * 12
        self.report["telemetry_series"] = [
            {"elapsed_ms": i * 250, "interval_us": 250_000,
             "ops_score": {"state": "measured", "value": 5000},
             **{name: {"state": "unavailable", "value": "unsupported_platform"}
                for name in ("steal_pct", "avg_freq_mhz", "cgroup_throttled_ms")}}
            for i in range(1, 13)
        ]
        cpu["subscores"] = {"int_single": 2500, "fp_single": 2500, "int_multi": 5000, "fp_multi": 5000}
        cpu["kernels"] = [
            {"id": key, "category": "integer" if i < 4 else "floating_point",
             "single_ops_per_sec": 1024, "multi_ops_per_sec": 2048,
             "single_score": 2500, "multi_score": 5000, "checksum": "0123456789abcdef",
             "single_round_ops_per_sec": [1024], "multi_round_ops_per_sec": [2048]}
            for i, key in enumerate(KERNEL_IDS)
        ]
        validator = Draft7Validator(self.schema)
        validator.validate(self.report)
        check_declared_fields(self.report, self.schema)
        native_cpu_contract(self.report)
        self.report["envelope"]["run_profile"] = "Soak"
        self.report["network"]["manifest_source"] = "remote"
        bucket = self.report["telemetry_series"][-1]
        self.report["telemetry_series"] = [bucket]
        bucket.update(sample_count=12, interval_us=3_000_000, ops_score_floor=5000, peak_steal_pct=0)
        validator.validate(self.report)
        check_declared_fields(self.report, self.schema)
        native_cpu_contract(self.report)
        bucket["ops_score_floor"] = 4000
        with self.assertRaisesRegex(ValueError, "incorrect compacted CPU throughput floor"):
            native_cpu_contract(self.report)
        bucket["ops_score_floor"] = 5000
        cpu["kernels"][0]["checksum"] = "bad"
        self.assertFalse(validator.is_valid(self.report))
        cpu["method"]["single_slice_scores"].pop()
        with self.assertRaisesRegex(ValueError, "complete rounds"):
            native_cpu_contract(self.report)

    def test_constrained_memory_contract(self):
        from verify_linux_e2e import verify_constrained_memory
        sample = dict(working_set_bytes=32 << 20, thp_advice={"state": "unavailable"})
        method = dict(allocation_budget_bytes=32 << 20, bytes_per_bandwidth_array=16 << 20,
                      latency=[sample])
        verify_constrained_memory(dict(method=method))
        verify_constrained_memory(dict(skipped_reason="Insufficient memory"))
        for change in [dict(allocation_budget_bytes=33 << 20), dict(pmd_alignment_bytes=2 << 20),
                       dict(bytes_per_bandwidth_array=17 << 20),
                       dict(latency=[dict(sample, thp_advice={"state": "measured", "value": True})])]:
            with self.assertRaises(ValueError):
                verify_constrained_memory(dict(method={**method, **change}))

    def test_native_v3_ai_fields_order_and_sliced_telemetry(self):
        from calibrate_cpu_v3 import KERNEL_CATEGORIES, KERNEL_IDS
        from verify_report_contract import native_cpu_contract

        report = self.report
        report["suite_revision"] = 11
        cpu = report["cpu"]
        cpu.update(engine="native-v3-separate-task", single_core_score=2500, multi_core_score=5000)
        cpu["method"].pop("sha256_kernel", None)
        cpu["method"].update(single_slice_scores=[2500] * 16, multi_slice_scores=[5000] * 16)
        cpu["subscores"] = dict(int_single=2500, fp_single=2500, ai_single=2500,
                                int_multi=5000, fp_multi=5000, ai_multi=5000)
        cpu["kernels"] = [dict(id=key, category=category, single_ops_per_sec=1024,
                               single_score=2500, checksum="0123456789abcdef", multi_score=5000,
                               single_round_ops_per_sec=[1024], multi_round_ops_per_sec=[2048])
                          for key, category in zip(KERNEL_IDS, KERNEL_CATEGORIES, strict=True)]
        report["telemetry_series"] = [
            {"elapsed_ms": 3000, "interval_us": 3_000_000, "sample_count": 16,
             "ops_score": {"state": "measured", "value": 5000}, "ops_score_floor": 5000,
             **{name: {"state": "unavailable", "value": "unsupported_platform"}
                for name in ("steal_pct", "avg_freq_mhz", "cgroup_throttled_ms")}}
        ]
        validator = Draft7Validator(self.schema)
        validator.validate(report)
        check_declared_fields(report, self.schema)
        native_cpu_contract(report)
        from verify_linux_e2e import verify_arm64_cpu
        arm = copy.deepcopy(report)
        native = arm["cpu"]
        native.update(score_scale="native_index", score_label="Native v3 · 50/30/20 · NEON+DotProd")
        native["method"]["native_kernel"] = "neon"
        for kernel in native["kernels"]:
            kernel["multi_ops_per_sec"] = 2048
        verify_arm64_cpu(arm)
        for obj, key, invalid in [(native["method"], "native_kernel", "scalar"),
                                  (native, "score_label", "Native v3 · 50/30/20 · Scalar"),
                                  (native["subscores"], "fp_multi", 0),
                                  (native["subscores"], "ai_multi", 0),
                                  (native["kernels"][7], "single_ops_per_sec", 0)]:
            original = obj[key]
            obj[key] = invalid
            with self.assertRaises(ValueError):
                verify_arm64_cpu(arm)
            obj[key] = original
        for backend in ("avx2_fma_vnni", "avx512_vnni"):
            cpu["method"]["native_kernel"] = backend
            validator.validate(report)
            check_declared_fields(report, self.schema)
        cpu["subscores"].pop("ai_single")
        self.assertFalse(validator.is_valid(report))
        cpu["subscores"]["ai_single"] = 2500
        cpu["kernels"][-1]["category"] = "floating_point"
        with self.assertRaisesRegex(ValueError, "kernel category"):
            native_cpu_contract(report)
        cpu["kernels"] = cpu["kernels"][:6]
        self.assertFalse(validator.is_valid(report))

    def test_iperf_mirror_metadata_is_optional_and_declared(self):
        node = {
            "region": "EU-West", "provider": "Mock", "host": "example.test", "port": 5202,
            "reachable": False, "engine": "iperf3", "status": "busy", "send_failure": "busy",
            "mirrors_tried": 2, "busy_retries": 2,
        }
        self.report["network"]["nodes"] = [node]
        validator = Draft7Validator(self.schema)
        validator.validate(self.report)
        check_declared_fields(self.report, self.schema)

        node.update(status="partial", reachable=True, send_mbps=440.0, port_used=5202,
                    recv_failure="failed")
        node.pop("send_failure")
        node["retransmit_pct"] = -1
        self.assertFalse(validator.is_valid(self.report))
        node["retransmit_pct"] = 10.2
        validator.validate(self.report)
        check_declared_fields(self.report, self.schema)
        node.update(status="unreachable", reachable=False, send_mbps=None, all_mirrors_unreachable=True)
        self.report["network"]["manifest_source"] = "remote"
        del node["port_used"]
        validator.validate(self.report)
        check_declared_fields(self.report, self.schema)
        self.report["network"]["manifest_source"] = "unknown"
        self.assertFalse(validator.is_valid(self.report))
        del self.report["network"]["manifest_source"]
        del node["all_mirrors_unreachable"]
        node["mirrors_tried"] = 0
        self.assertFalse(validator.is_valid(self.report))
        for key in ["mirrors_tried", "busy_retries", "recv_failure"]:
            del node[key]
        node["status"] = "NodeUnreachable"
        validator.validate(self.report)
        check_declared_fields(self.report, self.schema)

    def test_iperf_diagnostics_remain_optional_and_accept_only_safe_codes(self):
        probe = {
            "region": "EU-West", "provider": "Mock", "host": "example.test",
            "port": 5201, "status": "partial", "send_failure": "failed",
            "iperf3_diagnostics": {"send": "reset"},
        }
        self.report["network"]["nodes"] = [probe]
        validator = Draft7Validator(self.schema)
        validator.validate(self.report)
        check_declared_fields(self.report, self.schema)
        probe["iperf3_diagnostics"]["send"] = "raw error containing an IP"
        self.assertFalse(validator.is_valid(self.report))
        del probe["iperf3_diagnostics"]
        validator.validate(self.report)
        check_declared_fields(self.report, self.schema)


if __name__ == "__main__":
    unittest.main()
