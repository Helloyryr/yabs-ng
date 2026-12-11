#!/usr/bin/env python3
"""Aggregate yabs-ng CI distro-matrix outputs into a single Markdown summary
and optionally archive multi-version history into the ci-history branch."""

from __future__ import annotations

import argparse
from collections import Counter
import datetime as dt
import json
import shutil
from pathlib import Path
from typing import Any


from ci_distro_smoke import DISTROS


DISTRO_ORDER = [image for image, _, _ in DISTROS]


def order_key(image: str) -> tuple[int, str]:
    try:
        return (DISTRO_ORDER.index(image), image)
    except ValueError:
        return (len(DISTRO_ORDER), image)


def esc_cell(text: str) -> str:
    return text.replace("|", "\\|").replace("\n", " ").strip()


def fmt_opt_pct(val: Any) -> str:
    if val is None:
        return "N/A"
    try:
        return f"{float(val):.1f}%"
    except (TypeError, ValueError):
        return "N/A"


def metric_value(value: Any) -> int | float | None:
    if isinstance(value, dict):
        return value.get("value") if value.get("state") == "measured" else None
    # Historical scalar zero did not distinguish missing observation from zero.
    return value if isinstance(value, (int, float)) and value != 0 else None


def load_entries(input_dir: Path) -> list[dict[str, Any]]:
    entries: list[dict[str, Any]] = []
    for meta_path in sorted(input_dir.rglob("meta.json")):
        folder = meta_path.parent
        meta = json.loads(meta_path.read_text(encoding="utf-8"))
        report_path = folder / "report.json"
        term_path = folder / "terminal.txt"
        audit_path = folder / "audit.txt"
        report = (
            json.loads(report_path.read_text(encoding="utf-8"))
            if report_path.exists() and report_path.stat().st_size > 0
            else None
        )
        terminal = (
            term_path.read_text(encoding="utf-8", errors="replace").strip()
            if term_path.exists()
            else ""
        )
        entries.append(
            {
                "image": meta.get("image", folder.name),
                "pkg": meta.get("pkg", "-"),
                "slug": meta.get("slug", folder.name),
                "exit_code": int(meta.get("exit_code", 1)),
                "report": report,
                "terminal": terminal,
                "audit": audit_path.read_text(encoding="utf-8") if audit_path.exists() else "",
            }
        )

    received = {entry["image"] for entry in entries}
    entries.extend({
        "image": image,
        "pkg": "-",
        "slug": image,
        "exit_code": None,
        "report": None,
        "terminal": "",
    } for image in DISTRO_ORDER if image not in received)
    entries.sort(key=lambda e: order_key(e["image"]))
    return entries


def extract_row(entry: dict[str, Any]) -> dict[str, Any]:
    rep = entry["report"]
    passed = entry["exit_code"] == 0 and rep is not None
    status = "PASS" if passed else "MISSING" if entry["exit_code"] is None else "FAIL"
    if not rep:
        return {
            "image": entry["image"],
            "pkg": entry["pkg"],
            "passed": False,
            "status": status,
            "distro": "-",
            "kernel": "-",
            "cpu": "-",
            "sc": None,
            "mc": None,
            "threads": None,
            "steal": None,
            "cpu_psi": None,
            "freq_drop": None,
            "verdict": "No smoke-test artifact" if status == "MISSING" else f"exit {entry['exit_code']}",
            "elapsed_ms": None,
            "topology": "-", "scaling": "-", "sc_cv": None, "virt_stack": "-",
        }

    sys_info = rep.get("system", {})
    cpu_info = sys_info.get("cpu", {})
    cpu_res = rep.get("cpu", {})
    stab = rep.get("stability", {})
    verdict = rep.get("verdict", {})
    sc_cpu = verdict.get("scorecard", {}).get("cpu", {})
    timings = rep.get("timings", {})

    grade = sc_cpu.get("grade", "-")
    if not rep.get("schema_version"):
        grade = {"SPlus": "S+", "Rtt": "RTT", "Na": "-"}.get(grade, grade)
    health = str(sc_cpu.get("health", "-")).upper()
    short_label = verdict.get("short_label", "")
    archetype = verdict.get("archetype", "")
    verdict_short = f"CPU [{grade} · {health}] · {short_label} ({archetype})"

    topology = cpu_info.get("topology") or {}
    physical = metric_value(topology.get("physical_cores"))
    logical = topology.get("logical_cpus")
    topo = f"{physical}P/{logical}L" if physical is not None else f"{logical}L" if logical else "-"
    scaling = cpu_res.get("scaling_ratio")
    layers = sys_info.get("virt", {}).get("layers") or {}
    containers = (layers.get("containers") or {}).get("value")
    if isinstance(containers, list):
        containers = ["kubernetes"] if "kubernetes" in containers else [
            k for k in containers if k != "containerd" or not {"docker", "podman"}.intersection(containers)
        ]
    else:
        containers = []
    hypervisor = (layers.get("hypervisor") or {})
    names = {"docker": "Docker", "containerd": "containerd", "kubernetes": "Kubernetes",
             "podman": "Podman", "hyper_v": "Hyper-V", "kvm": "KVM", "nitro": "Nitro",
             "aws": "AWS", "azure": "Azure", "google_cloud": "Google Cloud"}
    parts = containers + ([hypervisor["value"]] if hypervisor.get("state") == "measured"
                          and hypervisor["value"] != "none_detected" else [])
    cloud = layers.get("cloud") or layers.get("additional_cloud")
    if cloud:
        parts.append(cloud)
    virt = " │ ".join(names.get(value, value) for value in parts) or sys_info.get("virt", {}).get("hypervisor", "-")

    return {
        "image": entry["image"],
        "pkg": entry["pkg"],
        "passed": passed,
        "status": status,
        "distro": sys_info.get("distro", "-"),
        "kernel": sys_info.get("kernel_release", "-"),
        "cpu": " ".join(str(cpu_info.get("model_name", "-")).split()),
        "sc": cpu_res.get("single_core_score"),
        "mc": cpu_res.get("multi_core_score"),
        "threads": cpu_res.get("threads_used"),
        "topology": topo,
        "scaling": f"{scaling:.2f}x" if isinstance(scaling, (int, float)) else "-",
        "sc_cv": cpu_res.get("sc_cv_pct"),
        "virt_stack": virt,
        "steal": metric_value(stab.get("avg_steal_pct")),
        "cpu_psi": metric_value(stab.get("psi_cpu_some_pct")),
        "freq_drop": metric_value(stab.get("freq_drop_pct")),
        "verdict": verdict_short,
        "elapsed_ms": timings.get("total_ms"),
    }


def render_summary_md(
    entries: list[dict[str, Any]],
    rows: list[dict[str, Any]],
    *,
    version: str,
    ref_name: str,
    sha_short: str,
    timestamp_utc: str,
    run_url: str,
) -> str:
    total = len(rows)
    passed = sum(1 for r in rows if r["passed"])
    lines: list[str] = []

    lines.append(f"# YABS-NG v{version} Distribution Package Smoke Tests")
    lines.append("")
    meta_parts = [
        f"**Version:** `v{version}`",
        f"**Ref:** `{ref_name}`",
        f"**Commit:** `{sha_short}`",
        f"**Date (UTC):** `{timestamp_utc}`",
        f"**Installation and smoke tests passed:** `{passed}/{total}`",
    ]
    if run_url:
        meta_parts.append(f"**Workflow:** [GitHub Actions Run]({run_url})")
    lines.append(" · ".join(meta_parts))
    lines.append("")

    if not rows:
        lines.append("> No distro-matrix results were collected in this run.")
        return "\n".join(lines) + "\n"

    lines.append("Each container uses the runner kernel and runs a short CPU-only measurement. "
                 "Scores are observations on the assigned runners.")
    lines.append("")
    lines.append(
        "| Smoke test | Image | Pkg | Detected Distro | CPU Model | Topology | SC | MC | Scaling | SC CV% | Virt Stack | Steal | CPU PSI | Freq Drop | Verdict |"
    )
    lines.append(
        "| :---: | :--- | :---: | :--- | :--- | :--- | ---: | ---: | ---: | ---: | :--- | ---: | ---: | ---: | :--- |"
    )

    for r in rows:
        status = r["status"]
        sc_s = f"{r['sc']:.1f}" if isinstance(r["sc"], (int, float)) else "-"
        if isinstance(r["mc"], (int, float)):
            t_sfx = f" ({r['threads']}T)" if r["threads"] else ""
            mc_s = f"{r['mc']:.1f}{t_sfx}"
        else:
            mc_s = "-"
        lines.append(
            f"| {status} | `{esc_cell(r['image'])}` | `{esc_cell(r['pkg'])}` "
            f"| {esc_cell(r['distro'])} | {esc_cell(r['cpu'])} "
            f"| {r['topology']} | {sc_s} | {mc_s} | {r['scaling']} | {fmt_opt_pct(r['sc_cv'])} | {esc_cell(r['virt_stack'])} | {fmt_opt_pct(r['steal'])} | {fmt_opt_pct(r['cpu_psi'])} "
            f"| {fmt_opt_pct(r['freq_drop'])} | {esc_cell(r['verdict'])} |"
        )

    lines.append("")
    lines.append("## Detailed Terminal Outputs")
    lines.append("")
    for entry, r in zip(entries, rows):
        status = r["status"]
        sc_tag = f"SC {r['sc']:.1f}" if isinstance(r["sc"], (int, float)) else "no score"
        summary_label = (
            f"[{status}] {r['image']} ({r['distro']}) — {sc_tag} · {r['verdict']}"
        )
        lines.append("<details>")
        lines.append(f"<summary>{summary_label}</summary>")
        lines.append("")
        lines.append("```text")
        lines.append(entry["terminal"] or "(no terminal output captured)")
        lines.append("```")
        lines.append("")
        if entry.get("audit"):
            lines.extend(["Audit view", "", "```text", entry["audit"].strip(), "```", ""])
        lines.append("</details>")
        lines.append("")

    return "\n".join(lines)


def update_history_repo(
    history_dir: Path,
    *,
    run_slug: str,
    version: str,
    ref_name: str,
    sha_short: str,
    timestamp_utc: str,
    run_url: str,
    rows: list[dict[str, Any]],
    summary_md_path: Path,
    results_json_path: Path,
) -> None:
    run_dir = history_dir / "runs" / run_slug
    run_dir.mkdir(parents=True, exist_ok=True)
    shutil.copy2(summary_md_path, run_dir / "summary.md")
    shutil.copy2(results_json_path, run_dir / "results.json")
    shutil.copy2(summary_md_path, history_dir / "latest.md")

    total = len(rows)
    passed = sum(1 for r in rows if r["passed"])
    index_path = history_dir / "index.json"
    if index_path.exists():
        index_data = json.loads(index_path.read_text(encoding="utf-8"))
        if not isinstance(index_data, list):
            index_data = []
    else:
        index_data = []

    record = {
        "run_slug": run_slug,
        "version": version,
        "ref_name": ref_name,
        "sha": sha_short,
        "timestamp_utc": timestamp_utc,
        "passed": passed,
        "total": total,
        "run_url": run_url,
    }
    index_data = [item for item in index_data if item.get("run_slug") != run_slug]
    index_data.insert(0, record)
    index_data.sort(key=lambda x: x.get("timestamp_utc", ""), reverse=True)
    index_path.write_text(
        json.dumps(index_data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )

    readme_lines = [
        "# YABS-NG Multi-Version CI History",
        "",
        "Automated cross-distro benchmark & compatibility archive generated by GitHub Actions.",
        "View the most recent run directly in [`latest.md`](latest.md).",
        "",
        "| Run ID | Version | Ref | Commit | Date (UTC) | Distros Passed | Artifacts |",
        "| :--- | :---: | :--- | :---: | :--- | :---: | :--- |",
    ]
    for item in index_data:
        slug = item["run_slug"]
        ver = item.get("version", "-")
        ref = item.get("ref_name", "-")
        sha = item.get("sha", "-")
        ts = item.get("timestamp_utc", "-")
        p = item.get("passed", 0)
        t = item.get("total", 0)
        links = f"[Summary](runs/{slug}/summary.md) · [JSON](runs/{slug}/results.json)"
        if item.get("run_url"):
            links += f" · [Actions]({item['run_url']})"
        readme_lines.append(
            f"| `{slug}` | `v{ver}` | `{ref}` | `{sha}` | `{ts}` | `{p}/{t}` | {links} |"
        )
    readme_lines.append("")
    (history_dir / "README.md").write_text("\n".join(readme_lines), encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description="Generate yabs-ng CI matrix summary & history")
    parser.add_argument("--input-dir", type=Path, required=True)
    parser.add_argument("--out-dir", type=Path, required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--ref-name", required=True)
    parser.add_argument("--sha", required=True)
    parser.add_argument("--run-url", default="")
    parser.add_argument("--history-dir", type=Path, default=None)
    parser.add_argument("--run-slug", default="")
    parser.add_argument("--require-all", action="store_true", help="Fail after writing reports unless all distros passed exactly once")
    args = parser.parse_args()

    ts_utc = dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%d %H:%M UTC")
    sha_short = args.sha[:7]

    entries = load_entries(args.input_dir)
    rows = [extract_row(e) for e in entries]

    args.out_dir.mkdir(parents=True, exist_ok=True)
    summary_md = render_summary_md(
        entries,
        rows,
        version=args.version,
        ref_name=args.ref_name,
        sha_short=sha_short,
        timestamp_utc=ts_utc,
        run_url=args.run_url,
    )
    summary_path = args.out_dir / "summary.md"
    summary_path.write_text(summary_md, encoding="utf-8")

    payload = {
        "version": args.version,
        "ref_name": args.ref_name,
        "sha": args.sha,
        "timestamp_utc": ts_utc,
        "run_url": args.run_url,
        "summary_rows": rows,
        "reports": [
            {
                "image": e["image"],
                "pkg": e["pkg"],
                "exit_code": e["exit_code"],
                "report": e["report"],
            }
            for e in entries
        ],
    }
    results_path = args.out_dir / "results.json"
    results_path.write_text(
        json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )

    if args.require_all:
        observed = Counter(e["image"] for e in entries if e["exit_code"] is not None)
        if observed != Counter(DISTRO_ORDER) or not all(row["passed"] for row in rows):
            parser.exit(1, "Expected exactly one passing smoke report per configured distro. See summary.md.\n")

    if args.history_dir is not None:
        slug = args.run_slug or f"v{args.version}-{sha_short}"
        update_history_repo(
            args.history_dir,
            run_slug=slug,
            version=args.version,
            ref_name=args.ref_name,
            sha_short=sha_short,
            timestamp_utc=ts_utc,
            run_url=args.run_url,
            rows=rows,
            summary_md_path=summary_path,
            results_json_path=results_path,
        )


if __name__ == "__main__":
    main()
