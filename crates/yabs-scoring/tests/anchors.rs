use serde::Deserialize;
use std::{fs, path::Path};
use yabs_core::{
    bench_model::ReportV1,
    rating::{Grade, HealthStatus, Tier},
};

#[derive(Deserialize)]
struct Anchor {
    report: String,
    model: String,
    tier: Tier,
    profile: String,
    cpu_grade: Grade,
    cpu_health: HealthStatus,
    health: HealthStatus,
}

#[test]
fn real_hardware_reference_grades_and_health_are_stable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/anchors");
    let data = fs::read(root.join("index.json")).unwrap();
    let anchors: Vec<Anchor> = serde_json::from_slice(&data).unwrap();
    assert!(
        anchors.len() >= 8,
        "expected at least eight physical reference runs"
    );
    for a in anchors {
        let report: ReportV1 =
            serde_json::from_slice(&fs::read(root.join(&a.report)).unwrap()).unwrap();
        assert_eq!(report.system.cpu.model_name, a.model, "{}", a.report);
        let verdict = yabs_scoring::evaluate(&report);
        let status = [
            verdict.scorecard.cpu.health,
            verdict.scorecard.memory.health,
            verdict.scorecard.disk.health,
            verdict.scorecard.network.health,
        ]
        .into_iter()
        .filter(|health| *health != HealthStatus::Skip)
        .max()
        .unwrap_or(HealthStatus::Skip);
        assert_eq!(verdict.tier, a.tier, "{}", a.report);
        assert_eq!(verdict.short_label, a.profile, "{}", a.report);
        assert_eq!(verdict.scorecard.cpu.grade, a.cpu_grade, "{}", a.report);
        assert_eq!(verdict.scorecard.cpu.health, a.cpu_health, "{}", a.report);
        assert_eq!(status, a.health, "{}", a.report);
    }
}
