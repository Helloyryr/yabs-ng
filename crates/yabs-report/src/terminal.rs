use crate::format::{
    format_bw_mbps, format_bytes, format_duration_ms, format_iops, format_lat_ms, format_net_mbps,
    render_sparkline, short_hash,
};
use std::fmt::Write;
use yabs_core::bench_model::FullRunReport;
use yabs_core::envelope::IsolationMode;

const MAX_LINE_WIDTH: usize = 78;

fn write_banner_line(out: &mut String, content: &str) {
    let inner_width = MAX_LINE_WIDTH - 2;
    let content_chars = content.chars().count();
    let pad = inner_width.saturating_sub(content_chars);
    let _ = writeln!(out, "│{content}{}│", " ".repeat(pad));
}

fn write_wrapped(out: &mut String, prefix: &str, indent: &str, text: &str) {
    let first_avail = MAX_LINE_WIDTH.saturating_sub(prefix.chars().count()).max(20);
    let cont_avail = MAX_LINE_WIDTH.saturating_sub(indent.chars().count()).max(20);

    let mut current = String::new();
    let mut is_first = true;

    for word in text.split_whitespace() {
        let limit = if is_first { first_avail } else { cont_avail };
        let needed = if current.is_empty() {
            word.chars().count()
        } else {
            current.chars().count() + 1 + word.chars().count()
        };

        if !current.is_empty() && needed > limit {
            let pfx = if is_first { prefix } else { indent };
            let _ = writeln!(out, "{pfx}{current}");
            current.clear();
            is_first = false;
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }

    let pfx = if is_first { prefix } else { indent };
    let _ = writeln!(out, "{pfx}{current}");
}

pub fn render_terminal(report: &FullRunReport, artifacts: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(4096);
    let env = &report.envelope;
    let sys = &report.system;
    let cpu = &report.cpu;
    let st = &report.stability;

    let uploaded = cpu.engine.contains("--upload") || cpu.result_url.is_some();
    let mode_str = if report.network.offline_skipped {
        if uploaded {
            "Local-GB (GB-Upload)"
        } else {
            "Offline-First (No-Upload)"
        }
    } else if report.network.iperf3_used {
        if uploaded {
            "Net-iperf3 (GB-Upload)"
        } else {
            "Net-iperf3 (No-Upload)"
        }
    } else if uploaded {
        "Net-RTT (GB-Upload)"
    } else {
        "Net-RTT (No-Upload)"
    };
    let privacy_str = if env.redacted { "Redacted" } else { "Unredacted" };

    let border = "─".repeat(MAX_LINE_WIDTH - 2);
    let _ = writeln!(out, "╭{border}╮");
    write_banner_line(
        &mut out,
        &format!(
            "  YABS-NG v{:<7} · Deterministic Linux Performance Instrument",
            env.tool_version
        ),
    );
    write_banner_line(
        &mut out,
        &format!(
            "  Mode: {:<25} │ Privacy: {:<10} │ Seed: {:#010x}",
            mode_str, privacy_str, env.prng_seed
        ),
    );
    let _ = writeln!(out, "╰{border}╯");
    let _ = writeln!(out);

    // 1. MEASUREMENT ENVELOPE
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
        IsolationMode::SharedCoreBestEffort { .. } => "SharedCoreBestEffort (1 vCPU)".to_string(),
    };

    let quota_str = match env.cgroup_cpu_quota {
        Some(q) => format!("{:.2} vCPU", q),
        None => "unlimited".to_string(),
    };
    let mem_lim = match env.cgroup_mem_limit_bytes {
        Some(b) => format_bytes(b),
        None => "unlimited".to_string(),
    };
    let oversell_tag = if sys.virt.oversell_signals.is_empty() {
        String::new()
    } else {
        format!(" [{}]", sys.virt.oversell_signals.join(", "))
    };
    let ip_display = sys.host.primary_ip.as_deref().unwrap_or("offline/none");
    let mit_display = if sys.cpu.mitigations_summary.is_empty() {
        env.cpu_mitigations_hash.as_str()
    } else {
        sys.cpu.mitigations_summary.as_str()
    };

    let _ = writeln!(out, "▸ MEASUREMENT ENVELOPE (Reproducibility Proof)");
    write_wrapped(
        &mut out,
        "  Binary SHA256 : ",
        "                  ",
        &format!("{} (Runtime Self-Hashed)", short_hash(&env.binary_sha256)),
    );
    write_wrapped(
        &mut out,
        "  Isolation     : ",
        "                  ",
        &format!("{} │ Overhead: {:.4}%", iso_desc, env.observer_cpu_overhead_pct),
    );
    write_wrapped(
        &mut out,
        "  Kernel / OS   : ",
        "                  ",
        &format!("{} ({}) │ {}", sys.kernel_release, sys.arch, sys.distro),
    );
    write_wrapped(
        &mut out,
        "  Cgroup Quota  : ",
        "                  ",
        &format!(
            "CPU {} (cpuset {}) │ Mem {} (Avail {})",
            quota_str,
            env.cpuset_effective,
            mem_lim,
            format_bytes(sys.memory.effective_available_bytes)
        ),
    );
    write_wrapped(
        &mut out,
        "  Governor/NUMA : ",
        "                  ",
        &format!("{} │ NUMA {:?}", env.scaling_governor, env.numa_nodes),
    );
    write_wrapped(&mut out, "  Mitigations   : ", "                  ", mit_display);
    write_wrapped(
        &mut out,
        "  Host / Virt   : ",
        "                  ",
        &format!(
            "{} │ {} │ {}{}",
            sys.host.hostname, ip_display, sys.virt.hypervisor, oversell_tag
        ),
    );
    if !env.external_tools.is_empty() {
        let tools_summary: Vec<String> = env
            .external_tools
            .iter()
            .map(|t| {
                let tag = if t.verified { "verified" } else { "unpinned" };
                format!("{} ({tag}, {})", t.name, short_hash(&t.sha256))
            })
            .collect();
        write_wrapped(
            &mut out,
            "  External Bins : ",
            "                  ",
            &tools_summary.join(" │ "),
        );
    }
    for note in &report.preflight.notes {
        write_wrapped(
            &mut out,
            "  Preflight     : ",
            "                  ",
            &format!("[!] {note}"),
        );
    }
    let _ = writeln!(out);

    // 2. CPU & STABILITY TELEMETRY
    let steals: Vec<f32> = report.telemetry_series.iter().map(|p| p.steal_pct).collect();
    let spark = render_sparkline(&steals, 16);
    let flag_mark = |b: bool| if b { "✔" } else { "✖" };

    let suite_desc = if cpu.score_label.starts_with("Geekbench") {
        format!("Official {}", cpu.score_label)
    } else {
        "Seeded Deterministic Suite".to_string()
    };
    let _ = writeln!(
        out,
        "▸ CPU BENCHMARK & STABILITY TELEMETRY ({} {})",
        format_duration_ms(cpu.duration_secs * 1000),
        suite_desc
    );
    write_wrapped(
        &mut out,
        "  Processor     : ",
        "                  ",
        &format!(
            "{} ({} logical) │ AES {} │ AVX2 {} │ AVX-512 {}",
            sys.cpu.model_name,
            sys.cpu.logical_cores,
            flag_mark(sys.cpu.aes_supported),
            flag_mark(sys.cpu.avx2_supported),
            flag_mark(sys.cpu.avx512_supported)
        ),
    );
    write_wrapped(
        &mut out,
        "  Score         : ",
        "                  ",
        &format!(
            "Single-Core {:.1} │ Multi-Core {:.1} ({}T) [{}]",
            cpu.single_core_score, cpu.multi_core_score, cpu.threads_used, cpu.score_label
        ),
    );
    if cpu.burst_score > 0.0 {
        let decay_label = if cpu.burst_to_sustained_decay_pct < 0.05 {
            "0.0% decay".to_string()
        } else {
            format!("-{:.1}% decay", cpu.burst_to_sustained_decay_pct)
        };
        write_wrapped(
            &mut out,
            "  Burst vs Sust : ",
            "                  ",
            &format!(
                "{:.1} -> P50 {:.1} │ P95-Floor {:.1} ({})",
                cpu.burst_score, cpu.sustained_p50_score, cpu.sustained_p95_floor_score, decay_label
            ),
        );
    }
    if let Some(url) = &cpu.result_url {
        write_wrapped(&mut out, "  Result URL    : ", "                  ", url);
    }
    write_wrapped(
        &mut out,
        "  %Steal (1Hz)  : ",
        "                  ",
        &format!(
            "{}  Avg {:.1}% │ P95 {:.1}% │ {:.1}% time > 5%",
            spark, st.avg_steal_pct, st.p95_steal_pct, st.steal_over_5_time_pct
        ),
    );
    write_wrapped(
        &mut out,
        "  Throttling    : ",
        "                  ",
        &format!(
            "cgroup {:.1}% │ CPU PSI {:.1}% │ Mem PSI {:.1}% │ Freq drop {:.1}%",
            st.cgroup_throttled_pct, st.psi_cpu_some_pct, st.psi_mem_some_pct, st.freq_drop_pct
        ),
    );
    let _ = writeln!(out);

    // VERDICT PANEL
    let _ = writeln!(out, "  ┌──────────────────────────────────────────────────────────────────────────");
    write_wrapped(&mut out, "  │ VERDICT : ", "  │           ", &report.verdict.final_title);
    write_wrapped(&mut out, "  │ Tier    : ", "  │           ", &report.verdict.tier_name);
    for (i, w) in report.verdict.warnings.iter().enumerate() {
        let pfx = format!("  │ Alert {}: ", i + 1);
        write_wrapped(&mut out, &pfx, "  │           ", w);
    }
    write_wrapped(&mut out, "  │ Advice  : ", "  │           ", &report.verdict.recommended_uses);
    let _ = writeln!(out, "  └──────────────────────────────────────────────────────────────────────────");
    let _ = writeln!(out);

    // 3. DISK I/O
    let direct_label = if report.disk.direct_io_effective {
        "Direct-IO ON"
    } else {
        "Buffered fallback"
    };
    write_wrapped(
        &mut out,
        "▸ DISK I/O: ",
        "            ",
        &format!(
            "{} │ {} │ {} MiB │ {} │ PSI I/O {:.1}%",
            report.disk.engine,
            report.disk.queue_depth,
            report.disk.test_file_size_mb,
            direct_label,
            report.disk.psi_io_some_pct
        ),
    );
    if let Some(reason) = &report.disk.skipped_reason {
        let _ = writeln!(out, "  Skipped: {}", reason);
    } else if report.disk.blocks.is_empty() {
        let _ = writeln!(out, "  No disk results recorded.");
    } else {
        let _ = writeln!(
            out,
            "  {:<5} │ {:<20} │ {:<20} │ {:>9} │ {:>9}",
            "Block", "Read BW (IOPS)", "Write BW (IOPS)", "P50 Lat", "P99 Lat"
        );
        let _ = writeln!(
            out,
            "  ──────┼──────────────────────┼──────────────────────┼───────────┼──────────"
        );
        for b in &report.disk.blocks {
            let r_col = format!("{} ({})", format_bw_mbps(b.read_bw_mbps), format_iops(b.read_iops));
            let w_col = format!("{} ({})", format_bw_mbps(b.write_bw_mbps), format_iops(b.write_iops));
            let _ = writeln!(
                out,
                "  {:<5} │ {:<20} │ {:<20} │ {:>9} │ {:>9}",
                b.block_size,
                r_col,
                w_col,
                format_lat_ms(b.latency_p50_ms),
                format_lat_ms(b.latency_p99_ms)
            );
        }
    }
    let _ = writeln!(out);

    // 4. NETWORK
    if report.network.offline_skipped {
        let _ = writeln!(
            out,
            "▸ NETWORK (Skipped in offline mode; pass --net to enable failover + iperf3)"
        );
    } else if report.network.iperf3_used {
        let _ = writeln!(out, "▸ NETWORK THROUGHPUT (Failover Probe + iperf3 -P 8 IPv4)");
        let _ = writeln!(
            out,
            "  {:<7} │ {:<9} │ {:>10} │ {:>10} │ {:>5} │ {:>8} │ {}",
            "Region", "Provider", "Send", "Recv", "Retr", "RTT", "Status"
        );
        let _ = writeln!(
            out,
            "  ────────┼───────────┼────────────┼────────────┼───────┼──────────┼─────────"
        );
        for n in &report.network.nodes {
            let rtt = n.rtt_ms.map(|v| format!("{v:.1} ms")).unwrap_or_else(|| "--".to_string());
            let retr = n
                .retransmits
                .map(|v| {
                    if v >= 100_000 {
                        format!("{:.1}k", v as f64 / 1000.0)
                    } else {
                        v.to_string()
                    }
                })
                .unwrap_or_else(|| "--".to_string());
            let _ = writeln!(
                out,
                "  {:<7} │ {:<9} │ {:>10} │ {:>10} │ {:>5} │ {:>8} │ {}",
                n.region,
                n.provider,
                format_net_mbps(n.send_mbps),
                format_net_mbps(n.recv_mbps),
                retr,
                rtt,
                n.status
            );
        }
    } else {
        let _ = writeln!(out, "▸ NETWORK FAILOVER PROBE (Concurrent TCP Health + Regional Failover)");
        if let Some(note) = &report.network.note {
            write_wrapped(&mut out, "  Note: ", "        ", note);
        }
        let _ = writeln!(
            out,
            "  {:<8} │ {:<10} │ {:<30} │ {:>8} │ {}",
            "Region", "Provider", "Endpoint", "TCP RTT", "Status"
        );
        let _ = writeln!(
            out,
            "  ─────────┼────────────┼────────────────────────────────┼──────────┼──────────"
        );
        for n in &report.network.nodes {
            let rtt = n.rtt_ms.map(|v| format!("{v:.1} ms")).unwrap_or_else(|| "--".to_string());
            let _ = writeln!(
                out,
                "  {:<8} │ {:<10} │ {:<30} │ {:>8} │ {}",
                n.region, n.provider, n.host, rtt, n.status
            );
        }
    }

    // 5. EXECUTION TIMING
    if report.timings.total_ms > 0 {
        let t = &report.timings;
        let disk_t = if report.disk.skipped_reason.is_some() {
            "skipped".to_string()
        } else {
            format_duration_ms(t.disk_ms)
        };
        let net_t = if report.network.offline_skipped {
            "skipped".to_string()
        } else {
            format_duration_ms(t.network_ms)
        };
        let _ = writeln!(out);
        let _ = writeln!(out, "▸ EXECUTION TIMING");
        write_wrapped(
            &mut out,
            "  ",
            "  ",
            &format!(
                "Total {} │ Preflight {} │ CPU {} │ Disk {} │ Net {}",
                format_duration_ms(t.total_ms),
                format_duration_ms(t.preflight_ms),
                format_duration_ms(t.cpu_ms),
                disk_t,
                net_t
            ),
        );
    }

    if !artifacts.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "▸ ARTIFACTS GENERATED");
        for (kind, path) in artifacts {
            let pfx = format!("  • {:<16} : ", kind);
            write_wrapped(&mut out, &pfx, "                       ", path);
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_lines_are_exact_78_columns() {
        let mut s = String::new();
        let border = "─".repeat(MAX_LINE_WIDTH - 2);
        let _ = writeln!(s, "╭{border}╮");
        write_banner_line(&mut s, "  YABS-NG v0.3.2   · Deterministic Linux Performance Instrument");
        write_banner_line(&mut s, "  Mode: Net-iperf3 (GB-Upload)    │ Privacy: Redacted   │ Seed: 0x59414253");
        let _ = writeln!(s, "╰{border}╯");
        for line in s.lines() {
            assert_eq!(line.chars().count(), MAX_LINE_WIDTH, "bad width: {line}");
        }
    }

    #[test]
    fn wrapped_lines_stay_within_78_cols() {
        let mut s = String::new();
        write_wrapped(
            &mut s,
            "  Preflight     : ",
            "                  ",
            "[!] Effective available RAM/cgroup quota (1395 MiB) < 1536 MiB; degraded to lite mode (threads=1, disk=256 MiB)",
        );
        assert!(s.lines().count() >= 2);
        for line in s.lines() {
            assert!(line.chars().count() <= MAX_LINE_WIDTH, "line too wide: {line}");
        }
    }
}
