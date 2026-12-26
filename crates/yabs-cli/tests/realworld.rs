use yabs_core::bench_model::{DiskAdaptiveProfile, NetworkBenchResult, NetworkNodeProbe, ReportV1};
use yabs_core::metric::Metric;
use yabs_core::rating::StabilityTelemetry;
use yabs_report::terminal::{render_terminal_view, RenderOptions, TerminalView};

#[test]
fn high_bandwidth_cv_is_visible_in_both_verdict_layouts() {
    let mut report: ReportV1 =
        serde_json::from_str(include_str!("../../../schema/fixtures/linux-kvm.json")).unwrap();
    report.memory.as_mut().unwrap().method.as_mut().unwrap().bandwidth_cv_pct =
        Some([6.7, 42.9, 9.0]);
    report.verdict = yabs_scoring::evaluate(&report);
    for width in [50, 88] {
        for view in [TerminalView::Simple, TerminalView::Audit] {
            let frame = render_terminal_view(
                &report,
                RenderOptions { width, view, ..RenderOptions::plain_default() },
            ).verdict_ansi;
            assert!(frame.contains("Memory bandwidth") && frame.contains("±42.9%"), "{frame}");
            assert!(frame.lines().all(|line| yabs_report::style::visible_width(line) <= width), "{frame}");
        }
    }
}

#[test]
fn realworld_findings_reach_all_report_formats() {
    let mut report: ReportV1 =
        serde_json::from_str(include_str!("../../../schema/fixtures/linux-kvm.json")).unwrap();
    report.stability = StabilityTelemetry {
        idle_cpu_psi_pct: Some(Metric::Measured(10.0)),
        idle_cpu_busy_pct: Some(35.0),
        avg_steal_pct: Metric::Measured(0.0),
        cgroup_throttled_pct: Metric::Measured(0.0),
        ..Default::default()
    };
    report.disk.test_file_size_mb = 32;
    report.disk.adaptive_profile = Some(DiskAdaptiveProfile {
        requested_mib: 1024,
        actual_mib: 32,
        low_ram_scaled_from_mib: None,
        estimated_write_mbps: Metric::default(),
        estimated_read_iops: Metric::default(),
        speed_class: "slow".into(),
        adaptive_downscaled: true,
        space_limited: false,
    });
    report.network = NetworkBenchResult {
        nodes: vec![NetworkNodeProbe {
            region: "EU-West".into(),
            provider: "Leaseweb".into(),
            engine: Some("iperf3".into()),
            reachable: true,
            status: "ok".into(),
            send_mbps: Some(716.),
            recv_mbps: Some(716.),
            retransmits: Some(20000),
            retransmit_pct: Some(10.0),
            ..Default::default()
        }],
        iperf3_used: true,
        ..Default::default()
    };
    report.verdict = yabs_scoring::evaluate(&report);
    for output in [
        yabs_report::markdown::render_markdown(&report),
        yabs_report::html_svg::render_html(&report),
    ] {
        assert!(output.contains("10.0% on EU-West (Leaseweb)"));
        assert!(output.contains("10.0%") && output.contains("policing"));
        assert!(output.contains("Local background load") && output.contains("slow-storage"));
        assert!(!output.contains("active host contention"));
    }
    let simple = render_terminal_view(
        &report,
        RenderOptions {
            view: TerminalView::Simple,
            ..RenderOptions::plain_default()
        },
    );
    assert!(simple.verdict_ansi.contains("10.000%"));
    assert!(simple.verdict_ansi.contains("EU-West (Leaseweb)"));
    for width in [50, 88] {
        let frame = render_terminal_view(
            &report,
            RenderOptions {
                width,
                view: TerminalView::Audit,
                ..RenderOptions::plain_default()
            },
        )
        .verdict_ansi;
        assert!(frame
            .lines()
            .all(|line| yabs_report::style::visible_width(line) <= width));
        let path = format!(
            "{}/tests/snapshots/realworld-{width}.txt",
            env!("CARGO_MANIFEST_DIR")
        );
        if std::env::var("UPDATE_SNAPSHOTS").as_deref() == Ok("1") {
            std::fs::write(&path, &frame).unwrap();
        }
        assert_eq!(frame, std::fs::read_to_string(path).unwrap());
    }
}
