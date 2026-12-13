use crate::format::{format_bytes, format_host_ip_display, format_metric, load_average, profile_badge, ram_capacity, short_hash, uptime, virt_controls, virt_environment, workdir_capacity};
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
    let badge = profile_badge(report, &ctx.run_profile, ctx.full_audit);
    let run_profile = badge.as_str();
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
    if sys.os.as_deref() == Some("linux") && !env.redacted {
        write_kv_segments(
            out, width, compact, st, "DMI identity",
            &[
                format!("UUID {}", sys.host.product_uuid.as_deref().unwrap_or("N/A")),
                format!("Serial {}", sys.host.bios_serial.as_deref().unwrap_or("N/A")),
            ],
            sep,
        );
    }
    let available_ram = crate::format::format_available_memory(sys.memory.effective_available_bytes);
    let [total, available, swap] = ram_capacity(sys);
    write_kv_segments(out, width, compact, st, "Memory", &[
        format!("Total RAM {total}"), format!("Avail RAM {available}"), format!("Swap {swap}"),
    ], sep);
    let [total, available, filesystem] = workdir_capacity(sys);
    write_kv_segments(out, width, compact, st, "Disk workdir", &[
        format!("Total {total}"), format!("Avail {available}"), format!("FS {filesystem}"),
    ], sep);
    write_kv_segments(out, width, compact, st, "Uptime", &[
        uptime(sys), format!("Load (1/5/15m) {}", load_average(sys)),
    ], sep);
    if macos {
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
                "Mem {} (effective avail {})",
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
                let source = if t.name == "iperf3" { format!(", {}", t.source) } else { String::new() };
                format!("{} ({tag}{source}, {})", t.name, st.dim(&short_hash(&t.sha256)))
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
