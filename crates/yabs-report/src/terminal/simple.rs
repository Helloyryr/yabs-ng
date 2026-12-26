use super::primitives::{format_subscore_badge, render_kv_block, write_section_header};
use super::RenderCtx;
use crate::format::{
    disk_fallback_note, format_bw_mbps, format_lat_ms, memory_latency, memory_status, net_direction, net_ip_label, net_note, net_region, net_status,
    virt_environment,
};
use crate::style::visible_width;
use std::fmt::Write;
use yabs_core::bench_model::{Confidence, ReportV1};
use yabs_core::metric::Metric;
use yabs_core::rating::{HealthStatus, StabilityTelemetry};

fn write_row(out: &mut String, ctx: &RenderCtx, label: &str, values: &[String]) {
    let value = values.join(&ctx.sep);
    render_kv_block(out, &[(label, &value)], super::primitives::SIMPLE_LABEL_WIDTH, ctx.width);
}

pub(super) fn render_summary(out: &mut String, report: &ReportV1, ctx: &RenderCtx) {
    let st = ctx.st;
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
    write_row(out, ctx, "System", &platform);
    let cpu = &report.cpu;
    let cpu_spec = format!(
        "{} ({})",
        sys.cpu.model_name,
        crate::format::cpu_topology(sys)
    );
    let single_missing = cpu.single_core_score <= 0.0;
    let cpu_capped = report.cpu_budget_capped();
    let mut single = if single_missing && cpu_capped {
        "Single N/A (capped)".into()
    } else {
        format!("Single {:.0}", cpu.single_core_score)
    };
    if let Some(cv) = cpu.sc_cv_pct {
        single.push_str(&format!(" (±{cv:.1}%)"));
    }
    let mut multi = if report.multi_core_capped() {
        "Multi N/A (capped)".into()
    } else if cpu.threads_used == 0 {
        "Multi N/A".into()
    } else {
        let phase = if cpu.threads_used == 1 && cpu.effective_score_scale().geekbench_label().is_none() {
            "Sustained"
        } else {
            "Multi"
        };
        let mut score = format!("{phase} {:.0} ({}T", cpu.multi_core_score, cpu.threads_used);
        if let Some(ratio) = cpu.scaling() {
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
    if single_missing && !cpu_capped {
        cpu_rows.push(("", "Benchmark unavailable"));
    } else if multi_has_room && visible_width(&scores) <= score_width {
        cpu_rows.push(("", &scores));
    } else {
        cpu_rows.extend([("", single.as_str()), ("", multi.as_str())]);
        if !multi_has_room {
            cpu_rows.push(("", label.as_str()));
        }
    }
    let subscores = cpu.subscores.as_ref().map(crate::format::cpu_subscores);
    if let Some(scores) = &subscores {
        cpu_rows.push(("Subscores", scores.as_str()));
    }
    render_kv_block(out, &cpu_rows, 12, ctx.width);
    let variance = cpu.max_cv_pct().zip(
        cpu.measurement_confidence(report.stability.sustained_p95_floor_drop_pct.value())
    );
    match variance {
        Some((cv, Confidence::Moderate)) if cv < 8.0 => write_row(
            out, ctx, "Confidence", &["Moderate (IQR or sustained floor)".into()],
        ),
        Some((cv, Confidence::Moderate)) => write_row(
            out, ctx, "Confidence", &[format!("Moderate measurement variance (±{cv:.1}% CV)")],
        ),
        Some((_, Confidence::Noisy)) => write_row(out, ctx, "Confidence", &["Noisy".into()]),
        _ => {}
    }
    let jitter = if matches!(verdict.scorecard.cpu.health, HealthStatus::Watch | HealthStatus::Warn) {
        if report.stability.throughput_jitter(report.is_shared_low_core()) != HealthStatus::Pass {
            report.stability.sustained_p95_floor_drop_pct.value().map(|pct| format!("{pct:.1}% floor drop"))
        } else {
            variance.filter(|(cv, confidence)| *confidence == Confidence::Noisy && *cv >= 15.0)
                .map(|(pct, _)| format!("±{pct:.1}% CV"))
        }
    } else {
        None
    };
    write_row(out, ctx, "Contention", &[contention_summary(&report.stability, jitter.as_deref())]);
    if let Some(window) = cpu.observation_window() {
        let label = window.label();
        if !verdict.final_title.contains(&label) {
            write_row(out, ctx, "Observation", &[label]);
        }
    }
    if let Some(mem) = &report.memory {
        if let Some(reason) = memory_status(report) {
            write_row(out, ctx, "Memory", &[reason.into()]);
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
            write_row(out, ctx, "Memory", &metrics);
        }
    }
    let disk = disk_summary(report);
    if !disk.is_empty() {
        write_row(out, ctx, "Disk", &disk);
    }
    if !report.network.offline_skipped {
        if let Some(note) = net_note(&report.network).filter(|note| {
            report.network.unverified == Some(true) || report.network.has_throughput()
                || crate::format::iperf3_note(note)
        }) {
            write_row(out, ctx, "Network", &[note.into()]);
        }
        for node in &report.network.nodes {
            let mut metrics = vec![format!("{} [{}]", net_region(node), net_ip_label(node))];
            if node.is_download_only_fallback() {
                metrics.push(node.provider.clone());
            }
            if let Some(rtt) = node.rtt_ms {
                metrics.push(format!("TCP {:.0} ms", rtt));
            }
            if node.send_mbps.is_some() || node.recv_mbps.is_some() {
                metrics.push(format!("Up {}", net_direction(node, node.send_mbps, node.send_failure)));
                metrics.push(format!("Down {}", net_direction(node, node.recv_mbps, node.recv_failure)));
            }
            if metrics.len() == 1 || !node.reachable {
                metrics.push(net_status(node).into());
            }
            write_row(out, ctx, "Network", &metrics);
        }
    }
}

pub(super) fn render_verdict(out: &mut String, report: &ReportV1, ctx: &RenderCtx) {
    let st = ctx.st;
    let verdict = &report.verdict;
    let cpu = &report.cpu;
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
    write_row(out, ctx, "Scorecard", &grades);
    write_row(out, ctx, "Profile", std::slice::from_ref(&verdict.final_title));
    if let Some(url) = &cpu.result_url {
        write_row(out, ctx, "Geekbench", std::slice::from_ref(url));
    }
    for warning in verdict.warnings.iter().chain(&verdict.watches).take(2) {
        write_row(out, ctx, "Finding", std::slice::from_ref(warning));
    }
    if let Some(note) = verdict.notes.iter().find(|note| note.starts_with("Memory bandwidth varied")) {
        write_row(out, ctx, "Note", std::slice::from_ref(note));
    }
    // Keep the rate visible even if other findings occupied both summary rows.
    let mut shown = verdict.warnings.iter().chain(&verdict.watches).take(2);
    if let Some((node, pct)) = report.network.peak_retransmission() {
        let path = node.iperf3_path();
        let finding = format!("TCP retransmission rate {pct:.1}% on {path}");
        if !shown.any(|line| line.contains(&finding)) {
            write_row(out, ctx, "TCP retr", &[format!("Estimated peak {pct:.3}% on {path}")]);
        }
    }
    if verdict.warnings.len() + verdict.watches.len() > 2 {
        write_row(out, ctx, "Details", &["See --audit for all findings".into()]);
    }
    write_row(
        out,
        ctx,
        "Best For",
        std::slice::from_ref(&verdict.recommended_uses),
    );
}

pub(super) fn render_timing(out: &mut String, report: &ReportV1, ctx: &RenderCtx) {
    let verdict = &report.verdict;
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
    write_row(out, ctx, "Elapsed", &[elapsed]);
}

pub(super) fn render_footer(out: &mut String, artifacts: &[(&str, String)], ctx: &RenderCtx) {
    for (label, path) in artifacts
        .iter()
        .filter(|(label, _)| *label == "Report JSON")
    {
        write_row(out, ctx, label, std::slice::from_ref(path));
    }
    write_row(
        out,
        ctx,
        "Tip",
        &["Run with --audit for full telemetry & reproducibility envelope.".into()],
    );
}

fn disk_summary(report: &ReportV1) -> Vec<String> {
    let disk = &report.disk;
    if report.preflight.skip_disk || disk.skipped_reason.as_deref() == Some("skipped by --skip-disk") {
        return Vec::new();
    }
    let largest = [("1M", "1 MiB"), ("512K", "512 KiB"), ("64K", "64 KiB"), ("4K", "4 KiB")]
        .into_iter()
        .find_map(|(size, label)| {
            disk.blocks.iter().find(|block| block.block_size == size).map(|block| (block, label))
        })
        .or_else(|| disk.blocks.last().map(|block| (block, block.block_size.as_str())));
    let mut metrics = Vec::new();
    if let Some((block, label)) = largest {
        metrics.push(format!("{label} read {}", format_bw_mbps(block.read_bw_mbps)));
        metrics.push(format!("write {}", format_bw_mbps(block.write_bw_mbps)));
    }
    if let Some(probe) = disk.latency_4k.iter().min_by_key(|probe| probe.iodepth) {
        metrics.push(format!("4 KiB QD{} P99 {}", probe.iodepth, format_lat_ms(probe.p99_ms)));
    } else if !metrics.is_empty() && !disk.direct_io_effective {
        metrics.push("Buffered I/O".into());
    }
    if metrics.is_empty() {
        return if report.verdict.scorecard.disk.health == HealthStatus::Skip {
            Vec::new()
        } else {
            disk.skipped_reason.iter().cloned().collect()
        };
    }
    if let Some(note) = disk_fallback_note(disk) {
        metrics.push(note);
    }
    if report.disk_budget_capped() && largest.is_none_or(|(block, _)| block.block_size != "1M") {
        metrics.push("Partial (time budget reached)".into());
    }
    metrics
}

fn contention_summary(tel: &StabilityTelemetry, jitter: Option<&str>) -> String {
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
    let mut values = [
        psi.map(|value| format!("{value:.1}% CPU PSI")),
        tel.avg_steal_pct
            .value()
            .map(|value| format!("{value:.1}% host steal")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    if let Some(jitter) = jitter {
        if values.is_empty() {
            values.extend(tel.cgroup_throttled_pct.value().map(|pct| format!("{pct:.1}% cgroup throttle")));
        }
        return if values.is_empty() {
            format!("Jitter observed — {jitter}")
        } else {
            format!("Jitter observed — {jitter} ({})", values.join(" · "))
        };
    }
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
