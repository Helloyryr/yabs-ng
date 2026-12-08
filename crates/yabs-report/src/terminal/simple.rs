use super::primitives::{format_subscore_badge, write_kv_segments, write_section_header};
use super::RenderCtx;
use crate::format::{
    format_bw_mbps, format_lat_ms, format_net_mbps, memory_latency, virt_environment,
};
use std::fmt::Write;
use yabs_core::bench_model::FullRunReport;
use yabs_core::rating::HealthStatus;

pub(super) fn render(
    out: &mut String,
    report: &FullRunReport,
    artifacts: &[(&str, String)],
    ctx: &RenderCtx,
) {
    let st = ctx.st;
    let write = |out: &mut String, label: &str, segments: &[String]| {
        write_kv_segments(out, ctx.width, ctx.compact, st, label, segments, &ctx.sep);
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
    write(
        out,
        "CPU",
        &[
            sys.cpu.model_name.clone(),
            format!("Single {:.0}", report.cpu.single_core_score),
            format!(
                "Multi {:.0} ({}T)",
                report.cpu.multi_core_score, report.cpu.threads_used
            ),
            report.cpu.score_label.clone(),
        ],
    );
    if let Some(cpu_steal) = report.stability.avg_steal_pct.value() {
        write(out, "CPU wait", &[format!("{cpu_steal:.1}% host steal")]);
    }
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
            if metrics.len() == 1 {
                metrics.push(node.status.clone());
            }
            write(out, "Network", &metrics);
        }
    }
    let _ = writeln!(out);
    write_section_header(out, ctx.width, ctx.compact, st, "▸ RESULT");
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
    write(out, "Summary", std::slice::from_ref(&verdict.final_title));
    for warning in verdict.warnings.iter().chain(&verdict.watches).take(2) {
        write(out, "Finding", std::slice::from_ref(warning));
    }
    if verdict.warnings.len() + verdict.watches.len() > 2 {
        write(out, "Details", &["See --audit for all findings".into()]);
    }
    write(
        out,
        "Best suited",
        std::slice::from_ref(&verdict.recommended_uses),
    );
    if report.timings.total_ms > 0 {
        write(
            out,
            "Elapsed",
            &[crate::format::format_duration_ms(report.timings.total_ms)],
        );
    }
    for (label, path) in artifacts {
        write(out, label, std::slice::from_ref(path));
    }
}
