#!/usr/bin/env python3
"""Probe each public iperf3 mirror and summarize regional availability."""
import argparse
from html import escape
import json
from pathlib import Path
import subprocess

from net_health import available, endpoint_key, failure_detail, probe


DETAILS = {
    "busy": "server busy", "budget": "budget exhausted", "timeout": "timed out",
    "refused": "connection refused", "reset": "connection reset",
    "dns": "DNS lookup failed", "no_route": "no route to host",
    "control": "control message failed", "connect": "TCP connect failed",
    "client": "iperf3 failed",
}


def probe_detail(node):
    diagnostics = node.get("iperf3_diagnostics") or {}
    parts = [
        f"{direction}: {DETAILS[diagnostics[direction]]}"
        for direction in ("connect", "send", "recv")
        if diagnostics.get(direction) in DETAILS
    ]
    return "; ".join(parts) if parts else failure_detail(node)


def assess(catalog, observed):
    regions = {}
    mirrors = []
    for configured in catalog:
        key = endpoint_key(configured)
        node = observed.get(key) or {}
        status = node.get("status", "failed").lower()
        status = {
            "connectionrefused": "unreachable",
            "nodeunreachable": "unreachable",
        }.get(status, status)
        if status not in {"ok", "partial", "busy", "timeout", "unreachable", "failed"}:
            status = "failed"
        usable = status in {"ok", "partial"} and available(node)
        if not usable and status in {"ok", "partial"}:
            status = "failed"
        mirror = {
            **configured,
            "port": node.get("port") or key[3],
            "status": status,
            "usable": usable,
            "detail": None if status == "ok" else probe_detail(node),
            **{name: node.get(name) for name in (
                "rtt_ms", "send_mbps", "recv_mbps", "busy_retries", "port_used",
            )},
        }
        regions.setdefault(mirror["region"], []).append(mirror)
        mirrors.append(mirror)
    health = {}
    for region, group in regions.items():
        if all(mirror["status"] == "ok" for mirror in group):
            health[region] = "HEALTHY"
        elif any(mirror["usable"] or mirror["status"] == "busy" for mirror in group):
            # Busy is evidence of a responsive iperf3 server, even if no slot
            # is free in the entire pool during this visit.
            health[region] = "DEGRADED"
        else:
            health[region] = "DOWN"
    return {"regions": health, "mirrors": mirrors}


def exit_code(assessment, strict):
    return int(strict and "DOWN" in assessment["regions"].values())


def render_summary(assessment):
    lines = [
        "## Public iperf3 mirror health",
        "",
        "| Region | Provider | Host | Port | Status | RTT | Send | Recv | Region Health | Detail |",
        "| --- | --- | --- | ---: | --- | ---: | ---: | ---: | --- | --- |",
    ]

    def metric(value, unit):
        return "—" if value is None else f"{value:.1f} {unit}"

    for mirror in assessment["mirrors"]:
        region = mirror["region"]
        cells = [
            region, mirror["provider"], mirror["host"], str(mirror["port"]),
            mirror["status"], metric(mirror["rtt_ms"], "ms"),
            metric(mirror["send_mbps"], "Mbps"), metric(mirror["recv_mbps"], "Mbps"),
            assessment["regions"][region], mirror["detail"] or "—",
        ]
        lines.append("| " + " | ".join(escape(cell).replace("|", "&#124;") for cell in cells) + " |")
    lines.extend(["", "Busy mirrors are reachable but temporarily lack a free slot.", ""])
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("summary", type=Path)
    parser.add_argument("--strict-fail-on-region-down", choices=("true", "false"), default="true")
    args = parser.parse_args()
    binary = args.binary.resolve()
    catalog = json.loads(subprocess.check_output([str(binary), "net-catalog"], timeout=10))
    mirrors = [node for node in catalog["nodes"] if node["protocol"] == "iperf3"]
    if not mirrors:
        parser.error("net-catalog contains no iperf3 mirrors")
    args.out.mkdir(parents=True, exist_ok=True)
    assessment = assess(mirrors, probe(binary, args.out, "mirror", mirrors))
    (args.out / "mirror-health.json").write_text(json.dumps(assessment, indent=2) + "\n", encoding="utf-8")
    summary = render_summary(assessment)
    with args.summary.open("a", encoding="utf-8") as output:
        output.write(summary)
    print(summary, end="")
    strict = args.strict_fail_on_region_down == "true"
    for region, state in assessment["regions"].items():
        if state != "HEALTHY":
            level = "error" if state == "DOWN" and strict else "warning"
            print(f"::{level}::{region} is {state}; see the step summary for mirror details")
    return exit_code(assessment, strict)


if __name__ == "__main__":
    raise SystemExit(main())
