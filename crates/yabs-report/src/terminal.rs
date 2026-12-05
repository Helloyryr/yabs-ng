use crate::format::{format_bw_mbps, format_bytes, format_iops, render_sparkline, short_hash};
use std::fmt::Write;
use yabs_core::bench_model::FullRunReport;
use yabs_core::envelope::IsolationMode;

const MAX_LINE_WIDTH: usize = 78;

/// 将超长文本按词边界折行，首行带 prefix，续行自动按 indent 缩进对齐，严格不超 78 列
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

/// Swiss-Watch 工业级终端渲染器（纯英文 + 78 列硬宽度约束，适配所有 SSH 终端）
pub fn render_terminal(report: &FullRunReport, artifacts: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(4096);
    let env = &report.envelope;
    let sys = &report.system;
    let cpu = &report.cpu;
    let st = &report.stability;

    let mode_str = if report.network.offline_skipped {
        "Offline-First (Zero-Upload)"
    } else {
        "Regional-Probe (Zero-Upload)"
    };
    let privacy_str = if env.redacted { "Redacted" } else { "Unredacted" };

    let _ = writeln!(out, "╭────────────────────────────────────────────────────────────────────────────╮");
    let _ = writeln!(
        out,
        "│  YABS-NG v{:<8} · Deterministic Linux Performance Instrument            │",
        env.tool_version
    );
    let _ = writeln!(
        out,
        "│  Mode: {:<28} │ Privacy: {:<10} │ Seed: {:#010x} │",
        mode_str, privacy_str, env.prng_seed
    );
    let _ = writeln!(out, "╰────────────────────────────────────────────────────────────────────────────╯");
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
        &format!(
            "{} │ NUMA {:?} │ Mitigations: {}",
            env.scaling_governor, env.numa_nodes, env.cpu_mitigations_hash
        ),
    );
    write_wrapped(
        &mut out,
        "  Host / Virt   : ",
        "                  ",
        &format!(
            "{} │ {} │ {}{}",
            sys.host.hostname, ip_display, sys.virt.hypervisor, oversell_tag
        ),
    );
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
    let spark = render_sparkline(&steals);
    let flag_mark = |b: bool| if b { "✔" } else { "✖" };

    let _ = writeln!(
        out,
        "▸ CPU BENCHMARK & STABILITY TELEMETRY ({}s Seeded Deterministic Suite)",
        cpu.duration_secs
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
        "  Calibrated    : ",
        "                  ",
        &format!(
            "Single-Core {:.1} pts (GB6-eq) │ Multi-Core {:.1} pts ({}T)",
            cpu.calibrated_single_score, cpu.calibrated_multi_score, cpu.threads_used
        ),
    );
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
            "{:.1} pts -> P50 {:.1} / P95 {:.1} ({})",
            cpu.burst_score, cpu.sustained_p50_score, cpu.sustained_p95_score, decay_label
        ),
    );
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

    // VERDICT PANEL (76 cols wide, wrapped cleanly inside)
    let _ = writeln!(out, "  ┌──────────────────────────────────────────────────────────────────────────");
    write_wrapped(&mut out, "  │ VERDICT : ", "  │           ", &report.verdict.final_title);
    write_wrapped(&mut out, "  │ Tier    : ", "  │           ", &report.verdict.tier_name);
    for (i, w) in report.verdict.warnings.iter().enumerate() {
        let pfx = format!("  │ Alert {}: ", i + 1);
        write_wrapped(&mut out, &pfx, "  │           ", w);
    }
    write_wrapped(&mut out, "  │ Fit For : ", "  │           ", &report.verdict.recommended_uses);
    let _ = writeln!(out, "  └──────────────────────────────────────────────────────────────────────────");
    let _ = writeln!(out);

    // 3. DISK I/O
    let direct_label = if report.disk.direct_io_effective {
        "Direct-IO ON"
    } else {
        "Buffered fallback"
    };
    let _ = writeln!(
        out,
        "▸ DISK I/O ({}, {} MiB, {})",
        report.disk.engine, report.disk.test_file_size_mb, direct_label
    );
    if let Some(reason) = &report.disk.skipped_reason {
        let _ = writeln!(out, "  Skipped: {}", reason);
    } else if report.disk.blocks.is_empty() {
        let _ = writeln!(out, "  No disk results recorded.");
    } else {
        let _ = writeln!(
            out,
            "  {:<5} │ {:<21} │ {:<21} │ {:>8} │ {:>8}",
            "Block", "Read BW (IOPS)", "Write BW (IOPS)", "P50 Lat", "P99 Lat"
        );
        let _ = writeln!(
            out,
            "  ──────┼───────────────────────┼───────────────────────┼──────────┼─────────"
        );
        for b in &report.disk.blocks {
            let r_col = format!("{} ({})", format_bw_mbps(b.read_bw_mbps), format_iops(b.read_iops));
            let w_col = format!("{} ({})", format_bw_mbps(b.write_bw_mbps), format_iops(b.write_iops));
            let _ = writeln!(
                out,
                "  {:<5} │ {:<21} │ {:<21} │ {:>5.2} ms │ {:>5.2} ms",
                b.block_size, r_col, w_col, b.latency_p50_ms, b.latency_p99_ms
            );
        }
    }
    let _ = writeln!(out);

    // 4. NETWORK
    if report.network.offline_skipped {
        let _ = writeln!(
            out,
            "▸ NETWORK FAILOVER PROBE (Skipped in offline mode; pass --net to enable)"
        );
    } else {
        let _ = writeln!(out, "▸ NETWORK FAILOVER PROBE (Concurrent TCP Health + Regional Failover)");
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
            let rtt = n
                .rtt_ms
                .map(|v| format!("{v:.1} ms"))
                .unwrap_or_else(|| "--".to_string());
            let _ = writeln!(
                out,
                "  {:<8} │ {:<10} │ {:<30} │ {:>8} │ {}",
                n.region, n.provider, n.host, rtt, n.status
            );
        }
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
