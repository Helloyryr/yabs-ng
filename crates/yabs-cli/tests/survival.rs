use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

// The native CPU runs otherwise compete for the same cores under the test harness.
static NATIVE_CPU_RUN: Mutex<()> = Mutex::new(());

#[test]
fn short_budget_returns_partial_json_and_never_implicitly_enables_network() {
    let _cpu_run = NATIVE_CPU_RUN.lock().unwrap_or_else(|err| err.into_inner());
    let start = Instant::now();
    let result = Command::new(env!("CARGO_BIN_EXE_yabs-ng"))
        .args([
            "run",
            "--max-duration",
            "2",
            "--skip-mem",
            "--skip-disk",
            "--json-out",
            "-",
        ])
        .output()
        .unwrap();
    assert!(start.elapsed() < Duration::from_secs(4));
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["network"]["offline_skipped"], true);
    assert_eq!(report["timings"]["budget_capped"], true);
    if cfg!(target_os = "macos") {
        for field in ["avg_steal_pct", "cgroup_throttled_pct", "psi_cpu_some_pct"] {
            assert_eq!(report["stability"][field]["value"], "unsupported_platform");
        }
    }
    assert!(report["timings"]["stages"]
        .as_array()
        .unwrap()
        .iter()
        .any(|stage| stage["stage"] == "cpu" && stage["state"] == "budget_capped"));
}

#[test]
fn local_manifest_is_validated_before_the_runner_starts() {
    let scratch =
        std::env::temp_dir().join(format!("yabs-invalid-manifest-{}.json", std::process::id()));
    std::fs::write(&scratch, "{invalid").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_yabs-ng"))
        .args(["run", "--net", "--net-manifest"])
        .arg(&scratch)
        .output()
        .unwrap();
    std::fs::remove_file(scratch).unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result.stderr).contains("schema/JSON error"));
    assert!(result.stdout.is_empty());
}

#[test]
fn native_audit_cpu_only_reports_measured_slices() {
    let _cpu_run = NATIVE_CPU_RUN.lock().unwrap_or_else(|err| err.into_inner());
    let result = Command::new(env!("CARGO_BIN_EXE_yabs-ng"))
        .args([
            "run",
            "--audit",
            "--offline",
            "--skip-disk",
            "--skip-mem",
            "--cpu-secs",
            "2",
            "--json-out",
            "-",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let stages = report["timings"]["stages"].as_array().unwrap();
    assert!(stages
        .iter()
        .any(|stage| stage["stage"] == "cpu" && stage["state"] == "completed"));
    assert_eq!(report["preflight"]["skip_disk"], true);
    assert_eq!(report["disk"]["skipped_reason"], "skipped by --skip-disk");
    assert!(stages
        .iter()
        .any(|stage| stage["stage"] == "disk" && stage["state"] == "skipped"));
    assert!(!stages.iter().any(|stage| stage["stage"] == "disk_probe"));
    assert_eq!(report["envelope"]["run_profile"], "Custom");
    assert_eq!(report["cpu"]["method"]["multi_warmup_ms"], 300);
    assert_eq!(
        report["cpu"]["sustained_p50_score"],
        serde_json::json!({"state": "measured", "value": report["cpu"]["multi_core_score"]})
    );
    let method = &report["cpu"]["method"];
    let single_scores = method["single_slice_scores"].as_array().unwrap();
    assert!(!single_scores.is_empty(), "{method}");
    assert!(single_scores
        .iter()
        .all(|score| score.as_f64().unwrap() > 0.0));

    // The sampler targets 250 ms, but a delayed tick can shorten the next slice.
    // Check the scores against the observed intervals that qualify for scoring.
    let multi_scores = method["multi_slice_scores"].as_array().unwrap();
    let eligible_scores: Vec<_> = report["telemetry_series"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|sample| sample["interval_us"].as_u64().unwrap() >= 225_000)
        .filter(|sample| sample["ops_score"]["state"] == "measured")
        .map(|sample| sample["ops_score"]["value"].as_f64().unwrap())
        .collect();
    assert!(!multi_scores.is_empty(), "{method}");
    assert_eq!(multi_scores.len(), eligible_scores.len(), "{method}");
    for (score, observed) in multi_scores.iter().zip(eligible_scores) {
        let score = score.as_f64().unwrap();
        // The public telemetry series rounds to one decimal place.
        assert!(
            (score - observed).abs() <= 0.05 + 1e-9,
            "{score} vs {observed}"
        );
    }
    let controls = &report["system"]["virt"]["layers"]["resource_controls"];
    if controls["cgroup_cpu_unlimited"] == true {
        let expected = serde_json::json!({"state": "unavailable", "value": "no_cpu_quota"});
        assert_eq!(report["stability"]["cgroup_throttled_pct"], expected);
        assert_eq!(controls["cgroup_throttled_period_pct"], expected);
    }
}
