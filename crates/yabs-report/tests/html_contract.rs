use yabs_core::bench_model::{
    CpuMethod, DiskLatencyProbe, NetworkBenchResult, NetworkIpFamily, NetworkNodeProbe, NetworkTransferFailure,
    ReportV1, StageExecution, StageState,
};
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::model::{CloudProvider, CpuPerfLevel, CpuTopology, HypervisorKind};
use yabs_core::rating::{Grade, HealthStatus};
use yabs_report::html_svg::render_html;
use yabs_report::markdown::render_markdown;
use yabs_report::terminal::{render_terminal_with_options, RenderOptions, TerminalView};

fn audit_formats(report: &ReportV1) -> [String; 3] {
    [
        render_terminal_with_options(report, &[], RenderOptions {
            view: TerminalView::Audit, ..RenderOptions::plain_default()
        }),
        render_html(report),
        render_markdown(report),
    ]
}

fn linux_report() -> ReportV1 {
    serde_json::from_str(include_str!("../../../schema/fixtures/linux-kvm.json")).unwrap()
}

#[test]
fn html_puts_four_kpis_before_six_or_eight_kernel_rows() {
    use yabs_core::bench_model::{CpuKernelCategory, CpuKernelResult};
    let mut report = linux_report();
    for count in [6, 8] {
        report.cpu.kernels = (1..=count).map(|index| CpuKernelResult {
            id: format!("kernel_{index}"),
            category: CpuKernelCategory::Integer,
            single_ops_per_sec: 250.0,
            single_score: 2000.0,
            multi_ops_per_sec: Some(750.0),
            multi_score: Some(6000.0),
            checksum: String::new(),
            single_round_ops_per_sec: vec![],
            multi_round_ops_per_sec: vec![],
        }).collect();
        let html = render_html(&report);
        let (before, table) = html.split_once("aria-label=\"CPU kernel details\"").unwrap();
        for kpi in ["Single-Core (", "Multi-Core (", "Avg / P95 CPU %Steal", "Burst → Sustained Decay", "Throughput floor below P50"] {
            assert!(before.contains(kpi), "missing {kpi} before kernel details");
        }
        let table = table.split_once("</table>").unwrap().0;
        assert_eq!(table.matches("<tr><td>kernel_").count(), count);
    }
}

#[test]
fn skipped_disk_and_unavailable_steal_keep_their_headings_compact() {
    let mut report: ReportV1 =
        serde_json::from_str(include_str!("../../../schema/fixtures/macos-arm64.json")).unwrap();
    report.telemetry_series = vec![yabs_core::bench_model::TelemetryPoint {
        elapsed_ms: 250, interval_us: 250_000,
        ops_score: Metric::Measured(1400.0),
        steal_pct: Metric::Unavailable(UnavailReason::UnsupportedPlatform),
        ..Default::default()
    }];
    let html = render_html(&report);
    assert!(html.contains("Disk I/O · SKIPPED"));
    assert!(!html.contains("System I/O PSI"));
    assert!(html.contains("Telemetry Chart") && html.contains("%Steal N/A"));
    assert!(!html.contains("5% Steal Threshold") && !html.contains("stroke-dasharray=\"4 3\""));
    report.telemetry_series[0].steal_pct = Metric::Measured(0.0);
    assert!(render_html(&report).contains("5% Steal Threshold"));
}

#[test]
fn html_reports_disk_totals_and_observed_network_family() {
    let mut report = linux_report();
    let first = &mut report.disk.blocks[0];
    first.read_bw_mbps = 100.0;
    first.write_bw_mbps = 150.0;
    first.read_iops = 20_000.0;
    first.write_iops = 30_000.0;
    report.disk.idle_io_psi_pct = Some(Metric::Measured(0.2));
    report.disk.psi_io_some_pct = Metric::Measured(50.4);
    report.system.storage.workdir_fs_type = Some("ext4".into());
    report.system.load_avg = Some([0.1, 0.2, 0.3]);
    report.network.nodes[0].ip_family = Some(NetworkIpFamily::Ipv6);
    let html = render_html(&report);
    assert!(html.contains("Total (IOPS)") && html.contains("250.00 MB/s (50.0k)"));
    assert!(html.contains("<th>IP</th>") && html.contains("<td>v6</td>"));
    assert!(html.contains("Idle I/O PSI 0.2% · During disk test 50.4%"));
    assert!(html.contains("FS ext4") && html.contains("0.10 / 0.20 / 0.30"));
}

#[test]
fn unredacted_host_kernel_and_manifest_text_cannot_inject_html_or_svg() {
    let mut report = linux_report();
    report.envelope.redacted = false;
    report.system.host.hostname = "<script>alert(1)</script>".into();
    report.envelope.kernel_release = "\"><svg onload=alert(1)>".into();
    report.system.kernel_release = report.envelope.kernel_release.clone();
    report.envelope.timestamp_utc = "{{NET_SECTION}}".into();
    report.network.nodes = vec![NetworkNodeProbe {
        engine: Some("https".into()),
        region: "East & West <script>alert(1)</script>".into(),
        provider: "O'Reilly\"><svg onload=alert(1)>".into(),
        recv_mbps: Some(1.0),
        status: "ok".into(),
        ..Default::default()
    }];
    let html = render_html(&report);
    assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt; /"));
    assert!(html.contains("&quot;&gt;&lt;svg onload=alert(1)&gt; ("));
    assert!(html.contains("East &amp; West &lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(html.contains("O&#39;Reilly&quot;&gt;&lt;svg onload=alert(1)&gt;"));
    assert!(html.contains("Audit Report · {{NET_SECTION}}</title>"));
    for raw in ["<script", "<svg onload", "\"><svg onload", "East & West", "O'Reilly"] {
        assert!(!html.contains(raw), "{raw} escaped its text context");
    }
    assert!(html.contains("<svg"));
}

#[test]
fn cgroup_quota_and_missing_psi_render_without_measured_zeros() {
    let mut report = linux_report();
    report.stability.psi_cpu_some_pct = Metric::Unavailable(UnavailReason::KernelUnexposed);
    report.stability.psi_mem_some_pct = Metric::PermissionDenied;
    report.stability.psi_io_some_pct = Metric::Unavailable(UnavailReason::KernelUnexposed);
    report.envelope.cgroup_cpu_quota = Some(1.0);
    for output in audit_formats(&report) {
        assert!(output.contains("1.00 vCPU"));
        assert!(output.contains("System CPU PSI"));
        assert!(output.contains("N/A (not exposed)"));
        assert!(output.contains("N/A (permission denied)"));
        assert!(!output.contains("System CPU PSI 0.0%"));
        assert!(!output.contains("System Mem PSI 0.0%"));
    }

    report.envelope.cgroup_cpu_quota = None;
    report.system.virt.layers.as_mut().unwrap().resource_controls.cgroup_cpu_unlimited = Some(true);
    let [audit, html, markdown] = audit_formats(&report);
    assert!(audit.contains("no CPU quota") && markdown.contains("no CPU quota"));
    assert!(html.contains("<th>Cgroup CPU Quota</th><td class=\"mono\">unlimited</td>"));
}

#[test]
fn capped_cpu_memory_and_disk_agree_across_report_formats() {
    let mut report = linux_report();
    report.cpu.duration_secs = 30;
    report.cpu.multi_core_score = 0.0;
    report.cpu.scaling_ratio = Some(0.0);
    report.cpu.method = Some(CpuMethod {
        native_kernel: None,
        optimization_level: Some("3".into()),
        sha256_kernel: None,
        single_warmup_ms: 800,
        multi_warmup_ms: 0,
        single_window_ms: 6000,
        multi_window_ms: 0,
        multi_throughput_cv_pct: Metric::default(),
        single_slice_scores: vec![4780.0; 24],
        multi_slice_scores: Vec::new(),
    });
    let memory = report.memory.as_mut().unwrap();
    let latency = memory.method.as_ref().unwrap().latency.clone();
    memory.method.as_mut().unwrap().latency.clear();
    memory.skipped_reason = Some("Memory wall-clock budget reached; latency samples retained".into());
    report.disk.skipped_reason = Some("Disk wall-clock budget reached".into());
    report.timings.total_ms = 7000;
    report.timings.cpu_ms = 6800;
    report.timings.memory_ms = 12;
    report.timings.disk_ms = 163;
    report.timings.stages = [("cpu", 6800), ("memory", 12), ("disk", 163)]
        .into_iter().map(|(name, elapsed_ms)| StageExecution {
            stage: name.into(), state: StageState::BudgetCapped, elapsed_ms,
        }).collect();

    for output in audit_formats(&report) {
        for expected in [
            "Capped · 6.0s SC / 0ms MC", "CPU 6.8s (capped)",
            "Mem 12ms (capped)", "Disk 163ms (capped)", "no samples completed",
        ] {
            assert!(output.contains(expected), "missing {expected}");
        }
        for stale in ["Multi-Core 0.0", "0.0x", "30.0s Seeded", "latency samples retained", "Mem skipped", "Disk skipped"] {
            assert!(!output.contains(stale), "stale {stale}");
        }
    }
    let [terminal, html, markdown] = audit_formats(&report);
    assert!(terminal.contains("N/A (capped)") && markdown.contains("N/A (capped)"));
    assert!(html.contains(r#"<div class="kpi-val kpi-val--text">N/A</div><div class="kpi-label">Multi-Core"#));
    assert!(html.contains(r#"<span class="kpi-detail"> · capped</span>"#));

    report.memory.as_mut().unwrap().method.as_mut().unwrap().latency = latency;
    report.timings.disk_ms = 0;
    report.timings.stages[2].stage = "disk_probe".into();
    for output in audit_formats(&report) {
        assert!(output.contains("latency samples retained"));
        assert!(!output.contains("no samples completed"));
        assert!(output.contains("Disk 163ms (capped)"));
    }
    let html = render_html(&report);
    assert!(html.contains("Median latency (range)"));
    assert!(html.contains("PMD THP backing"));
}

#[test]
fn one_worker_has_no_scaling_and_all_formats_expose_provenance() {
    let mut report = linux_report();
    report.cpu.threads_used = 1;
    report.cpu.scaling_ratio = Some(0.91);
    report.cpu.result_url = Some("https://browser.geekbench.com/v6/cpu/123456".into());
    report.preflight.notes = vec!["Low available RAM: scaled --full workload to 8s CPU".into()];
    for output in audit_formats(&report) {
        assert!(output.contains("Low available RAM"));
        assert!(output.contains("https://browser.geekbench.com/v6/cpu/123456"));
        assert!(!output.contains("0.91x") && !output.contains("MC Scaling") && !output.contains("CPU scaling"));
    }
    for artifact in [render_html(&report), render_markdown(&report)] {
        assert!(artifact.contains("href=\"https://browser.geekbench.com/v6/cpu/123456\""));
    }
}

#[test]
fn network_failover_keeps_protocol_and_direction_labels_consistent_in_all_formats() {
    let mut report = linux_report();
    for primary_send in [None, Some(250.0)] {
        let primary = NetworkNodeProbe {
            region: "Global".into(), provider: "Cloudflare (anycast)".into(), reachable: primary_send.is_some(),
            engine: Some("https".into()), send_mbps: primary_send, recv_failure: Some(NetworkTransferFailure::Failed),
            status: if primary_send.is_some() { "partial" } else { "NodeUnreachable" }.into(), ..Default::default()
        };
        report.network = NetworkBenchResult { nodes: vec![
            primary,
            NetworkNodeProbe {
                region: "US-West".into(), provider: "Vultr (Los Angeles)".into(), reachable: true,
                engine: Some("https".into()), recv_mbps: Some(450.0), send_failure: Some(NetworkTransferFailure::NotConfigured),
                status: "ok (download-only)".into(), failover_used: true, ..Default::default()
            },
            NetworkNodeProbe {
                provider: "iperf regional".into(), region: "US-East".into(), reachable: true,
                engine: Some("iperf3".into()), send_mbps: Some(500.0), recv_mbps: Some(500.0),
                status: "ok".into(), ..Default::default()
            },
            NetworkNodeProbe {
                provider: "busy regional".into(), region: "EU-West".into(), status: "Busy".into(),
                ..Default::default()
            },
        ], ..Default::default() };
        for output in audit_formats(&report) {
            for expected in [
                "Net-Hybrid", "download-only fallback (upload not configured)",
                "Vultr (Los Angeles)", "busy",
                if primary_send.is_some() { "partial" } else { "unreachable" },
            ] {
                assert!(output.contains(expected), "missing {expected}");
            }
            assert!(!output.contains("NodeUnreachable") && !output.contains("Busy"));
        }
        assert!(render_html(&report).contains("N/A (not configured)"));
    }
}

#[test]
fn hybrid_reports_keep_protocols_and_aligned_columns_when_all_iperf_nodes_fail() {
    let mut report = linux_report();
    report.network = NetworkBenchResult {
        nodes: vec![NetworkNodeProbe {
            region: "Global".into(), provider: "Cloudflare (anycast)".into(),
            engine: Some("https".into()), status: "ok".into(), reachable: true,
            send_mbps: Some(1400.0), recv_mbps: Some(1600.0), rtt_ms: Some(9.0),
            ..Default::default()
        }],
        ..Default::default()
    };
    report.network.nodes.extend([
        ("US-East", "Busy", Some(32.0)),
        ("AP-East", "Timeout", None),
        ("EU-West", "NodeUnreachable", Some(194.0)),
        ("US-West", "NodeUnreachable", None),
        ("SA-BR", "Busy", Some(95.0)),
    ].into_iter().map(|(region, status, rtt_ms)| NetworkNodeProbe {
        region: region.into(), provider: "Clouvider".into(),
        engine: Some("iperf3".into()), status: status.into(), rtt_ms,
        ..Default::default()
    }));
    for http_succeeded in [true, false] {
        if !http_succeeded {
            let primary = &mut report.network.nodes[0];
            primary.send_mbps = None;
            primary.recv_mbps = None;
            primary.status = "Timeout".into();
            primary.reachable = false;
            report.network.unverified = Some(true);
        }
        let [audit, html, markdown] = audit_formats(&report);
        for text in [&audit, &markdown] {
            assert!(text.contains("Mode: Net-Hybrid"));
            let network = text.split_once("▸ NETWORK THROUGHPUT (HTTP(S) / iperf3)").unwrap().1;
            let table = network.split_once("▸ FINAL VERDICT").unwrap().0;
            let rows: Vec<_> = table.lines().filter(|line| line.contains('│')).collect();
            assert_eq!(rows.len(), 7);
            let headers: Vec<_> = rows[0].split('│').map(str::trim).collect();
            assert_eq!(headers, ["Region", "Provider", "IP", "Send", "Recv", "Retr", "RTT", "Status"]);
            assert!(table.contains('┼'));
            assert!(rows.iter().all(|line| yabs_report::style::visible_width(line) <= 88));
            assert!(rows.iter().any(|line| line.contains("EU-West") && line.rsplit('│').next().unwrap().trim() == "failed"));
            assert!(!table.contains("transfer failed"));
        }
        assert!(html.contains("Net-Hybrid") && html.contains("<td>failed</td>"));
        assert!(!html.contains("transfer failed"));
        assert!(html.contains("<th class=\"num\">Send</th>"));
    }
}

#[test]
fn memory_worker_count_is_singular_for_one_worker_across_formats() {
    let mut report = linux_report();
    for (threads, expected) in [(1, "1 thread"), (2, "2 threads")] {
        report.memory.as_mut().unwrap().threads_used = threads;
        for output in audit_formats(&report) {
            assert!(output.contains(expected), "{output}");
            assert!(!output.contains("1 threads"));
        }
    }
}

#[test]
fn cache_labels_account_for_observed_latency_on_kvm_and_preserve_apple_l2() {
    use yabs_core::bench_model::MemoryRegion::{Dram, Llc, L2};

    let mut report = linux_report();
    for (host, baseline, measured, l2_mib, llc_mib, expected, label) in [
        ("RackNerd", 5.81, 138.60, 4, Some(16), Llc, "LLC"),
        ("Ion", 4.13, 22.88, 4, Some(16), Llc, "LLC"),
        ("M4 Pro", 4.13, 6.51, 16, Some(16), L2, "L2"),
        ("LLC smaller than footprint", 5.81, 138.60, 4, Some(1), Dram, "DRAM working set"),
    ] {
        let method = report.memory.as_mut().unwrap().method.as_mut().unwrap();
        method.cache.l1d_bytes = Some(32 << 10);
        method.cache.l2_bytes = Some(l2_mib << 20);
        method.cache.llc_bytes = llc_mib.map(|mib| mib << 20);
        let sample = |working_set_bytes, latency_ns| {
            let mut point = method.latency[0].clone();
            point.working_set_bytes = working_set_bytes;
            point.latency_ns = latency_ns;
            point.min_latency_ns = latency_ns;
            point.max_latency_ns = latency_ns;
            point.transition_ratio = None;
            point.region = Some(L2);
            point
        };
        method.latency = vec![sample(128 << 10, baseline), sample(2 << 20, measured)];
        assert_eq!(method.latency_region(&method.latency[1]), Some(expected), "{host}");
        let [terminal, html, markdown] = audit_formats(&report);
        assert!(html.contains(&format!("<td>{label}</td><td>2.0 MiB</td><td>{measured:.2} ns")), "{host}");
        for output in [terminal, markdown] {
            assert!(output.contains(&format!("{label} 2.0 MiB ({measured:.2} ns)")), "{host}");
            if expected != L2 {
                assert!(!output.contains("L2 2.0 MiB"), "{host}");
            }
        }
    }
}

#[test]
fn linux_html_includes_topology_variance_and_low_queue_latency() {
    let mut report: ReportV1 =
        serde_json::from_str(include_str!("../../../schema/fixtures/linux-kvm.json")).unwrap();
    report.system.cpu.physical_cores = Some(2);
    report.system.cpu.available_cpus = vec![0, 1, 2, 3];
    report.system.virt.layers.as_mut().unwrap().cloud = Some(CloudProvider::Azure);
    report.cpu.sc_cv_pct = Some(0.2);
    report.cpu.mc_cv_pct = Some(1.3);
    report.cpu.scaling_ratio = Some(2.71);
    report.verdict.tier_name = "Apex".into();
    report.verdict.scorecard.cpu.grade = Grade::SPlus;
    report.system.distro = "<unsafe & label>".into();

    let text = render_html(&report);
    for expected in [
        "2P/4L",
        "2.71x",
        "Single CV 0.2%",
        "Multi CV 1.3%",
        "Docker",
        "KVM",
        "Azure",
        "4K QD1 P99",
        "Apex",
        "&lt;unsafe &amp; label&gt;",
    ] {
        assert!(text.contains(expected), "missing {expected}");
    }
    assert!(!text.contains("SPlus") && !text.contains("<unsafe") && !text.contains("NaN"));
}

#[test]
fn macos_html_keeps_unavailable_values_distinct_from_zero() {
    let mut report: ReportV1 =
        serde_json::from_str(include_str!("../../../schema/fixtures/macos-arm64.json")).unwrap();
    report.system.cpu.topology = Some(CpuTopology {
        logical_cpus: 12,
        physical_cores: Metric::Measured(12),
        smt_active: Metric::Measured(false),
        perf_levels: vec![
            CpuPerfLevel {
                name: "P".into(),
                physical_cores: 8,
            },
            CpuPerfLevel {
                name: "E".into(),
                physical_cores: 4,
            },
        ],
    });
    report.system.virt.layers.as_mut().unwrap().hypervisor =
        Metric::Measured(HypervisorKind::NoneDetected);
    report.system.virt.hypervisor = "Bare-Metal".into();
    report.cpu.sc_cv_pct = None;
    report.cpu.mc_cv_pct = Some(f64::NAN);
    report.disk.skipped_reason = None;
    report.disk.latency_4k.push(DiskLatencyProbe {
        iodepth: 1,
        p50_ms: 0.1,
        p99_ms: 0.2,
        operations: 1024,
    });

    let text = render_html(&report);
    for expected in [
        "8P+4E",
        r#">N/A / N/A</div><div class="kpi-label">Avg / P95 CPU %Steal<span class="kpi-detail"> · unsupported platform</span>"#,
        "Single CV N/A",
        "Multi CV N/A",
        "Bare-Metal",
        "4K QD1 P99",
    ] {
        assert!(text.contains(expected), "missing {expected}");
    }
    assert!(!text.contains("SPlus") && !text.contains("NaN"));
}

#[test]
fn kpi_primary_text_is_compact_and_distinct_missing_reasons_stay_labeled() {
    let mut report = linux_report();
    report.stability.avg_steal_pct = Metric::Unavailable(UnavailReason::UnsupportedPlatform);
    report.stability.p95_steal_pct = Metric::Unavailable(UnavailReason::InsufficientSamples);
    report.cpu.burst_to_sustained_decay_pct = Metric::default();
    report.stability.sustained_p95_floor_drop_pct = Metric::PermissionDenied;
    let html = render_html(&report);
    assert!(html.contains(r#"<div class="kpi-val kpi-val--text">N/A / N/A</div>"#));
    assert!(html.contains("Avg: unsupported platform · P95: too few samples"));
    assert!(html.contains(r#"Burst → Sustained Decay<span class="kpi-detail"> · too few samples"#));
    assert!(html.contains(r#"Throughput floor below P50<span class="kpi-detail"> · permission denied"#));
    assert!(!html.contains("N/A (unsupported platform) / N/A (too few samples)"));

    report.stability.avg_steal_pct = Metric::Measured(4.5);
    let html = render_html(&report);
    assert!(html.contains(r#"<div class="kpi-val kpi-val--text">4.5% / N/A</div>"#));
    assert!(html.contains(r#"> · P95: too few samples</span>"#));
}

#[test]
fn verdict_findings_and_scorecard_use_separate_theme_status_classes() {
    let mut report = linux_report();
    report.verdict.scorecard.cpu.health = HealthStatus::Watch;
    report.verdict.warnings = vec!["Warning detail".into()];
    report.verdict.watches = vec!["Watch detail".into()];
    report.verdict.notes = vec!["Note detail".into()];
    let html = render_html(&report);
    for markup in [
        r#"<li class="status-warn"><strong>[WARN]</strong> Warning detail</li>"#,
        r#"<li class="status-watch"><strong>[WATCH]</strong> Watch detail</li>"#,
        r#"<li class="status-note"><strong>[NOTE]</strong> Note detail</li>"#,
        r#"<span class="score-badge status-watch">CPU:"#,
    ] {
        assert!(html.contains(markup), "missing {markup}");
    }
}

#[test]
fn missing_iperf3_guidance_wraps_at_both_widths_and_survives_successful_http() {
    use yabs_core::bench_model::IPERF3_MISSING_NOTE;
    use yabs_report::style::visible_width;

    let mut report = linux_report();
    report.network = NetworkBenchResult {
        note: Some(IPERF3_MISSING_NOTE.into()),
        nodes: vec![NetworkNodeProbe {
            region: "Global".into(), provider: "Cloudflare (anycast)".into(),
            engine: Some("https".into()), reachable: true, recv_mbps: Some(120.0),
            send_mbps: Some(80.0), status: "ok".into(), ..Default::default()
        }],
        ..Default::default()
    };
    let unwrapped = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    for view in [TerminalView::Simple, TerminalView::Audit] {
        for width in [50, 88] {
            let output = render_terminal_with_options(&report, &[], RenderOptions {
                view, width, ..RenderOptions::plain_default()
            });
            assert!(unwrapped(&output).contains(IPERF3_MISSING_NOTE), "{output}");
            assert!(output.lines().all(|line| visible_width(line) <= width));
        }
    }
    for output in [render_html(&report), render_markdown(&report)] {
        assert!(unwrapped(&output).contains(IPERF3_MISSING_NOTE));
    }
    assert_eq!(serde_json::to_value(&report).unwrap()["network"]["note"], IPERF3_MISSING_NOTE);
}

#[test]
fn fallback_titles_follow_measured_disk_tiers_without_rewriting_saved_reports() {
    use yabs_core::bench_model::DiskEngineTier;

    let mut report = linux_report();
    report.disk.engine = "native-io_uring (incompressible-chacha8)".into();
    report.disk.engine_fallback_reason = Some("io_uring did not finish draining requests".into());
    for block in &mut report.disk.blocks {
        block.engine_tier = Some(DiskEngineTier::NativeMt);
    }
    for output in audit_formats(&report) {
        let text = output.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(text.contains("native-direct-mt (incompressible-chacha8)"));
        assert!(text.contains("Fallback: native-direct-mt from native-io_uring"));
        assert!(text.contains("io_uring did not finish draining requests"));
        assert!(!text.contains("native-io_uring (incompressible-chacha8)"));
    }
    assert_eq!(report.disk.engine, "native-io_uring (incompressible-chacha8)");

    for block in &mut report.disk.blocks {
        block.engine_tier = Some(DiskEngineTier::NativeUring);
    }
    for output in audit_formats(&report) {
        assert!(output.contains("native-io_uring (incompressible-chacha8)"));
        assert!(!output.contains("Fallback: native-direct-mt"));
    }
}

#[test]
fn current_renderers_replay_all_historical_wire_reports() {
    use std::{fs, path::Path};
    use yabs_report::style::visible_width;

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut reports: Vec<_> = fs::read_dir(root.join("../yabs-core/tests/compat_fixtures")).unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    reports.push(root.join("../../schema/fixtures/legacy-v1-1.json"));
    reports.sort();
    assert!(reports.len() >= 15);
    for path in reports {
        let report: ReportV1 = serde_json::from_slice(&fs::read(&path).unwrap())
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        for view in [TerminalView::Simple, TerminalView::Audit] {
            for width in [50, 88] {
                let output = render_terminal_with_options(&report, &[], RenderOptions {
                    view, width, ..RenderOptions::plain_default()
                });
                assert!(output.contains("YABS-NG") && !output.contains('\u{fffd}'), "{}", path.display());
                assert!(output.lines().all(|line| visible_width(line) <= width), "{} ({width})", path.display());
            }
        }
        let html = render_html(&report);
        assert!(html.contains("<svg") && html.ends_with("</html>\n"), "{}", path.display());
        let markdown = render_markdown(&report);
        assert!(markdown.contains("## Measurement details") && markdown.contains("YABS-NG"), "{}", path.display());
    }
}
