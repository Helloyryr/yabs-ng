use crate::format::{format_bw_mbps, format_bytes, format_iops, render_sparkline, short_hash};
use std::fmt::Write;
use yabs_core::bench_model::FullRunReport;
use yabs_core::envelope::IsolationMode;

/// Swiss-Watch 工业级终端渲染器（纯 ASCII 框线 + 左引导竖线，杜绝中英文混排右框错位）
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

    let _ = writeln!(out, "╭──────────────────────────────────────────────────────────────────────────────╮");
    let _ = writeln!(
        out,
        "│  YABS-NG v{:<8} · Deterministic Linux Performance Instrument              │",
        env.tool_version
    );
    let _ = writeln!(
        out,
        "│  Mode: {:<28} │ Privacy: {:<10} │ Seed: {:#010x} │",
        mode_str, privacy_str, env.prng_seed
    );
    let _ = writeln!(out, "╰──────────────────────────────────────────────────────────────────────────────╯");
    let _ = writeln!(out);

    // 1. MEASUREMENT ENVELOPE
    let iso_desc = match &env.isolation_mode {
        IsolationMode::StrictPinned {
            harness_cpu,
            workload_cpus,
        } => format!(
            "StrictPinned (Harness -> CPU {}, Workload -> {} cores)",
            harness_cpu,
            workload_cpus.len()
        ),
        IsolationMode::LogicalSeparated { harness_cpu } => {
            format!("LogicalSeparated (Harness -> CPU {})", harness_cpu)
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
    let _ = writeln!(out, "  Binary SHA256 : {} (Runtime Self-Hashed)", short_hash(&env.binary_sha256));
    let _ = writeln!(
        out,
        "  Isolation     : {} │ Overhead: {:.4}%",
        iso_desc, env.observer_cpu_overhead_pct
    );
    let _ = writeln!(
        out,
        "  Kernel / OS   : {} ({}) │ {}",
        sys.kernel_release, sys.arch, sys.distro
    );
    let _ = writeln!(
        out,
        "  Cgroup Quota  : CPU {} (cpuset {}) │ Mem Limit {} (Eff Avail {})",
        quota_str,
        env.cpuset_effective,
        mem_lim,
        format_bytes(sys.memory.effective_available_bytes)
    );
    let _ = writeln!(
        out,
        "  Governor/NUMA : {} │ NUMA Nodes: {:?} │ Mitigations: {}",
        env.scaling_governor, env.numa_nodes, env.cpu_mitigations_hash
    );
    let _ = writeln!(
        out,
        "  Host / Virt   : {} │ {} │ {}{}",
        sys.host.hostname, ip_display, sys.virt.hypervisor, oversell_tag
    );
    if !report.preflight.notes.is_empty() {
        for note in &report.preflight.notes {
            let _ = writeln!(out, "  Preflight     : [!] {}", note);
        }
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
    let _ = writeln!(
        out,
        "  Processor     : {} ({} logical) │ AES {} │ AVX2 {} │ AVX-512 {}",
        sys.cpu.model_name,
        sys.cpu.logical_cores,
        flag_mark(sys.cpu.aes_supported),
        flag_mark(sys.cpu.avx2_supported),
        flag_mark(sys.cpu.avx512_supported)
    );
    let _ = writeln!(
        out,
        "  Calibrated    : Single-Core {:.1} pts (GB6-eq) │ Multi-Core {:.1} pts ({}T)",
        cpu.calibrated_single_score, cpu.calibrated_multi_score, cpu.threads_used
    );
    let decay_label = if cpu.burst_to_sustained_decay_pct < 0.05 {
        "0.0% decay".to_string()
    } else {
        format!("-{:.1}% decay", cpu.burst_to_sustained_decay_pct)
    };
    let _ = writeln!(
        out,
        "  Burst vs Sust : {:.1} pts -> P50 {:.1} / P95 {:.1} ({})",
        cpu.burst_score,
        cpu.sustained_p50_score,
        cpu.sustained_p95_score,
        decay_label
    );
    let _ = writeln!(
        out,
        "  %Steal (1Hz)  : {}  Avg {:.1}% │ P95 {:.1}% │ {:.1}% time > 5%",
        spark, st.avg_steal_pct, st.p95_steal_pct, st.steal_over_5_time_pct
    );
    let _ = writeln!(
        out,
        "  Throttling    : cgroup {:.1}% │ CPU PSI {:.1}% │ Mem PSI {:.1}% │ Freq drop {:.1}%",
        st.cgroup_throttled_pct, st.psi_cpu_some_pct, st.psi_mem_some_pct, st.freq_drop_pct
    );
    let _ = writeln!(out);

    // VERDICT PANEL (left-accent style avoids CJK right-edge misalignment)
    let _ = writeln!(out, "  ┌──────────────────────────────────────────────────────────────────────────");
    let _ = writeln!(out, "  │ VERDICT : {}", report.verdict.final_title);
    let _ = writeln!(out, "  │ Tier    : {}", report.verdict.tier_name);
    for (i, w) in report.verdict.warnings.iter().enumerate() {
        let _ = writeln!(out, "  │ Alert {}: {}", i + 1, w);
    }
    let _ = writeln!(out, "  │ Fit For : {}", report.verdict.recommended_uses);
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
            "  {:<5} │ {:<22} │ {:<22} │ {:>8} │ {:>8}",
            "Block", "Read BW (IOPS)", "Write BW (IOPS)", "P50 Lat", "P99 Lat"
        );
        let _ = writeln!(
            out,
            "  ──────┼────────────────────────┼────────────────────────┼──────────┼─────────"
        );
        for b in &report.disk.blocks {
            let r_col = format!("{} ({})", format_bw_mbps(b.read_bw_mbps), format_iops(b.read_iops));
            let w_col = format!("{} ({})", format_bw_mbps(b.write_bw_mbps), format_iops(b.write_iops));
            let _ = writeln!(
                out,
                "  {:<5} │ {:<22} │ {:<22} │ {:>5.2} ms │ {:>5.2} ms",
                b.block_size, r_col, w_col, b.latency_p50_ms, b.latency_p99_ms
            );
        }
    }
    let _ = writeln!(out);

    // 4. NETWORK
    if report.network.offline_skipped {
        let _ = writeln!(out, "▸ NETWORK FAILOVER PROBE (Skipped in offline-first mode; pass --net to enable)");
    } else {
        let _ = writeln!(out, "▸ NETWORK FAILOVER PROBE (Concurrent TCP Health + Regional Failover)");
        let _ = writeln!(
            out,
            "  {:<10} │ {:<12} │ {:<30} │ {:>8} │ {}",
            "Region", "Provider", "Endpoint", "TCP RTT", "Status"
        );
        let _ = writeln!(
            out,
            "  ───────────┼──────────────┼────────────────────────────────┼──────────┼────────────────"
        );
        for n in &report.network.nodes {
            let rtt = n
                .rtt_ms
                .map(|v| format!("{v:.1} ms"))
                .unwrap_or_else(|| "--".to_string());
            let _ = writeln!(
                out,
                "  {:<10} │ {:<12} │ {:<30} │ {:>8} │ {}",
                n.region, n.provider, n.host, rtt, n.status
            );
        }
    }

    if !artifacts.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "▸ ARTIFACTS GENERATED");
        for (kind, path) in artifacts {
            let _ = writeln!(out, "  • {:<16} : {}", kind, path);
        }
    }

    out
}
