use crate::format::{
    disk_fallback_note, disk_random_mix, format_iops, format_lat_ms, format_metric,
    format_net_mbps, format_retransmits, net_ip_label, net_note, net_region, net_status,
    show_network_throughput,
};
use crate::terminal::primitives::{
    color_net_status, wrap_ansi_text, write_kv_plain, write_kv_segments, write_section_header,
};
use crate::terminal::table::{render_disk_compact_cards, render_net_compact_cards, render_spaced_table_if_fits, render_table_if_fits, Align};
use crate::terminal::RenderCtx;
use crate::style::visible_width;
use std::fmt::Write;
use yabs_core::bench_model::ReportV1;

pub(crate) fn render_disk(out: &mut String, report: &ReportV1, ctx: &RenderCtx) {
    let width = ctx.width;
    let compact = ctx.compact;
    let st = ctx.st;
    let sep = ctx.sep.as_str();

    // 4. DISK I/O
    if let Some(reason) = &report.disk.skipped_reason {
        let line = format!(
            "{} {}",
            st.bold_cyan("▸ DISK I/O"),
            st.dim(&format!("({reason})"))
        );
        if visible_width(&line) > width {
            for wrapped in wrap_ansi_text(&line, width, width.saturating_sub(2)) {
                let _ = writeln!(out, "{wrapped}");
            }
        } else {
            let _ = writeln!(out, "{line}");
        }
        if let Some(note) = disk_fallback_note(&report.disk) {
            write_kv_plain(out, width, compact, st, "Engine note", &note, |text| st.dim(text));
        }
    } else {
        let direct_label = if report.disk.direct_io_effective {
            if report.system.os.as_deref() == Some("macos") {
                st.green("F_NOCACHE ON")
            } else {
                st.green("Direct-IO ON")
            }
        } else {
            st.yellow("Direct-IO OFF (Page Cache)")
        };
        let psi_io_styled = format_metric(report.disk.psi_io_some_pct, ctx.full_audit, |v| {
            format!("{v:.1}%")
        });
        write_section_header(
            out,
            width,
            compact,
            st,
            &format!("▸ DISK I/O ({})", report.disk.result_engine()),
        );
        let mut profile = vec![
            report.disk.queue_depth.clone(),
            format!("{} MiB", report.disk.test_file_size_mb),
            direct_label,
        ];
        if let Some(mix) = disk_random_mix(&report.disk) {
            profile.insert(1, mix.into());
        }
        if report.system.os.as_deref() != Some("macos") {
            profile.push(format!("System I/O PSI {psi_io_styled} (during disk test)"));
        }
        write_kv_segments(out, width, compact, st, "Profile", &profile, sep);
        if let Some(note) = disk_fallback_note(&report.disk) {
            write_kv_plain(out, width, compact, st, "Engine note", &note, |text| st.dim(text));
        }
        if let Some(idle) = report.disk.idle_io_psi_pct {
            let baseline = format_metric(idle, ctx.full_audit, |pct| format!("{pct:.1}%"));
            write_kv_plain(out, width, compact, st, "Idle I/O PSI", &baseline, |text| st.dim(text));
        }
        if let Some(adaptive) = &report.disk.adaptive_profile {
            let (sizing, requested_mib) = adaptive.low_ram_scaled_from_mib
                .map_or((adaptive.speed_class.as_str(), adaptive.requested_mib), |mib| ("low-ram", mib));
            let estimates = [
                format!("{sizing} · {requested_mib} → {} MiB", adaptive.actual_mib),
                format!("Probe write {}", format_metric(adaptive.estimated_write_mbps, true, |v| format!("{v:.1} MB/s"))),
                format!("Probe read {}", format_metric(adaptive.estimated_read_iops, true, |v| format!("{v:.0} IOPS"))),
            ];
            write_kv_segments(out, width, compact, st, "Disk sizing", &estimates, sep);
        }
        let latency = report
            .disk
            .latency_4k
            .iter()
            .map(|probe| format!("QD{} P99 {}", probe.iodepth, format_lat_ms(probe.p99_ms)))
            .collect::<Vec<_>>();
        if !latency.is_empty() {
            write_kv_segments(out, width, compact, st, "4K Rand response", &latency, sep);
        } else if report.disk.direct_io_effective {
            write_kv_plain(
                out,
                width,
                compact,
                st,
                "4K Rand response",
                "N/A (too few samples)",
                |text| st.dim(text),
            );
        }
        if report.disk.blocks.is_empty() {
            let _ = writeln!(out, "  {}", st.dim("No disk results recorded."));
        } else if compact {
            render_disk_compact_cards(out, width, st, &report.disk.blocks);
        } else {
            let mut rows: Vec<Vec<String>> = report
                .disk
                .blocks
                .iter()
                .map(|b| {
                    let reading = |rate, iops| {
                        let bw = if rate >= 1000.0 {
                            format!("{:.1}GB/s", rate / 1000.0)
                        } else if rate >= 100.0 {
                            format!("{rate:.1}MB/s")
                        } else {
                            format!("{rate:.2}MB/s")
                        };
                        format!("{}{}", st.cyan(&bw), st.dim(&format!("({})", format_iops(iops))))
                    };
                    let latency = |ms| {
                        if (100.0..1000.0).contains(&ms) {
                            format!("{ms:.1} ms")
                        } else {
                            format_lat_ms(ms)
                        }
                    };
                    let p50 = latency(b.latency_p50_ms);
                    let p99 = latency(b.latency_p99_ms);
                    let p99_unit = p99.split_once(' ').map(|(_, unit)| unit);
                    let p50 = p50.split_once(' ').filter(|(_, unit)| Some(*unit) == p99_unit)
                        .map_or(p50.as_str(), |(value, _)| value);
                    let block = crate::format::disk_workload(b).replace(" / ", "/");
                    vec![
                        st.bold(&block),
                        reading(b.read_bw_mbps, b.read_iops),
                        reading(b.write_bw_mbps, b.write_iops),
                        reading(b.read_bw_mbps + b.write_bw_mbps, b.read_iops + b.write_iops),
                        format!("{p50}/{p99}").replace(' ', ""),
                    ]
                })
                .collect();
            let mut columns = [
                ("Block / QD", Align::Left, 0),
                ("Read (IOPS)", Align::Right, 0),
                ("Write (IOPS)", Align::Right, 0),
                ("Total (IOPS)", Align::Right, 0),
                ("P50 / P99", Align::Right, 0),
            ];
            if !render_spaced_table_if_fits(out, st, &columns, &rows, width) {
                // Wide rates and mixed latency units can consume the last
                // few columns. Move the common pattern into the header.
                if report.disk.blocks.iter().all(|b| {
                    b.access_pattern == Some(yabs_core::bench_model::DiskAccessPattern::Random)
                }) {
                    columns[0].0 = "Rand/QD";
                    for row in &mut rows {
                        row[0] = row[0].replace(" Rand", "");
                    }
                }
                if !render_table_if_fits(out, st, &columns, &rows, width) {
                    render_disk_compact_cards(out, width, st, &report.disk.blocks);
                }
            }
        }
    }
    let _ = writeln!(out);
}

pub(crate) fn render_network(out: &mut String, report: &ReportV1, ctx: &RenderCtx) {
    let width = ctx.width;
    let compact = ctx.compact;
    let st = ctx.st;

    let throughput = show_network_throughput(&report.network);
    if report.network.offline_skipped {
        let line = format!(
            "{} {}",
            st.bold_cyan("▸ NETWORK"),
            st.dim("(Skipped in offline mode; pass --net or --full to enable)")
        );
        if compact {
            for wrapped in wrap_ansi_text(&line, width, width.saturating_sub(2)) {
                let _ = writeln!(out, "{wrapped}");
            }
        } else {
            let _ = writeln!(out, "{line}");
        }
    } else if throughput {
        write_section_header(
            out,
            width,
            compact,
            st,
            match (report.network.used_http(), report.network.used_iperf3()) {
                (true, true) => "▸ NETWORK THROUGHPUT (HTTP(S) / iperf3)",
                (true, false) => "▸ NETWORK THROUGHPUT (HTTP(S))",
                (false, true) => "▸ NETWORK THROUGHPUT (Failover Probe + iperf3 -P 8 Dual-Stack)",
                (false, false) => "▸ NETWORK THROUGHPUT",
            },
        );
    } else {
        write_section_header(
            out, width, compact, st,
            "▸ NETWORK FAILOVER PROBE (Concurrent Dual-Stack TCP Health)",
        );
    }
    if let Some(stack) = &report.network.local_stack {
        let metrics = [
            format!("TCP {}", format_metric(stack.congestion_control.clone(), true, |v| v)),
            format!("qdisc {}", format_metric(stack.default_qdisc.clone(), true, |v| v)),
            format!("MTU {}", format_metric(stack.active_mtu.clone(), true, |links| {
                if links.is_empty() { "N/A".into() } else {
                    links.iter().map(|link| format!("{} {}", link.interface, link.mtu)).collect::<Vec<_>>().join(", ")
                }
            })),
            format!("IPv4 route {}", format_metric(stack.ipv4_route, true, |v| if v { "available" } else { "absent" }.into())),
            format!("IPv6 route {}", format_metric(stack.ipv6_route, true, |v| if v { "available" } else { "absent" }.into())),
        ];
        write_kv_segments(out, width, compact, st, "Local stack", &metrics, &ctx.sep);
    }
    if report.network.offline_skipped {
        let _ = writeln!(out);
        return;
    }
    if let Some(source) = report.network.manifest_source {
        write_kv_plain(out, width, compact, st, "Manifest", source.as_str(), |text| st.dim(text));
    }
    if let Some(note) = net_note(&report.network) {
        write_kv_plain(out, width, compact, st, "Note         ", note, |text| st.dim(text));
    }
    if throughput {
        if compact {
            render_net_compact_cards(out, width, st, true, &report.network.nodes);
        } else {
            let rows: Vec<Vec<String>> = report
                .network
                .nodes
                .iter()
                .map(|n| {
                    let rtt = n
                        .rtt_ms
                        .map(|v| format!("{v:.1} ms"))
                        .unwrap_or_else(|| "--".to_string());
                    let retr_raw = format_retransmits(n.retransmits);
                    let retr = match n.retransmits {
                        Some(v) if v >= 15_000 => st.bold_red(&retr_raw),
                        Some(v) if v >= 2_000 => st.yellow(&retr_raw),
                        _ => st.dim(&retr_raw),
                    };
                    let status = net_status(n);
                    let direction = |mbps: Option<f64>| match (status, mbps) {
                        ("busy" | "timeout" | "unreachable", _) => st.dim("--"),
                        ("partial", None) => st.dim("failed"),
                        (_, None) => st.dim("--"),
                        (_, Some(mbps)) => st.cyan(&format_net_mbps(Some(mbps))),
                    };
                    vec![
                        st.bold(&n.region),
                        n.provider.clone(),
                        net_ip_label(n).into(),
                        direction(n.send_mbps),
                        direction(n.recv_mbps),
                        retr,
                        rtt,
                        color_net_status(st, status),
                    ]
                })
                .collect();
            let columns = [
                    ("Region", Align::Left, 7),
                    ("Provider", Align::Left, 8),
                    ("IP", Align::Left, 2),
                    ("Send", Align::Right, 8),
                    ("Recv", Align::Right, 8),
                    ("Retr", Align::Right, 4),
                    ("RTT", Align::Right, 8),
                    ("Status", Align::Left, 6),
                ];
            if !render_table_if_fits(out, st, &columns, &rows, width) {
                render_net_compact_cards(out, width, st, true, &report.network.nodes);
            }
        }
    } else {
        if compact {
            render_net_compact_cards(out, width, st, false, &report.network.nodes);
        } else {
            let rows: Vec<Vec<String>> = report
                .network
                .nodes
                .iter()
                .map(|n| {
                    let rtt = n
                        .rtt_ms
                        .map(|v| st.cyan(&format!("{v:.1} ms")))
                        .unwrap_or_else(|| st.dim("--"));
                    vec![
                        st.bold(net_region(n)),
                        n.provider.clone(),
                        st.dim(&n.host),
                        net_ip_label(n).into(),
                        rtt,
                        color_net_status(st, net_status(n)),
                    ]
                })
                .collect();
            let columns = [
                    ("Region", Align::Left, 7),
                    ("Provider", Align::Left, 8),
                    ("Endpoint", Align::Left, 24),
                    ("IP", Align::Left, 2),
                    ("TCP RTT", Align::Right, 8),
                    ("Status", Align::Left, 8),
                ];
            if !render_table_if_fits(out, st, &columns, &rows, width) {
                render_net_compact_cards(out, width, st, false, &report.network.nodes);
            }
        }
    }
    let _ = writeln!(out);
}
