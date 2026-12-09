use super::primitives::{format_subscore_badge, render_kv_block, write_section_header};
use super::RenderCtx;
use crate::format::{
    format_bw_mbps, format_lat_ms, format_net_mbps, memory_latency, virt_environment,
};
use std::fmt::Write;
use yabs_core::bench_model::ReportV1;
use yabs_core::rating::HealthStatus;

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
    let mut multi = format!("Multi {:.0} ({}T", cpu.multi_core_score, cpu.threads_used);
    if let Some(ratio) = ratio {
        multi.push_str(&format!(" · {ratio:.2}x"));
    }
    multi.push(')');
    if let Some(cv) = cpu.mc_cv_pct.filter(|cv| *cv >= 6.0) {
        multi.push_str(&format!(" (±{cv:.1}% CV)"));
    }
    let scores = if cpu.single_core_score <= 0.0 {
        "Benchmark unavailable".into()
    } else if cpu.threads_used == 0 {
        format!("{single}{}Multi N/A [{}]", ctx.sep, cpu.score_label)
    } else {
        format!("{single}{}{multi} [{}]", ctx.sep, cpu.score_label)
    };
    render_kv_block(out, &[("CPU", &cpu_spec), ("", &scores)], 12, ctx.width);
    let signals = report.stability.cpu_contention();
    let severity = signals.first().map(|sample| sample.2);
    let mut values = signals
        .into_iter()
        .filter(|(label, v, _)| *label != "cgroup throttle" || *v > 0.0)
        .map(|(label, value, _)| format!("{value:.1}% {label}"))
        .collect::<Vec<_>>();
    if let Some(psi) = report.stability.multi_core_cpu_psi_pct.and_then(yabs_core::metric::Metric::value)
        .filter(|_| report.stability.self_induced_cpu_psi == Some(true))
    {
        values.push(format!("{psi:.1}% PSI consistent with full load"));
    }
    let contention = match severity {
        Some(HealthStatus::Warn) => format!("Active — {}", values.join(", ")),
        Some(HealthStatus::Watch) => format!("Elevated — {}", values.join(", ")),
        Some(_) if !values.is_empty() => format!("None observed ({})", values.join(" · ")),
        Some(_) => "None observed (cgroup throttle measured)".into(),
        None if !values.is_empty() => values.join(" · "),
        None => "Unobservable in this environment".into(),
    };
    write(out, "Contention", &[contention]);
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
