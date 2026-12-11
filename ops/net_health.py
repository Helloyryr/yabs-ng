"""Probe all built-in endpoints and summarize their reachability in Markdown."""
import argparse
from html import escape
import json
from pathlib import Path
import subprocess
from urllib.parse import urlsplit


def endpoint_key(node):
    if node.get("url"):
        url = urlsplit(node["url"])
        host, port = url.hostname, url.port or 443
    else:
        host, port = node["host"], node["port"]
    return node["region"], node["provider"], host, port


def configured_key(record, batch):
    region, provider, host, port = endpoint_key(record)
    for node in batch:
        key = endpoint_key(node)
        if key[:3] == (region, provider, host) and key[3] <= port <= (node.get("port_max") or key[3]):
            return key
    return None


def probe(binary, out, label, nodes):
    groups = {}
    for node in nodes:
        groups.setdefault(node["region"], []).append(node)

    observed = {}
    # A manifest chooses at most one mirror per region. Run successive mirror
    # batches so the health check actually observes the entire catalog.
    for index in range(max(map(len, groups.values()), default=0)):
        batch = [group[index] for group in groups.values() if index < len(group)]
        manifest = out / f"{label}-{index + 1}-manifest.json"
        report = out / f"{label}-{index + 1}.json"
        manifest.write_text(json.dumps({"version": 1, "nodes": batch}), encoding="utf-8")
        try:
            with report.open("w", encoding="utf-8") as output:
                subprocess.run([
                    str(binary), "run", "--net", "--no-upload", "--skip-mem", "--skip-disk", "--cpu-secs", "2",
                    "--max-duration", "70", "--net-manifest", str(manifest), "--json-out", "-",
                ], stdout=output, check=True, timeout=80)
            records = json.loads(report.read_text(encoding="utf-8"))["network"]["nodes"]
        except (subprocess.SubprocessError, ValueError, KeyError) as error:
            print(f"{label} batch {index + 1}: {error}")
            continue
        for node in records:
            key = configured_key(node, batch)
            if key is not None:
                observed[key] = node
    return observed


def needs_retry(node):
    return node is None or (
        not available(node) and node.get("status", "").lower() in {
            "timeout", "connectionrefused", "nodeunreachable", "unreachable", "failed"
        }
    )


def available(node):
    return node is not None and (node.get("send_mbps") is not None or node.get("recv_mbps") is not None)


def assess(catalog, first, retry):
    http = [node for node in catalog if node["protocol"] == "https"]
    regional = [node for node in catalog if node["protocol"] == "iperf3"]
    reached = sum(available(first.get(endpoint_key(node))) for node in http)
    persistent = 0
    incomplete = 0
    rows = []
    for configured in catalog:
        key = endpoint_key(configured)
        initial = first.get(key)
        current = retry.get(key, initial)
        regional_probe = configured["protocol"] == "iperf3"
        failed_twice = (regional_probe and initial is not None and key in retry
                        and needs_retry(initial) and needs_retry(current))
        persistent += failed_twice
        incomplete += current is None or (regional_probe and needs_retry(initial) and key not in retry)
        rows.append((configured, current, failed_twice, key in retry))
    reasons = []
    if reached == 0:
        reasons.append("All built-in HTTP(S) endpoints were unavailable.")
    if persistent * 5 > len(regional) * 3:
        reasons.append("More than 60% of the regional iperf3 endpoints produced no throughput on both attempts.")
    if incomplete:
        reasons.append(f"{incomplete} endpoints did not produce all required observations.")
    return reached, len(http), persistent, len(regional), rows, reasons


def failure_detail(node):
    directions = [
        f"{label} {node[key].replace('_', ' ')}"
        for label, key in (("send", "send_failure"), ("recv", "recv_failure"))
        if node.get(key)
    ]
    if directions:
        return "; ".join(directions)
    status = node.get("status", "").lower()
    connected = node.get("rtt_ms") is not None
    if status == "connectionrefused":
        return "connection refused"
    if status == "timeout":
        return "transfer timed out" if connected else "TCP probe timed out"
    if status in {"nodeunreachable", "unreachable", "failed"}:
        return "transfer failed after TCP handshake" if connected else "TCP connect failed (no RTT)"
    if status == "busy":
        return "endpoint busy"
    return "no probe result" if not node else "—"


def render_summary(assessment):
    reached, http_total, persistent, regional_total, rows, reasons = assessment
    lines = [
        "## Built-in network endpoint health", "",
        f"- HTTP(S) with a measured transfer: **{reached}/{http_total}**",
        f"- Regional iperf3 unavailable on both attempts: **{persistent}/{regional_total}**",
        "", "| Region | Provider | Endpoint | Protocol | TCP RTT | Send | Recv | Status | Detail |",
        "| --- | --- | --- | --- | ---: | ---: | ---: | --- | --- |",
    ]

    def measurement(node, field, unit):
        value = node.get(field)
        return f"{value:.1f} {unit}" if value is not None else "N/A"

    for configured, node, failed_twice, retried in rows:
        status = (node or {}).get("status", "not tested")
        status = {
            "Busy": "busy", "ConnectionRefused": "unreachable",
            "NodeUnreachable": "unreachable", "Timeout": "timeout",
        }.get(status, status)
        if status == "unreachable" and node.get("rtt_ms") is not None:
            status = "failed"
        if failed_twice:
            status += " twice"
        elif retried:
            status += " on retry"
        node = node or {}
        _, _, host, port = endpoint_key(configured)
        port = node.get("port", port)
        endpoint = f"[{host}]:{port}" if ":" in host else f"{host}:{port}"
        cells = [
            configured["region"], configured["provider"], endpoint, configured["protocol"],
            measurement(node, "rtt_ms", "ms"), measurement(node, "send_mbps", "Mbps"),
            measurement(node, "recv_mbps", "Mbps"), status, failure_detail(node),
        ]
        lines.append("| " + " | ".join(escape(" ".join(cell.split())).replace("|", "&#124;") for cell in cells) + " |")
    lines.extend(["", *(f"- {reason}" for reason in reasons), ""])
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("summary", type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve()
    args.out.mkdir(parents=True, exist_ok=True)
    catalog = json.loads(subprocess.check_output([str(binary), "net-catalog"], timeout=10))["nodes"]
    http = [node for node in catalog if node["protocol"] == "https"]
    regional = [node for node in catalog if node["protocol"] == "iperf3"]
    first = probe(binary, args.out, "https", http)
    first.update(probe(binary, args.out, "iperf3", regional))
    retry = probe(binary, args.out, "iperf3-retry", [
        node for node in regional if needs_retry(first.get(endpoint_key(node)))
    ])
    assessment = assess(catalog, first, retry)
    summary = render_summary(assessment)
    with args.summary.open("a", encoding="utf-8") as output:
        output.write(summary)
    print(summary, end="")
    return int(bool(assessment[-1]))


if __name__ == "__main__":
    raise SystemExit(main())
