use yabs_core::bench_model::ReportV1;
use yabs_core::rating::HealthStatus;
use yabs_scoring::evaluate;

const LINUX: &str = include_str!("../../../schema/fixtures/linux-kvm.json");
const MACOS: &str = include_str!("../../../schema/fixtures/macos-arm64.json");
const LEGACY: &str = include_str!("../../../schema/fixtures/legacy-v1-1.json");

#[test]
fn replays_golden_verdicts_from_the_measurements() {
    for (file, fixture) in [("linux-kvm", LINUX), ("macos-arm64", MACOS)] {
        let mut report: ReportV1 = serde_json::from_str(fixture).unwrap();
        let expected = std::mem::take(&mut report.verdict);
        let actual = evaluate(&report);
        assert_eq!(actual, expected, "{file}");
    }
}

#[test]
fn legacy_score_label_and_measured_zero_can_be_replayed() {
    let mut report: ReportV1 = serde_json::from_str(LEGACY).unwrap();
    assert_eq!(report.stability.avg_steal_pct.value(), Some(0.0));
    let from_label = evaluate(&report);
    report.cpu.score_scale = Some(yabs_core::rating::ScoreScale::NativeIndex);
    assert_eq!(evaluate(&report), from_label);
    assert!(!from_label.downgraded);
}

#[test]
fn failed_disk_work_is_distinct_from_a_planned_skip() {
    let mut report: ReportV1 = serde_json::from_str(MACOS).unwrap();
    assert_eq!(evaluate(&report).scorecard.disk.health, HealthStatus::Skip);
    report.disk.queue_depth = "N/A".into();
    report.disk.skipped_reason = Some("Could not initialize the disk engine".into());
    assert_eq!(evaluate(&report).scorecard.disk.health, HealthStatus::Watch);
}
