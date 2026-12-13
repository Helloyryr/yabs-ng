use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const REPORT: &str = include_str!("../../../schema/fixtures/linux-kvm.json");

struct Pair(PathBuf);

impl Pair {
    fn new(base: &Value, target: &Value) -> Self {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("yabs-diff-test-{}-{id}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for (name, report) in [("base.json", base), ("target.json", target)] {
            fs::write(dir.join(name), serde_json::to_vec(report).unwrap()).unwrap();
        }
        Self(dir)
    }

    fn run(&self, width: &str, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_yabs-ng"))
            .args(["diff", "base.json", "target.json"])
            .args(args)
            .env("YABS_WIDTH", width)
            .env("NO_COLOR", "1")
            .current_dir(&self.0)
            .output()
            .unwrap()
    }
}

impl Drop for Pair {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn cpu_pair(base_score: f64, target_score: f64, cv: Option<f64>) -> (Value, Value) {
    let mut base: Value = serde_json::from_str(REPORT).unwrap();
    base["cpu"]["single_core_score"] = base_score.into();
    base["cpu"]["sc_cv_pct"] = cv.into();
    let mut target = base.clone();
    target["cpu"]["single_core_score"] = target_score.into();
    (base, target)
}

fn json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|err| {
        panic!(
            "{err}; stdout: {}; stderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

fn row<'a>(diff: &'a Value, key: &str) -> &'a Value {
    diff["metrics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == key)
        .unwrap()
}

#[test]
fn capped_multi_core_has_no_diff_delta_on_either_side() {
    let (normal, mut capped) = cpu_pair(3800.0, 3800.0, None);
    capped["timings"]["budget_capped"] = true.into();
    capped["timings"]["stages"] = serde_json::json!([
        {"stage": "cpu", "state": "budget_capped", "elapsed_ms": 6800}
    ]);
    capped["cpu"]["method"] = serde_json::json!({
        "single_warmup_ms": 800,
        "single_window_ms": 6000,
        "single_slice_scores": vec![3800.0; 24],
        "multi_warmup_ms": 0,
        "multi_window_ms": 0,
        "multi_throughput_cv_pct": {"state": "unavailable", "value": "insufficient_samples"}
    });
    for score in [0.0, 1.0] {
        capped["cpu"]["multi_core_score"] = score.into();
        for (base, target, unavailable) in [(&normal, &capped, "target"), (&capped, &normal, "base")] {
            let pair = Pair::new(base, target);
            let output = pair.run("88", &["--json", "--fail-on-regression", "1"]);
            assert_eq!(output.status.code(), Some(0));
            let diff = json(&output);
            let multi = row(&diff, "cpu.multi_core");
            assert_eq!(multi["status"], "unavailable");
            assert!(multi[unavailable].is_null());
            assert!(multi["delta_pct"].is_null());
            assert_eq!(row(&diff, "cpu.single_core")["status"], "noise");
            let terminal = String::from_utf8(pair.run("88", &[]).stdout).unwrap();
            let line = terminal.lines().find(|line| line.starts_with("CPU Multi-Core")).unwrap();
            assert!(line.contains("N/A") && !line.contains("-100"), "{line}");
        }
    }
}

#[test]
fn cross_suite_never_computes_cpu_deltas() {
    let (mut base, mut target) = cpu_pair(3800.0, 3200.0, Some(0.5));
    base["suite_revision"] = 6.into();
    target["suite_revision"] = 7.into();
    let pair = Pair::new(&base, &target);
    let output = pair.run("88", &["--json", "--fail-on-regression", "1"]);
    assert_eq!(output.status.code(), Some(0));
    let diff = json(&output);
    assert_eq!(row(&diff, "cpu.single_core")["status"], "incomparable");
    assert!(row(&diff, "cpu.single_core")["delta_pct"].is_null());
    let text = String::from_utf8(pair.run("88", &[]).stdout).unwrap();
    assert!(text.contains("INCOMPARABLE (suite rev 6 vs 7)"), "{text}");
}

#[test]
fn significance_and_exit_code_use_unrounded_values() {
    for (base, target, cv, threshold, status, exit) in [
        (3700.0, 3760.0, Some(2.0), "1.0", "noise", 0),
        (3700.0, 3640.0, Some(2.0), "1.0", "noise", 0),
        (3800.0, 3200.0, Some(0.5), "10.0", "regression", 2),
        (100.0, 97.0, None, "1.0", "noise", 0),
        (100.0, 90.0, None, "10.0", "regression", 2),
        (100.0, 90.0, None, "10.01", "regression", 0),
    ] {
        let (baseline, current) = cpu_pair(base, target, cv);
        let pair = Pair::new(&baseline, &current);
        let result = pair.run(
            "88",
            &[
                "--mode",
                "regression",
                "--json",
                "--fail-on-regression",
                threshold,
            ],
        );
        assert_eq!(
            result.status.code(),
            Some(exit),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let diff = json(&result);
        let metric = row(&diff, "cpu.single_core");
        assert_eq!(metric["status"], status);
        let expected_band = cv.map_or(3.0, |v| 2.0 * v.hypot(v));
        assert!((metric["noise_band_pct"].as_f64().unwrap() - expected_band).abs() < 1e-6);
        assert_eq!(
            diff["exit_reason"],
            if exit == 2 {
                "regression_threshold_met"
            } else {
                "ok"
            }
        );
    }
}

#[test]
fn unavailable_disk_and_frequency_stay_missing_and_bad_inputs_exit_one() {
    let (base, mut target) = cpu_pair(3800.0, 3800.0, None);
    target["disk"]["blocks"] = serde_json::json!([]);
    target["disk"]["latency_4k"] = serde_json::json!([]);
    target["disk"]["skipped_reason"] = "skipped by --skip-disk".into();
    target["stability"]["freq_drop_pct"] =
        serde_json::json!({"state":"unavailable","value":"unsupported_platform"});
    let pair = Pair::new(&base, &target);
    let output = pair.run("88", &["--json"]);
    assert!(output.status.success());
    let diff = json(&output);
    for key in ["disk.4k_read_iops", "stability.freq_drop"] {
        let metric = row(&diff, key);
        assert!(metric["target"].is_null(), "{metric}");
        assert!(metric["delta_pct"].is_null(), "{metric}");
        assert_eq!(metric["status"], "unavailable");
    }
    for args in [
        &["--json", "--markdown"][..],
        &["--fail-on-regression", "NaN"][..],
        &["--fail-on-regression", "-1"][..],
    ] {
        assert_eq!(pair.run("88", args).status.code(), Some(1));
    }
    fs::write(pair.0.join("target.json"), "{").unwrap();
    assert_eq!(pair.run("88", &["--json"]).status.code(), Some(1));
    fs::remove_file(pair.0.join("target.json")).unwrap();
    assert_eq!(pair.run("88", &[]).status.code(), Some(1));
}

#[test]
fn matching_suite_displays_cross_arch_with_a_warning() {
    let (base, mut target) = cpu_pair(3800.0, 3200.0, Some(0.5));
    target["system"]["arch"] = "x86_64".into();
    let result = Pair::new(&base, &target).run("88", &["--json"]);
    let diff = json(&result);
    assert!(diff["envelope_checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|check| { check["field"] == "arch" && check["severity"] == "WARN" }));
    assert!(row(&diff, "cpu.single_core")["delta_pct"].is_number());
}

#[test]
fn snapshots() {
    let (base, mut target) = cpu_pair(3800.0, 3200.0, Some(0.5));
    target["system"]["cpu"]["model_name"] = "Other processor | sample".into();
    target["disk"]["engine"] = "different disk engine".into();
    target["verdict"]["final_title"] = "[WATCH] Recheck storage | sample".into();
    let pair = Pair::new(&base, &target);
    for (name, width, args) in [
        ("diff-88.txt", "88", &[][..]),
        ("diff-50-ascii.txt", "50", &["--ascii"][..]),
        ("diff.md", "88", &["--markdown"][..]),
        ("diff.json", "88", &["--json"][..]),
    ] {
        let output = pair.run(width, args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let actual = String::from_utf8(output.stdout).unwrap();
        if name == "diff-50-ascii.txt" {
            assert!(actual.is_ascii());
        }
        if name.ends_with(".txt") {
            let limit: usize = width.parse().unwrap();
            assert!(actual.lines().all(|line| line.chars().count() <= limit));
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/snapshots")
            .join(name);
        if std::env::var_os("UPDATE_DIFF_SNAPSHOTS").is_some() {
            fs::write(&path, &actual).unwrap();
        }
        assert_eq!(actual, fs::read_to_string(&path).unwrap(), "{name}");
    }
}

#[test]
fn current_reader_diffs_every_historical_report() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../yabs-core/tests/compat_fixtures");
    let target: Value = serde_json::from_str(include_str!(
        "../../yabs-core/tests/compat_fixtures/v092-alpine-scalar.json"
    )).unwrap();
    let mut reports: Vec<_> = fs::read_dir(fixtures).unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    reports.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schema/fixtures/legacy-v1-1.json"));
    reports.sort();
    for path in reports {
        let historical: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        for (base, next) in [(&historical, &target), (&target, &historical)] {
            let pair = Pair::new(base, next);
            for args in [&[][..], &["--markdown"][..], &["--json"][..]] {
                let output = pair.run("88", args);
                assert!(output.status.success(), "{}: {}", path.display(), String::from_utf8_lossy(&output.stderr));
                if args == ["--json"] {
                    assert!(json(&output)["metrics"].is_array());
                } else {
                    assert!(String::from_utf8_lossy(&output.stdout).contains("YABS-NG Diff"));
                }
            }
        }
    }
}

#[test]
fn historical_suite_remains_comparable_when_reserialized_by_current_writer() {
    use yabs_core::bench_model::{ReportV1, REPORT_SCHEMA_VERSION};

    for capture in [
        include_str!("../../yabs-core/tests/compat_fixtures/v081-ubuntu.json"),
        include_str!("../../yabs-core/tests/compat_fixtures/v083-ubuntu.json"),
    ] {
        let historical: Value = serde_json::from_str(capture).unwrap();
        let mut current: ReportV1 = serde_json::from_str(capture).unwrap();
        current.tool_version = env!("CARGO_PKG_VERSION").into();
        current.envelope.tool_version = current.tool_version.clone();
        current.schema_version = REPORT_SCHEMA_VERSION.into();
        current.cpu.single_core_score *= 1.0001;
        let current = serde_json::to_value(current).unwrap();
        assert_ne!(historical["tool_version"], current["tool_version"]);
        for (base, target) in [(&historical, &current), (&current, &historical)] {
            let pair = Pair::new(base, target);
            let output = pair.run("88", &["--json", "--fail-on-drift", "--fail-on-regression", "1"]);
            assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
            let diff = json(&output);
            let score = row(&diff, "cpu.single_core");
            assert_eq!(score["status"], "noise");
            assert!(score["noise_band_pct"].as_f64().unwrap() > 0.0);
            assert_eq!(row(&diff, "network.rtt")["status"], "unavailable");
            for mode in [&[][..], &["--markdown"][..]] {
                let text = String::from_utf8(pair.run("88", mode).stdout).unwrap();
                assert!(text.contains("Omitted (both N/A)") && !text.contains("BREAKING"), "{text}");
            }
        }
    }
}

#[test]
fn network_regression_requires_comparable_targets_and_latency_direction() {
    let (mut base, mut target) = cpu_pair(3800.0, 3800.0, Some(0.5));
    let node = serde_json::json!({
        "region": "Test", "provider": "example", "host": "first.example", "port": 443,
        "reachable": true, "rtt_ms": 20.0, "send_mbps": null, "recv_mbps": 150.0,
        "retransmits": null, "failover_used": false, "status": "ok", "engine": "https"
    });
    base["network"]["offline_skipped"] = false.into();
    target["network"]["offline_skipped"] = false.into();
    base["network"]["nodes"] = serde_json::json!([node.clone()]);
    let mut slower = node;
    slower["rtt_ms"] = 40.0.into();
    slower["host"] = "other.example".into();
    target["network"]["nodes"] = serde_json::json!([slower]);
    for (mode, state) in [("compare", "observed"), ("regression", "unavailable")] {
        let pair = Pair::new(&base, &target);
        let result = pair.run(
            "88",
            &["--mode", mode, "--json", "--fail-on-regression", "10"],
        );
        assert_eq!(result.status.code(), Some(0));
        assert_eq!(row(&json(&result), "network.rtt")["status"], state);
    }
    target["network"]["nodes"][0]["host"] = "first.example".into();
    let result = Pair::new(&base, &target).run(
        "88",
        &[
            "--mode",
            "regression",
            "--json",
            "--fail-on-regression",
            "10",
        ],
    );
    assert_eq!(result.status.code(), Some(2));
    let diff = json(&result);
    assert_eq!(row(&diff, "network.rtt")["delta_pct"], 100.0);
    assert_eq!(row(&diff, "network.rtt")["status"], "regression");
}

#[test]
fn native_cpu_scores_are_comparable_across_the_audited_suite_revisions() {
    for (base_revision, target_revision) in [(7, 9), (8, 9), (9, 8)] {
        let (mut base, mut target) = cpu_pair(3800.0, 3200.0, Some(0.5));
        base["suite_revision"] = base_revision.into();
        target["suite_revision"] = target_revision.into();
        let output = Pair::new(&base, &target).run("88", &["--json", "--fail-on-drift"]);
        assert_eq!(output.status.code(), Some(0));
        let diff = json(&output);
        assert!(row(&diff, "cpu.single_core")["delta_pct"].is_number());
        assert!(diff["envelope_checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| { c["field"] == "suite_revision" && c["severity"] == "WARN" }));
    }
}

#[test]
fn diff_folds_only_metrics_that_are_unavailable_on_both_sides_in_human_views() {
    let mut report: Value =
        serde_json::from_str(include_str!("../../../schema/fixtures/macos-arm64.json")).unwrap();
    report["memory"] = Value::Null;
    report["stability"]["sustained_p95_floor_drop_pct"] =
        serde_json::json!({"state": "measured", "value": 0.0});
    let pair = Pair::new(&report, &report);
    let diff = json(&pair.run("88", &["--json"]));
    let rows = diff["metrics"].as_array().unwrap();
    assert_eq!(rows.len(), 19);
    assert_eq!(row(&diff, "memory.read")["status"], "unavailable");
    assert_eq!(row(&diff, "stability.sustained_floor_drop")["base"], 0.0);

    for (width, args) in [
        ("88", &[][..]),
        ("50", &["--ascii"][..]),
        ("88", &["--markdown"][..]),
    ] {
        let output = pair.run(width, args);
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.contains("Omitted (both N/A): 16 metrics"), "{text}");
        assert!(text.contains("Sustained P95 Drop") && text.contains("0.00"));
        for absent in ["Mem Read", "Disk 4K Read", "Net Median RTT", "CPU PSI"] {
            assert!(!text.contains(absent), "{text}");
        }
    }

    let measured: Value = serde_json::from_str(REPORT).unwrap();
    let mut target = report.clone();
    target["memory"] = measured["memory"].clone();
    let pair = Pair::new(&report, &target);
    for args in [&[][..], &["--markdown"][..]] {
        let text = String::from_utf8(pair.run("88", args).stdout).unwrap();
        assert!(text.contains("Mem Read") && text.contains("42.50"));
    }
}

#[test]
fn diff_compares_displayed_verdict_and_measurement_quality() {
    let (mut base, mut target) = cpu_pair(4698.0, 4504.0, Some(8.4));
    for report in [&mut base, &mut target] {
        report["cpu"]["confidence"] = "Noisy".into();
        report["verdict"]["scorecard"]["cpu"]["health"] = "Watch".into();
    }
    base["verdict"]["scorecard"]["cpu"]["detail"] = "SC 4698".into();
    target["verdict"]["scorecard"]["cpu"]["detail"] = "SC 4504".into();
    base["verdict"]["final_title"] = "Flagship · [WATCH] Usable with Caveats".into();
    target["verdict"]["final_title"] = " Flagship ·\t[WATCH] Usable with  Caveats ".into();
    let pair = Pair::new(&base, &target);
    let diff = json(&pair.run("88", &["--json"]));
    assert_eq!(diff["verdict"]["changed"], false);
    assert_ne!(
        diff["verdict"]["base"]["scorecard"],
        diff["verdict"]["target"]["scorecard"]
    );
    assert!(!diff["envelope_checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["field"] == "measurement_quality"));
    for args in [&[][..], &["--markdown"][..]] {
        let text = String::from_utf8(pair.run("88", args).stdout).unwrap();
        assert!(text.contains("Verdict · unchanged"), "{text}");
    }

    target["verdict"]["scorecard"]["cpu"]["health"] = "Warn".into();
    let output = Pair::new(&base, &target).run("88", &["--json"]);
    let diff = json(&output);
    assert_eq!(diff["verdict"]["changed"], true);
    let quality = diff["envelope_checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["field"] == "measurement_quality")
        .unwrap();
    assert_ne!(quality["base"], quality["target"]);
}

#[test]
fn historical_bare_metal_and_unobserved_hypervisors_keep_performance_deltas() {
    let (mut base, mut target) = cpu_pair(3800.0, 4200.0, Some(0.5));
    let virt = &mut base["system"]["virt"];
    virt["hypervisor"] = "Bare-Metal".into();
    virt["is_container"] = false.into();
    virt.as_object_mut().unwrap().remove("layers");

    let virt = &mut target["system"]["virt"];
    virt["hypervisor"] = "No hypervisor detected".into();
    virt["is_container"] = false.into();
    virt["layers"]["hypervisor"] = serde_json::json!({"state": "measured", "value": "none_detected"});
    virt["layers"]["containers"] = serde_json::json!({"state": "measured", "value": []});
    virt["layers"]["cloud"] = Value::Null;
    virt["layers"].as_object_mut().unwrap().remove("additional_cloud");
    target["disk"]["blocks"][0]["read_iops"] = 9000.0.into();

    for legacy_label in ["Bare-Metal", "Unknown", "KVM"] {
        base["system"]["virt"]["hypervisor"] = legacy_label.into();
        if legacy_label == "KVM" {
            target["system"]["virt"]["hypervisor"] = "Hyper-V".into();
            target["system"]["virt"]["layers"]["hypervisor"]["value"] = "hyper_v".into();
        }
        let diff = json(&Pair::new(&base, &target).run("88", &["--json"]));
        for metric in ["cpu.single_core", "disk.4k_read_iops"] {
            let row = row(&diff, metric);
            if legacy_label == "KVM" {
                assert_eq!(row["status"], "incomparable");
                assert!(row["delta_pct"].is_null());
            } else {
                assert!(row["delta_pct"].is_number(), "{legacy_label}: {row}");
            }
        }
        if legacy_label == "Bare-Metal" {
            assert!(!diff["envelope_checks"].as_array().unwrap().iter()
                .any(|check| check["field"] == "virt_stack"));
        }
    }
}

#[test]
fn method_drift_is_visible_and_cannot_trigger_a_fake_regression() {
    use serde_json::json;

    let (normal, _) = cpu_pair(3800.0, 3800.0, Some(0.5));
    let cases = [
        ("/suite_revision", json!(123), "suite_revision", "BREAKING", "cpu.single_core"),
        ("/cpu/score_scale", json!("geekbench_6"), "score_scale", "BREAKING", "cpu.single_core"),
        ("/cpu/method/native_kernel", json!("scalar"), "cpu_native_kernel", "WARN", "cpu.single_core"),
        ("/preflight/cpu_engine", json!("native_full"), "cpu_workload_profile", "WARN", "cpu.single_core"),
        ("/cpu/threads_used", json!(1), "cpu_threads", "WARN", "cpu.multi_core"),
        ("/system/cpu/logical_cores", json!(12), "cpu_cores", "WARN", "cpu.multi_core"),
        ("/system/virt/layers/hypervisor/value", json!("hyper_v"), "virt_stack", "WARN", "cpu.single_core"),
        ("/disk/blocks/0/engine_tier", json!("NativeMt"), "disk_engine_tier", "WARN", "disk.4k_read_iops"),
    ];
    for (pointer, value, field, severity, metric) in cases {
        let mut target = normal.clone();
        if field == "disk_engine_tier" {
            target["disk"]["blocks"][0]["engine_tier"] = value;
            target["disk"]["blocks"][0]["read_iops"] = 1.0.into();
        } else {
            if field == "score_scale" {
                target["cpu"]["score_scale"] = Value::Null;
            }
            *target.pointer_mut(pointer).unwrap_or_else(|| panic!("{pointer}")) = value;
            let score = if metric == "cpu.multi_core" { "multi_core_score" } else { "single_core_score" };
            target["cpu"][score] = 1.0.into();
        }
        let pair = Pair::new(&normal, &target);
        let output = pair.run("88", &["--mode", "regression", "--json", "--fail-on-regression", "1"]);
        assert!(output.status.success(), "{field}: {}", String::from_utf8_lossy(&output.stderr));
        let data = self::json(&output);
        assert!(data["envelope_checks"].as_array().unwrap().iter()
            .any(|entry| entry["field"] == field && entry["severity"] == severity), "{field}: {data}");
        let row = row(&data, metric);
        assert_eq!(row["status"], "incomparable", "{field}: {row}");
        assert!(row["delta_pct"].is_null());
        assert!(row["base"].is_number() && row["target"].is_number());
        let text = pair.run("50", &["--ascii"]);
        assert!(String::from_utf8_lossy(&text.stdout).contains(&format!("[{severity}] {field}")));
        let drift = pair.run("88", &["--json", "--fail-on-drift"]);
        assert_eq!(drift.status.code(), Some(i32::from(severity == "BREAKING")));
    }
}

#[test]
fn tmpfs_warns_on_either_side_and_is_not_a_disk_baseline() {
    let (direct, mut buffered) = cpu_pair(3800.0, 3800.0, None);
    buffered["disk"]["direct_io_effective"] = false.into();
    buffered["preflight"]["notes"] = serde_json::json!([
        "Explicit tmpfs disk benchmark uses buffered I/O and is ungraded"
    ]);
    for (base, target) in [(&direct, &buffered), (&buffered, &direct), (&buffered, &buffered)] {
        let pair = Pair::new(base, target);
        let result = pair.run("88", &["--json", "--fail-on-regression", "1", "--fail-on-drift"]);
        assert!(result.status.success());
        let data = json(&result);
        assert!(data["envelope_checks"].as_array().unwrap().iter().any(|check| {
            check["field"] == "disk_io_mode" && check["severity"] == "WARN"
            && (check["base"] == "tmpfs (buffered)" || check["target"] == "tmpfs (buffered)")
        }));
        assert_eq!(row(&data, "disk.4k_read_iops")["status"], "incomparable");
        assert!(row(&data, "disk.4k_read_iops")["delta_pct"].is_null());
    }
}

#[test]
fn native_v2_and_v3_never_compare_scores_across_suite_boundaries() {
    let mut base: Value = serde_json::from_str(include_str!("../../yabs-core/tests/compat_fixtures/v081-ubuntu.json")).unwrap();
    for (old, new) in [(9, 10), (9, 11), (10, 11)] {
        base["suite_revision"] = old.into();
        let mut target = base.clone();
        target["suite_revision"] = new.into();
        target["cpu"]["single_core_score"] = 2500.into();
        let output = Pair::new(&base, &target).run("88", &["--json"]);
        let data = json(&output);
        for id in ["cpu.single_core", "cpu.multi_core"] {
            let metric = row(&data, id);
            assert_eq!(metric["status"], "incomparable");
            assert!(!metric["delta_pct"].is_number());
        }
        assert!(String::from_utf8_lossy(&output.stdout).contains("CPU benchmark suite changed"));
    }
}

#[test]
fn native_v3_score_deltas_require_the_same_calibration() {
    let (mut base, mut target) = cpu_pair(2200.0, 2500.0, None);
    for report in [&mut base, &mut target] {
        report["suite_revision"] = 11.into();
        report["cpu"]["engine"] = "native-v3-separate-task".into();
        report["cpu"]["score_label"] = "Native v3 · 50/30/20 · AVX2+FMA".into();
    }
    let output = Pair::new(&base, &target).run("88", &["--json"]);
    assert!(row(&json(&output), "cpu.single_core")["delta_pct"].is_number());

    base["cpu"]["score_label"] = "Native v3 · 40/25/35 · AVX2+FMA".into();
    let output = Pair::new(&base, &target).run("88", &["--json"]);
    let data = json(&output);
    let metric = row(&data, "cpu.single_core");
    assert_eq!(metric["status"], "incomparable");
    assert!(metric["delta_pct"].is_null());
    assert_eq!(metric["reason"], "different Native v3 CPU calibrations");
}
