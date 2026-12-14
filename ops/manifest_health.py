#!/usr/bin/env python3
"""Audit a published public iperf3 manifest without starting throughput tests."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import errno
import ipaddress
import json
from pathlib import Path
import secrets
import socket
import time
from urllib.request import urlopen

from probe_network_mirrors import validate_public_manifest

DEFAULT = "https://raw.githubusercontent.com/Helloyryr/yabs-ng/mirrors-data/mirrors-v1.json"
ALERT_AFTER = 2
NO_ROUTE = {"ENETUNREACH", "EAFNOSUPPORT", "EADDRNOTAVAIL"}


def read_manifest(source):
    if source.startswith("https://"):
        with urlopen(source, timeout=10) as response:
            raw = response.read(65537)
    else:
        raw = Path(source).read_bytes()
    if len(raw) > 65536:
        raise ValueError("manifest exceeds 64 KiB")
    data = json.loads(raw)
    validate_public_manifest(data, allow_other_protocols=True)
    data["nodes"] = [node for node in data["nodes"] if node["protocol"] == "iperf3"]
    if not data["nodes"]:
        raise ValueError("no iperf3 nodes in manifest")
    for node in data["nodes"]:
        if len(ports(node)) > 32:
            raise ValueError("public control port range exceeds 32 ports")
    return data


def ports(node):
    start = node.get("port", 5201)
    return range(start, node.get("port_max", start) + 1)


def handshake(address, port):
    start = time.monotonic()
    result = {"port": port, "tcp": False}
    try:
        with socket.create_connection((str(address), port), timeout=1.5) as sock:
            result.update(tcp=True, rtt_ms=round(1000 * (time.monotonic() - start), 2))
            # iperf3 control cookie. Stop at PARAM_EXCHANGE, before requesting streams.
            sock.sendall(secrets.token_hex(18).encode("ascii") + b"\0")
            reply = sock.recv(1)
            result["status"] = {b"\x09": "ok", b"\xff": "busy"}.get(reply, "bad_handshake")
    except TimeoutError:
        result["status"] = "timeout"
    except OSError as exc:
        result["status"] = errno.errorcode.get(exc.errno, "failed")
    return result


def inspect_node(node):
    attempts = []
    for key, family in (("ipv4", socket.AF_INET), ("ipv6", socket.AF_INET6)):
        if not node.get(key, True):
            continue
        try:
            records = socket.getaddrinfo(node["host"], None, family, socket.SOCK_STREAM)
        except socket.gaierror:
            attempts.append(dict(family=key, status="dns"))
            continue
        # Pin the numeric address so a second DNS lookup cannot redirect a probe.
        addresses = [ipaddress.ip_address(record[4][0]) for record in records]
        public = next((ip for ip in addresses if ip.is_global and not ip.is_multicast
                       and not ip.is_reserved and not ip.is_unspecified), None)
        if not public:
            attempts.append(dict(family=key, status="non_public"))
            continue
        for port in ports(node):
            attempt = handshake(public, port)
            attempts.append(dict(family=key, **attempt))
            if attempt["status"] in NO_ROUTE:
                break
    return attempts


def identity(node):
    return node["region"], node["host"].lower(), ports(node)


def audit(manifest, previous):
    prior = {identity(row["node"]): row["failures"] for row in previous.get("results", [])}
    rows = []
    nodes = manifest["nodes"]
    with ThreadPoolExecutor(max_workers=8) as pool:
        for node, attempts in zip(nodes, pool.map(inspect_node, nodes), strict=True):
            ready = sum(a["status"] == "ok" for a in attempts)
            busy = sum(a["status"] == "busy" for a in attempts)
            replies = ready + busy
            offline = all(a["status"] in NO_ROUTE for a in attempts)
            state = "ok" if ready else "busy" if busy else "unknown" if offline else "down"
            streak = prior.get(identity(node), 0)
            failures = streak + 1 if state == "down" else streak if offline else 0
            rows.append(dict(node=node, attempts=attempts, status=state, failures=failures,
                             busy_pct=round(100 * busy / replies, 1) if replies else None))
    return {"results": rows}


def filtered(report):
    rows = report["results"]
    # Keep the original regional pool if the observer has no usable alternative.
    live = {r["node"]["region"] for r in rows if r["status"] in ("ok", "busy")}
    nodes = [r["node"] for r in rows if r["status"] != "down" or r["node"]["region"] not in live]
    return {"version": 1, "nodes": nodes}


def summary(report):
    lines = ["## iperf3 control health", "", "| Host | IPv4 | IPv6 | Busy / replies | Consecutive failures |",
             "|---|---|---|---|---|"]
    alerts = []
    for row in report["results"]:
        host = row["node"]["host"]
        stacks = []
        for family in ("ipv4", "ipv6"):
            states = [a["status"] for a in row["attempts"] if a["family"] == family]
            stacks.append(", ".join(f"{s} ×{states.count(s)}" for s in sorted(set(states))) or "—")
        busy = "—" if row["busy_pct"] is None else f"{row['busy_pct']}%"
        lines.append(f"| {host} | {stacks[0]} | {stacks[1]} | {busy} | {row['failures']} |")
        if row["status"] == "down" and row["failures"] >= ALERT_AFTER:
            alerts.append(f"**WARNING** {host} unavailable for {row['failures']} consecutive checks")
    return "\n".join(lines + [""] + alerts)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", default=DEFAULT, help="local JSON file or HTTPS URL")
    parser.add_argument("--dry-run", action="store_true", help="validate and list nodes without probing")
    parser.add_argument("--json-out", type=Path)
    parser.add_argument("--previous", type=Path, help="previous report for consecutive failure counts")
    parser.add_argument("--filtered-out", type=Path, help="write a separate iperf3-only candidate manifest")
    args = parser.parse_args()
    outputs = [p.resolve() for p in (args.json_out, args.filtered_out) if p]
    if len(set(outputs)) != len(outputs) or Path(args.manifest).resolve() in outputs:
        parser.error("input manifest and output paths must be distinct")
    data = read_manifest(args.manifest)
    if args.dry_run:
        report = {"dry_run": True, "nodes": data["nodes"]}
        print(json.dumps(report, indent=2))
    else:
        previous = json.loads(args.previous.read_bytes()) if args.previous else {}
        report = audit(data, previous)
        print(summary(report))
        if args.filtered_out:
            args.filtered_out.write_text(json.dumps(filtered(report), indent=2) + "\n")
    if args.json_out:
        args.json_out.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
