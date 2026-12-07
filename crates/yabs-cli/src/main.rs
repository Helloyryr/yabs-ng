use clap::{Parser, Subcommand, ValueEnum};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicU64;
use std::sync::Arc;
use std::time::{Duration, Instant};
use yabs_bench::cpu::{run_cpu_benchmark, run_jitter_probe, CpuBenchConfig, NATIVE_OPS_PER_INDEX_PT};
use yabs_bench::disk::{run_disk_benchmark, DiskBenchConfig};
use yabs_bench::geekbench::{run_geekbench_with_telemetry, GeekbenchConfig};
use yabs_bench::mem::{run_memory_benchmark, MemBenchConfig};
use yabs_bench::net::{run_network_benchmark, IpFamily, NetBenchConfig};
use yabs_bench::tools::{resolve_external_tools, ToolResolveConfig};
use yabs_core::bench_model::{DiskBenchResult, FullRunReport, StageTimings, TelemetryPoint};
use yabs_core::envelope::{diff_envelopes, IsolationMode, MeasurementEnvelope};
use yabs_core::model::{PreflightPlan, SystemFingerprint};
use yabs_core::rating::{ScoreScale, StabilityTelemetry};
use yabs_rating::{evaluate, RatingContext};
use yabs_privacy::redact::{redact_full_report, redact_system_fingerprint};
use yabs_report::html_svg::render_html;
use yabs_report::style::ColorMode;
use yabs_report::terminal::{render_terminal_with_options, RenderOptions};
use yabs_supplychain::manifest::ComponentManifest;
use yabs_supplychain::verify::{verify_and_parse_manifest, verify_file_sha256_or_purge};
use yabs_telemetry::sampler::{start_isolated_sampler, SamplerConfig};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ColorArg {
    Auto,
    Always,
    Never,
}

impl From<ColorArg> for ColorMode {
    fn from(v: ColorArg) -> Self {
        match v {
            ColorArg::Auto => ColorMode::Auto,
            ColorArg::Always => ColorMode::Always,
            ColorArg::Never => ColorMode::Never,
        }
    }
}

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
    /// Run deterministic benchmark suite (default: --quick zero-litter; pass --full for deep audit)
    Run {
        /// Quick profile (default): ~10s CPU, 2s/block disk, 3-region net (when --net), zero file litter
        #[arg(long, default_value_t = false, conflicts_with = "full")]
        quick: bool,
        /// Full audit profile: 30s sustained CPU, 4s/block disk, all-region net, auto HTML + JSON reports
        #[arg(long, default_value_t = false, conflicts_with = "quick")]
        full: bool,
        /// Enable network tests (failover probe + iperf3 throughput if available)
        #[arg(long, default_value_t = false, conflicts_with = "offline")]
        net: bool,
        /// Force strictly offline mode (zero network requests, even with --full)
        #[arg(long, default_value_t = false, conflicts_with = "net")]
        offline: bool,
        /// Reduce network locations to 3 primary regions (EU-West, US-East, AP-East)
        #[arg(short = 'r', long, default_value_t = false, conflicts_with = "all_regions")]
        reduce_net: bool,
        /// Probe all 5 global regions even in --quick --net mode
        #[arg(long, default_value_t = false, conflicts_with = "reduce_net")]
        all_regions: bool,
        /// Only run TCP RTT failover probes (skip iperf3 bandwidth transfers)
        #[arg(long, default_value_t = false)]
        rtt_only: bool,
        /// Force IPv4 only for network probes and iperf3 (default: auto dual-stack)
        #[arg(short = '4', long, default_value_t = false, conflicts_with = "ipv6")]
        ipv4: bool,
        /// Force IPv6 only for network probes and iperf3 (default: auto dual-stack)
        #[arg(short = '6', long, default_value_t = false, conflicts_with = "ipv4")]
        ipv6: bool,
        /// Run official Geekbench 6 or 7 wrapped with 1Hz isolated telemetry
        #[arg(long, value_parser = parse_gb_version)]
        gb: Option<u8>,
        /// Explicitly allow uploading results (required for unlicensed Geekbench Tryout)
        #[arg(long, default_value_t = false)]
        upload: bool,
        /// Path to Geekbench Pro license file ('<email> <key>') for offline --no-upload scoring
        #[arg(long)]
        gb_license: Option<PathBuf>,
        /// Pin expected SHA256 for downloaded Geekbench tarball (zero-trust gate)
        #[arg(long)]
        gb_sha256: Option<String>,
        /// Timeout in seconds for official Geekbench execution (default 1800s / 30m)
        #[arg(long, default_value_t = 1800)]
        gb_timeout: u64,
        /// Fetch ephemeral static fio/iperf3 binaries if not installed locally (wiped on exit)
        #[arg(long, default_value_t = false)]
        fetch_tools: bool,
        /// Path to Ed25519-signed component manifest JSON for zero-trust tool fetching
        #[arg(long)]
        manifest: Option<PathBuf>,
        /// Hex-encoded Ed25519 signature for --manifest
        #[arg(long)]
        manifest_sig: Option<String>,
        /// Hex-encoded Ed25519 public key for --manifest
        #[arg(long)]
        pubkey: Option<String>,
        /// Explicitly allow downloading unpinned upstream tools (SHA256 still recorded in envelope)
        #[arg(long, default_value_t = false)]
        allow_unverified_download: bool,
        /// Disable privacy redaction (redaction is ON by default)
        #[arg(long, default_value_t = false)]
        no_redact: bool,
        /// Deterministic PRNG seed (decimal or 0x hex)
        #[arg(long, default_value_t = 0x5941_4253, value_parser = parse_seed)]
        seed: u64,
        /// Override multi-core sustained native CPU duration in seconds (default: 8s quick / 30s full)
        #[arg(long)]
        cpu_secs: Option<u64>,
        /// Override disk test file size in MiB (default determined by preflight guard)
        #[arg(long)]
        disk_mb: Option<u64>,
        /// Directory for temporary disk benchmark file (auto-avoids tmpfs/NFS by default)
        #[arg(long)]
        disk_dir: Option<PathBuf>,
        /// Force built-in native io_uring / multi-thread O_DIRECT disk engine even if fio is available
        #[arg(long, default_value_t = false)]
        force_native_disk: bool,
        /// Skip memory bandwidth & cache latency benchmark
        #[arg(long, default_value_t = false)]
        skip_mem: bool,
        /// Skip disk benchmark
        #[arg(long, default_value_t = false)]
        skip_disk: bool,
        /// Write JSON provenance report to path (pass "-" for pure JSON stdout)
        #[arg(long)]
        json_out: Option<PathBuf>,
        /// Disable automatic local JSON report generation in --full mode
        #[arg(long, default_value_t = false)]
        no_json: bool,
        /// Generate a self-contained HTML/SVG report in current directory (automatic in --full)
        #[arg(long, default_value_t = false, conflicts_with = "no_html")]
        html: bool,
        /// Write self-contained HTML/SVG audit report to explicit path
        #[arg(long)]
        html_out: Option<PathBuf>,
        /// Disable automatic local HTML/SVG report generation
        #[arg(long, default_value_t = false)]
        no_html: bool,
        /// Terminal ANSI color policy (auto respects TTY and NO_COLOR)
        #[arg(long, value_enum, default_value_t = ColorArg::Auto)]
        color: ColorArg,
        /// Exit with code 2 if dynamic stability downgrade is triggered
        #[arg(long, default_value_t = false)]
        fail_on_downgrade: bool,
    },
    /// Inspect hardware ABI, cgroup quotas, isolation plan and preflight guard
    InspectEnv {
        #[arg(long, default_value_t = 0x5941_4253, value_parser = parse_seed)]
        seed: u64,
        #[arg(long, default_value_t = 0)]
        probe_secs: u64,
        #[arg(long, default_value_t = false)]
        no_redact: bool,
    },
    /// Diff two JSON provenance reports (environment drift + performance regression)
    Diff {
        baseline: PathBuf,
        current: PathBuf,
        /// Exit with code 3 if BREAKING environment drift is detected
        #[arg(long, default_value_t = false)]
        fail_on_drift: bool,
        /// Exit with code 5 if single-core or multi-core score drops beyond threshold
        #[arg(long, default_value_t = false)]
        fail_on_regression: bool,
        /// Regression alert threshold percentage (default 10.0%)
        #[arg(long, default_value_t = 10.0)]
        regression_threshold_pct: f64,
    },
    /// Verify artifact SHA256 or Ed25519-signed component manifest (zero-trust gate)
    Verify {
        #[arg(long)]
        file: Option<PathBuf>,
        #[arg(long)]
        sha256: Option<String>,
        #[arg(long)]
        manifest: Option<PathBuf>,
        #[arg(long)]
        sig: Option<String>,
        #[arg(long)]
        pubkey: Option<String>,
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

fn load_verified_manifest(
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

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Commands::Run {
            quick: _,
            full,
            net,
            offline,
            reduce_net,
            all_regions,
            rtt_only,
            ipv4,
            ipv6,
            gb,
            upload,
            gb_license,
            gb_sha256,
            gb_timeout,
            fetch_tools,
            manifest,
            manifest_sig,
            pubkey,
            allow_unverified_download,
            no_redact,
            seed,
            cpu_secs,
            disk_mb,
            disk_dir,
            force_native_disk,
            skip_mem,
            skip_disk,
            json_out,
            no_json,
            html,
            html_out,
            no_html,
            color,
            fail_on_downgrade,
        } => {
            let profile_name = format_run_profile(full, gb, cpu_secs.is_some() || disk_mb.is_some());
            let effective_net = if offline {
                false
            } else if full {
                true
            } else {
                net
            };
            let offline_net = !effective_net;
            let effective_reduce_net = if all_regions {
                false
            } else if reduce_net {
                true
            } else {
                !full
            };
            let effective_cpu_secs = cpu_secs.unwrap_or(if full { 30 } else { 8 }).max(2);
            let effective_single_secs = if full {
                6
            } else {
                (effective_cpu_secs / 3).clamp(2, 6)
            };
            let effective_disk_secs = if full { 4 } else { 2 };
            let effective_iperf_secs = if full { 5 } else { 3 };

            let redact_enabled = !no_redact;
            let pure_json_stdout = json_out
                .as_ref()
                .map(|p| p.as_os_str() == "-")
                .unwrap_or(false);

            let verified_manifest =
                match load_verified_manifest(&manifest, &manifest_sig, &pubkey) {
                    Ok(m) => m,
                    Err(e) => {
                        eprintln!("❌ Supply-chain manifest error: {e}");
                        return ExitCode::from(4);
                    }
                };

            let show_progress = !pure_json_stdout && io::stderr().is_terminal();
            let progress = |msg: &str| {
                if show_progress {
                    eprint!("\r\x1b[2K[yabs-ng] {msg}");
                    let _ = io::stderr().flush();
                }
            };

            let run_t0 = Instant::now();
            let preflight_t0 = Instant::now();
            progress(&format!(
                "[1/5] [{profile_name}] Probing hardware ABI, cgroup quotas & isolation plan..."
            ));
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            let (disk_workdir, disk_dir_note) = if skip_disk {
                (cwd.clone(), None)
            } else {
                yabs_sys::storage::select_disk_workdir(disk_dir.as_deref(), &cwd)
            };
            let fp = yabs_sys::collect_system_fingerprint(&disk_workdir);
            let mut envelope =
                yabs_sys::build_envelope(env!("CARGO_PKG_VERSION"), seed, redact_enabled, &fp);
            envelope.run_profile = profile_name.clone();
            let mut preflight = yabs_sys::preflight::build_preflight_plan(&fp);
            if let Some(note) = disk_dir_note {
                preflight.notes.push(note);
            }

            let resolved_tools = resolve_external_tools(&ToolResolveConfig {
                fetch_missing: fetch_tools,
                offline: offline_net && !fetch_tools,
                allow_unverified: allow_unverified_download,
                manifest: verified_manifest.as_ref(),
                need_fio: !skip_disk && !preflight.skip_disk && !force_native_disk,
                need_iperf3: effective_net && !rtt_only,
            });
            envelope.external_tools.extend(resolved_tools.provenance.clone());
            preflight.notes.extend(resolved_tools.notes.clone());
            let preflight_ms = preflight_t0.elapsed().as_millis() as u64;

            // Phase 2: CPU Benchmark
            let cpu_t0 = Instant::now();
            let (cpu_res, mut tel_report, score_scale) = if let Some(gb_ver) = gb {
                progress(&format!(
                    "[2/5] Running official Geekbench {gb_ver} with 1Hz isolated telemetry..."
                ));
                match run_geekbench_with_telemetry(
                    &GeekbenchConfig {
                        major_version: gb_ver,
                        allow_upload: upload,
                        license_file: gb_license,
                        expected_sha256: gb_sha256,
                        allow_unverified: allow_unverified_download,
                        timeout_secs: gb_timeout,
                        show_progress,
                        manifest: verified_manifest.as_ref(),
                    },
                    &fp,
                    &envelope.isolation_mode,
                ) {
                    Ok((mut res, mut tel, prov)) => {
                        envelope.external_tools.push(prov);
                        progress(
                            "[2/5] Running 10s native multi-core jitter probe (micro-stability check)...",
                        );
                        let jitter = run_jitter_probe(
                            seed,
                            10,
                            &fp,
                            &preflight,
                            &envelope.isolation_mode,
                        );
                        res.burst_score = jitter.burst_score;
                        res.sustained_p50_score = jitter.sustained_p50_score;
                        res.sustained_p95_floor_score = jitter.sustained_p95_floor_score;
                        res.burst_to_sustained_decay_pct = jitter.burst_to_sustained_decay_pct;

                        let js = &jitter.telemetry.summary;
                        tel.summary.p95_steal_pct = tel.summary.p95_steal_pct.max(js.p95_steal_pct);
                        tel.summary.max_steal_pct = tel.summary.max_steal_pct.max(js.max_steal_pct);
                        tel.summary.steal_over_5_secs =
                            tel.summary.steal_over_5_secs.saturating_add(js.steal_over_5_secs);
                        tel.summary.cgroup_throttled_pct =
                            tel.summary.cgroup_throttled_pct.max(js.cgroup_throttled_pct);
                        tel.summary.psi_cpu_some_pct =
                            opt_max_f64(tel.summary.psi_cpu_some_pct, js.psi_cpu_some_pct);
                        tel.summary.psi_mem_some_pct =
                            opt_max_f64(tel.summary.psi_mem_some_pct, js.psi_mem_some_pct);
                        tel.summary.freq_drop_pct = tel.summary.freq_drop_pct.max(js.freq_drop_pct);
                        tel.summary.burst_to_sustained_decay_pct = js.burst_to_sustained_decay_pct;
                        tel.summary.sustained_p95_floor_drop_pct = js.sustained_p95_floor_drop_pct;
                        tel.summary.sustained_jitter_bad_samples = js.sustained_jitter_bad_samples;

                        let scale = if gb_ver == 7 {
                            ScoreScale::Geekbench7
                        } else {
                            ScoreScale::Geekbench6
                        };
                        (res, tel, scale)
                    }
                    Err(e) => {
                        if show_progress {
                            eprint!("\r\x1b[2K");
                        }
                        eprintln!("❌ Geekbench {gb_ver} aborted: {e}");
                        return ExitCode::from(4);
                    }
                }
            } else {
                let total_cpu_s = effective_single_secs + effective_cpu_secs;
                progress(&format!(
                    "[2/5] [{profile_name}] Running deterministic CPU benchmark & 1Hz telemetry (~{total_cpu_s}s)..."
                ));
                let (res, tel) = run_cpu_benchmark(
                    &CpuBenchConfig {
                        seed,
                        single_core_secs: effective_single_secs,
                        multi_core_secs: effective_cpu_secs,
                    },
                    &fp,
                    &preflight,
                    &envelope.isolation_mode,
                );
                (res, tel, ScoreScale::NativeIndex)
            };
            let cpu_ms = cpu_t0.elapsed().as_millis() as u64;

            envelope.observer_cpu_overhead_pct =
                (tel_report.observer_cpu_overhead_pct * 10_000.0).round() / 10_000.0;

            let telemetry_series: Vec<TelemetryPoint> = tel_report
                .samples
                .iter()
                .map(|s| TelemetryPoint {
                    elapsed_ms: s.elapsed_ms,
                    steal_pct: (s.steal_pct * 10.0).round() / 10.0,
                    ops_score: ((s.ops_delta as f64 / NATIVE_OPS_PER_INDEX_PT) * 10.0).round()
                        / 10.0,
                    avg_freq_mhz: s.avg_freq_mhz,
                    cgroup_throttled_ms: (s.cgroup_throttled_us as f64 / 1000.0 * 100.0).round()
                        / 100.0,
                })
                .collect();

            // Phase 3: Memory Bandwidth & Cache Latency
            let mem_t0 = Instant::now();
            let mem_res = if skip_mem {
                None
            } else {
                progress(&format!(
                    "[3/5] [{profile_name}] Measuring memory bandwidth & L1/L2/L3/DRAM latency..."
                ));
                Some(run_memory_benchmark(&MemBenchConfig {
                    seed,
                    threads: preflight.cpu_threads,
                    lite_mode: preflight.cpu_engine == "native_lite",
                    avail_mem_bytes: fp.memory.effective_available_bytes,
                }))
            };
            let memory_ms = mem_t0.elapsed().as_millis() as u64;

            // Phase 4: Disk I/O
            let disk_t0 = Instant::now();
            let disk_res = if skip_disk || preflight.skip_disk {
                DiskBenchResult {
                    engine: "native-direct-rw".to_string(),
                    queue_depth: "skipped".to_string(),
                    effective_iodepth: 0,
                    engine_tier: yabs_core::bench_model::DiskEngineTier::Unknown,
                    test_file_size_mb: 0,
                    direct_io_requested: true,
                    direct_io_effective: false,
                    psi_io_some_pct: None,
                    skipped_reason: Some(if skip_disk {
                        "skipped by --skip-disk".to_string()
                    } else {
                        "skipped by preflight storage guard".to_string()
                    }),
                    blocks: Vec::new(),
                }
            } else {
                let size_mb = disk_mb.unwrap_or(preflight.disk_test_size_mb);
                progress(&format!(
                    "[4/5] [{profile_name}] Running incompressible direct disk I/O ({size_mb} MiB, {effective_disk_secs}s/blk)..."
                ));
                run_disk_benchmark(&DiskBenchConfig {
                    workdir: disk_workdir.clone(),
                    seed,
                    file_size_mb: size_mb,
                    iodepth: preflight.disk_iodepth,
                    secs_per_block_size: effective_disk_secs,
                    force_native: force_native_disk,
                    fio_bin: resolved_tools.fio_bin.clone(),
                })
            };
            let disk_ms = disk_t0.elapsed().as_millis() as u64;

            // Phase 4: Network
            let net_t0 = Instant::now();
            let ip_family = if ipv6 {
                IpFamily::Ipv6Only
            } else if ipv4 {
                IpFamily::Ipv4Only
            } else {
                IpFamily::Auto
            };
            if !offline_net {
                let regions_lbl = if effective_reduce_net { "3 regions" } else { "5 regions" };
                let msg = if rtt_only {
                    format!("[5/5] [{profile_name}] Running dual-stack TCP RTT probes ({regions_lbl})...")
                } else {
                    format!(
                        "[5/5] [{profile_name}] Running failover probes + iperf3 ({regions_lbl}, {effective_iperf_secs}s)..."
                    )
                };
                progress(&msg);
            }
            let net_res = run_network_benchmark(&NetBenchConfig {
                offline: offline_net,
                reduced: effective_reduce_net,
                rtt_only,
                ip_family,
                probe_timeout_ms: 800,
                iperf_secs: effective_iperf_secs,
                iperf3_bin: resolved_tools.iperf3_bin.clone(),
            });
            let network_ms = net_t0.elapsed().as_millis() as u64;

            tel_report.summary.psi_io_some_pct =
                opt_max_f64(tel_report.summary.psi_io_some_pct, disk_res.psi_io_some_pct);
            let disk_4k = disk_res.blocks.first();
            let disk_1m_bw_mbps = disk_res
                .blocks
                .iter()
                .find(|b| b.block_size == "1M")
                .map(|b| (b.read_bw_mbps + b.write_bw_mbps) / 2.0);
            let disk_max_p99_ms = disk_res
                .blocks
                .iter()
                .map(|b| b.latency_p99_ms)
                .reduce(f64::max);
            let net_max_retransmits = net_res.nodes.iter().filter_map(|n| n.retransmits).max();
            let (net_failed_nodes, net_partial_nodes) =
                count_net_node_issues(&net_res.nodes, net_res.iperf3_used);
            let net_median_mbps = compute_median_f64(
                net_res
                    .nodes
                    .iter()
                    .filter_map(|n| match (n.send_mbps, n.recv_mbps) {
                        (Some(a), Some(b)) => Some((a + b) / 2.0),
                        (Some(a), None) | (None, Some(a)) => Some(a * 0.5),
                        (None, None) => None,
                    })
                    .collect(),
            );
            let net_median_rtt_ms = compute_median_f64(
                net_res
                    .nodes
                    .iter()
                    .filter_map(|n| if n.reachable { n.rtt_ms } else { None })
                    .collect(),
            );
            let net_peak_mbps = net_res
                .nodes
                .iter()
                .filter_map(|n| match (n.send_mbps, n.recv_mbps) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (Some(a), None) | (None, Some(a)) => Some(a),
                    (None, None) => None,
                })
                .reduce(f64::max);
            let mem_ok = mem_res.as_ref().filter(|m| m.skipped_reason.is_none());
            let verdict = evaluate(&RatingContext {
                scale: score_scale,
                single_score: cpu_res.single_core_score,
                telemetry: &tel_report.summary,
                has_avx2: fp.cpu.avx2_supported,
                is_shared_low_core: !matches!(
                    envelope.isolation_mode,
                    IsolationMode::StrictPinned { .. }
                ),
                cpu_cores: fp.cpu.available_cpus.len().max(1),
                mem_avail_gib: fp.memory.effective_available_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
                mem_threads: mem_ok.map(|m| m.threads_used).unwrap_or(1),
                mem_copy_gbps: mem_ok.map(|m| m.seq_copy_gbps),
                mem_dram_lat_ns: mem_ok.map(|m| m.dram_lat_ns),
                total_disk_gib: fp.storage.total_local_disk_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
                disk_4k_iops: disk_4k.map(|b| b.read_iops + b.write_iops),
                disk_4k_p99_ms: disk_4k.map(|b| b.latency_p99_ms),
                disk_1m_bw_mbps,
                disk_effective_iodepth: disk_res.effective_iodepth,
                disk_direct_io_effective: disk_res.direct_io_effective,
                disk_psi_io_pct: disk_res.psi_io_some_pct,
                disk_max_p99_ms,
                disk_skipped: disk_res.skipped_reason.is_some(),
                net_offline: net_res.offline_skipped,
                net_iperf3_used: net_res.iperf3_used,
                net_peak_mbps,
                net_median_mbps,
                net_median_rtt_ms,
                net_max_retransmits,
                net_failed_nodes,
                net_partial_nodes,
                net_total_nodes: net_res.nodes.len(),
            });

            let total_ms = run_t0.elapsed().as_millis() as u64;

            let mut report = FullRunReport {
                envelope,
                system: fp,
                preflight,
                cpu: cpu_res,
                memory: mem_res,
                stability: tel_report.summary,
                telemetry_series,
                verdict,
                disk: disk_res,
                network: net_res,
                timings: StageTimings {
                    preflight_ms,
                    cpu_ms,
                    memory_ms,
                    disk_ms,
                    network_ms,
                    total_ms,
                },
            };

            if redact_enabled {
                redact_full_report(&mut report);
            }

            let mut artifacts: Vec<(&str, String)> = Vec::new();
            let json_payload = serde_json::to_string_pretty(&report).unwrap();
            let stamp = report.envelope.timestamp_utc.replace([':', '-'], "");

            // Zero-litter default in --quick: only emit JSON if explicitly requested OR in --full (unless --no-json)
            let effective_json_path = if let Some(explicit) = &json_out {
                if explicit.as_os_str() == "-" {
                    None
                } else {
                    Some(explicit.clone())
                }
            } else if full && !no_json && !pure_json_stdout {
                Some(cwd.join(format!("yabs-ng-{stamp}.json")))
            } else {
                None
            };

            if let Some(jpath) = effective_json_path {
                if let Err(e) = fs::write(&jpath, &json_payload) {
                    eprintln!("\nfailed to write JSON report to {:?}: {e}", jpath);
                    return ExitCode::FAILURE;
                }
                artifacts.push(("JSON Provenance", jpath.display().to_string()));
            }

            // Zero-litter default in --quick: only emit HTML if --html / --html-out OR in --full (unless --no-html)
            let effective_html_path = if let Some(explicit) = html_out {
                Some(explicit)
            } else if (html || full) && !no_html && !pure_json_stdout {
                Some(cwd.join(format!("yabs-ng-{stamp}.html")))
            } else {
                None
            };

            if let Some(hpath) = effective_html_path {
                let html_body = render_html(&report);
                if let Err(e) = fs::write(&hpath, &html_body) {
                    eprintln!("\nfailed to write HTML report to {:?}: {e}", hpath);
                    return ExitCode::FAILURE;
                }
                artifacts.push((
                    "Audit HTML/SVG",
                    format!(
                        "{} ({} KB, self-contained)",
                        hpath.display(),
                        html_body.len() / 1024
                    ),
                ));
            }

            if show_progress {
                eprint!("\r\x1b[2K");
                let _ = io::stderr().flush();
            }

            if pure_json_stdout {
                println!("{json_payload}");
            } else {
                let render_opts = RenderOptions::detect(color.into());
                print!("{}", render_terminal_with_options(&report, &artifacts, render_opts));
            }

            if fail_on_downgrade && report.verdict.downgraded {
                return ExitCode::from(2);
            }
            ExitCode::SUCCESS
        }
        Commands::InspectEnv {
            seed,
            probe_secs,
            no_redact,
        } => {
            let redact_enabled = !no_redact;
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            let mut fp = yabs_sys::collect_system_fingerprint(&cwd);
            let mut envelope =
                yabs_sys::build_envelope(env!("CARGO_PKG_VERSION"), seed, redact_enabled, &fp);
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
        Commands::Diff {
            baseline,
            current,
            fail_on_drift,
            fail_on_regression,
            regression_threshold_pct,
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

            let perf_delta = match (
                serde_json::from_str::<FullRunReport>(&base_raw),
                serde_json::from_str::<FullRunReport>(&curr_raw),
            ) {
                (Ok(b), Ok(c)) => {
                    let sc_pct = pct_change(b.cpu.single_core_score, c.cpu.single_core_score);
                    let mc_pct = pct_change(b.cpu.multi_core_score, c.cpu.multi_core_score);
                    let reg = sc_pct <= -regression_threshold_pct
                        || mc_pct <= -regression_threshold_pct
                        || (!b.verdict.downgraded && c.verdict.downgraded);
                    Some(PerfDelta {
                        single_core_delta_pct: sc_pct,
                        multi_core_delta_pct: mc_pct,
                        baseline_verdict: b.verdict.final_title,
                        current_verdict: c.verdict.final_title,
                        regression_detected: reg,
                    })
                }
                _ => None,
            };

            let summary = serde_json::json!({
                "envelope_drifts": drifts,
                "performance_delta": perf_delta,
            });
            println!("{}", serde_json::to_string_pretty(&summary).unwrap());

            if fail_on_drift && has_breaking_drift {
                return ExitCode::from(3);
            }
            if fail_on_regression
                && perf_delta
                    .as_ref()
                    .map(|p| p.regression_detected)
                    .unwrap_or(false)
            {
                return ExitCode::from(5);
            }
            ExitCode::SUCCESS
        }
        Commands::Verify {
            file,
            sha256,
            manifest,
            sig,
            pubkey,
        } => {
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
        Commands::DemoVerdict => {
            let sample = StabilityTelemetry {
                avg_steal_pct: 9.4,
                p95_steal_pct: 19.2,
                steal_over_5_time_pct: 26.7,
                cgroup_throttled_pct: 6.2,
                ..Default::default()
            };
            let verdict = evaluate(&RatingContext {
                scale: ScoreScale::Geekbench6,
                single_score: 1920.0,
                telemetry: &sample,
                has_avx2: true,
                is_shared_low_core: false,
                cpu_cores: 4,
                mem_avail_gib: 8.0,
                mem_threads: 4,
                mem_copy_gbps: Some(85.0),
                mem_dram_lat_ns: Some(68.0),
                total_disk_gib: 80.0,
                disk_4k_iops: Some(25_000.0),
                disk_4k_p99_ms: Some(1.2),
                disk_1m_bw_mbps: Some(900.0),
                disk_effective_iodepth: 64,
                disk_direct_io_effective: true,
                disk_psi_io_pct: Some(0.4),
                disk_max_p99_ms: Some(8.5),
                disk_skipped: false,
                net_offline: true,
                net_iperf3_used: false,
                net_peak_mbps: None,
                net_median_mbps: None,
                net_median_rtt_ms: None,
                net_max_retransmits: None,
                net_failed_nodes: 0,
                net_partial_nodes: 0,
                net_total_nodes: 0,
            });
            println!("{}", serde_json::to_string_pretty(&verdict).unwrap());
            ExitCode::SUCCESS
        }
    }
}

fn opt_max_f64(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.max(y)),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    }
}

fn pct_change(base: f64, curr: f64) -> f64 {
    if base <= 0.0 {
        return 0.0;
    }
    (((curr - base) / base) * 1000.0).round() / 10.0
}

fn parse_gb_version(raw: &str) -> Result<u8, String> {
    match raw.trim() {
        "6" => Ok(6),
        "7" => Ok(7),
        _ => Err(format!("unsupported Geekbench version '{raw}' (supported: 6, 7)")),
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

fn format_run_profile(full: bool, gb: Option<u8>, custom_overrides: bool) -> String {
    let base = match (full, custom_overrides) {
        (true, false) => "Full",
        (true, true) => "Full·Custom",
        (false, false) => "Quick",
        (false, true) => "Custom",
    };
    match gb {
        Some(v) => format!("{base}·GB{v}"),
        None => base.to_string(),
    }
}

fn compute_median_f64(mut vals: Vec<f64>) -> Option<f64> {
    if vals.is_empty() {
        return None;
    }
    vals.sort_by(|a, b| a.total_cmp(b));
    let mid = vals.len() / 2;
    if vals.len() % 2 == 1 {
        Some(vals[mid])
    } else {
        Some((vals[mid - 1] + vals[mid]) / 2.0)
    }
}

fn count_net_node_issues(
    nodes: &[yabs_core::bench_model::NetworkNodeProbe],
    iperf3_used: bool,
) -> (usize, usize) {
    let failed = nodes
        .iter()
        .filter(|n| {
            !n.reachable || (iperf3_used && n.send_mbps.is_none() && n.recv_mbps.is_none())
        })
        .count();
    let partial = if iperf3_used {
        nodes
            .iter()
            .filter(|n| n.reachable && (n.send_mbps.is_some() ^ n.recv_mbps.is_some()))
            .count()
    } else {
        0
    };
    (failed, partial)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_decimal_and_hex_seeds_and_gb_version() {
        assert_eq!(parse_seed("0x59414253").unwrap(), 0x5941_4253);
        assert_eq!(parse_seed("0X12345678").unwrap(), 0x1234_5678);
        assert_eq!(parse_seed("42").unwrap(), 42);
        assert!(parse_seed("0xZZZ").is_err());
        assert_eq!(parse_gb_version("6").unwrap(), 6);
        assert_eq!(parse_gb_version("7").unwrap(), 7);
        assert!(parse_gb_version("4").is_err());
    }

    #[test]
    fn formats_run_profile_labels() {
        assert_eq!(format_run_profile(false, None, false), "Quick");
        assert_eq!(format_run_profile(true, None, false), "Full");
        assert_eq!(format_run_profile(false, Some(6), false), "Quick·GB6");
        assert_eq!(format_run_profile(true, Some(7), false), "Full·GB7");
        assert_eq!(format_run_profile(false, None, true), "Custom");
        assert_eq!(format_run_profile(true, None, true), "Full·Custom");
        assert_eq!(format_run_profile(true, Some(6), true), "Full·Custom·GB6");
    }

    #[test]
    fn counts_net_node_issues_correctly_for_rtt_only_and_iperf3() {
        let mk = |reachable: bool, send: Option<f64>, recv: Option<f64>| {
            yabs_core::bench_model::NetworkNodeProbe {
                region: "EU-West".to_string(),
                provider: "Test".to_string(),
                host: "example.com".to_string(),
                port: 5201,
                reachable,
                rtt_ms: if reachable { Some(10.0) } else { None },
                send_mbps: send,
                recv_mbps: recv,
                retransmits: None,
                send_retransmits: None,
                recv_retransmits: None,
                failover_used: false,
                status: "ok".to_string(),
            }
        };

        // RTT-only 模式：可达节点吞吐为 None 不应计为失败
        let rtt_nodes = vec![mk(true, None, None), mk(true, None, None), mk(false, None, None)];
        assert_eq!(count_net_node_issues(&rtt_nodes, false), (1, 0));

        // iperf3 模式：双空（busy）计为 failed，单向（partial）计为 partial
        let iperf_nodes = vec![
            mk(true, None, Some(826.0)),
            mk(true, None, None),
            mk(true, Some(303.0), Some(7.0)),
        ];
        assert_eq!(count_net_node_issues(&iperf_nodes, true), (1, 1));
    }
}
