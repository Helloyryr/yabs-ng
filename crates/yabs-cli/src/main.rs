use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicU64;
use std::sync::Arc;
use std::time::Duration;
use yabs_core::envelope::{diff_envelopes, IsolationMode, MeasurementEnvelope};
use yabs_core::model::{PreflightPlan, SystemFingerprint};
use yabs_core::rating::{evaluate, ScoreScale, StabilityTelemetry};
use yabs_telemetry::sampler::{start_isolated_sampler, SamplerConfig};

#[derive(Parser)]
#[command(
    name = "yabs-ng",
    version,
    about = "Deterministic Linux Performance Instrument (Offline-First & Privacy-by-Design)"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Inspect hardware ABI, cgroup quotas, isolation plan and preflight guard
    InspectEnv {
        #[arg(long, default_value_t = 0x5941_4253, value_parser = parse_seed)]
        seed: u64,
        /// Optional brief telemetry probe duration in seconds (default 0 = skip)
        #[arg(long, default_value_t = 0)]
        probe_secs: u64,
    },
    /// Diff two JSON provenance reports and detect measurement condition drift
    Diff {
        baseline: PathBuf,
        current: PathBuf,
        /// Exit with code 3 if BREAKING environment drift is detected
        #[arg(long, default_value_t = false)]
        fail_on_drift: bool,
    },
    /// Demo dynamic downgrade verdict engine locally
    DemoVerdict,
}

#[derive(Debug, Serialize, Deserialize)]
struct EnvInspectOutput {
    envelope: MeasurementEnvelope,
    system: SystemFingerprint,
    preflight: PreflightPlan,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Commands::InspectEnv { seed, probe_secs } => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            let fp = yabs_sys::collect_system_fingerprint(&cwd);
            let mut envelope =
                yabs_sys::build_envelope(env!("CARGO_PKG_VERSION"), seed, true, &fp);
            let preflight = yabs_sys::preflight::build_preflight_plan(&fp);

            if probe_secs > 0 {
                let harness_cpu = match &envelope.isolation_mode {
                    IsolationMode::StrictPinned { harness_cpu, .. } => Some(*harness_cpu),
                    IsolationMode::LogicalSeparated { harness_cpu } => Some(*harness_cpu),
                    IsolationMode::SharedCoreBestEffort { .. } => None,
                };
                let handle = start_isolated_sampler(
                    SamplerConfig {
                        harness_cpu,
                        cgroup_v2_dir: fp.cgroup_v2_path.as_ref().map(PathBuf::from),
                        monitor_cpus: fp.cpu.available_cpus.clone(),
                        expected_secs: probe_secs as usize,
                        balloon_or_ksm_detected: !fp.virt.oversell_signals.is_empty(),
                    },
                    Arc::new(AtomicU64::new(0)),
                );
                std::thread::sleep(Duration::from_secs(probe_secs));
                let report = handle.stop_and_collect();
                envelope.observer_cpu_overhead_pct =
                    (report.observer_cpu_overhead_pct * 10_000.0).round() / 10_000.0;
            }

            let out = EnvInspectOutput {
                envelope,
                system: fp,
                preflight,
            };
            println!("{}", serde_json::to_string_pretty(&out).unwrap());
            ExitCode::SUCCESS
        }
        Commands::Diff {
            baseline,
            current,
            fail_on_drift,
        } => {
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
            let base: EnvInspectOutput = match serde_json::from_str(&base_raw) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("invalid baseline JSON: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let curr: EnvInspectOutput = match serde_json::from_str(&curr_raw) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("invalid current JSON: {e}");
                    return ExitCode::FAILURE;
                }
            };

            let drifts = diff_envelopes(&base.envelope, &curr.envelope);
            if drifts.is_empty() {
                println!("✅ MeasurementEnvelope identical: conditions are strictly comparable.");
                return ExitCode::SUCCESS;
            }

            println!("{}", serde_json::to_string_pretty(&drifts).unwrap());
            let has_breaking = drifts.iter().any(|d| d.severity == "BREAKING");
            if fail_on_drift && has_breaking {
                return ExitCode::from(3);
            }
            ExitCode::SUCCESS
        }
        Commands::DemoVerdict => {
            let sample = StabilityTelemetry {
                avg_steal_pct: 9.4,
                p95_steal_pct: 19.2,
                steal_over_5_time_pct: 26.7,
                cgroup_throttled_pct: 6.2,
                ..Default::default()
            };
            let verdict = evaluate(ScoreScale::Geekbench6Eq, 1920.0, &sample);
            println!("{}", serde_json::to_string_pretty(&verdict).unwrap());
            ExitCode::SUCCESS
        }
    }
}

fn parse_seed(raw: &str) -> Result<u64, String> {
    let s = raw.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).map_err(|e| format!("invalid hex seed '{raw}': {e}"))
    } else {
        s.parse::<u64>()
            .map_err(|e| format!("invalid decimal seed '{raw}': {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_decimal_and_hex_seeds() {
        assert_eq!(parse_seed("0x59414253").unwrap(), 0x5941_4253);
        assert_eq!(parse_seed("0X12345678").unwrap(), 0x1234_5678);
        assert_eq!(parse_seed("42").unwrap(), 42);
        assert!(parse_seed("0xZZZ").is_err());
    }
}
