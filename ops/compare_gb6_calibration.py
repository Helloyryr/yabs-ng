#!/usr/bin/env python3
"""Aggregate Native Index and optional Geekbench 6 CPU runs from platform artifacts."""

import argparse
import json
import math
from pathlib import Path
import re

from calibrate_cpu_v2 import KERNEL_IDS
from calibrate_cpu_v3 import KERNEL_IDS as V3_KERNEL_IDS

KERNELS_BY_REVISION = {
    10: KERNEL_IDS,
    11: V3_KERNEL_IDS,
}


def positive(value, name):
    if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value) or value <= 0:
        raise ValueError(f"{name} must be positive and finite")
    return value


def read_geekbench(text):
    """Parse CPU stdout locally. Never include the private result claim link."""
    scores = {}
    for label, points in re.findall(
        r"^[ \t]*(Single|Multi)-Core Score[ \t]*:?[ \t]+([0-9]+)[ \t\r]*$", text, flags=re.MULTILINE
    ):
        if label.lower() in scores:
            raise ValueError(f"Duplicate GB6 {label}-Core score")
        scores[label.lower()] = positive(int(points), f"GB6 {label}-Core")
    url = re.search(r"(?<!\S)https://browser\.geekbench\.com/v6/cpu/[0-9]+/?(?!\S)", text)
    if set(scores) != {"single", "multi"}:
        link = f" (result: {url.group()})" if url else ""
        raise ValueError("Geekbench 6 stdout has no complete CPU score pair" + link)
    if url:
        scores["result_url"] = url.group()
    return scores


def calibration_row(platform, report, gb6=None):
    cpu = report["cpu"]
    revision = report["suite_revision"]
    kernels = cpu["kernels"]
    ids = [kernel["id"] for kernel in kernels]
    expected = KERNELS_BY_REVISION.get(revision)
    if cpu.get("score_scale") != "native_index" or expected is None or sorted(ids) != sorted(expected):
        raise ValueError(f"{platform}: expected a complete Native Index v2 or v3 report")
    native = {
        "single": positive(cpu["single_core_score"], "Native Single-Core"),
        "multi": positive(cpu["multi_core_score"], "Native Multi-Core"),
    }
    pillars = ("int", "fp", "ai") if revision == 11 else ("int", "fp")
    # Older v2 artifacts can omit the entire optional subscore object.
    if revision == 10 and cpu.get("subscores") is None:
        pillars = ()
    subscores = {
        key: positive(cpu.get("subscores", {}).get(key), key)
        for pillar in pillars for key in (f"{pillar}_single", f"{pillar}_multi")
    }
    verdict = report["verdict"]
    # Preserve the report's ISA label, which can describe several SIMD
    # dispatch paths in a single Native v3 run.
    return {
        "platform": platform,
        "cpu_model": report["system"]["cpu"]["model_name"],
        "arch": report["envelope"]["arch"],
        "suite_revision": revision,
        "isa": cpu["method"].get("native_kernel") or cpu["score_label"],
        "score_label": cpu["score_label"],
        "native": native,
        "subscores": subscores,
        "geekbench6": gb6,
        "native_over_gb6": {key: native[key] / gb6[key] for key in native} if gb6 else None,
        "kernels": {kernel["id"]: positive(kernel["single_ops_per_sec"], kernel["id"])
                    for kernel in kernels},
        "rating": verdict["scorecard"]["cpu"],
        "verdict": verdict["final_title"],
    }


def collect(input_dir):
    results = []
    for path in sorted(input_dir.glob("*/native.json")):
        report = json.loads(path.read_text(encoding="utf-8"))
        gb6_path = path.with_name("gb6.txt")
        gb6 = read_geekbench(gb6_path.read_text(encoding="utf-8")) if gb6_path.is_file() else None
        results.append(calibration_row(path.parent.name.removeprefix("calibration-"), report, gb6))
    return results


def cell(value):
    return (str(value).replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
            .replace("|", "&#124;").replace("\n", " ").replace("\r", " "))


def markdown(rows, missing=()):
    lines = [
        "## CPU benchmark calibration", "",
        "| Platform | CPU model | Arch | Native scale / ISA | Native SC | Native MC | GB6 SC | GB6 MC | Native / GB6 SC | Native / GB6 MC | YABS-NG CPU |",
        "| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |",
    ]
    for row in rows:
        native = row["native"]
        gb6 = row["geekbench6"]
        ratio = row["native_over_gb6"]
        rating = row["rating"]
        values = [
            row["platform"], row["cpu_model"], row["arch"], row["score_label"],
            f"{native['single']:.1f}", f"{native['multi']:.1f}",
            gb6["single"] if gb6 else "—", gb6["multi"] if gb6 else "—",
            f"{ratio['single']:.3f}×" if ratio else "—", f"{ratio['multi']:.3f}×" if ratio else "—",
            f"{rating['grade']} · {rating['health']}",
        ]
        lines.append("| " + " | ".join(map(cell, values)) + " |")
    for row in rows:
        url = (row["geekbench6"] or {}).get("result_url")
        if url:
            lines.append(f"\n[{cell(row['platform'])} · Geekbench 6]({url})")
    if rows:
        platforms = [cell(row["platform"]) for row in rows]
        lines += ["", "### Native subscores (SC / MC)", "",
                  "| Platform | Int | FP | AI |", "| --- | ---: | ---: | ---: |"]
        for row in rows:
            scores = row["subscores"]
            pairs = [f"{scores[p + '_single']:.1f} / {scores[p + '_multi']:.1f}"
                     if p + "_single" in scores else "—" for p in ("int", "fp", "ai")]
            lines.append("| " + " | ".join([cell(row["platform"]), *pairs]) + " |")
        lines += ["", "### Single-core kernel throughput (ops/s)", "",
                  "| Kernel | " + " | ".join(platforms) + " |",
                  "| --- | " + " | ".join(["---:"] * len(rows)) + " |"]
        for kernel in KERNELS_BY_REVISION[11]:
            rates = [f"{row['kernels'][kernel]:,.1f}" if kernel in row["kernels"] else "—" for row in rows]
            if any(kernel in row["kernels"] for row in rows):
                lines.append(f"| {kernel} | " + " | ".join(rates) + " |")
    if any(row["geekbench6"] is None for row in rows):
        lines += ["", "— indicates an unavailable score or a kernel absent from that suite."]
    if missing:
        lines += ["", "Missing native reports for " + ", ".join(map(cell, missing)) + "."]
    if not rows:
        lines += ["", "No native CPU results were collected."]
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input-dir", required=True, type=Path)
    parser.add_argument("--json-out", required=True, type=Path)
    parser.add_argument("--markdown-out", required=True, type=Path)
    parser.add_argument("--expect", nargs="+", default=[])
    args = parser.parse_args()
    rows = collect(args.input_dir)
    missing = sorted(set(args.expect) - {row["platform"] for row in rows})
    args.json_out.write_text(json.dumps({"results": rows, "missing_platforms": missing},
                                        ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    args.markdown_out.write_text(markdown(rows, missing), encoding="utf-8")
    return int(bool(missing) or not rows)


if __name__ == "__main__":
    raise SystemExit(main())
