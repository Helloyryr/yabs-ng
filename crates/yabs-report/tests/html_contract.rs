use yabs_core::bench_model::{DiskLatencyProbe, ReportV1};
use yabs_core::metric::Metric;
use yabs_core::model::{CloudProvider, CpuPerfLevel, CpuTopology, HypervisorKind};
use yabs_core::rating::Grade;
use yabs_report::html_svg::render_html;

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
        "N/A (unsupported platform) / N/A (unsupported platform)",
        "Single CV N/A",
        "Multi CV N/A",
        "Bare-Metal",
        "4K QD1 P99",
    ] {
        assert!(text.contains(expected), "missing {expected}");
    }
    assert!(!text.contains("SPlus") && !text.contains("NaN"));
}
