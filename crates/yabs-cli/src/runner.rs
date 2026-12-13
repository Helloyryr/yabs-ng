mod telemetry;

use crate::cli::{disk_target_mib, format_run_profile, RunArgs, RunProfile};
use crate::commands::load_verified_manifest;
use crate::output::{emit_run_outputs, OutputOptions, RunOutcome};
use crate::stage::{with_disk_pressure, Budget, HostProbe, Work};
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};
use yabs_bench::cpu::{
    resolve_cpu_topology, run_jitter_probe, CpuBenchConfig,
};
use yabs_bench::disk::{disk_unavailable, DiskBenchConfig, DiskWorkdir};
use yabs_bench::geekbench::{run_geekbench_with_telemetry, GeekbenchConfig};
use yabs_bench::net::{IpFamily, NetBenchConfig};
use yabs_bench::tools::{resolve_external_tools, ToolResolveConfig};
use yabs_core::bench_model::{
    CpuBenchResult, DiskBenchResult, MemoryBenchResult, NetworkBenchResult, ReportV1, StageState,
    StageTimings, REPORT_SCHEMA_VERSION, SUITE_REVISION,
};
use yabs_core::envelope::IsolationMode;
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::model::{PreflightPlan, SystemFingerprint};
use yabs_pal::storage::{self, DiskSpace};
use yabs_report::terminal::TerminalView;
use yabs_scoring::evaluate;
use yabs_telemetry::stats::summarize;

pub fn execute_run(args: RunArgs) -> ExitCode {
    yabs_bench::cmd::install_signal_handlers();
    let (result, committed) = match run(args) {
        RunOutcome::BeforeCommit(code) => (code, false),
        RunOutcome::Committed(code) => (code, true),
    };
    if let Some(sig) = yabs_bench::cmd::abort_signal() {
        let (directories, groups) = yabs_bench::cmd::cleanup_resources();
        if committed {
            return result;
        }
        if io::stderr().is_terminal() {
            eprint!("\r\x1b[2K");
        }
        if directories.is_empty() && groups.is_empty() {
            eprintln!("[yabs-ng] Interrupted; cleaned up temporary files and child processes.");
        } else {
            eprintln!("[yabs-ng] Interrupted; cleanup pending for temporary directories {directories:?}, process groups {groups:?}.");
        }
        ExitCode::from((128 + sig) as u8)
    } else {
        result
    }
}

fn run(args: RunArgs) -> RunOutcome {
    let profile = args.profile();
    let full = profile.extended();
    let soak = profile == RunProfile::Soak;
    let RunArgs {
        quick: _,
        full: _,
        soak: _,
        simple,
        audit,
        ascii,
        width,
        net,
        offline,
        no_auto_install,
        no_upload,
        share_endpoint,
        max_duration,
        net_manifest,
        no_remote_manifest,
        reduce_net,
        all_regions: _,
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
        threads,
        cpu_secs,
        isolate,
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
        md_out,
        no_md,
        color,
        fail_on_downgrade,
    } = args;

    let profile_name = format_run_profile(profile, gb, cpu_secs.is_some() || disk_mb.is_some() || threads.is_some());
    let effective_net = !offline && (net || full);
    let offline_net = !effective_net;
    let share_mode = crate::share::ShareMode::from_run(offline, effective_net, no_upload, share_endpoint);
    if offline_net && (fetch_tools || gb.is_some() || upload) {
        eprintln!("[yabs-ng] --fetch-tools, --gb and --upload require network opt-in with --net, --full or --soak");
        return RunOutcome::BeforeCommit(ExitCode::from(2));
    }
    let ip_family = if ipv6 {
        IpFamily::Ipv6Only
    } else if ipv4 {
        IpFamily::Ipv4Only
    } else {
        IpFamily::Auto
    };
    let manifest_source =
        match yabs_bench::net::validate_manifest_source(net_manifest.as_deref(), effective_net) {
            Ok(source) => source,
            Err(err) => {
                eprintln!("[yabs-ng] network manifest: {err}");
                return RunOutcome::BeforeCommit(ExitCode::from(2));
            }
        };
    let remote_manifest_url = (effective_net && manifest_source.is_none()
        && !no_remote_manifest && std::env::var("YABS_NO_REMOTE_MANIFEST").as_deref() != Ok("1"))
        .then(|| std::env::var("YABS_NET_MANIFEST_URL")
            .unwrap_or_else(|_| yabs_bench::net::DEFAULT_REMOTE_MANIFEST_URL.into()));
    let effective_reduce_net = reduce_net;
    let effective_iperf_secs = if full { 5 } else { 3 };

    let redact_enabled = !no_redact;
    let pure_json_stdout = json_out
        .as_ref()
        .map(|p| p.as_os_str() == "-")
        .unwrap_or(false);

    let verified_manifest = match load_verified_manifest(&manifest, &manifest_sig, &pubkey) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("❌ Supply-chain manifest error: {e}");
            return RunOutcome::BeforeCommit(ExitCode::from(4));
        }
    };

    let ascii = ascii || posix_ascii_locale();
    let show_progress = !ascii && !pure_json_stdout && io::stderr().is_terminal()
        && std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty());
    let progress = |msg: &str| {
        if show_progress {
            eprint!("\r\x1b[2K[yabs-ng] {msg}");
            let _ = io::stderr().flush();
        }
    };

    // Phase 1: Preflight & External Tool Resolution
    let run_t0 = Instant::now();
    let overall_secs = profile.wall_budget(max_duration, gb.map(|_| gb_timeout), cpu_secs);
    let mut budget = Budget::new(run_t0, overall_secs);
    let preflight_t0 = Instant::now();
    progress(&format!(
        "[1/5] [{profile_name}] Probing hardware ABI, cgroup quotas & isolation plan..."
    ));
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if let Some(directory) = &disk_dir {
        yabs_bench::cmd::set_requested_tool_dir(directory.clone());
    }
    let explicit_disk_dir = disk_dir.is_some();
    let host: Option<Result<HostProbe, String>> = budget.execute(
        "preflight",
        if full { 10 } else { 4 },
        Work::Host {
            cwd: cwd.clone(),
            requested_dir: disk_dir,
            skip_disk,
            redact: redact_enabled,
            seed,
        },
    );
    if yabs_bench::cmd::abort_signal().is_some() {
        return RunOutcome::BeforeCommit(ExitCode::FAILURE);
    }
    let host = match host {
        Some(Ok(probe)) => Some(probe),
        Some(Err(error)) => {
            eprintln!("[yabs-ng] {error}");
            return RunOutcome::BeforeCommit(ExitCode::from(2));
        }
        None if explicit_disk_dir => {
            eprintln!("[yabs-ng] Could not verify --disk-dir. Choose an existing writable local directory.");
            return RunOutcome::BeforeCommit(ExitCode::from(2));
        }
        None => None,
    };
    let preflight_state = budget.last_state().unwrap_or(StageState::Failed);
    let host_unavailable = host.is_none();
    let HostProbe { directory: disk_workdir, disk_capacity_bytes, disk_unavailable: disk_dir_error, system: fp, mut envelope } =
        host.unwrap_or_else(|| {
            let mut system = SystemFingerprint {
                os: Some(std::env::consts::OS.into()),
                arch: std::env::consts::ARCH.into(),
                distro: "unavailable".into(),
                kernel_release: "unavailable".into(),
                clocksource: Metric::Unavailable(if preflight_state == StageState::BudgetCapped {
                    UnavailReason::BudgetExceeded
                } else {
                    UnavailReason::ReadFailed
                }),
                ..Default::default()
            };
            system.host.hostname = "unavailable".into();
            system.cpu.model_name = "unavailable".into();
            system.cpu.scaling_governor = "unavailable".into();
            system.virt.hypervisor = "unavailable".into();
            let envelope = yabs_pal::build_envelope_with_digest(
                env!("CARGO_PKG_VERSION"),
                seed,
                redact_enabled,
                &system,
                "unavailable".into(),
            );
            HostProbe {
                directory: cwd.clone(),
                disk_capacity_bytes: 0,
                disk_unavailable: Some(stage_failure(&budget, "System preflight")),
                system,
                envelope,
            }
        });
    envelope.run_profile = profile_name.clone();
    if gb.is_some() {
        envelope.isolation_mode = IsolationMode::SharedLightweight {
            reason: "Geekbench controls its own worker affinity".into(),
        };
    } else if isolate {
        envelope.isolation_mode = yabs_pal::affinity::plan_isolation(&fp.cpu.available_cpus, true);
    }
    let mut preflight = yabs_pal::preflight::build_preflight_plan(&fp);
    if let Some(threads) = threads {
        preflight.cpu_threads = preflight.cpu_threads.min(threads.get());
    }
    let placement = resolve_cpu_topology(&fp, &preflight, &envelope.isolation_mode);
    let planned_disk_mib = disk_target_mib(full, preflight.degraded, disk_mb);
    let mut disk_reason;
    let mut disk_unavail = None;
    let disk_tmpfs = storage::is_tmpfs(&disk_workdir);
    if skip_disk || disk_dir_error.is_some() {
        preflight.skip_disk = true;
        preflight.disk_test_size_mb = 0;
        disk_reason = if skip_disk { Some("skipped by --skip-disk".into()) } else { disk_dir_error };
        if !skip_disk {
            preflight.notes.extend(disk_reason.iter().cloned());
            disk_unavail = Some(UnavailReason::ReadFailed);
        }
    } else {
        let disk_space = DiskSpace {
            total_bytes: disk_capacity_bytes,
            available_bytes: fp.storage.workdir_avail_bytes,
        };
        disk_reason = yabs_pal::preflight::apply_disk_space(&mut preflight, planned_disk_mib, disk_space, disk_tmpfs);
        if disk_reason.is_some() {
            if disk_tmpfs {
                preflight
                    .notes
                    .push(format!("{} is on tmpfs (in-memory)", disk_workdir.display()));
            }
            disk_unavail = Some(UnavailReason::InsufficientDiskSpace);
        } else if disk_tmpfs {
            let mem_cap = fp.memory.effective_available_bytes.map_or(32, |bytes| bytes / (4 << 20));
            let capped = preflight.disk_test_size_mb.min(mem_cap);
            if capped < 32 {
                let note = "insufficient available memory for a 32 MiB tmpfs disk workload";
                preflight.skip_disk = true;
                preflight.disk_test_size_mb = 0;
                preflight.notes.push(note.into());
                disk_reason = Some(note.into());
                disk_unavail = Some(UnavailReason::InsufficientMemory);
            } else {
                if capped < preflight.disk_test_size_mb {
                    preflight.notes.push(format!("Available memory limits the tmpfs disk workload to {capped} MiB"));
                }
                preflight.disk_test_size_mb = capped;
                preflight.notes.push("Explicit tmpfs disk benchmark uses buffered I/O and is ungraded".into());
            }
        }
    }

    let (effective_single_secs, effective_cpu_secs) =
        profile.cpu_windows(preflight.degraded, cpu_secs);
    let memory_enabled = !skip_mem && !host_unavailable
        && (fp.memory.cgroup_limit_bytes.is_none() || fp.memory.effective_available_bytes.is_some());
    let need_iperf3 = effective_net && !rtt_only && !host_unavailable
        && manifest_source.as_ref().is_none_or(|source| source.may_use_iperf3());
    let auto_install = !no_auto_install && std::env::var("YABS_NO_AUTO_INSTALL").as_deref() != Ok("1");
    let cpu_window = gb.map_or(effective_single_secs + effective_cpu_secs, |_| {
        gb_timeout.clamp(120, 86_400) + 10
    });
    let iperf3_window = budget.remaining().saturating_sub(benchmark_reserve(
        cpu_window,
        memory_enabled,
        !preflight.skip_disk,
        effective_net,
    ));
    let resolved_tools = resolve_external_tools(&ToolResolveConfig {
        fetch_missing: fetch_tools,
        offline: offline_net,
        allow_unverified: allow_unverified_download,
        manifest: verified_manifest.as_ref(),
        need_fio: cfg!(target_os = "linux")
            && full
            && !preflight.degraded
            && !host_unavailable
            && !preflight.skip_disk
            && !disk_tmpfs
            && !force_native_disk,
        need_iperf3,
        iperf3_window,
        auto_install_iperf3: auto_install,
    });
    preflight.notes.extend(resolved_tools.notes.clone());
    let low_ram_full = full && preflight.cpu_engine == "native_lite";
    let low_ram_scaled_from_mib = (low_ram_full && disk_mb.is_none() && !preflight.skip_disk)
        .then_some(disk_target_mib(true, false, None));
    if low_ram_full {
        note_low_ram_reduction(
            &mut preflight,
            fp.memory.effective_available_bytes,
            if soak { "--soak" } else { "--full" },
            (!soak && gb.is_none() && cpu_secs.is_none()).then_some(effective_single_secs + effective_cpu_secs),
            low_ram_scaled_from_mib.map(|_| planned_disk_mib),
        );
    }
    let preflight_ms = preflight_t0.elapsed().as_millis() as u64;

    // Phase 2: CPU Benchmark
    let cpu_t0 = Instant::now();
    let (cpu_res, mut tel_report) = if host_unavailable {
        budget.record("cpu", preflight_state, cpu_t0.elapsed());
        unmeasured_cpu()
    } else if let Some(gb_ver) = gb {
        progress(&format!(
            "[2/5] Running official Geekbench {gb_ver} with 4Hz isolated telemetry..."
        ));
        match run_geekbench_with_telemetry(
            &GeekbenchConfig {
                major_version: gb_ver,
                allow_upload: upload,
                license_file: gb_license,
                expected_sha256: gb_sha256,
                allow_unverified: allow_unverified_download,
                timeout_secs: gb_timeout.min(budget.remaining().as_secs().max(1)),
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
                let jitter = run_jitter_probe(seed, 10, &fp, &preflight, &envelope.isolation_mode);
                res.burst_score = jitter.burst_score;
                res.sustained_p50_score = jitter.sustained_p50_score;
                res.sustained_p95_floor_score = jitter.sustained_p95_floor_score;
                res.burst_to_sustained_decay_pct = jitter.burst_to_sustained_decay_pct;

                let probe = jitter.telemetry;
                res.jitter_probe_window_ms = probe.cpu_score_samples.last().map(|sample| sample.elapsed_ms);
                let offset_ms = tel.samples.last().map_or(0, |sample| sample.elapsed_ms);
                tel.samples
                    .extend(probe.samples.into_iter().map(|mut sample| {
                        sample.elapsed_ms += offset_ms;
                        sample
                    }));
                let samples = probe.cpu_score_samples.into_iter().map(|mut sample| {
                    sample.elapsed_ms += offset_ms;
                    sample
                }).collect();
                let freq_drop = tel.summary.freq_drop_pct.max(probe.summary.freq_drop_pct);
                let mut tel = summarize(
                    tel.samples,
                    tel.summary.balloon_or_ksm_detected,
                    tel.observer_cpu_overhead_pct
                        .max(probe.observer_cpu_overhead_pct),
                    tel.affinity_applied && probe.affinity_applied,
                );
                // Compare frequencies within each workload so the change from
                // Geekbench to the native probe cannot look like a frequency dip.
                tel.cpu_score_samples = samples;
                res.telemetry_samples = tel.samples.len();
                tel.summary.freq_drop_pct = freq_drop;
                tel.summary.burst_to_sustained_decay_pct = probe.summary.burst_to_sustained_decay_pct;
                tel.summary.sustained_p95_floor_drop_pct = probe.summary.sustained_p95_floor_drop_pct;
                tel.summary.sustained_jitter_bad_samples = probe.summary.sustained_jitter_bad_samples;
                tel.summary.psi_cpu_some_pct = probe.summary.psi_cpu_some_pct;
                tel.summary.cpu_psi_basis = probe.summary.cpu_psi_basis;

                (res, tel)
            }
            Err(e) => {
                if show_progress {
                    eprint!("\r\x1b[2K");
                }
                eprintln!("❌ Geekbench {gb_ver} aborted: {e}");
                return RunOutcome::BeforeCommit(ExitCode::from(4));
            }
        }
    } else {
        let total_cpu_s = effective_single_secs + effective_cpu_secs;
        progress(&format!(
            "[2/5] [{profile_name}] Running deterministic CPU benchmark & 4Hz telemetry (~{total_cpu_s}s)..."
        ));
        budget
            .execute(
                "cpu",
                if soak { total_cpu_s + 12 } else if full { 70 } else { 12 },
                Work::Cpu {
                    config: CpuBenchConfig {
                        seed,
                        single_core_secs: effective_single_secs,
                        multi_core_secs: effective_cpu_secs,
                    },
                    system: Box::new(fp.clone()),
                    preflight: preflight.clone(),
                    isolation: envelope.isolation_mode.clone(),
                },
            )
            .unwrap_or_else(unmeasured_cpu)
    };
    if gb.is_some() && !host_unavailable {
        budget.record("cpu", StageState::Completed, cpu_t0.elapsed());
    }
    let cpu_ms = cpu_t0.elapsed().as_millis() as u64;

    if envelope.isolation_mode.harness_cpu().is_some() && !tel_report.affinity_applied {
        envelope.isolation_mode = IsolationMode::SharedCoreBestEffort {
            reason: "CPU affinity could not be verified for every benchmark thread".into(),
        };
    }
    if fp.virt.cpu_quota_unlimited() {
        // A capped run may have reached preflight but never started the sampler.
        tel_report.summary.cgroup_throttled_pct = Metric::Unavailable(UnavailReason::NoCpuQuota);
    }
    if !cfg!(target_os = "linux") {
        let unsupported = Metric::Unavailable(UnavailReason::UnsupportedPlatform);
        let stability = &mut tel_report.summary;
        stability.avg_steal_pct = unsupported;
        stability.p95_steal_pct = unsupported;
        stability.max_steal_pct = unsupported;
        stability.steal_over_5_time_pct = unsupported;
        stability.cgroup_throttled_pct = unsupported;
        stability.psi_cpu_some_pct = unsupported;
        stability.psi_mem_some_pct = unsupported;
        stability.psi_io_some_pct = unsupported;
    }
    envelope.observer_cpu_overhead_pct = tel_report
        .observer_cpu_overhead_pct
        .map(|v| (v * 10_000.0).round() / 10_000.0);

    let telemetry_series = telemetry::cpu_telemetry_points(&tel_report);

    if yabs_bench::cmd::abort_signal().is_some() {
        return RunOutcome::BeforeCommit(ExitCode::FAILURE);
    }

    // Phase 3: Memory Bandwidth & Cache Latency
    let mem_t0 = Instant::now();
    let mem_res = if skip_mem {
        budget.record("memory", StageState::Skipped, mem_t0.elapsed());
        None
    } else if host_unavailable {
        budget.record("memory", StageState::Skipped, mem_t0.elapsed());
        Some(MemoryBenchResult {
            skipped_reason: Some("System preflight did not provide safe memory headroom".into()),
            ..Default::default()
        })
    } else if !memory_enabled {
        budget.record("memory", StageState::Skipped, mem_t0.elapsed());
        Some(MemoryBenchResult {
            skipped_reason: Some("Memory headroom is unavailable for this cgroup limit".into()),
            ..Default::default()
        })
    } else {
        progress("[3/5] Measuring memory bandwidth and working-set latency...");
        let result = budget.execute(
            "memory",
            if full { 45 } else { 6 },
            Work::Memory {
                seed,
                threads: placement.threads,
                workload_cpus: if matches!(
                    envelope.isolation_mode,
                    IsolationMode::StrictPinned { .. }
                ) {
                    placement.workload_cpus
                } else {
                    Vec::new()
                },
                available_cpus: fp.cpu.available_cpus.clone(),
                available_memory: fp.memory.effective_available_bytes,
            },
        );
        if result.as_ref().is_some_and(|memory: &MemoryBenchResult| {
            memory.unavailable_reason == Some(UnavailReason::InsufficientMemory)
        }) {
            budget.mark_last_skipped();
        }
        let mut memory = result.unwrap_or_else(|| MemoryBenchResult {
            skipped_reason: Some(stage_failure(&budget, "Memory")),
            ..Default::default()
        });
        if budget.last_state() == Some(StageState::BudgetCapped) && memory.skipped_reason.is_some() {
            memory.unavailable_reason = Some(UnavailReason::BudgetExceeded);
            memory.skipped_reason = Some(memory.budget_cap_reason().into());
        }
        Some(memory)
    };
    let memory_ms = mem_t0.elapsed().as_millis() as u64;

    if yabs_bench::cmd::abort_signal().is_some() {
        return RunOutcome::BeforeCommit(ExitCode::FAILURE);
    }

    // Phase 4: Disk I/O
    let disk_t0 = Instant::now();
    let extended_disk = soak && !preflight.degraded;
    if !preflight.skip_disk {
        let space = DiskSpace::at(&disk_workdir).unwrap_or_default();
        if let Some(reason) = space.skip_reason() {
            disk_reason = Some(reason.clone());
            disk_unavail = Some(UnavailReason::InsufficientDiskSpace);
            preflight.skip_disk = true;
            preflight.disk_test_size_mb = 0;
            preflight.notes.push(format!("Skipping disk test: {reason}"));
        }
    }
    let disk_res = if preflight.skip_disk {
        budget.record("disk", StageState::Skipped, disk_t0.elapsed());
        let mut result = disk_unavailable(
            0,
            disk_reason.unwrap_or_else(|| "disk test skipped".into()),
        );
        result.queue_depth = "skipped".into();
        result.unavailable_reason = disk_unavail;
        result
    } else if budget.remaining().is_zero() {
        budget.record("disk", StageState::BudgetCapped, disk_t0.elapsed());
        let mut result = disk_unavailable(0, "Disk wall-clock budget reached".into());
        result.unavailable_reason = Some(UnavailReason::BudgetExceeded);
        result
    } else if let Ok(workspace) = DiskWorkdir::new(&disk_workdir) {
        with_disk_pressure(budget.remaining().min(crate::stage::disk_stage_window(disk_t0.elapsed(), extended_disk)), || {
            progress("[4/5] Probing storage and running adaptive disk I/O...");
            let estimate = budget
                .execute_window(
                    "disk_probe",
                    crate::stage::disk_probe_window(disk_t0.elapsed(), extended_disk),
                    Work::DiskProbe {
                        directory: workspace.path().to_owned(),
                        seed,
                    },
                )
                .unwrap_or_default();
            let result: Option<DiskBenchResult> = budget.execute_window(
                "disk",
                crate::stage::disk_stage_window(disk_t0.elapsed(), extended_disk),
                Work::Disk {
                    config: DiskBenchConfig {
                        workdir: disk_workdir.clone(),
                        seed,
                        file_size_mb: planned_disk_mib,
                        explicit_size: disk_mb.is_some(),
                        audit: full,
                        max_size_mib: Some(preflight.disk_test_size_mb),
                        estimate: Some(estimate),
                        iodepth: preflight.disk_iodepth,
                        secs_per_block_size: if extended_disk { 8 } else { 2 },
                        force_native: force_native_disk || !full || preflight.degraded,
                        fio_bin: resolved_tools.fio_bin.clone(),
                    },
                    directory: workspace.path().to_owned(),
                },
            );
            if result.as_ref().is_some_and(|disk| {
                disk.unavailable_reason == Some(UnavailReason::InsufficientDiskSpace)
            }) {
                budget.mark_last_skipped();
                preflight.skip_disk = true;
                preflight.disk_test_size_mb = 0;
                if let Some(reason) = result.as_ref().and_then(|disk| disk.skipped_reason.as_deref()) {
                    preflight.notes.push(format!("Skipping disk test: {reason}"));
                }
            }
            let mut result = result.unwrap_or_else(|| disk_unavailable(0, stage_failure(&budget, "Disk")));
            if budget.last_state() == Some(StageState::BudgetCapped) {
                result.unavailable_reason = Some(UnavailReason::BudgetExceeded);
            }
            if let Some(profile) = &mut result.adaptive_profile {
                if profile.space_limited && profile.actual_mib < preflight.disk_test_size_mb {
                    preflight.notes.push(format!(
                        "Limited disk space during preparation: reduced {} MiB to {} MiB",
                        preflight.disk_test_size_mb, profile.actual_mib,
                    ));
                    preflight.disk_test_size_mb = profile.actual_mib;
                }
                profile.low_ram_scaled_from_mib = low_ram_scaled_from_mib;
                profile.adaptive_downscaled |= low_ram_scaled_from_mib.is_some();
            }
            result
        })
    } else {
        budget.record("disk", StageState::Skipped, disk_t0.elapsed());
        disk_unavailable(0, "No writable disk workspace".into())
    };
    let disk_ms = disk_t0.elapsed().as_millis() as u64;

    if yabs_bench::cmd::abort_signal().is_some() {
        return RunOutcome::BeforeCommit(ExitCode::FAILURE);
    }

    // Phase 5: Network
    let net_t0 = Instant::now();
    let local_stack = (!host_unavailable && (audit || full || effective_net))
        .then(|| yabs_pal::network::observe(&fp.host));
    let mut net_res = if effective_net {
        progress("[5/5] Running bounded network probes...");
        budget
            .execute(
                "network",
                60,
                Work::Network(NetBenchConfig {
                    offline: false,
                    reduced: effective_reduce_net,
                    rtt_only,
                    ip_family,
                    dual_stack: local_stack.as_ref().is_some_and(|stack| stack.has_dual_stack()),
                    probe_timeout_ms: 3000,
                    iperf_secs: effective_iperf_secs,
                    iperf3_bin: resolved_tools.iperf3_bin.clone(),
                    manifest: manifest_source,
                    remote_manifest_url,
                }),
            )
            .unwrap_or_else(|| NetworkBenchResult {
                note: Some(stage_failure(&budget, "Network")),
                unverified: Some(true),
                ..Default::default()
            })
    } else {
        budget.record("network", StageState::Skipped, net_t0.elapsed());
        NetworkBenchResult {
            offline_skipped: true,
            ..Default::default()
        }
    };
    net_res.local_stack = local_stack;
    if let Some(note) = &resolved_tools.iperf3_note {
        net_res.note = Some(match net_res.note.take() {
            Some(previous) => format!("{}. {note}", previous.trim_end_matches('.')),
            None => note.clone(),
        });
    }
    let network_ms = net_t0.elapsed().as_millis() as u64;
    envelope.external_tools.extend(resolved_tools.executed(&budget.started_programs));

    if yabs_bench::cmd::abort_signal().is_some() {
        return RunOutcome::BeforeCommit(ExitCode::FAILURE);
    }

    let share_deadline = Instant::now() + budget.remaining();
    let mut report = ReportV1 {
        schema_version: REPORT_SCHEMA_VERSION.into(),
        tool_version: envelope.tool_version.clone(),
        suite_revision: SUITE_REVISION,
        envelope,
        system: fp,
        preflight,
        cpu: cpu_res,
        memory: mem_res,
        stability: tel_report.summary,
        telemetry_series,
        verdict: Default::default(),
        disk: disk_res,
        network: net_res,
        timings: StageTimings {
            preflight_ms,
            cpu_ms,
            memory_ms,
            disk_ms,
            network_ms,
            total_ms: 0,
            budget_capped: Some(
                budget
                    .stages
                    .iter()
                    .any(|s| s.state == StageState::BudgetCapped),
            ),
            stages: budget.stages,
        },
    };

    report.verdict = evaluate(&report);
    report.timings.total_ms = run_t0.elapsed().as_millis() as u64;
    emit_run_outputs(
        &report,
        &cwd,
        &disk_workdir,
        OutputOptions {
            full,
            redact_enabled,
            pure_json_stdout,
            json_out,
            no_json,
            html,
            html_out,
            no_html,
            md_out,
            no_md,
            view: if audit {
                TerminalView::Audit
            } else if simple {
                TerminalView::Simple
            } else {
                TerminalView::Auto
            },
            ascii,
            width,
            color,
            fail_on_downgrade,
            show_progress,
            share_mode,
            share_deadline,
            share_family: ip_family,
            custom_net_manifest: net_manifest.is_some(),
        },
    )
}

fn benchmark_reserve(cpu_window: u64, memory: bool, disk: bool, network: bool) -> Duration {
    // CPU warmups, idle sampling and worker/report overhead are outside the timed windows.
    let cpu_and_reporting = cpu_window + 4;
    // Reserve enough for memory to start sampling, the base disk pair, and one HTTP probe.
    Duration::from_secs(
        cpu_and_reporting + 6 * u64::from(memory) + 6 * u64::from(disk) + 8 * u64::from(network),
    )
}

fn note_low_ram_reduction(
    preflight: &mut PreflightPlan,
    available_bytes: Option<u64>,
    profile_flag: &str,
    cpu_secs: Option<u64>,
    disk_mib: Option<u64>,
) {
    let Some(available) = available_bytes else { return };
    let targets: Vec<_> = [
        cpu_secs.map(|secs| format!("{secs}s CPU")),
        disk_mib.map(|mib| format!("{mib} MiB disk")),
    ].into_iter().flatten().collect();
    if !targets.is_empty() {
        let mib = available as f64 / (1024.0 * 1024.0);
        preflight.notes.push(format!(
            "Low available RAM ({mib:.1} MiB): scaled {profile_flag} workload to {}",
            targets.join(" and "),
        ));
    }
}

fn stage_failure(budget: &Budget, subsystem: &str) -> String {
    if budget.last_state() == Some(StageState::BudgetCapped) {
        format!("{subsystem} wall-clock budget reached")
    } else {
        format!("{subsystem} worker did not complete")
    }
}

fn unmeasured_cpu() -> (CpuBenchResult, yabs_telemetry::stats::TelemetryReport) {
    let cpu = CpuBenchResult {
        engine: "unavailable".into(),
        score_label: "N/A".into(),
        ..Default::default()
    };
    (cpu, summarize(Vec::new(), false, Metric::default(), false))
}

fn posix_ascii_locale() -> bool {
    ["LC_ALL", "LC_CTYPE", "LANG"]
        .into_iter()
        .filter_map(std::env::var_os)
        .find(|locale| !locale.is_empty())
        .is_some_and(|locale| locale == "C" || locale == "POSIX")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::native_cpu_windows;
    use crate::stage::{disk_probe_window, disk_stage_window};
    use std::time::Duration;

    #[test]
    fn soak_disk_budget_leaves_the_existing_probe_and_normal_cap_unchanged() {
        let probe = disk_probe_window(Duration::ZERO, true);
        assert_eq!(probe, Duration::from_millis(500));
        assert_eq!(disk_stage_window(probe, true), Duration::from_millis(59_500));
        assert_eq!(disk_stage_window(probe, false), Duration::from_millis(24_500));
    }

    #[test]
    fn iperf_install_reserves_actual_cpu_windows_and_enabled_stages() {
        let (single, multi) = native_cpu_windows(true, false, None);
        let all_stages = benchmark_reserve(single + multi, true, true, true);
        assert!(Duration::from_secs(45).saturating_sub(all_stages) < Duration::from_secs(10));
        assert!(Duration::from_secs(240).saturating_sub(all_stages) > Duration::from_secs(60));

        let (single, multi) = native_cpu_windows(true, false, Some(2));
        let network_only = benchmark_reserve(single + multi, false, false, true);
        assert_eq!(network_only, Duration::from_secs(16));
        assert!(network_only < benchmark_reserve(single + multi, true, true, true));
    }

    #[test]
    fn ion_full_preflight_discloses_the_reduced_targets() {
        let mut system = SystemFingerprint::default();
        system.memory.effective_available_bytes = Some(260_151_706);
        system.storage.workdir_avail_bytes = 20 << 30;
        let mut preflight = yabs_pal::preflight::build_preflight_plan(&system);
        assert_eq!(preflight.cpu_engine, "native_lite");
        let (single, multi) = native_cpu_windows(true, preflight.degraded, None);
        let disk = disk_target_mib(true, preflight.degraded, None);
        note_low_ram_reduction(
            &mut preflight,
            system.memory.effective_available_bytes,
            "--full",
            Some(single + multi),
            Some(disk),
        );
        assert!(preflight.notes.iter().any(|note| note ==
            "Low available RAM (248.1 MiB): scaled --full workload to 8s CPU and 256 MiB disk"));
    }

    #[test]
    fn dedirock_low_ram_full_keeps_the_standard_disk_budget() {
        let mut system = SystemFingerprint::default();
        system.cpu.available_cpus = vec![0];
        system.memory.effective_available_bytes = Some(651 << 20);
        system.storage.workdir_avail_bytes = 20 << 30;
        let preflight = yabs_pal::preflight::build_preflight_plan(&system);
        assert!(preflight.degraded);
        assert_eq!(preflight.cpu_threads, 1);
        assert_eq!(native_cpu_windows(true, preflight.degraded, None), (2, 6));
        assert_eq!(disk_target_mib(true, preflight.degraded, None), 256);

        let budget = Budget::new(Instant::now() - Duration::from_secs(15), 240);
        let disk_window = disk_stage_window(Duration::ZERO, false).min(budget.remaining());
        assert_eq!(disk_window, Duration::from_secs(25));
        let probe = disk_probe_window(Duration::ZERO, false);
        assert_eq!(probe, Duration::from_millis(500));
        assert_eq!(disk_stage_window(probe, false), Duration::from_millis(24_500));
    }
}
