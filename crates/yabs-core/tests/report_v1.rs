use serde_json::Value;
use yabs_core::bench_model::{FullRunReport, NativeCpuKernel, ReportV1, REPORT_SCHEMA_VERSION};
use yabs_core::metric::Metric;

const LINUX: &str = include_str!("../../../schema/fixtures/linux-kvm.json");
const MACOS: &str = include_str!("../../../schema/fixtures/macos-arm64.json");
const LEGACY: &str = include_str!("../../../schema/fixtures/legacy-v1-1.json");

#[test]
fn canonical_linux_and_macos_wire_shapes_roundtrip() {
    for (json, expected_kernel) in [
        (LINUX, NativeCpuKernel::Avx2Fma),
        (MACOS, NativeCpuKernel::Neon),
    ] {
        let wire: Value = serde_json::from_str(json).unwrap();
        let report: ReportV1 = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(report.schema_version, REPORT_SCHEMA_VERSION);
        assert_eq!(
            report.cpu.method.as_ref().unwrap().native_kernel,
            Some(expected_kernel)
        );
        assert_eq!(serde_json::to_value(report).unwrap(), wire);
    }
}

#[test]
fn readers_accept_previous_shapes_and_additive_v1_fields() {
    let mut wire: Value = serde_json::from_str(LEGACY).unwrap();
    let report: FullRunReport = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(report.schema_version, "1.1.0");
    assert!(report.cpu.score_scale.is_none());
    assert!(report.system.os.is_none());
    assert_eq!(report.stability.avg_steal_pct, Metric::Measured(0.0));

    wire["schema_version"] = "1.20.0".into();
    wire["extension"] = serde_json::json!({"implementation": "future"});
    wire["cpu"]["optional_new_method"] = "future".into();
    wire["stability"]["avg_steal_pct"] = 0.0.into();
    let newer: ReportV1 = serde_json::from_value(wire).unwrap();
    assert!(ReportV1::supports_schema_version(&newer.schema_version));
    assert_eq!(newer.stability.avg_steal_pct.value(), None);
}

#[test]
fn version_boundary_distinguishes_legacy_v1_and_new_majors() {
    for version in ["", "1.0.0", "1.2.0", "1.20.0"] {
        assert!(ReportV1::supports_schema_version(version), "{version:?}");
    }
    for version in [
        "0.9.0",
        "2.0.0",
        "1.0",
        "1.02.0",
        "1.1.0.0",
        "1.2.0-rc.1",
        "1.2.bad",
    ] {
        assert!(!ReportV1::supports_schema_version(version), "{version:?}");
    }
}
