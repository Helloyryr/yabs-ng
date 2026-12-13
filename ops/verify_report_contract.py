#!/usr/bin/env python3
"""Fail fast on invalid benchmark contracts or over-wide terminal output."""

import argparse
import json
import math
import re
import unicodedata
from pathlib import Path

from jsonschema import Draft7Validator

ANSI = re.compile(r"\x1b\[[0-?]*[ -/]*[@-~]")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def read_json(path):
    def reject(token):
        raise ValueError(f"non-finite JSON number: {token}")

    def finite_number(token):
        number = float(token)
        require(math.isfinite(number), f"non-finite JSON number: {token}")
        return number

    return json.loads(path.read_text(encoding="utf-8"), parse_constant=reject, parse_float=finite_number)


def check_declared_fields(report, schema):
    # The public reader schema stays extensible. Writer verification walks the
    # same declarations, including fields inherited by refs and conditionals.
    def facets(rules):
        for rule in rules:
            if not isinstance(rule, dict):
                continue
            if "$ref" in rule:
                ref = schema
                for component in rule["$ref"].removeprefix("#/").split("/"):
                    ref = ref[component.replace("~1", "/").replace("~0", "~")]
                yield from facets([ref])
                continue
            yield rule
            for name in ("allOf", "anyOf", "oneOf"):
                yield from facets(rule.get(name, []))
            yield from facets([rule.get("then"), rule.get("else")])

    def visit(value, rules, path):
        declarations = list(facets(rules))
        if isinstance(value, dict):
            properties = {}
            for rule in declarations:
                for key, child in rule.get("properties", {}).items():
                    properties.setdefault(key, []).append(child)
            for key, child in value.items():
                require(key in properties, f"{path}: undeclared field {key!r}")
                visit(child, properties[key], f"{path}.{key}")
        elif isinstance(value, list):
            items = [d["items"] for d in declarations if isinstance(d.get("items"), dict)]
            for index, member in enumerate(value):
                visit(member, items, f"{path}[{index}]")

    visit(report, [schema], "$")


def columns(text):
    return sum(0 if unicodedata.category(char) in ("Mn", "Me", "Cf") else
               2 if unicodedata.east_asian_width(char) in ("W", "F") else 1
               for char in text)


def terminal_contract(path, width):
    text = ANSI.sub("", path.read_text(encoding="utf-8"))
    require("SPlus" not in text, f"{path}: Rust grade spelling")
    box = False
    for index, line in enumerate(text.splitlines(), 1):
        require(not any(ord(char) < 32 for char in line), f"{path}:{index}: control character")
        require(columns(line) <= width, f"{path}:{index}: display width {columns(line)} > {width}")
        if line.startswith("╭"):
            require(not box and line.endswith("╮"), f"{path}:{index}: broken top border")
            box = True
        elif box:
            if line.startswith("╰"):
                require(line.endswith("╯"), f"{path}:{index}: broken bottom border")
                box = False
            else:
                require(line.startswith("│") and line.endswith("│"), f"{path}:{index}: broken side border")
            require(columns(line) == width, f"{path}:{index}: incomplete frame")
    require(not box, f"{path}: unclosed frame")


def full_workload(report):
    cpu, memory, disk = (report[key] for key in ("cpu", "memory", "disk"))
    require(cpu["single_core_score"] > 0 and cpu["multi_core_score"] > 0, "CPU benchmark did not finish")
    require(memory and memory["seq_copy_gbps"] > 0, "memory benchmark did not finish")
    method = memory["method"]
    llc = method["cache"].get("llc_bytes")
    budget = method["allocation_budget_bytes"]
    require(2 * method["bytes_per_bandwidth_array"] <= budget, "bandwidth arrays exceed memory budget")
    if method.get("available_memory_bytes") is not None:
        require(budget <= method["available_memory_bytes"] // 4, "memory budget exceeds 25%")
    alignment = method.get("pmd_alignment_bytes", 1)
    require(all(p["working_set_bytes"] <= budget for p in method["latency"]),
            "pointer-chase working set exceeds memory budget")
    require(all(p["working_set_bytes"] < alignment or p["working_set_bytes"] % alignment == 0
                for p in method["latency"]), "pointer-chase working set is not PMD-aligned")
    if llc:
        target = max(64 * 1024**2, 4 * llc)
        require(method["dram_target_bytes"] == target, "DRAM target does not follow LLC size")
        feasible_target = target
        if target >= alignment:
            feasible_target = (target + alignment - 1) // alignment * alignment
        if budget >= feasible_target:
            require(any(p["working_set_bytes"] >= target and p["region"] == "dram" for p in method["latency"]),
                    "DRAM target was feasible but not measured")
        else:
            require(not any(p["region"] == "dram" for p in method["latency"]),
                    "budget-limited working set labeled DRAM")
    require(disk["direct_io_effective"], "disk direct I/O is unavailable")
    if report["suite_revision"] >= 7:
        if cpu.get("score_scale") == "native_index":
            require(cpu["method"].get("optimization_level") in {"2", "3"},
                    "full native benchmark requires an optimized build")
        require(all(b.get("access_pattern") in {"random", "sequential"} for b in disk["blocks"]),
                "disk workloads must declare their access pattern")
    require({b["block_size"] for b in disk["blocks"]} == {"4K", "64K", "512K", "1M"},
            "disk throughput matrix is incomplete")
    low_queue = {p["iodepth"]: p["p99_ms"] for p in disk["latency_4k"]}
    require(1 in low_queue, "missing independent 4 KiB QD1 probe")
    verdict = report["verdict"]
    findings = verdict.get("warnings", []) + verdict.get("watches", [])
    if max(low_queue.values()) <= 5:
        require(not any("storage tail latency" in line.lower() for line in findings),
                "storage tail latency finding without an elevated 4 KiB low-queue P99")


def calibrated_v3_contract(report):
    """Require the current writer and complete CPU measurements in CI smoke runs."""
    cpu = report["cpu"]
    require(report["suite_revision"] == 11 and cpu.get("score_scale") == "native_index"
            and cpu["score_label"].startswith("Native v3 · 50/30/20 · "),
            "expected calibrated Native v3 CPU scores")
    require(cpu["single_core_score"] > 0 and cpu["multi_core_score"] > 0,
            "CPU benchmark did not complete")
    native_cpu_contract(report)


def native_cpu_contract(report):
    cpu = report["cpu"]
    revision = report["suite_revision"]
    if revision not in (10, 11) or cpu.get("score_scale") != "native_index":
        return
    require("sha256_kernel" not in cpu["method"], "native CPU suite reports a legacy SHA-256 path")
    if cpu["single_core_score"] <= 0:
        require("kernels" not in cpu and "subscores" not in cpu, "unmeasured CPU has scores")
        return
    if revision == 11:
        from calibrate_cpu_v3 import KERNEL_CATEGORIES, KERNEL_IDS
        require(cpu["engine"] == "native-v3-separate-task", "unexpected Native v3 engine")
        require(cpu["subscores"]["ai_single"] > 0, "missing single-core AI subscore")
        require((cpu["multi_core_score"] > 0) == (cpu["subscores"].get("ai_multi", 0) > 0),
                "AI subscore does not match multi-core availability")
    else:
        from calibrate_cpu_v2 import KERNEL_IDS
        KERNEL_CATEGORIES = ("integer",) * 4 + ("floating_point",) * 2
    kernels = cpu.get("kernels", [])
    require([kernel["id"] for kernel in kernels] == list(KERNEL_IDS), "invalid native CPU kernel order")
    require([kernel["category"] for kernel in kernels] == list(KERNEL_CATEGORIES), "invalid native CPU kernel category")
    slices_per_round = 2 * len(KERNEL_IDS)
    single_rounds = len(kernels[0]["single_round_ops_per_sec"])
    multi_rounds = len(kernels[0].get("multi_round_ops_per_sec", []))
    require(len(cpu["method"]["single_slice_scores"]) == slices_per_round * single_rounds,
            "single-core telemetry does not contain complete rounds")
    multi_series = cpu["method"].get("multi_slice_scores", [])
    require(len(multi_series) == slices_per_round * multi_rounds,
            "multi-core telemetry does not contain complete rounds")
    series = report["telemetry_series"]
    if any("sample_count" in point for point in series):
        require(len(series) <= 120, "too many compacted CPU telemetry buckets")
        offset = 0
        for point in series:
            count = point.get("sample_count", 0)
            bucket = multi_series[offset:offset + count]
            require(count > 0 and len(bucket) == count, "invalid compacted CPU telemetry coverage")
            offset += count
            score = point["ops_score"]
            require(score["state"] == "measured" and min(bucket) <= score["value"] <= max(bucket),
                    "compacted CPU telemetry mean is outside the bucket")
            require(point.get("ops_score_floor") == min(bucket), "incorrect compacted CPU throughput floor")
        require(offset == len(multi_series), "compacted CPU telemetry did not cover every raw slice")
    else:
        require([point["ops_score"]["value"] for point in series
                 if point["ops_score"]["state"] == "measured"] == multi_series,
                "report telemetry disagrees with normalized multi-core slices")
    require(all(len(kernel["single_round_ops_per_sec"]) == single_rounds
                and len(kernel.get("multi_round_ops_per_sec", [])) == multi_rounds for kernel in kernels),
            "kernel telemetry round counts differ")
    require(cpu["subscores"]["int_single"] > 0 and cpu["subscores"]["fp_single"] > 0,
            "missing single-core subscores")



def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("--terminal", type=Path)
    parser.add_argument("--width", type=int, default=88)
    parser.add_argument("--strict-fields", action="store_true", help="reject fields absent from the writer contract")
    parser.add_argument("--full", action="store_true", help="require CPU, memory and disk workloads")
    parser.add_argument("--disk-dir", type=Path, help="require a clean temporary workload directory")
    parser.add_argument("--platform", choices=["linux", "macos"])
    parser.add_argument("--native-kernel", choices=["neon", "avx2_fma", "scalar", "avx2_fma_vnni", "avx512_vnni"])
    args = parser.parse_args()

    try:
        schema = read_json(Path(__file__).resolve().parents[1] / "schema/yabs-report-1.schema.json")
        Draft7Validator.check_schema(schema)
        report = read_json(args.report)
        Draft7Validator(schema).validate(report)
        if args.strict_fields:
            check_declared_fields(report, schema)
            native_cpu_contract(report)
        require("SPlus" not in args.report.read_text(encoding="utf-8"), "Rust grade spelling in JSON")
        if args.full:
            full_workload(report)
        if args.platform:
            require(report["system"]["os"] == args.platform, "wrong OS in report")
        if args.native_kernel:
            require(report["cpu"]["method"]["native_kernel"] == args.native_kernel,
                    "unexpected native CPU kernel")
        if args.platform == "macos":
            for key in ("avg_steal_pct", "psi_cpu_some_pct", "cgroup_throttled_pct"):
                require(report["stability"][key] == {"state": "unavailable", "value": "unsupported_platform"},
                        f"macOS {key} must be unsupported")
        if args.terminal:
            terminal_contract(args.terminal, args.width)
        if args.disk_dir:
            require(not any(args.disk_dir.iterdir()), "temporary workload directory is not empty")
    except Exception as error:
        parser.exit(1, f"FAIL {args.report}: {error}\n")
    print(f"PASS {args.report}: Schema {report['schema_version']}"
          f"{', CPU + memory + disk' if args.full else ''}"
          f"{', terminal <= ' + str(args.width) + ' columns' if args.terminal else ''}"
          f"{', no workload residue' if args.disk_dir else ''}")


if __name__ == "__main__":
    main()
