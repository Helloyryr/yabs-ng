use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;
use yabs_core::bench_model::ReportV1;
use yabs_core::envelope::{diff_envelopes, IsolationMode, MeasurementEnvelope};
use yabs_core::metric::Metric;
use yabs_core::model::{PreflightPlan, SystemFingerprint};
use yabs_core::rating::{ScoreScale, StabilityTelemetry};
use yabs_pal::{NativePlatform, Platform};
use yabs_privacy::redact::redact_system_fingerprint;
use yabs_scoring::{evaluate_context, RatingContext};
use yabs_supplychain::manifest::ComponentManifest;
use yabs_supplychain::verify::{verify_and_parse_manifest, verify_file_sha256_or_purge};
use yabs_telemetry::sampler::{start_isolated_sampler, SamplerConfig};

#[derive(Debug, Serialize, Deserialize)]
struct EnvInspectOutput {
    envelope: MeasurementEnvelope,
    system: SystemFingerprint,
    preflight: PreflightPlan,
}

#[derive(Debug, Deserialize)]
struct EnvelopeContainer {
    envelope: MeasurementEnvelope,
}

#[derive(Debug, Serialize)]
struct PerfDelta {
    single_core_delta_pct: f64,
    multi_core_delta_pct: f64,
    baseline_verdict: String,
    current_verdict: String,
    regression_detected: bool,
}

pub fn load_verified_manifest(
    manifest_path: &Option<PathBuf>,
    sig_hex: &Option<String>,
    pubkey_hex: &Option<String>,
) -> Result<Option<ComponentManifest>, String> {
    let Some(path) = manifest_path else {
        return Ok(None);
    };
    let sig = sig_hex
        .as_deref()
        .ok_or_else(|| "--manifest requires --manifest-sig <hex>".to_string())?;
    let pk = pubkey_hex
        .as_deref()
        .ok_or_else(|| "--manifest requires --pubkey <hex>".to_string())?;
    let raw = fs::read(path).map_err(|e| format!("failed to read manifest {:?}: {e}", path))?;
    let parsed = verify_and_parse_manifest(pk, &raw, sig).map_err(|e| e.to_string())?;
    Ok(Some(parsed))
}

pub fn run_inspect_env(seed: u64, probe_secs: u64, no_redact: bool) -> ExitCode {
    let redact_enabled = !no_redact;
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut fp = NativePlatform.fingerprint(&cwd);
    let mut envelope =
        yabs_pal::build_envelope(env!("CARGO_PKG_VERSION"), seed, redact_enabled, &fp);
    let preflight = yabs_pal::preflight::build_preflight_plan(&fp);

    if probe_secs > 0 {
        let harness_cpu = envelope.isolation_mode.harness_cpu();
        let handle = start_isolated_sampler(
            SamplerConfig {
                harness_cpu,
                cgroup_v2_dir: fp.cgroup_v2_path.as_ref().map(PathBuf::from),
                monitor_cpus: fp.cpu.available_cpus.clone(),
                expected_secs: probe_secs as usize,
                balloon_or_ksm_detected: !fp.virt.oversell_signals.is_empty(),
            },
            None,
        );
        std::thread::sleep(Duration::from_secs(probe_secs));
        let report = handle.stop_and_collect();
        if harness_cpu.is_some() && !report.affinity_applied {
            envelope.isolation_mode = IsolationMode::SharedLightweight {
                reason: "Sampler CPU affinity could not be applied".into(),
            };
        }
        envelope.observer_cpu_overhead_pct = report
            .observer_cpu_overhead_pct
            .map(|v| (v * 10_000.0).round() / 10_000.0);
    }

    if redact_enabled {
        redact_system_fingerprint(&mut fp);
    }

    let out = EnvInspectOutput {
        envelope,
        system: fp,
        preflight,
    };
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
    ExitCode::SUCCESS
}

pub fn run_diff(
    baseline: PathBuf,
    current: PathBuf,
    fail_on_drift: bool,
    fail_on_regression: bool,
    regression_threshold_pct: f64,
) -> ExitCode {
    let base_raw = match fs::read_to_string(&baseline) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("failed to read baseline {:?}: {e}", baseline);
            return ExitCode::FAILURE;
        }
    };
    let curr_raw = match fs::read_to_string(&current) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("failed to read current {:?}: {e}", current);
            return ExitCode::FAILURE;
        }
    };
    let base: EnvelopeContainer = match serde_json::from_str(&base_raw) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("invalid baseline JSON: {e}");
            return ExitCode::FAILURE;
        }
    };
    let curr: EnvelopeContainer = match serde_json::from_str(&curr_raw) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("invalid current JSON: {e}");
            return ExitCode::FAILURE;
        }
    };

    let drifts = diff_envelopes(&base.envelope, &curr.envelope);
    let has_breaking_drift = drifts.iter().any(|d| d.severity == "BREAKING");

    let performance = compare_performance(&base_raw, &curr_raw, regression_threshold_pct);
    let summary = serde_json::json!({
        "envelope_drifts": drifts,
        "performance_delta": performance.as_ref().ok(),
        "performance_unavailable_reason": performance.as_ref().err(),
    });
    println!("{}", serde_json::to_string_pretty(&summary).unwrap());

    if fail_on_drift && has_breaking_drift {
        return ExitCode::from(3);
    }
    if fail_on_regression {
        match performance {
            Ok(delta) if delta.regression_detected => return ExitCode::from(5),
            Err(err) => {
                eprintln!("Performance regression cannot be evaluated: {err}");
                return ExitCode::FAILURE;
            }
            _ => {}
        }
    }
    ExitCode::SUCCESS
}

fn compare_performance(
    baseline: &str,
    current: &str,
    threshold_pct: f64,
) -> Result<PerfDelta, String> {
    if !threshold_pct.is_finite() || threshold_pct <= 0.0 {
        return Err("regression threshold must be finite and positive".into());
    }
    let b: ReportV1 = serde_json::from_str(baseline)
        .map_err(|err| format!("baseline is not a complete run report ({err})"))?;
    let c: ReportV1 = serde_json::from_str(current)
        .map_err(|err| format!("current input is not a complete run report ({err})"))?;
    for (name, report) in [("baseline", &b), ("current", &c)] {
        if !ReportV1::supports_schema_version(&report.schema_version) {
            return Err(format!(
                "unsupported {name} report schema version {:?}",
                report.schema_version
            ));
        }
    }
    let different_os = b
        .system
        .os
        .as_ref()
        .zip(c.system.os.as_ref())
        .is_some_and(|(a, b)| a != b);
    if b.system.arch != c.system.arch || different_os {
        return Err(
            "operating system and architecture must match for performance regression".into(),
        );
    }
    if b.cpu.optimization_level() != c.cpu.optimization_level()
        || b.cpu.unoptimized_native_workload()
        || c.cpu.unoptimized_native_workload()
    {
        return Err("CPU performance comparisons require matching optimized builds".into());
    }
    if b.suite_revision != c.suite_revision
        || b.cpu.score_label != c.cpu.score_label
        || b.cpu.threads_used != c.cpu.threads_used
        || (!b.cpu.score_label.starts_with("Geekbench")
            && b.cpu.duration_secs != c.cpu.duration_secs)
    {
        return Err(
            "suite revision, CPU score label, thread count and measurement window must match"
                .into(),
        );
    }
    let scores = [
        b.cpu.single_core_score,
        b.cpu.multi_core_score,
        c.cpu.single_core_score,
        c.cpu.multi_core_score,
    ];
    if scores
        .iter()
        .any(|score| !score.is_finite() || *score <= 0.0)
    {
        return Err("both reports must have finite positive CPU scores".into());
    }
    let sc_pct = pct_change(b.cpu.single_core_score, c.cpu.single_core_score);
    let mc_pct = pct_change(b.cpu.multi_core_score, c.cpu.multi_core_score);
    if !sc_pct.is_finite() || !mc_pct.is_finite() {
        return Err("performance delta exceeds the representable range".into());
    }
    Ok(PerfDelta {
        single_core_delta_pct: (sc_pct * 10.0).round() / 10.0,
        multi_core_delta_pct: (mc_pct * 10.0).round() / 10.0,
        baseline_verdict: b.verdict.final_title,
        current_verdict: c.verdict.final_title,
        regression_detected: sc_pct <= -threshold_pct
            || mc_pct <= -threshold_pct
            || (!b.verdict.downgraded && c.verdict.downgraded),
    })
}

pub fn run_verify(
    file: Option<PathBuf>,
    sha256: Option<String>,
    manifest: Option<PathBuf>,
    sig: Option<String>,
    pubkey: Option<String>,
) -> ExitCode {
    if let Some(m_path) = manifest {
        match load_verified_manifest(&Some(m_path), &sig, &pubkey) {
            Ok(Some(m)) => {
                println!(
                    "✅ Verified Ed25519 manifest ({} components, published {})",
                    m.components.len(),
                    m.published_utc
                );
                return ExitCode::SUCCESS;
            }
            Ok(None) => unreachable!(),
            Err(e) => {
                eprintln!("❌ Manifest verification failed: {e}");
                return ExitCode::from(4);
            }
        }
    }
    match (file, sha256) {
        (Some(f), Some(h)) => match verify_file_sha256_or_purge(&f, &h) {
            Ok(actual) => {
                println!("✅ Verified SHA256: {actual}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("❌ Supply-chain verification failed: {e}");
                ExitCode::from(4)
            }
        },
        _ => {
            eprintln!("Usage: yabs-ng verify --file <path> --sha256 <hex>  OR  --manifest <path> --sig <hex> --pubkey <hex>");
            ExitCode::FAILURE
        }
    }
}

pub fn run_demo_verdict() -> ExitCode {
    let sample = StabilityTelemetry {
        avg_steal_pct: Metric::Measured(9.4),
        p95_steal_pct: Metric::Measured(19.2),
        steal_over_5_time_pct: Metric::Measured(26.7),
        cgroup_throttled_pct: Metric::Measured(6.2),
        ..Default::default()
    };
    let verdict = evaluate_context(&RatingContext {
        scale: ScoreScale::Geekbench6,
        single_score: 1920.0,
        cpu_max_cv_pct: None,
        unoptimized_cpu: false,
        telemetry: &sample,
        has_avx2: true,
        is_shared_low_core: false,
        cpu_cores: 4,
        mem_avail_gib: 8.0,
        mem_threads: 4,
        mem_copy_gbps: Some(85.0),
        mem_dram_lat_ns: Some(68.0),
        mem_measurement_incomplete: false,
        total_disk_gib: 80.0,
        disk_4k_iops: Some(25_000.0),
        disk_low_queue_p99_ms: Some(1.2),
        disk_1m_bw_mbps: Some(900.0),
        disk_effective_iodepth: 64,
        disk_direct_io_effective: true,
        disk_psi_io_pct: Some(0.4),
        disk_skipped: false,
        net_offline: true,
        net_unverified: false,
        net_throughput_used: false,
        net_peak_mbps: None,
        net_median_mbps: None,
        net_median_rtt_ms: None,
        net_max_retransmits: None,
        net_failed_nodes: 0,
        net_endpoint_failures: 0,
        net_partial_nodes: 0,
        net_total_nodes: 0,
    });
    println!("{}", serde_json::to_string_pretty(&verdict).unwrap());
    ExitCode::SUCCESS
}

fn pct_change(base: f64, curr: f64) -> f64 {
    (curr - base) / base * 100.0
}

#[cfg(test)]
mod tests {
    use super::compare_performance;

    #[test]
    fn rejects_cross_platform_and_unknown_major_performance_comparisons() {
        let baseline = include_str!("../../../schema/fixtures/macos-arm64.json");
        let mut report: serde_json::Value = serde_json::from_str(baseline).unwrap();
        assert!(compare_performance(baseline, baseline, 10.0).is_ok());

        report["system"]["os"] = "linux".into();
        let error = compare_performance(baseline, &report.to_string(), 10.0)
            .err()
            .unwrap();
        assert!(
            error.contains("operating system and architecture"),
            "{error}"
        );

        report["schema_version"] = "2.0.0".into();
        let error = compare_performance(baseline, &report.to_string(), 10.0)
            .err()
            .unwrap();
        assert!(
            error.contains("unsupported current report schema version"),
            "{error}"
        );
    }
}
