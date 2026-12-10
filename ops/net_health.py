"""Probe all built-in endpoints and summarize their reachability in Markdown."""
import argparse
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
                    str(binary), "run", "--net", "--skip-mem", "--skip-disk", "--cpu-secs", "2",
                    "--max-duration", "70", "--net-manifest", str(manifest), "--json-out", "-",
                ], stdout=output, check=True, timeout=80)
            records = json.loads(report.read_text(encoding="utf-8"))["network"]["nodes"]
        except (subprocess.SubprocessError, ValueError, KeyError) as error:
            print(f"{label} batch {index + 1}: {error}")
            continue
        observed.update((endpoint_key(node), node) for node in records)
    return observed


def needs_retry(node):
    return node is None or (node.get("rtt_ms") is None and node["status"] in {"Timeout", "NodeUnreachable"})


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
        reasons.append("More than 60% of the regional iperf3 endpoints were unreachable on both attempts.")
    if incomplete:
        reasons.append(f"{incomplete} endpoints did not produce all required observations.")
    return reached, len(http), persistent, len(regional), rows, reasons


def render_summary(assessment):
    reached, http_total, persistent, regional_total, rows, reasons = assessment
    lines = [
        "## Built-in network endpoint health", "",
        f"- HTTP(S) with a measured transfer: **{reached}/{http_total}**",
        f"- Regional iperf3 unreachable on both attempts: **{persistent}/{regional_total}**",
        "", "| Region | Provider | Protocol | TCP RTT | Send | Recv | Status |",
        "| --- | --- | --- | ---: | ---: | ---: | --- |",
    ]

    def measurement(node, field, unit):
        value = node.get(field)
        return f"{value:.1f} {unit}" if value is not None else "N/A"

    for configured, node, failed_twice, retried in rows:
        status = (node or {}).get("status", "not tested")
        status = {"Busy": "busy", "NodeUnreachable": "unreachable", "Timeout": "timeout"}.get(status, status)
        if failed_twice:
            status += " twice"
        elif retried:
            status += " on retry"
        node = node or {}
        cells = [
            configured["region"], configured["provider"], configured["protocol"],
            measurement(node, "rtt_ms", "ms"), measurement(node, "send_mbps", "Mbps"),
            measurement(node, "recv_mbps", "Mbps"), status,
        ]
        lines.append("| " + " | ".join(cell.replace("|", "\\|") for cell in cells) + " |")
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
    with args.summary.open("a", encoding="utf-8") as output:
        output.write(render_summary(assessment))
    return int(bool(assessment[-1]))


if __name__ == "__main__":
    raise SystemExit(main())
