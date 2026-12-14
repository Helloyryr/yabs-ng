"""Check the additional workload and artifact guarantees of Linux CI."""
import argparse
import math
from html.parser import HTMLParser
from pathlib import Path
import re
import subprocess
import sys

from verify_report_contract import calibrated_v3_contract, read_json, require


class OfflineHtml(HTMLParser):
    def __init__(self):
        super().__init__()
        self.svg = False

    def handle_starttag(self, tag, attrs):
        self.svg |= tag == "svg"
        for name, value in attrs:
            if value and name in {"href", "src", "srcset", "poster", "xlink:href", "data", "action"}:
                require(not value.strip().startswith("//"), f"external HTML resource: {value}")


def check_html(text):
    parser = OfflineHtml()
    parser.feed(text)
    require(parser.svg, "missing inline SVG in full HTML")
    require(not re.search(r"https?://|(?:url\(|@import\s+)[\s'\"]*//", text, re.I),
            "external HTTP(S) reference in full HTML")


def report_contract(out, name, *options):
    report = out / f"{name}.json"
    terminal = out / f"{name}.txt"
    subprocess.run([
        sys.executable, str(Path(__file__).with_name("verify_report_contract.py")),
        str(report), "--terminal", str(terminal), "--width", "88",
        "--strict-fields", "--platform", "linux", *options,
    ], check=True)
    data = read_json(report)
    require(data["schema_version"] == "1.4.0" and data["suite_revision"] == 11,
            "unexpected benchmark contract")
    require(data["network"]["offline_skipped"] and not data["network"]["nodes"], "network ran in offline mode")
    return data


def verify_full(out):
    data = report_contract(out, "full", "--full")
    latencies = data["memory"]["method"]["latency"]
    require(len({sample["working_set_bytes"] for sample in latencies if sample["latency_ns"] > 0}) >= 2,
            "fewer than two pointer-chase working sets completed")
    disk = data["disk"]
    require(not disk["skipped_reason"], "disk workload was skipped")
    require({1, 4} <= {sample["iodepth"] for sample in disk["latency_4k"]}, "4 KiB QD1/QD4 latency incomplete")
    require(disk["adaptive_profile"]["actual_mib"] == 32, "explicit 32 MiB disk workload was altered")
    require(data["system"]["cgroup_cpu_quota"] is None, "full benchmark unexpectedly has a CPU quota")
    require(data["stability"]["cgroup_throttled_pct"] == {"state": "unavailable", "value": "no_cpu_quota"},
            "unlimited CPU quota did not reach the telemetry contract")
    check_html((out / "full.html").read_text(encoding="utf-8"))
    require((out / "full.md").read_text(encoding="utf-8").strip(), "Markdown report is empty")


def verify_constrained_memory(memory):
    require(memory and (memory.get("method") or memory.get("skipped_reason")), "missing low-RAM outcome")
    if method := memory.get("method"):
        require(method["allocation_budget_bytes"] <= 32 * 1024**2
                and 2 * method["bytes_per_bandwidth_array"] <= method["allocation_budget_bytes"]
                and not method.get("pmd_alignment_bytes")
                and all(sample["working_set_bytes"] <= method["allocation_budget_bytes"]
                        and sample["thp_advice"].get("value") is not True for sample in method["latency"]),
                "low-RAM memory benchmark exceeded its working set or requested huge pages")


def verify_constrained(out):
    data = report_contract(out, "lowram")
    events = dict(line.split() for line in (out / "lowram.memory-events").read_text().splitlines())
    require(events.get("oom") == events.get("oom_kill") == "0", f"OOM events: {events}")
    require(data["system"]["memory"]["cgroup_limit_bytes"] == 256 * 1024**2, "incorrect memory limit")
    preflight = data["preflight"]
    require(preflight["cpu_engine"] == "native_lite" and any(
        "scaled --full workload" in note for note in preflight["notes"]
    ), "low-RAM preflight did not disclose scaling")
    cpu = data["cpu"]
    require(cpu["threads_used"] == 1 and 0 < cpu["duration_secs"] <= 8 and cpu["multi_core_score"] > 0,
            "expected the measured low-RAM one-worker CPU workload")
    require(cpu.get("scaling_ratio") is None and not re.search(
        r"\b\d+(?:\.\d+)?x scaling\b", (out / "lowram.txt").read_text(encoding="utf-8")
    ), "one-worker run reported a scaling ratio")
    disk = data["disk"]
    profile = disk.get("adaptive_profile")
    scaled = profile and profile.get("low_ram_scaled_from_mib") == 1024 and 0 < profile["actual_mib"] <= 256
    skipped = preflight["skip_disk"] and not disk["blocks"] and disk["skipped_reason"]
    require(scaled or skipped, "low-RAM disk workload was neither reduced nor safely skipped")
    verify_constrained_memory(data["memory"])
    require(data["system"]["cgroup_cpu_quota"] == 1.0, "expected a measured one-CPU quota")
    require(data["stability"]["cgroup_throttled_pct"]["state"] == "measured",
            "quota throttling should be measured, including a real zero")


def verify_arm64_cpu(data):
    calibrated_v3_contract(data)
    cpu = data["cpu"]
    require(cpu["method"]["native_kernel"] == "neon" and
            cpu["score_label"].split(" · ")[-1] in ("NEON", "NEON+DotProd"),
            "incorrect FP32 dispatch or ISA label")
    for phase in ("single", "multi"):
        for pillar in ("int", "fp", "ai"):
            score = cpu["subscores"].get(f"{pillar}_{phase}", 0)
            require(math.isfinite(score) and score > 0, f"invalid {pillar} {phase} subscore")
        for kernel in cpu["kernels"]:
            rate = kernel.get(f"{phase}_ops_per_sec", 0)
            require(math.isfinite(rate) and rate > 0 and kernel[f"{phase}_round_ops_per_sec"],
                    f"incomplete {phase} throughput for {kernel['id']}")


def verify_arm64(out):
    environment = read_json(out / "arm64-env.json")
    require(environment["system"]["arch"] == "aarch64", "inspect-env did not report ARM64")
    features = (out / "arm64-features.txt").read_text().split()
    require("asimd" in features, "/proc/cpuinfo did not expose Advanced SIMD")
    for name in ("arm64-quick", "arm64-audit"):
        data = report_contract(out, name, "--native-kernel", "neon")
        require(data["system"]["arch"] == "aarch64" and data["system"]["cpu"]["neon_supported"],
                f"{name}: ARM64 feature flags missing")
        verify_arm64_cpu(data)
        disk = data["disk"]
        if name == "arm64-quick":
            require(disk["blocks"] and not disk["skipped_reason"]
                    and disk["engine"].startswith(("native-io_uring", "native-direct-mt")),
                    f"{name}: ARM64 native disk path did not complete")
        else:
            require(data["memory"] is None and not disk["blocks"], f"{name}: requested skips were ignored")
    print("ARM64 NEON verified in Quick and Audit, including eight kernels and all six Native v3 subscores")


def verify_disk_safety(out):
    low = report_contract(out, "low-disk")
    reason = low["disk"]["skipped_reason"]
    require("insufficient free disk space" in reason and "preserving 128.0 MiB" in reason, reason)
    require(low["preflight"]["skip_disk"] and low["preflight"]["disk_test_size_mb"] == 0,
            "low-space preflight did not skip")
    require(any(reason in note for note in low["preflight"]["notes"]), "missing low-space note")
    require(not low["disk"]["blocks"] and not any(
        stage["stage"] == "disk_probe" for stage in low["timings"]["stages"]
    ), "low-space test issued a disk probe or workload")
    require(low["verdict"]["scorecard"]["disk"]["health"].lower() == "skip", "low-space disk was graded")
    print(f"300 MiB tmpfs: {reason}")

    resized = report_contract(out, "resized-disk")
    disk = resized["disk"]
    profile = disk["adaptive_profile"]
    require(profile["requested_mib"] == 2048 and profile["actual_mib"] == 320
            and profile["space_limited"], "explicit size did not respect the half-free limit")
    require(resized["preflight"]["disk_test_size_mb"] == 320
            and any("reduced 2048 MiB to 320 MiB" in note for note in resized["preflight"]["notes"]),
            "missing resize disclosure")
    require(disk["blocks"] and not disk["direct_io_effective"]
            and resized["verdict"]["scorecard"]["disk"]["health"].lower() == "watch",
            "tmpfs workload must complete as ungraded buffered I/O")
    print("640 MiB tmpfs: explicit 2048 MiB request limited to 320 MiB")


def main():
    checks = {"full": verify_full, "constrained": verify_constrained, "arm64": verify_arm64,
              "disk-safety": verify_disk_safety}
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=checks)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    checks[args.mode](args.out)
    print(f"PASS Linux E2E {args.mode}")


if __name__ == "__main__":
    main()
