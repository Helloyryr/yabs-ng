use std::process::Command;
use std::time::{Duration, Instant};

#[test]
fn short_budget_returns_partial_json_and_never_implicitly_enables_network() {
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
fn native_audit_cpu_only_reports_eight_quarter_second_slices() {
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
    let method = &report["cpu"]["method"];
    for field in ["single_slice_scores", "multi_slice_scores"] {
        assert_eq!(
            method[field].as_array().unwrap().len(),
            8,
            "{field}: {method}"
        );
    }
    let controls = &report["system"]["virt"]["layers"]["resource_controls"];
    if controls["cgroup_cpu_unlimited"] == true {
        let expected = serde_json::json!({"state": "unavailable", "value": "no_cpu_quota"});
        assert_eq!(report["stability"]["cgroup_throttled_pct"], expected);
        assert_eq!(controls["cgroup_throttled_period_pct"], expected);
    }
}
