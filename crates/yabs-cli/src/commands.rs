use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;
use yabs_core::envelope::{IsolationMode, MeasurementEnvelope};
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
    let mut preflight = yabs_pal::preflight::build_preflight_plan(&fp);
    let requested = preflight.disk_test_size_mb;
    let disk_space = yabs_pal::storage::DiskSpace::at(&cwd).unwrap_or_default();
    yabs_pal::preflight::apply_disk_space(&mut preflight, requested, disk_space, yabs_pal::storage::is_tmpfs(&cwd));

    if probe_secs > 0 {
        let harness_cpu = envelope.isolation_mode.harness_cpu();
        let handle = start_isolated_sampler(
            SamplerConfig {
                harness_cpu,
                cgroup_v2_dir: fp.cgroup_v2_path.as_ref().map(PathBuf::from),
                cpu_quota_unlimited: fp.virt.cpu_quota_unlimited(),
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

pub fn run_net_catalog() -> ExitCode {
    let manifest = yabs_bench::net::builtin_net_manifest();
    println!("{}", serde_json::to_string_pretty(&manifest).unwrap());
    ExitCode::SUCCESS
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
        native_v2: false,
        single_score: 1920.0,
        cpu_max_cv_pct: None,
        cpu_confidence: None,
        cpu_observation_window: None,
        unoptimized_cpu: false,
        multi_core_capped: false,
        telemetry: &sample,
        has_avx2: true,
        is_shared_low_core: false,
        cpu_cores: 4,
        load_per_core: None,
        mem_avail_gib: 8.0,
        mem_threads: 4,
        mem_copy_gbps: Some(85.0),
        mem_dram_lat_ns: Some(68.0),
        mem_ungraded: None,
        total_disk_gib: 80.0,
        disk_4k_iops: Some(25_000.0),
        disk_4k_p99_ms: None,
        disk_qd1_p99_ms: None,
        disk_low_queue_p99_ms: Some(1.2),
        disk_large_block_tail: None,
        reduced_disk: None,
        disk_1m_bw_mbps: Some(900.0),
        disk_effective_iodepth: 64,
        disk_direct_io_effective: true,
        disk_psi_io_pct: Some(0.4),
        disk_skipped: false,
        disk_throughput_capped: false,
        net_offline: true,
        net_unverified: false,
        net_handshake_observed: true,
        net_throughput_used: false,
        net_has_bidirectional_50m: false,
        net_best_path_mbps: None,
        net_http_only: None,
        net_dual_stack_regional_coverage: None,
        net_median_rtt_ms: None,
        net_max_retransmits: None,
        net_retransmission: None,
        net_failed_nodes: 0,
        net_failed_regions: 0,
        net_slow_regions: 0,
        net_busy_pools: 0,
        net_unavailable_public_pools: 0,
        net_endpoint_failures: 0,
        net_partial_nodes: 0,
        net_partial_http_nodes: 0,
        net_partial_iperf3_nodes: 0,
        net_total_nodes: 0,
    });
    println!("{}", serde_json::to_string_pretty(&verdict).unwrap());
    ExitCode::SUCCESS
}
