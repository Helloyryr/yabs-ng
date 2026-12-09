use super::primitives::{format_subscore_badge, render_kv_block, write_section_header};
use super::RenderCtx;
use crate::format::{
    format_bw_mbps, format_lat_ms, format_net_mbps, memory_latency, virt_environment,
};
use crate::style::visible_width;
use std::fmt::Write;
use yabs_core::bench_model::ReportV1;
use yabs_core::metric::Metric;
use yabs_core::rating::{HealthStatus, StabilityTelemetry};

pub(super) fn render(
    out: &mut String,
    report: &ReportV1,
    artifacts: &[(&str, String)],
    ctx: &RenderCtx,
) {
    let st = ctx.st;
    let write = |out: &mut String, label: &str, values: &[String]| {
        let value = values.join(&ctx.sep);
        render_kv_block(out, &[(label, &value)], 12, ctx.width);
    };
    let sys = &report.system;
    let verdict = &report.verdict;
    write_section_header(out, ctx.width, ctx.compact, st, "▸ PERFORMANCE SUMMARY");

    let mut platform = vec![sys.distro.clone(), sys.arch.clone()];
    platform.extend(
        virt_environment(&sys.virt, false)
            .into_iter()
            .map(|(_, value)| value)
            .filter(|value| {
                !matches!(
                    value.as_str(),
                    "N/A" | "None detected" | "No hypervisor detected"
                )
            }),
    );
    write(out, "System", &platform);
    let cpu = &report.cpu;
    let cpu_spec = format!(
        "{} ({})",
        sys.cpu.model_name,
        crate::format::cpu_topology(sys)
    );
    let mut single = format!("Single {:.0}", cpu.single_core_score);
    if let Some(cv) = cpu.sc_cv_pct {
        single.push_str(&format!(" (±{cv:.1}%)"));
    }
    let ratio = cpu.scaling_ratio.or_else(|| {
        yabs_core::bench_model::CpuBenchResult::score_ratio(
            cpu.single_core_score,
            cpu.multi_core_score,
        )
    });
    let mut multi = if cpu.threads_used == 0 {
        "Multi N/A".into()
    } else {
        let mut score = format!("Multi {:.0} ({}T", cpu.multi_core_score, cpu.threads_used);
        if let Some(ratio) = ratio {
            score.push_str(&format!(" · {ratio:.2}x"));
        }
        if let Some(cv) = cpu.mc_cv_pct.filter(|cv| *cv >= 6.0) {
            score.push_str(&format!(", ±{cv:.1}%"));
        }
        score.push(')');
        score
    };
    let label = cpu.score_label.strip_prefix("Native Index").map_or_else(
        || format!("[{}]", cpu.score_label),
        |isa| format!("[Native{isa}]"),
    );
    let score_width = ctx.width.saturating_sub(16);
    let multi_has_room = visible_width(&multi) + 1 + visible_width(&label) <= score_width;
    if multi_has_room {
        multi.push(' ');
        multi.push_str(&label);
    }
    let scores = format!("{single}{}{multi}", ctx.sep);
    let mut cpu_rows = vec![("CPU", cpu_spec.as_str())];
    if cpu.single_core_score <= 0.0 {
        cpu_rows.push(("", "Benchmark unavailable"));
    } else if multi_has_room && visible_width(&scores) <= score_width {
        cpu_rows.push(("", &scores));
    } else {
        cpu_rows.extend([("", single.as_str()), ("", multi.as_str())]);
        if !multi_has_room {
            cpu_rows.push(("", label.as_str()));
        }
    }
    render_kv_block(out, &cpu_rows, 12, ctx.width);
    write(out, "Contention", &[contention_summary(&report.stability)]);
    if let Some(mem) = &report.memory {
        if let Some(reason) = &mem.skipped_reason {
            write(out, "Memory", std::slice::from_ref(reason));
        } else {
            let mut metrics = vec![format!("Copy {:.2} GB/s", mem.seq_copy_gbps)];
            if mem.l3_bypassed != Some(true) {
                metrics.push("Cache coverage unverified".into());
            }
            if mem.dram_lat_ns.is_some() {
                metrics.push(format!(
                    "DRAM working set {}",
                    memory_latency(mem.dram_lat_ns)
                ));
            }
            write(out, "Memory", &metrics);
        }
    }
    if let Some(reason) = &report.disk.skipped_reason {
        if verdict.scorecard.disk.health != HealthStatus::Skip {
            write(out, "Disk", std::slice::from_ref(reason));
        }
    } else {
        let mut metrics = Vec::new();
        if let Some(block) = report
            .disk
            .blocks
            .iter()
            .find(|point| point.block_size == "1M")
        {
            metrics.push(format!("1 MiB read {}", format_bw_mbps(block.read_bw_mbps)));
            metrics.push(format!("write {}", format_bw_mbps(block.write_bw_mbps)));
        }
        if let Some(probe) = report
            .disk
            .latency_4k
            .iter()
            .find(|probe| probe.iodepth == 1)
        {
            metrics.push(format!("4 KiB QD1 P99 {}", format_lat_ms(probe.p99_ms)));
        } else if !metrics.is_empty() && !report.disk.direct_io_effective {
            metrics.push("Buffered I/O".into());
        }
        if !metrics.is_empty() {
            write(out, "Disk", &metrics);
        }
    }
    if !report.network.offline_skipped {
        if report.network.unverified == Some(true) {
            if let Some(note) = &report.network.note {
                write(out, "Network", std::slice::from_ref(note));
            }
        }
        for node in &report.network.nodes {
            let mut metrics = vec![node.region.clone()];
            if let Some(rtt) = node.rtt_ms {
                metrics.push(format!("TCP {:.0} ms", rtt));
            }
            if node.send_mbps.is_some() {
                metrics.push(format!("Up {}", format_net_mbps(node.send_mbps)));
            }
            if node.recv_mbps.is_some() {
                metrics.push(format!("Down {}", format_net_mbps(node.recv_mbps)));
            }
            if metrics.len() == 1 || !node.reachable {
                metrics.push(node.status.clone());
            }
            write(out, "Network", &metrics);
        }
    }
    let _ = writeln!(out);
    write_section_header(out, ctx.width, ctx.compact, st, "▸ VERDICT");
    let grades = [
        ("CPU", &verdict.scorecard.cpu),
        ("MEM", &verdict.scorecard.memory),
        ("DISK", &verdict.scorecard.disk),
        ("NET", &verdict.scorecard.network),
    ]
    .into_iter()
    .filter(|(_, score)| score.health != HealthStatus::Skip)
    .map(|(name, score)| format_subscore_badge(st, name, score))
    .collect::<Vec<_>>();
    write(out, "Scorecard", &grades);
    write(out, "Profile", std::slice::from_ref(&verdict.final_title));
    for warning in verdict.warnings.iter().chain(&verdict.watches).take(2) {
        write(out, "Finding", std::slice::from_ref(warning));
    }
    if verdict.warnings.len() + verdict.watches.len() > 2 {
        write(out, "Details", &["See --audit for all findings".into()]);
    }
    write(
        out,
        "Best For",
        std::slice::from_ref(&verdict.recommended_uses),
    );
    let mut skipped = Vec::new();
    if report.memory.is_none() {
        skipped.push("mem");
    }
    if verdict.scorecard.disk.health == HealthStatus::Skip {
        skipped.push("disk");
    }
    if report.network.offline_skipped {
        skipped.push("net");
    }
    let mut elapsed = crate::format::format_duration_ms(report.timings.total_ms);
    if !skipped.is_empty() {
        elapsed.push_str(&format!(" ({} skipped)", skipped.join("/")));
    }
    write(out, "Elapsed", &[elapsed]);
    for (label, path) in artifacts
        .iter()
        .filter(|(label, _)| *label == "Report JSON")
    {
        write(out, label, std::slice::from_ref(path));
    }
    write(
        out,
        "Tip",
        &["Run with --audit for full telemetry & reproducibility envelope.".into()],
    );
}

fn contention_summary(tel: &StabilityTelemetry) -> String {
    let signals = tel.cpu_contention();
    let severity = signals.first().map(|sample| sample.2);
    let self_induced = tel.self_induced_cpu_psi == Some(true);
    if self_induced || matches!(severity, Some(HealthStatus::Watch | HealthStatus::Warn)) {
        let mut values: Vec<_> = signals
            .iter()
            .filter(|(label, value, _)| *label != "cgroup throttle" || *value > 0.0)
            .map(|(label, value, _)| format!("{value:.1}% {label}"))
            .collect();
        if self_induced {
            if let Some(psi) = tel.multi_core_cpu_psi_pct.and_then(Metric::value) {
                values.push(format!("{psi:.1}% PSI consistent with full load"));
            }
        }
        return match severity {
            Some(HealthStatus::Warn) => format!("Active — {}", values.join(", ")),
            Some(HealthStatus::Watch) => format!("Elevated — {}", values.join(", ")),
            _ => values.join(" · "),
        };
    }

    let psi = tel
        .multi_core_cpu_psi_pct
        .unwrap_or(tel.psi_cpu_some_pct)
        .value()
        .or_else(|| {
            signals
                .iter()
                .find(|(label, _, _)| label.ends_with("CPU PSI"))
                .map(|(_, value, _)| *value)
        });
    let values = [
        psi.map(|value| format!("{value:.1}% CPU PSI")),
        tel.avg_steal_pct
            .value()
            .map(|value| format!("{value:.1}% host steal")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    if values.is_empty() {
        if let Some(throttle) = tel.cgroup_throttled_pct.value() {
            format!("None observed ({throttle:.1}% cgroup throttle)")
        } else {
            "Unobservable in this environment".into()
        }
    } else {
        format!("None observed ({})", values.join(" · "))
    }
}
