use yabs_core::bench_model::ReportV1;
use yabs_core::rating::HealthStatus;
use yabs_scoring::evaluate;

const LINUX: &str = include_str!("../../../schema/fixtures/linux-kvm.json");
const MACOS: &str = include_str!("../../../schema/fixtures/macos-arm64.json");
const LEGACY: &str = include_str!("../../../schema/fixtures/legacy-v1-1.json");

#[test]
fn replays_golden_verdicts_from_the_measurements() {
    // Historical JSON stays byte-for-byte unchanged while the CPU policy advances.
    for (file, fixture) in [("linux-kvm", LINUX), ("macos-arm64", MACOS)] {
        let mut report: ReportV1 = serde_json::from_str(fixture).unwrap();
        let expected = std::mem::take(&mut report.verdict);
        let actual = evaluate(&report);
        assert_eq!(
            actual.scorecard.cpu.grade, expected.scorecard.cpu.grade,
            "{file}"
        );
        assert_eq!(actual.scorecard.memory, expected.scorecard.memory, "{file}");
        assert_eq!(actual.scorecard.disk, expected.scorecard.disk, "{file}");
        assert_eq!(
            actual.scorecard.network, expected.scorecard.network,
            "{file}"
        );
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

#[test]
fn cpu_contention_and_noise_golden_cases() {
    use yabs_core::metric::Metric;
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("fixtures/cpu-contention.json")).unwrap();
    for case in cases {
        let mut report: ReportV1 = serde_json::from_str(MACOS).unwrap();
        report.cpu.single_core_score = 3567.0;
        report.memory = None;
        report.stability.avg_steal_pct = Metric::Measured(case["steal"].as_f64().unwrap());
        report.stability.psi_cpu_some_pct = Metric::Measured(case["psi"].as_f64().unwrap());
        report.stability.cgroup_throttled_pct =
            Metric::Measured(case["throttle"].as_f64().unwrap());
        report.cpu.sc_cv_pct = case["cv"].as_f64();
        let verdict = evaluate(&report);
        assert_eq!(verdict.scorecard.cpu.grade.as_str(), "S");
        assert_eq!(
            serde_json::to_value(verdict.scorecard.cpu.health).unwrap(),
            case["health"],
            "{}",
            case["name"]
        );
        assert!(verdict
            .final_title
            .contains(case["title"].as_str().unwrap()));
        if case["name"] == "noisy" {
            assert!(verdict
                .watches
                .iter()
                .any(|finding| finding.contains("±8.2% CV")));
        }
    }
}

#[test]
fn apex_and_flagship_profiles_do_not_share_a_name() {
    let mut report: ReportV1 = serde_json::from_str(MACOS).unwrap();
    report.cpu.single_core_score = 3500.0;
    assert_eq!(evaluate(&report).short_label, "Flagship");
    report.cpu.single_core_score = 4800.0;
    assert_eq!(evaluate(&report).short_label, "Apex");
}

#[test]
fn high_queue_one_mebibyte_latency_does_not_trigger_tail_alert() {
    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    report
        .disk
        .blocks
        .iter_mut()
        .find(|b| b.block_size == "1M")
        .unwrap()
        .latency_p99_ms = 325.0;
    for probe in &mut report.disk.latency_4k {
        probe.p99_ms = 2.0;
    }
    let verdict = evaluate(&report);
    assert!(!verdict
        .warnings
        .iter()
        .chain(&verdict.watches)
        .any(|finding| finding.contains("storage tail latency")));
    report.disk.latency_4k[0].p99_ms = 51.0;
    assert!(evaluate(&report)
        .warnings
        .iter()
        .any(|finding| finding.contains("storage tail latency")));
}

#[test]
fn ungraded_memory_never_produces_a_pass_profile() {
    let report: ReportV1 = serde_json::from_str(MACOS).unwrap();
    let verdict = evaluate(&report);
    assert_eq!(verdict.scorecard.memory.health, HealthStatus::Watch);
    assert!(verdict.final_title.contains("[WATCH] Partial verification (memory ungraded)"));
    assert!(!verdict.final_title.contains("Entry / Budget"));
}

#[test]
fn debug_scores_are_recorded_but_do_not_grade_the_processor() {
    let mut report: ReportV1 = serde_json::from_str(MACOS).unwrap();
    report.cpu.single_core_score = 258.0;
    report.cpu.method.as_mut().unwrap().optimization_level = Some("0".into());
    let verdict = evaluate(&report);
    assert_eq!(verdict.scorecard.cpu.grade.as_str(), "-");
    assert_eq!(verdict.scorecard.cpu.health, HealthStatus::Watch);
    assert!(verdict.final_title.contains("unoptimized CPU build"));
    assert_eq!(report.cpu.single_core_score, 258.0);
}
