use std::fmt::Write;
use crate::format::{format_bw_mbps, format_iops, format_lat_ms, format_net_mbps, format_retransmits};
use crate::terminal::primitives::{color_net_status, wrap_ansi_text, write_kv_plain, write_kv_segments, write_section_header};
use crate::terminal::table::{Align, render_table, render_disk_compact_cards, render_net_compact_cards};
use yabs_core::bench_model::{FullRunReport};
use crate::terminal::RenderCtx;

pub(crate) fn render_disk(out: &mut String, report: &FullRunReport, ctx: &RenderCtx) {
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
        if compact {
            for wrapped in wrap_ansi_text(&line, width, width.saturating_sub(2)) {
                let _ = writeln!(out, "{wrapped}");
            }
        } else {
            let _ = writeln!(out, "{line}");
        }
    } else {
        let direct_label = if report.disk.direct_io_effective {
            st.green("Direct-IO ON")
        } else {
            st.yellow("Direct-IO OFF (Page Cache)")
        };
        let max_disk_p99 = report
            .disk
            .blocks
            .iter()
            .map(|b| b.latency_p99_ms)
            .fold(0.0f64, f64::max);
        let disk_4k_p99 = report
            .disk
            .blocks
            .iter()
            .find(|b| b.block_size == "4K")
            .map(|b| b.latency_p99_ms)
            .unwrap_or(0.0);
        let psi_io_styled = match report.disk.psi_io_some_pct {
            Some(v) => {
                let raw = format!("{v:.1}%");
                if max_disk_p99 > 500.0 || (v > 20.0 && max_disk_p99 > 100.0) {
                    st.bold_red(&raw)
                } else if max_disk_p99 > 150.0
                    || disk_4k_p99 > 25.0
                    || (v > 15.0 && max_disk_p99 > 80.0)
                {
                    st.yellow(&raw)
                } else {
                    st.green(&raw)
                }
            }
            None => st.dim("N/A"),
        };
        write_section_header(
            out,
            width,
            compact,
            st,
            &format!("▸ DISK I/O ({})", report.disk.engine),
        );
        write_kv_segments(
            out,
            width,
            compact,
            st,
            "Profile      ",
            &[
                report.disk.queue_depth.clone(),
                format!("{} MiB", report.disk.test_file_size_mb),
                direct_label,
                format!("PSI I/O {psi_io_styled}"),
            ],
            sep,
        );
        if report.disk.blocks.is_empty() {
            let _ = writeln!(out, "  {}", st.dim("No disk results recorded."));
        } else if compact {
            render_disk_compact_cards(out, width, st, &report.disk.blocks);
        } else {
            let rows: Vec<Vec<String>> = report
                .disk
                .blocks
                .iter()
                .map(|b| {
                    let r_bw = format!(
                        "{} {}",
                        st.cyan(&format_bw_mbps(b.read_bw_mbps)),
                        st.dim(&format!("({})", format_iops(b.read_iops)))
                    );
                    let w_bw = format!(
                        "{} {}",
                        st.cyan(&format_bw_mbps(b.write_bw_mbps)),
                        st.dim(&format!("({})", format_iops(b.write_iops)))
                    );
                    let p50 = format_lat_ms(b.latency_p50_ms);
                    let p99_raw = format_lat_ms(b.latency_p99_ms);
                    let p99 = if b.latency_p99_ms > 500.0 {
                        st.bold_red(&p99_raw)
                    } else if b.latency_p99_ms > 150.0 {
                        st.yellow(&p99_raw)
                    } else {
                        st.green(&p99_raw)
                    };
                    vec![st.bold(&b.block_size), r_bw, w_bw, p50, p99]
                })
                .collect();
            render_table(
                out,
                st,
                &[
                    ("Block", Align::Left, 5),
                    ("Read BW (IOPS)", Align::Left, 18),
                    ("Write BW (IOPS)", Align::Left, 18),
                    ("P50 Lat", Align::Right, 8),
                    ("P99 Lat", Align::Right, 8),
                ],
                &rows,
                Some(width),
            );
        }
    }
    let _ = writeln!(out);
}

pub(crate) fn render_network(out: &mut String, report: &FullRunReport, ctx: &RenderCtx) {
    let width = ctx.width;
    let compact = ctx.compact;
    let st = ctx.st;

    // 5. NETWORK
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
    } else if report.network.iperf3_used {
        write_section_header(
            out,
            width,
            compact,
            st,
            "▸ NETWORK THROUGHPUT (Failover Probe + iperf3 -P 8 Dual-Stack)",
        );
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
                    let status = color_net_status(st, &n.status);
                    vec![
                        st.bold(&n.region),
                        n.provider.clone(),
                        st.cyan(&format_net_mbps(n.send_mbps)),
                        st.cyan(&format_net_mbps(n.recv_mbps)),
                        retr,
                        rtt,
                        status,
                    ]
                })
                .collect();
            render_table(
                out,
                st,
                &[
                    ("Region", Align::Left, 7),
                    ("Provider", Align::Left, 8),
                    ("Send", Align::Right, 8),
                    ("Recv", Align::Right, 8),
                    ("Retr", Align::Right, 5),
                    ("RTT", Align::Right, 8),
                    ("Status", Align::Left, 6),
                ],
                &rows,
                Some(width),
            );
        }
    } else {
        write_section_header(
            out,
            width,
            compact,
            st,
            "▸ NETWORK FAILOVER PROBE (Concurrent Dual-Stack TCP Health)",
        );
        if let Some(note) = &report.network.note {
            write_kv_plain(out, width, compact, st, "Note         ", note, |s| {
                st.dim(s)
            });
        }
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
                        st.bold(&n.region),
                        n.provider.clone(),
                        st.dim(&n.host),
                        rtt,
                        color_net_status(st, &n.status),
                    ]
                })
                .collect();
            render_table(
                out,
                st,
                &[
                    ("Region", Align::Left, 7),
                    ("Provider", Align::Left, 8),
                    ("Endpoint", Align::Left, 24),
                    ("TCP RTT", Align::Right, 8),
                    ("Status", Align::Left, 8),
                ],
                &rows,
                Some(width),
            );
        }
    }
    let _ = writeln!(out);
}
