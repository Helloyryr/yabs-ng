use crate::cli::{format_run_profile, RunArgs};
use crate::commands::load_verified_manifest;
use crate::output::{emit_run_outputs, OutputOptions};
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;
use yabs_bench::cpu::{
    resolve_cpu_topology, run_cpu_benchmark, run_jitter_probe, CpuBenchConfig,
    NATIVE_OPS_PER_INDEX_PT,
};
use yabs_bench::disk::{run_disk_benchmark, DiskBenchConfig};
use yabs_bench::geekbench::{run_geekbench_with_telemetry, GeekbenchConfig};
use yabs_bench::mem::{run_memory_benchmark, MemBenchConfig};
use yabs_bench::net::{run_network_benchmark, IpFamily, NetBenchConfig};
use yabs_bench::tools::{resolve_external_tools, ToolResolveConfig};
use yabs_core::bench_model::{
    DiskBenchResult, DiskEngineTier, FullRunReport, MemoryBenchResult, NetworkNodeProbe, StageTimings, TelemetryPoint,
    REPORT_SCHEMA_VERSION, SUITE_REVISION,
};
use yabs_core::envelope::IsolationMode;
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::rating::ScoreScale;
use yabs_rating::{evaluate, RatingContext};
use yabs_report::terminal::TerminalView;
use yabs_telemetry::stats::summarize;

pub fn execute_run(args: RunArgs) -> ExitCode {
    let RunArgs {
        quick: _,
        full,
        simple,
        audit,
        ascii,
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

    let verified_manifest = match load_verified_manifest(&manifest, &manifest_sig, &pubkey) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("❌ Supply-chain manifest error: {e}");
            return ExitCode::from(4);
        }
    };

    yabs_bench::cmd::install_signal_handlers();

    let show_progress = !ascii && !pure_json_stdout && io::stderr().is_terminal();
    let progress = |msg: &str| {
        if show_progress {
            eprint!("\r\x1b[2K[yabs-ng] {msg}");
            let _ = io::stderr().flush();
        }
    };

    // Phase 1: Preflight & External Tool Resolution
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
    if gb.is_some() {
        envelope.isolation_mode = IsolationMode::SharedLightweight {
            reason: "Geekbench controls its own worker affinity".into(),
        };
    } else if isolate {
        envelope.isolation_mode = yabs_sys::affinity::plan_isolation(&fp.cpu.available_cpus, true);
    }
    let mut preflight = yabs_sys::preflight::build_preflight_plan(&fp);
    let (_, workload_cpus, workload_threads) =
        resolve_cpu_topology(&fp, &preflight, &envelope.isolation_mode);
    if let Some(note) = disk_dir_note {
        preflight.notes.push(note);
    }

    let resolved_tools = resolve_external_tools(&ToolResolveConfig {
        fetch_missing: fetch_tools,
        offline,
        allow_unverified: allow_unverified_download,
        manifest: verified_manifest.as_ref(),
        need_fio: !skip_disk && !preflight.skip_disk && !force_native_disk,
        need_iperf3: effective_net && !rtt_only,
    });
    envelope
        .external_tools
        .extend(resolved_tools.provenance.clone());
    preflight.notes.extend(resolved_tools.notes.clone());
    let preflight_ms = preflight_t0.elapsed().as_millis() as u64;

    // Phase 2: CPU Benchmark
    let cpu_t0 = Instant::now();
    let (cpu_res, tel_report, score_scale) = if let Some(gb_ver) = gb {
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
                let jitter = run_jitter_probe(seed, 10, &fp, &preflight, &envelope.isolation_mode);
                res.burst_score = jitter.burst_score;
                res.sustained_p50_score = jitter.sustained_p50_score;
                res.sustained_p95_floor_score = jitter.sustained_p95_floor_score;
                res.burst_to_sustained_decay_pct = jitter.burst_to_sustained_decay_pct;

                let probe = jitter.telemetry;
                let offset_ms = tel.samples.last().map_or(0, |sample| sample.elapsed_ms);
                tel.samples.extend(probe.samples.into_iter().map(|mut sample| {
                    sample.elapsed_ms += offset_ms;
                    sample
                }));
                res.telemetry_samples = tel.samples.len();
                let freq_drop = tel.summary.freq_drop_pct.max(probe.summary.freq_drop_pct);
                let mut tel = summarize(
                    tel.samples,
                    tel.summary.balloon_or_ksm_detected,
                    tel.observer_cpu_overhead_pct.max(probe.observer_cpu_overhead_pct),
                    tel.affinity_applied && probe.affinity_applied,
                );
                // Compare frequencies within each workload so the change from
                // Geekbench to the native probe cannot look like a frequency dip.
                tel.summary.freq_drop_pct = freq_drop;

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

    if envelope.isolation_mode.harness_cpu().is_some() && !tel_report.affinity_applied {
        envelope.isolation_mode = IsolationMode::SharedCoreBestEffort {
            reason: "CPU affinity could not be verified for every benchmark thread".into(),
        };
    }
    envelope.observer_cpu_overhead_pct = tel_report
        .observer_cpu_overhead_pct
        .map(|v| (v * 10_000.0).round() / 10_000.0);

    let telemetry_series: Vec<TelemetryPoint> = tel_report
        .samples
        .iter()
        .map(|s| TelemetryPoint {
            elapsed_ms: s.elapsed_ms,
            interval_us: s.interval_us,
            steal_pct: s.steal_pct.map(|v| (v * 10.0).round() / 10.0),
            ops_score: s
                .ops_per_sec()
                .map(|v| ((v / NATIVE_OPS_PER_INDEX_PT) * 10.0).round() / 10.0),
            avg_freq_mhz: s.avg_freq_mhz,
            cgroup_throttled_ms: s
                .cgroup_throttled_us
                .map(|us| (us as f64 / 10.0).round() / 100.0),
        })
        .collect();

    if let Some(sig) = yabs_bench::cmd::abort_signal() {
        if show_progress {
            eprint!("\r\x1b[2K");
            let _ = io::stderr().flush();
        }
        eprintln!("[yabs-ng] Interrupted by signal {sig}; temporary files cleaned up.");
        return ExitCode::from((128 + sig) as u8);
    }

    // Phase 3: Memory Bandwidth & Cache Latency
    let mem_t0 = Instant::now();
    let mem_res = if skip_mem {
        None
    } else if fp.memory.cgroup_limit_bytes.is_some() && fp.memory.effective_available_bytes.is_none() {
        Some(MemoryBenchResult {
            skipped_reason: Some("Memory headroom is unavailable for this cgroup limit".into()),
            ..Default::default()
        })
    } else {
        progress(&format!(
            "[3/5] [{profile_name}] Measuring memory bandwidth and working-set latency..."
        ));
        Some(run_memory_benchmark(&MemBenchConfig {
            seed,
            threads: workload_threads,
            workload_cpus: if matches!(envelope.isolation_mode, IsolationMode::StrictPinned { .. })
            {
                &workload_cpus
            } else {
                &[]
            },
            available_cpus: &fp.cpu.available_cpus,
            avail_mem_bytes: fp.memory.effective_available_bytes,
        }))
    };
    let memory_ms = mem_t0.elapsed().as_millis() as u64;

    if let Some(sig) = yabs_bench::cmd::abort_signal() {
        if show_progress {
            eprint!("\r\x1b[2K");
            let _ = io::stderr().flush();
        }
        eprintln!("[yabs-ng] Interrupted by signal {sig}; temporary files cleaned up.");
        return ExitCode::from((128 + sig) as u8);
    }

    // Phase 4: Disk I/O
    let disk_t0 = Instant::now();
    let disk_res = if skip_disk || preflight.skip_disk {
        DiskBenchResult {
            engine: "native-direct-rw".to_string(),
            queue_depth: "skipped".to_string(),
            effective_iodepth: 0,
            engine_tier: DiskEngineTier::Unknown,
            test_file_size_mb: 0,
            direct_io_requested: true,
            direct_io_effective: false,
            psi_io_some_pct: Metric::Unavailable(UnavailReason::NotApplicable),
            skipped_reason: Some(if skip_disk {
                "skipped by --skip-disk".to_string()
            } else {
                "skipped by preflight storage guard".to_string()
            }),
            blocks: Vec::new(),
            latency_4k: Vec::new(),
        }
    } else {
        let requested_mb = disk_mb.unwrap_or(preflight.disk_test_size_mb).max(4);
        let free_mib = fp.storage.workdir_avail_bytes / (1024 * 1024);
        let size_mb = if free_mib > 256 {
            requested_mb.min(free_mib - 256)
        } else {
            requested_mb.min(preflight.disk_test_size_mb)
        };
        if size_mb != requested_mb {
            preflight.notes.push(format!(
                "Disk test size reduced from {requested_mb} to {size_mb} MiB by the space guard"
            ));
        }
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

    if let Some(sig) = yabs_bench::cmd::abort_signal() {
        if show_progress {
            eprint!("\r\x1b[2K");
            let _ = io::stderr().flush();
        }
        eprintln!("[yabs-ng] Interrupted by signal {sig}; temporary files cleaned up.");
        return ExitCode::from((128 + sig) as u8);
    }

    // Phase 5: Network
    let net_t0 = Instant::now();
    let ip_family = if ipv6 {
        IpFamily::Ipv6Only
    } else if ipv4 {
        IpFamily::Ipv4Only
    } else {
        IpFamily::Auto
    };
    if !offline_net {
        let regions_lbl = if effective_reduce_net {
            "3 regions"
        } else {
            "5 regions"
        };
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

    if let Some(sig) = yabs_bench::cmd::abort_signal() {
        if show_progress {
            eprint!("\r\x1b[2K");
            let _ = io::stderr().flush();
        }
        eprintln!("[yabs-ng] Interrupted by signal {sig}; temporary files cleaned up.");
        return ExitCode::from((128 + sig) as u8);
    }

    // Rating Evaluation
    let disk_4k = disk_res
        .blocks
        .iter()
        .find(|block| block.block_size == "4K");
    let disk_1m_bw_mbps = disk_res
        .blocks
        .iter()
        .find(|b| b.block_size == "1M")
        .map(|b| (b.read_bw_mbps + b.write_bw_mbps) / 2.0);
    let disk_low_queue_p99_ms = disk_res
        .latency_4k
        .iter()
        .map(|probe| probe.p99_ms)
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
    let mem_comparable = mem_ok.filter(|mem| mem.l3_bypassed == Some(true));
    let host_observed = fp.virt.layers.as_ref().is_some_and(|layers| {
        layers.hypervisor.value() == Some(yabs_core::model::HypervisorKind::NoneDetected)
    });
    let comparable_dram = mem_comparable.and_then(|mem| {
        let verifies_backing = mem.method.as_ref().is_some_and(|method| {
            method.latency.iter().any(|sample| {
                sample.region == Some(yabs_core::bench_model::MemoryRegion::Dram)
                    && sample.stable_pmd_bytes().is_some_and(|covered| covered >= sample.working_set_bytes)
            })
        });
        if host_observed || verifies_backing { mem.dram_lat_ns } else { None }
    });

    let verdict = evaluate(&RatingContext {
        scale: score_scale,
        single_score: cpu_res.single_core_score,
        telemetry: &tel_report.summary,
        has_avx2: fp.arch != "x86_64" || fp.cpu.avx2_supported,
        is_shared_low_core: fp.cpu.available_cpus.len() <= 7
            && !matches!(envelope.isolation_mode, IsolationMode::StrictPinned { .. }),
        cpu_cores: fp.cpu.available_cpus.len().max(1),
        mem_avail_gib: fp.memory.effective_available_bytes.unwrap_or(0) as f64 / (1024.0 * 1024.0 * 1024.0),
        mem_threads: mem_ok.map(|m| m.threads_used).unwrap_or(1),
        mem_copy_gbps: mem_comparable.map(|m| m.seq_copy_gbps),
        mem_dram_lat_ns: comparable_dram,
        mem_measurement_incomplete: mem_res.is_some() && mem_comparable.is_none(),
        total_disk_gib: fp.storage.total_local_disk_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
        disk_4k_iops: disk_4k.map(|b| b.read_iops + b.write_iops),
        disk_low_queue_p99_ms: disk_low_queue_p99_ms,
        disk_1m_bw_mbps,
        disk_effective_iodepth: disk_res.effective_iodepth,
        disk_direct_io_effective: disk_res.direct_io_effective,
        disk_psi_io_pct: disk_res.psi_io_some_pct.value(),
        disk_skipped: skip_disk || preflight.skip_disk,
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

    emit_run_outputs(
        &mut report,
        &cwd,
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
            color,
            fail_on_downgrade,
            show_progress,
        },
    )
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

fn count_net_node_issues(nodes: &[NetworkNodeProbe], iperf3_used: bool) -> (usize, usize) {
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
    fn counts_net_node_issues_correctly_for_rtt_only_and_iperf3() {
        let mk = |reachable: bool, send: Option<f64>, recv: Option<f64>| NetworkNodeProbe {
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
