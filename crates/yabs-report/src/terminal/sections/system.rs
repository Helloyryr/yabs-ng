use crate::format::{format_bytes, format_host_ip_display, format_metric, short_hash};
use crate::terminal::primitives::{
    build_banner_title_line, style_profile_badge, wrap_ansi_text, write_banner_line, write_kv_plain,
    write_kv_segments, write_section_header,
};
use crate::terminal::RenderCtx;
use std::fmt::Write;
use yabs_core::bench_model::FullRunReport;
use yabs_core::envelope::IsolationMode;
use yabs_core::rating::HealthStatus;

pub(crate) fn render_banner(out: &mut String, report: &FullRunReport, ctx: &RenderCtx) {
    let width = ctx.width;
    let compact = ctx.compact;
    let st = ctx.st;
    let sep = ctx.sep.as_str();
    let run_profile = ctx.run_profile.as_str();
    let ts_banner = ctx.ts_banner.as_str();
    let uploaded = ctx.uploaded;
    let mode_str = ctx.mode_str;
    let privacy_str = ctx.privacy_str;
    let env = &report.envelope;

    // TOP BANNER (standard closed box vs narrow compact header)
    if compact {
        let rule = st.dim(&"─".repeat(width));
        let _ = writeln!(out, "{rule}");
        let badge = style_profile_badge(st, &run_profile);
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
                st.dim(&ts_banner)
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
        let meta = format!(
            "{} {} {} {} {} {} {}",
            st.dim("Mode:"),
            mode_styled,
            st.dim("·"),
            st.dim("Privacy:"),
            priv_styled,
            st.dim("·"),
            st.dim(&format!("Seed {:#010x}", env.prng_seed))
        );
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
            &run_profile,
            &ts_banner,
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
        let meta_line = format!(
            "  {} {}{}{} {}{}{} {}",
            st.dim("Mode:"),
            mode_styled,
            sep,
            st.dim("Privacy:"),
            priv_styled,
            sep,
            st.dim("Seed:"),
            st.dim(&format!("{:#010x}", env.prng_seed))
        );
        write_banner_line(out, width, st, &meta_line);
        let _ = writeln!(out, "{}", st.dim(&format!("╰{border}╯")));
        let _ = writeln!(out);
    }
}

pub(crate) fn render_system_or_envelope(out: &mut String, report: &FullRunReport, ctx: &RenderCtx) {
    let width = ctx.width;
    let compact = ctx.compact;
    let full_audit = ctx.full_audit;
    let st = ctx.st;
    let sep = ctx.sep.as_str();
    let env = &report.envelope;
    let sys = &report.system;
    let tel = &report.stability;

    // 1. SYSTEM SUMMARY (Quick) vs FULL MEASUREMENT ENVELOPE (Full)
    let ip_display = format_host_ip_display(&sys.host);
    let mit_display = if sys.cpu.mitigations_summary.is_empty() {
        env.cpu_mitigations_hash.as_str()
    } else {
        sys.cpu.mitigations_summary.as_str()
    };
    let mem_pressure_active = tel.psi_mem_some_pct.value().is_some_and(|v| v > 2.0)
        || report.verdict.scorecard.memory.health == HealthStatus::Warn;

    if full_audit {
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
            Some(q) => format!("{:.2} vCPU", q),
            None => "unlimited".to_string(),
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
            &format!("{} (Runtime Self-Hashed)", short_hash(&env.binary_sha256)),
            |s| st.dim(s),
        );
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
        write_kv_segments(
            out,
            width,
            compact,
            st,
            "Cgroup Quota ",
            &[
                format!("CPU {} (cpuset {})", quota_str, env.cpuset_effective),
                format!(
                    "Mem {} (Avail {})",
                    mem_lim,
                    st.cyan(&format_bytes(sys.memory.effective_available_bytes))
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
        write_kv_plain(out, width, compact, st, "Mitigations  ", mit_display, |s| {
            if s.contains("0 vuln") {
                st.green(s)
            } else if s.contains("vuln") {
                st.yellow(s)
            } else {
                st.dim(s)
            }
        });

        let virt_display = if sys.virt.oversell_signals.is_empty() {
            sys.virt.hypervisor.clone()
        } else {
            let compact_sigs: Vec<&str> = sys
                .virt
                .oversell_signals
                .iter()
                .map(|s| match s.as_str() {
                    "virtio_balloon active" => "balloon",
                    "KSM enabled" => "KSM",
                    other => other,
                })
                .collect();
            let sig = format!("[{}]", compact_sigs.join(", "));
            let sig_styled = if mem_pressure_active {
                st.yellow(&sig)
            } else {
                st.dim(&sig)
            };
            format!("{} {sig_styled}", sys.virt.hypervisor)
        };
        let host_segs = vec![
            st.dim(&sys.host.hostname),
            st.magenta(&ip_display),
            virt_display,
        ];
        write_kv_segments(out, width, compact, st, "Host / Virt  ", &host_segs, sep);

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
    } else {
        // Quick mode: crisp 3–4 line SYSTEM overview so the whole report fits in one screenshot
        write_section_header(out, width, compact, st, "▸ SYSTEM");
        write_kv_segments(
            out,
            width,
            compact,
            st,
            "OS / Kernel  ",
            &[
                sys.distro.clone(),
                format!("{} ({})", sys.kernel_release, sys.arch),
            ],
            sep,
        );

        let mut host_segs = vec![st.magenta(&ip_display), sys.virt.hypervisor.clone()];
        if !sys.virt.oversell_signals.is_empty() && mem_pressure_active {
            host_segs.push(st.yellow(&format!("[{}]", sys.virt.oversell_signals.join(", "))));
        }
        write_kv_segments(out, width, compact, st, "Host / Virt  ", &host_segs, sep);

        let iso_short = match &env.isolation_mode {
            IsolationMode::StrictPinned { .. } => "StrictPinned",
            IsolationMode::LogicalSeparated { .. } => "LogicalSep",
            IsolationMode::SharedCoreBestEffort { .. } => "Best effort",
            IsolationMode::SharedLightweight { .. } => "SharedLightweight",
        };
        let mut res_segs = Vec::new();
        if let Some(q) = env.cgroup_cpu_quota {
            res_segs.push(format!("Quota {:.2} vCPU", q));
        }
        let ram_avail = format_bytes(sys.memory.effective_available_bytes);
        let ram_str = if let Some(lim) = env.cgroup_mem_limit_bytes {
            format!("RAM {} / {}", st.cyan(&ram_avail), format_bytes(lim))
        } else if sys.memory.total_bytes > 0 {
            format!(
                "RAM {} avail / {}",
                st.cyan(&ram_avail),
                format_bytes(sys.memory.total_bytes)
            )
        } else {
            format!("RAM {} avail", st.cyan(&ram_avail))
        };
        res_segs.push(ram_str);
        if sys.storage.total_local_disk_bytes > 0 {
            res_segs.push(format!("Disk {}", format_bytes(sys.storage.total_local_disk_bytes)));
        }
        res_segs.push(st.dim(iso_short));
        write_kv_segments(out, width, compact, st, "Resources    ", &res_segs, sep);

        if mit_display.contains("vuln") && !mit_display.contains("0 vuln") {
            write_kv_plain(out, width, compact, st, "Mitigations  ", mit_display, |s| {
                st.yellow(s)
            });
        }
    }

    for note in &report.preflight.notes {
        write_kv_plain(
            out,
            width,
            compact,
            st,
            "Preflight    ",
            &format!("[!] {note}"),
            |s| st.yellow(s),
        );
    }
    let _ = writeln!(out);
}
