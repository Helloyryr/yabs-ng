use crate::format::{format_bytes, format_host_ip_display, format_metric, short_hash, virt_controls, virt_environment};
use crate::terminal::primitives::{
    build_banner_title_line, style_profile_badge, wrap_ansi_text, write_banner_line, write_kv_plain,
    write_kv_segments, write_section_header,
};
use crate::terminal::RenderCtx;
use std::fmt::Write;
use yabs_core::bench_model::ReportV1;
use yabs_core::envelope::IsolationMode;

pub(crate) fn render_banner(out: &mut String, report: &ReportV1, ctx: &RenderCtx) {
    let width = ctx.width;
    let compact = ctx.compact;
    let st = ctx.st;
    let sep = ctx.sep.as_str();
    let mut audit_scope = String::new();
    if ctx.run_profile.starts_with("Full") && (report.timings.has_budget_cap() || report.disk_budget_capped()) {
        audit_scope = "Full · Capped".into();
    } else if let Some(geekbench) = report.cpu.effective_score_scale().geekbench_label() {
        audit_scope = if ctx.full_audit { format!("Audit · {geekbench}") } else { geekbench.into() };
    } else if ctx.full_audit && ctx.run_profile.starts_with("Full")
        && report.preflight.cpu_engine == "native_lite"
        && !report.disk.blocks.is_empty()
    {
        audit_scope = "Full · Low RAM".into();
    } else if ctx.full_audit {
        let memory_measured = report.memory.as_ref().is_some_and(|memory| memory.skipped_reason.is_none());
        let disk_measured = !report.disk.blocks.is_empty() || !report.disk.latency_4k.is_empty();
        if !memory_measured || !disk_measured {
            let mut modules = vec!["CPU"];
            if memory_measured {
                modules.push("Mem");
            }
            if disk_measured {
                modules.push("Disk");
            }
            if !report.network.offline_skipped {
                modules.push("Net");
            }
            let scope = if modules.len() == 1 { "CPU-Only".into() } else { modules.join(" + ") };
            audit_scope = format!("Audit · {scope}");
        } else if ctx.run_profile != "Full" {
            audit_scope = format!("Audit · {}", ctx.run_profile);
        }
    }
    let run_profile = if !audit_scope.is_empty() {
        &audit_scope
    } else if ctx.full_audit {
        ctx.run_profile.as_str()
    } else if report.memory.is_none() && report.verdict.scorecard.disk.health == yabs_core::rating::HealthStatus::Skip
        && report.network.offline_skipped {
        "CPU-Only"
    } else if ctx.run_profile.starts_with("Full") {
        "Standard"
    } else {
        "Quick"
    };
    let ts_banner = ctx.ts_banner.as_str();
    let uploaded = ctx.uploaded;
    let mode_str = ctx.mode_str;
    let privacy_str = ctx.privacy_str;
    let env = &report.envelope;

    // TOP BANNER (standard closed box vs narrow compact header)
    if compact {
        let rule = st.dim(&"─".repeat(width));
        let _ = writeln!(out, "{rule}");
        let badge = style_profile_badge(st, run_profile);
        let hdr = if ts_banner.is_empty() {
            format!(
                "{} {} {badge}",
                st.bold_cyan("YABS-NG"),
                st.bold(&format!("v{}", env.tool_version))
            )
        } else {
            format!(
                "{} {} {badge} {} {}",
                st.bold_cyan("YABS-NG"),
                st.bold(&format!("v{}", env.tool_version)),
                st.dim("·"),
                st.dim(ts_banner)
            )
        };
        for line in wrap_ansi_text(&hdr, width, width) {
            let _ = writeln!(out, "{line}");
        }
        let mode_styled = if uploaded {
            st.yellow(mode_str)
        } else {
            st.green(mode_str)
        };
        let priv_styled = if env.redacted {
            st.cyan(privacy_str)
        } else {
            st.yellow(privacy_str)
        };
        let mut meta = format!("{} {} · {} {}", st.dim("Mode:"), mode_styled, st.dim("Privacy:"), priv_styled);
        if ctx.full_audit {
            meta.push_str(&format!(" · Seed {:#010x}", env.prng_seed));
        }
        for line in wrap_ansi_text(&meta, width, width) {
            let _ = writeln!(out, "{line}");
        }
        let _ = writeln!(out, "{rule}");
        let _ = writeln!(out);
    } else {
        let border = "─".repeat(width - 2);
        let _ = writeln!(out, "{}", st.dim(&format!("╭{border}╮")));
        let title_line = build_banner_title_line(
            width - 2,
            st,
            &env.tool_version,
            run_profile,
            ts_banner,
        );
        write_banner_line(out, width, st, &title_line);

        let mode_styled = if uploaded {
            st.yellow(&format!("{:<25}", mode_str))
        } else {
            st.green(&format!("{:<25}", mode_str))
        };
        let priv_styled = if env.redacted {
            st.cyan(&format!("{:<10}", privacy_str))
        } else {
            st.yellow(&format!("{:<10}", privacy_str))
        };
        let mut meta_line = format!("  {} {}{}{} {}", st.dim("Mode:"), mode_styled, sep, st.dim("Privacy:"), priv_styled);
        if ctx.full_audit {
            meta_line.push_str(&format!("{sep}Seed: {:#010x}", env.prng_seed));
        }
        write_banner_line(out, width, st, &meta_line);
        let _ = writeln!(out, "{}", st.dim(&format!("╰{border}╯")));
        let _ = writeln!(out);
    }
}

pub(crate) fn render_envelope(out: &mut String, report: &ReportV1, ctx: &RenderCtx) {
    let width = ctx.width;
    let compact = ctx.compact;
    let st = ctx.st;
    let sep = ctx.sep.as_str();
    let env = &report.envelope;
    let sys = &report.system;

    // 1. SYSTEM SUMMARY (Quick) vs FULL MEASUREMENT ENVELOPE (Full)
    let ip_display = format_host_ip_display(&sys.host);
    let mit_display = if sys.cpu.mitigations_summary.is_empty() {
    env.cpu_mitigations_hash.as_str()
    } else {
    sys.cpu.mitigations_summary.as_str()
    };
    write_section_header(
        out,
        width,
        compact,
        st,
        "▸ MEASUREMENT ENVELOPE (Environment & Provenance)",
    );
    let iso_desc = match &env.isolation_mode {
        IsolationMode::StrictPinned {
            harness_cpu,
            workload_cpus,
        } => format!(
            "StrictPinned (Harness CPU {}, Workload {} cores)",
            harness_cpu,
            workload_cpus.len()
        ),
        IsolationMode::LogicalSeparated { harness_cpu } => {
            format!("LogicalSeparated (Harness CPU {})", harness_cpu)
        }
        IsolationMode::SharedCoreBestEffort { reason } => format!("Best effort ({reason})"),
        IsolationMode::SharedLightweight { reason } => format!("SharedLightweight ({reason})"),
    };
    let quota_str = match env.cgroup_cpu_quota {
        Some(q) => format!("CPU {q:.2} vCPU"),
        None if sys.virt.cpu_quota_unlimited() => "no CPU quota".to_string(),
        None => "CPU N/A (unverified quota)".to_string(),
    };
    let mem_lim = match env.cgroup_mem_limit_bytes {
        Some(b) => format_bytes(b),
        None => "unlimited".to_string(),
    };

    write_kv_plain(
        out,
        width,
        compact,
        st,
        "Binary SHA256",
        &env.binary_sha256,
        |s| st.dim(s),
    );
    for note in &report.preflight.notes {
        write_kv_plain(out, width, compact, st, "Preflight note", note, |value| st.dim(value));
    }
    write_kv_segments(
        out,
        width,
        compact,
        st,
        "Isolation    ",
        &[
            iso_desc,
            format!(
                "Overhead: {}",
                st.cyan(&format_metric(
                    env.observer_cpu_overhead_pct,
                    true,
                    |v| format!("{v:.4}%")
                ))
            ),
        ],
        sep,
    );
    write_kv_segments(
        out,
        width,
        compact,
        st,
        "Kernel / OS  ",
        &[
            format!("{} ({})", sys.kernel_release, sys.arch),
            sys.distro.clone(),
        ],
        sep,
    );
    let macos = sys.os.as_deref() == Some("macos");
    let available_ram = crate::format::format_available_memory(sys.memory.effective_available_bytes);
    if macos {
        write_kv_plain(out, width, compact, st, "Available RAM", &available_ram, |value| st.cyan(value));
        write_kv_plain(out, width, compact, st, "Linux telemetry",
            "N/A on macOS (cgroup, PSI, host steal, cpufreq, KSM, balloon)", |value| st.dim(value));
    } else {
    write_kv_segments(
        out,
        width,
        compact,
        st,
        "Cgroup Quota ",
        &[
            format!("{quota_str} (cpuset {})", env.cpuset_effective),
            format!(
                "Mem {} (Avail {})",
                mem_lim,
                st.cyan(&available_ram)
            ),
        ],
        sep,
    );
    write_kv_segments(
        out,
        width,
        compact,
        st,
        "Governor/NUMA",
        &[env.scaling_governor.clone(), format!("NUMA {:?}", env.numa_nodes)],
        sep,
    );
    }
    write_kv_plain(out, width, compact, st, "Mitigations  ", mit_display, |s| {
        if s.contains("0 vuln") {
            st.green(s)
        } else if s.contains("vuln") {
            st.yellow(s)
        } else {
            st.dim(s)
        }
    });

    let host_segs = [st.dim(&sys.host.hostname), st.magenta(&ip_display)];
    write_kv_segments(out, width, compact, st, "Host", &host_segs, sep);
    write_kv_segments(out, width, compact, st, "Report", &[
        format!("Schema {}", report.schema_version),
        format!("Suite revision {}", report.suite_revision),
        format!("Clocksource {}", format_metric(sys.clocksource.clone(), true, |value| value)),
    ], sep);
    let (available, unavailable): (Vec<_>, Vec<_>) = virt_environment(&sys.virt, true)
        .into_iter().partition(|(_, value)| {
            !value.starts_with("N/A") && value != "None detected" && value != "No hypervisor detected"
        });
    if !available.is_empty() {
        let values = available.into_iter().map(|(_, value)| value).collect::<Vec<_>>();
        write_kv_segments(out, width, compact, st, "Virt stack", &values, sep);
    }
    let controls = if macos { Vec::new() } else { virt_controls(&sys.virt) };
    for (label, value) in unavailable.into_iter().filter(|(label, _)| !macos || *label != "Containers").chain(controls) {
        write_kv_plain(out, width, compact, st, label, &value, |s| st.dim(s));
    }
    let mut unaffected = 0;
    let mut unknown = 0;
    for (name, status) in &sys.cpu.mitigations {
        let lower = status.trim().to_ascii_lowercase();
        if lower.starts_with("not affected") {
            unaffected += 1;
        } else if lower.starts_with("vulnerable") || lower.starts_with("mitigation") || lower.starts_with("mitigated") {
            write_kv_plain(out, width, compact, st, "Kernel mitigation", &format!("{name} · {status}"), |s| st.dim(s));
        } else {
            unknown += 1;
        }
    }
    for (label, count) in [("Not affected", unaffected), ("Other mitigations", unknown)] {
        if count > 0 {
            let text = format!("{count} {} (full list in JSON)", if count == 1 { "entry" } else { "entries" });
            write_kv_plain(out, width, compact, st, label, &text, |s| st.dim(s));
        }
    }

    if !env.external_tools.is_empty() {
        let tools_segs: Vec<String> = env
            .external_tools
            .iter()
            .map(|t| {
                let tag = if t.verified {
                    st.green("verified")
                } else {
                    st.yellow("unpinned")
                };
                format!("{} ({tag}, {})", t.name, st.dim(&short_hash(&t.sha256)))
            })
            .collect();
        write_kv_segments(
            out,
            width,
            compact,
            st,
            "External Bins",
            &tools_segs,
            sep,
        );
    }
    let _ = writeln!(out);
}
