"""Plan the release matrix and validate, summarize and bundle its reports."""

import argparse
from dataclasses import dataclass
from html import escape
import json
import os
from pathlib import Path
import re
import shutil


CORE = (
    ("ubuntu-2404", "ubuntu:24.04", "deb", "x86_64", "native"),
    ("debian-12", "debian:12", "deb", "x86_64", "native"),
    ("rocky-9", "rockylinux/rockylinux:9", "rpm", "x86_64", "native"),
    ("alpine", "alpine:latest", "apk", "x86_64", "native"),
    ("archlinux", "archlinux:latest", "arch", "x86_64", "native"),
    ("ubuntu-2404-mixed", "ubuntu:24.04", "deb", "x86_64", "mixed"),
    ("rocky-9-mixed", "rockylinux/rockylinux:9", "rpm", "x86_64", "mixed"),
    ("ubuntu-2404-arm64", "ubuntu:24.04", "deb", "aarch64", "native"),
    ("alpine-arm64", "alpine:latest", "apk", "aarch64", "native"),
    ("ubuntu-2404-nonroot-narrow", "ubuntu:24.04", "deb", "x86_64", "nonroot-narrow"),
    ("ubuntu-2404-lowram", "ubuntu:24.04", "deb", "x86_64", "lowram"),
)
EXTENDED = (
    ("ubuntu-2204", "ubuntu:22.04", "deb", "x86_64", "native"),
    ("debian-11", "debian:11", "deb", "x86_64", "native"),
    ("debian-13", "debian:13", "deb", "x86_64", "native"),
    ("rocky-8", "rockylinux/rockylinux:8", "rpm", "x86_64", "native"),
    ("almalinux-8", "almalinux:8", "rpm", "x86_64", "native"),
    ("fedora", "fedora:latest", "rpm", "x86_64", "native"),
)
LIVE_CASES = {"ubuntu-2404-mixed", "ubuntu-2404-arm64"}
ARTIFACT_PREFIX = "full-matrix-case-"
SCHEMA_PATH = Path(__file__).resolve().parents[1] / "schema/yabs-report-1.schema.json"
REPORT_FILES = ("report.json", "report.html", "report.md", "terminal.txt", "meta.json")
DIAGNOSTICS = ("image-pull.log", "image-build.log", "stderr.txt", "uid.txt")
HEADERS = (
    "Scenario", "Image", "Arch", "Engine", "SC", "MC", "Mem Copy", "DRAM ns",
    "Disk 4K", "Net", "Scorecard", "Elapsed", "Status",
)


def plan(include_live_net=False, include_extended_distros=False):
    cases = CORE + EXTENDED if include_extended_distros else CORE
    return [
        {
            "scenario": scenario, "image": image, "arch": arch, "package": package,
            "runner": "ubuntu-24.04-arm" if arch == "aarch64" else "ubuntu-latest",
            "variant": variant, "live_net": include_live_net and scenario in LIVE_CASES,
            "width": 50 if variant == "nonroot-narrow" else 88,
            "uid": 1000 if variant == "nonroot-narrow" else 0,
        }
        for scenario, image, package, arch, variant in cases
    ]


def validate_report(case, report, paths):
    from verify_linux_e2e import check_html
    from verify_report_contract import full_workload, require, terminal_contract

    require(report["schema_version"] == "1.4.0", "expected Schema 1.4.0")
    require(report["suite_revision"] == 10, "expected Suite revision 10")
    require(report["system"]["os"] == "linux" and report["system"]["arch"] == case["arch"],
            "report OS or architecture does not match the scenario")
    terminal_path = paths / "terminal.txt"
    terminal = terminal_path.read_text(encoding="utf-8")
    require(terminal.strip(), "terminal.txt is empty")
    terminal_contract(terminal_path, case["width"])
    require((paths / "report.md").read_text(encoding="utf-8").strip(), "report.md is empty")
    html = (paths / "report.html").read_text(encoding="utf-8")
    require("<html" in html.lower() and "</body>" in html.lower() and html.rstrip().endswith("</html>"),
            "report.html is incomplete")
    check_html(html)

    cpu, disk, envelope = (report[key] for key in ("cpu", "disk", "envelope"))
    require(envelope["run_profile"].startswith("Full"), "expected a Full workload")
    require(int((paths / "uid.txt").read_text()) == case["uid"], "unexpected workload UID")
    require(envelope["redacted"] == (case["variant"] != "nonroot-narrow"), "unexpected redaction mode")
    if case["variant"] == "nonroot-narrow":
        require("\x1b" not in terminal, "plain narrow output contains ANSI escapes")

    if case["variant"] == "lowram":
        require(report["system"]["memory"]["cgroup_limit_bytes"] == 256 * 1024**2,
                "missing 256 MiB memory limit")
        require("Full · Low RAM" in terminal and report["preflight"]["degraded"]
                and report["preflight"]["cpu_engine"] == "native_lite", "missing Low RAM disclosure")
        require(cpu["threads_used"] == 1 and 0 < cpu["duration_secs"] <= 8
                and min(cpu["single_core_score"], cpu["multi_core_score"]) > 0,
                "low-RAM CPU workload did not complete in its reduced window")
        require(report["memory"] is not None, "missing memory result or low-RAM reason")
        require(disk["blocks"] and 0 < disk["test_file_size_mb"] <= 256, "missing scaled disk workload")
    else:
        full_workload(report)

    network = report["network"]
    if case["live_net"]:
        require(not network["offline_skipped"] and network["nodes"], "live network probe did not run")
    else:
        require(network["offline_skipped"] and not network["nodes"], "network probe ran in offline scenario")

    tools = {tool["name"]: tool for tool in envelope["external_tools"]}
    if case["variant"] == "mixed":
        require(disk.get("engine_tier") in {"FioAsync", "FioPsync"}, "fio did not measure the disk workload")
        expected_tools = {"fio"}
        if network["iperf3_used"]:
            expected_tools.add("iperf3")
        # A failed live iperf3 launch can also be recorded without throughput.
        allowed_tools = {"fio", "iperf3"} if case["live_net"] else {"fio"}
        require(expected_tools <= tools.keys() <= allowed_tools, "unexpected External Bins or missing fio")
        require(all(tool["source"] == "local-path" and tool["verified"]
                    and re.fullmatch(r"[0-9a-f]{64}", tool["sha256"]) for tool in tools.values()),
                "invalid External Bins provenance")
        require(any("External Bins" in line and "fio" in line for line in terminal.splitlines()),
                "Audit output did not disclose fio under External Bins")
    else:
        require(not tools and disk.get("engine_tier") in {"NativeUring", "NativeMt"},
                "native scenario used an external engine or did not measure the disk")


@dataclass
class Result:
    case: dict
    status: str
    reason: str = ""
    terminal: str = ""
    report: dict | None = None


def collect_case(case, source, bundle, validator):
    from jsonschema import ValidationError
    from verify_report_contract import check_declared_fields, read_json, require

    name = case["scenario"]
    path = source / f"{ARTIFACT_PREFIX}{name}"
    if not path.is_dir():
        return Result(case, "MISSING", "No scenario artifact was uploaded")

    destination = bundle / name
    destination.mkdir(parents=True, exist_ok=True)
    result = Result(case, "FAIL")
    try:
        collected = set()
        for file in REPORT_FILES + DIAGNOSTICS:
            original = path / file
            if original.is_file() and not original.is_symlink():
                shutil.copyfile(original, destination / file)
                collected.add(file)
        if "terminal.txt" in collected:
            result.terminal = (destination / "terminal.txt").read_text(encoding="utf-8", errors="replace").rstrip()
        require("meta.json" in collected, "missing meta.json")
        meta = read_json(destination / "meta.json")
        require(isinstance(meta, dict) and all(meta.get(key) == value for key, value in case.items()),
                "scenario metadata does not match plan")
        code = meta.get("exit_code")
        require(type(code) is int and code == 0,
                f"{meta.get('phase', 'setup')} did not finish successfully (exit code {code})")
        missing = (set(REPORT_FILES) | {"uid.txt"}) - collected
        require(not missing, f"missing report files: {', '.join(sorted(missing))}")
        report = read_json(destination / "report.json")
        require(isinstance(report, dict) and report.get("schema_version") == "1.4.0", "expected Schema 1.4.0")
        validator.validate(report)
        check_declared_fields(report, validator.schema)
        result.report = report
        validate_report(case, report, destination)
    except ValidationError as exc:
        result.reason = f"Schema violation at {exc.json_path} — {exc.message}"
    except (OSError, ValueError, KeyError, TypeError) as exc:
        result.reason = str(exc)
    else:
        result.status = "PASS"
    return result


def value(number, digits=1):
    return f"{number:.{digits}f}" if number is not None else "N/A"


def net_text(network):
    if network["offline_skipped"]:
        return "offline"
    rates = [max((node[key] for node in network["nodes"] if node.get(key) is not None), default=None)
             for key in ("send_mbps", "recv_mbps")]
    if any(rate is not None for rate in rates):
        return f"↑ {value(rates[0], 0)} / ↓ {value(rates[1], 0)} Mbps"
    return "unverified" if network.get("unverified") else "RTT only"


def row(result):
    case, report = result.case, result.report
    prefix = [case[key] for key in ("scenario", "image", "arch")]
    if report is None:
        return [*prefix, *["—"] * 9, result.status]
    cpu, disk, timings = report["cpu"], report["disk"], report["timings"]
    memory = report["memory"] or {}
    block = next((block for block in disk["blocks"] if block["block_size"] == "4K"), None)
    io = f"{value(block['read_iops'], 0)} / {value(block['write_iops'], 0)} IOPS" if block else "N/A"
    scorecard = report["verdict"]["scorecard"]
    scores = " · ".join(f"{label} {scorecard[key]['grade']}/{scorecard[key]['health'].upper()}"
                        for label, key in (("CPU", "cpu"), ("MEM", "memory"), ("DISK", "disk"), ("NET", "network")))
    kernel = (cpu.get("method") or {}).get("native_kernel", cpu["engine"])
    engine = f"{kernel} / {disk['engine']}"
    mem_copy = f"{value(memory['seq_copy_gbps'], 2)} GB/s" if memory.get("seq_copy_gbps", 0) > 0 else "N/A"
    return [
        *prefix, engine, value(cpu["single_core_score"]), value(cpu["multi_core_score"]),
        mem_copy, value(memory.get("dram_lat_ns"), 2), io, net_text(report["network"]),
        scores, f"{timings['total_ms'] / 1000:.1f}s", result.status,
    ]


def table_line(cells):
    return "| " + " | ".join(escape(" ".join(str(cell).split())).replace("|", "&#124;") for cell in cells) + " |"


def render(results):
    table = "\n".join([table_line(HEADERS), table_line(["---"] * len(HEADERS)),
                        *(table_line(row(result)) for result in results)])
    body = [
        "# Full release matrix", "", table, "",
        f"{sum(result.status == 'PASS' for result in results)}/{len(results)} scenarios passed.",
        "", "Disk 4K shows read / write IOPS. Net shows the best measured send / receive rates.", "",
    ]
    for result in results:
        name = escape(result.case["scenario"])
        body.extend([f"<details><summary>{name} — {result.status}</summary>", ""])
        if result.reason:
            body.extend([escape(result.reason), ""])
        terminal = result.terminal or "No terminal output was captured."
        body.extend([f"<pre>{escape(terminal)}</pre>", "", "</details>", ""])
    return table, "\n".join(body)


def summarize(source, bundle, cases):
    from jsonschema import Draft7Validator
    from verify_report_contract import read_json

    validator = Draft7Validator(read_json(SCHEMA_PATH))
    bundle.mkdir(parents=True, exist_ok=True)
    results = [collect_case(case, source, bundle, validator) for case in cases]
    table, summary = render(results)
    print(table)
    (bundle / "summary.md").write_text(summary, encoding="utf-8")
    if path := os.environ.get("GITHUB_STEP_SUMMARY"):
        with Path(path).open("a", encoding="utf-8") as stream:
            stream.write(summary)
    return int(any(result.status != "PASS" for result in results))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--include-live-net", action="store_true")
    parser.add_argument("--include-extended-distros", action="store_true")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("plan", help="emit the GitHub Actions matrix as JSON")
    summary = commands.add_parser("summarize", help="validate and bundle the scenario artifacts")
    summary.add_argument("source", type=Path)
    summary.add_argument("bundle", type=Path)
    args = parser.parse_args()
    cases = plan(args.include_live_net, args.include_extended_distros)
    if args.command == "plan":
        print(json.dumps({"include": cases}, separators=(",", ":")))
        return 0
    return summarize(args.source, args.bundle, cases)


if __name__ == "__main__":
    raise SystemExit(main())
