use crate::style::visible_width;
use yabs_core::bench_model::{DiskBlockResult, NetworkNodeProbe};
use yabs_core::rating::{HealthStatus, SubScore, Verdict};
use std::fmt::Write;
use super::primitives::*;
use super::table::*;
use super::*;
use yabs_core::rating::{Grade, Scorecard, Tier};

#[test]
fn narrow_share_status_keeps_url_intact_and_wraps_the_token_file_hint() {
    let options = RenderOptions { width: 40, ..RenderOptions::plain_default() };
    let url = "https://yabs-ng.vps-craft.com/s/MockShare01";
    assert_eq!(
        render_share_status("Share URL", url, options),
        format!("  Share URL   :\n  {url}\n")
    );
    let filename = "yabs-ng-20261213-123.delete-token";
    let hint = render_share_status("Delete token file", &format!("{filename} (chmod 600, keep private)"), options);
    let mut lines = hint.lines();
    let first = lines.next().unwrap();
    let indent = first.find(':').unwrap() + 2;
    assert!(lines.all(|line| line.starts_with(&" ".repeat(indent))));
    assert!(hint.lines().all(|line| visible_width(line) <= 40));
    let unavailable = render_share_status(
        "Share URL",
        "unavailable (the share server took too long to respond)",
        options,
    );
    assert_eq!(unavailable.lines().count(), 3);
    assert!(unavailable.lines().all(|line| visible_width(line) <= 40));
}

#[test]
fn share_status_matches_summary_and_audit_label_columns() {
    for (view, expected) in [
        (TerminalView::Simple, "  Share URL   : https://example.test/s/abc\n"),
        (TerminalView::Audit, "  Share URL         : https://example.test/s/abc\n"),
    ] {
        let opts = RenderOptions { view, ..RenderOptions::plain_default() };
        let status = render_share_status("Share URL", "https://example.test/s/abc", opts);
        assert_eq!(status, expected);
        let mut reference = String::new();
        if view == TerminalView::Audit {
            write_kv_plain(&mut reference, 88, false, Styler::new(false), "Note", "value", str::to_owned);
        } else {
            render_kv_block(&mut reference, &[("Network", "value")], SIMPLE_LABEL_WIDTH, 88);
        }
        assert_eq!(status.find(':'), reference.find(':'));
        assert!(status.lines().all(|line| visible_width(line) <= 88));
    }
}

#[test]
fn banner_and_closed_verdict_box_align_at_any_adaptive_width() {
    for width in [78usize, 88usize] {
        for color in [false, true] {
            let st = Styler::new(color);
            let mut s = String::new();
            let border = "─".repeat(width - 2);
            let _ = writeln!(s, "{}", st.dim(&format!("╭{border}╮")));
            let title = build_banner_title_line(
                width - 2,
                st,
                "0.7.0",
                "Full·GB6",
                "2026-12-06 14:10 UTC",
            );
            write_banner_line(&mut s, width, st, &title);
            let _ = writeln!(s, "{}", st.dim(&format!("╰{border}╯")));

            let box_b = "─".repeat(width - 4);
            let _ = writeln!(s, "  {}", st.yellow(&format!("╭{box_b}╮")));
            let segs = vec![
                format_subscore_badge(
                    st,
                    "CPU",
                    &SubScore {
                        grade: Grade::A,
                        health: HealthStatus::Pass,
                        detail: String::new(),
                    },
                ),
                format_subscore_badge(
                    st,
                    "MEM",
                    &SubScore {
                        grade: Grade::B,
                        health: HealthStatus::Watch,
                        detail: String::new(),
                    },
                ),
                format_subscore_badge(
                    st,
                    "DISK",
                    &SubScore {
                        grade: Grade::B,
                        health: HealthStatus::Pass,
                        detail: String::new(),
                    },
                ),
                format_subscore_badge(
                    st,
                    "NET",
                    &SubScore {
                        grade: Grade::Rtt,
                        health: HealthStatus::Pass,
                        detail: String::new(),
                    },
                ),
            ];
            write_box_segments(
                &mut s,
                width,
                st,
                Styler::yellow,
                &st.bold("SCORECARD : "),
                &segs,
                &st.dim(" │ "),
            );
            write_box_row(
                &mut s,
                width,
                st,
                Styler::yellow,
                &st.dim("PROFILE   : "),
                "High-End (Balanced) · [WARN] Severe Oversell + Net Congestion (稳定性降级)",
                |txt| st.bold_red(txt),
            );
            let _ = writeln!(s, "  {}", st.yellow(&format!("╰{box_b}╯")));

            for line in s.lines() {
                assert_eq!(
                    visible_width(line),
                    width,
                    "misaligned width={width} color={color}: {line}"
                );
            }
        }
    }
}

#[test]
fn dynamic_table_keeps_vertical_bars_aligned_with_cjk_and_colors() {
    let st = Styler::new(true);
    let mut out = String::new();
    let rows = vec![
        vec![
            st.bold("EU-West"),
            "法兰克福节点".to_string(),
            st.cyan("1.45 Gbps"),
            st.bold_red("23.6k"),
        ],
        vec![
            st.bold("AP-East"),
            "Leaseweb".to_string(),
            st.cyan("487 Mbps"),
            st.dim("12"),
        ],
    ];
    assert!(render_table_if_fits(
        &mut out,
        st,
        &[
            ("Region", Align::Left, 7),
            ("Provider", Align::Left, 8),
            ("Send", Align::Right, 8),
            ("Retr", Align::Right, 5),
        ],
        &rows,
        88,
    ));
    let widths: Vec<usize> = out.lines().map(visible_width).collect();
    assert_eq!(widths.len(), 4);
    assert!(
        widths.iter().all(|&w| w == 88),
        "fitted table row widths diverged from 88: {widths:?}\n{out}"
    );
}

#[test]
fn quick_vs_full_layout_detection_works() {
    use super::TerminalView;
    assert!(!TerminalView::Auto.is_audit("Quick"));
    assert!(!TerminalView::Auto.is_audit("Custom"));
    assert!(TerminalView::Auto.is_audit("Full"));
    assert!(TerminalView::Auto.is_audit("Full·GB6"));
    assert!(TerminalView::Audit.is_audit("Quick"));
    assert!(!TerminalView::Simple.is_audit("Full"));
}

#[test]
fn narrow_compact_cards_never_overflow_terminal_width() {
    let blocks = vec![DiskBlockResult {
        block_size: "4K".to_string(),
        read_bw_mbps: 115.49,
        write_bw_mbps: 115.33,
        read_iops: 28_200.0,
        write_iops: 28_150.0,
        latency_p50_ms: 0.09,
        latency_p99_ms: 0.48,
        effective_iodepth: None,
        engine_tier: None,
        access_pattern: None,
    }];
    let nodes = vec![NetworkNodeProbe {
        rtt: None,
        engine: None,
        region: "EU-West".to_string(),
        provider: "Clouvider".to_string(),
        host: "lon.speedtest.clouvider.net".to_string(),
        port: 5200,
        reachable: true,
        rtt_ms: Some(134.8),
        send_mbps: Some(440.0),
        recv_mbps: Some(279.0),
        retransmits: Some(17_600),
        send_failure: None,
        recv_failure: None,
        send_retransmits: Some(9_000),
        recv_retransmits: Some(8_600),
        failover_used: false,
        status: "ok/v4".to_string(),
        ..Default::default()
    }];
    let verdict = Verdict {
        tier: Tier::MidRange,
        tier_name: "Mid-Range / Balanced".to_string(),
        short_label: "Mid-Range".to_string(),
        archetype: "Balanced".to_string(),
        scorecard: Scorecard {
            cpu: SubScore {
                grade: Grade::B,
                health: HealthStatus::Pass,
                detail: "SC 1350".to_string(),
            },
            memory: SubScore {
                grade: Grade::B,
                health: HealthStatus::Watch,
                detail: "42.0 GB/s".to_string(),
            },
            disk: SubScore {
                grade: Grade::A,
                health: HealthStatus::Pass,
                detail: "4K 28.2k".to_string(),
            },
            network: SubScore {
                grade: Grade::B,
                health: HealthStatus::Warn,
                detail: "440 Mbps".to_string(),
            },
        },
        downgraded: true,
        final_title: "Mid-Range (Balanced) · [WARN] Net Congestion (Stability Downgraded)"
            .to_string(),
        warnings: vec!["Heavy TCP retransmissions observed during iperf3 (peak 17600 retr)".to_string()],
        notes: Vec::new(),
        watches: vec!["Elevated memory latency (DRAM 138.0 ns)".to_string()],
        recommended_uses: "Web apps, microservices, staging; verify WAN peering first".to_string(),
    };

    for width in [44usize, 56usize] {
        for color in [false, true] {
            let st = Styler::new(color);
            let mut out = String::new();
            render_disk_compact_cards(&mut out, width, st, &blocks);
            render_net_compact_cards(&mut out, width, st, true, &nodes);
            render_verdict_compact(&mut out, width, st, &verdict);
            assert!(!out.contains('╭'), "compact mode must not draw closed boxes");
            for line in out.lines() {
                let vw = visible_width(line);
                assert!(
                    vw <= width,
                    "compact line exceeded width={width} (got {vw}, color={color}): {line}"
                );
            }
        }
    }
}
