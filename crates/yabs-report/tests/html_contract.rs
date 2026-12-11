use yabs_core::bench_model::{
    CpuMethod, DiskLatencyProbe, NetworkBenchResult, NetworkNodeProbe, NetworkTransferFailure,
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
