use crate::format::{
    cpu_topology, escape_html, format_bw_mbps, format_bytes, format_duration_ms, format_iops, format_lat_ms,
    format_metric, format_net_mbps, memory_bandwidth_scope, memory_latency, memory_region, resolve_run_profile, short_hash, thp_backing, virt_controls, virt_environment,
};
use std::fmt::Write;
use yabs_core::bench_model::{ReportV1, TelemetryPoint};
use yabs_core::envelope::IsolationMode;
use yabs_core::rating::{HealthStatus, SubScore, Tier};

const REPORT_TEMPLATE: &str = include_str!("templates/report.html");
const MAX_SVG_POINTS: usize = 120;

pub fn render_html(report: &ReportV1) -> String {
    let env = &report.envelope;
    let cpu = &report.cpu;
    let st = &report.stability;

    let tier_color = match report.verdict.tier {
        Tier::LowEnd => "#22c55e",
        Tier::MidRange => "#3b82f6",
        Tier::HighEnd => "#a855f7",
        Tier::Flagship | Tier::Apex => "#f97316",
    };

    let uploaded = cpu.engine.contains("--upload") || cpu.result_url.is_some();
    let mode_badge = if report.network.offline_skipped {
        if uploaded {
            "Local-GB · GB-Upload"
        } else {
            "Offline-First · Zero-Upload"
        }
    } else if report.network.iperf3_used {
        if uploaded {
            "Net-iperf3 · GB-Upload"
        } else {
            "Net-iperf3 · Zero-Upload"
        }
    } else if report.network.has_throughput() {
        "Net-HTTP(S)"
    } else if uploaded {
        "Net-RTT · GB-Upload"
    } else {
        "Net-RTT · Zero-Upload"
    };
    let privacy_badge = if env.redacted {
        "Privacy: Redacted"
    } else {
        "Privacy: Raw"
    };
    let iso_badge = match &env.isolation_mode {
        IsolationMode::StrictPinned { harness_cpu, .. } => format!("StrictPinned (CPU {harness_cpu})"),
        IsolationMode::LogicalSeparated { harness_cpu } => format!("LogicalSeparated (CPU {harness_cpu})"),
        IsolationMode::SharedCoreBestEffort { .. } => "Best effort".to_string(),
        IsolationMode::SharedLightweight { .. } => "SharedLightweight".to_string(),
    };

    let fmt_badge = |name: &str, sub: &SubScore| -> String {
        let color = match sub.health {
            HealthStatus::Pass => "#22c55e",
            HealthStatus::Watch => "#f59e0b",
            HealthStatus::Warn => "#ef4444",
            HealthStatus::Skip => "#64748b",
        };
        let label = if sub.health == HealthStatus::Skip {
            format!("{name}: SKIP")
        } else {
            format!("{name}: {} · {}", sub.grade.as_str(), sub.status_label())
        };
        format!(
            "<span class=\"mono\" style=\"display:inline-block;margin:2px 6px 2px 0;padding:2px 8px;border:1px solid {color};border-radius:4px;color:{color};font-size:12px\">{}</span>",
            escape_html(&label)
        )
    };
    let sc = &report.verdict.scorecard;
    let mut warnings_html = format!(
        "<div style=\"margin:8px 0\">{}{}{}{}</div>",
        fmt_badge("CPU", &sc.cpu),
        fmt_badge("MEM", &sc.memory),
        fmt_badge("DISK", &sc.disk),
        fmt_badge("NET", &sc.network),
    );
    if !report.verdict.warnings.is_empty() || !report.verdict.watches.is_empty() || !report.verdict.notes.is_empty() {
        warnings_html.push_str("<ul class=\"warn-list\">");
        for w in &report.verdict.warnings {
            let _ = write!(warnings_html, "<li><strong>[WARN]</strong> {}</li>", escape_html(w));
        }
        for w in &report.verdict.watches {
            let _ = write!(
                warnings_html,
                "<li style=\"color:#fbbf24\"><strong>[WATCH]</strong> {}</li>",
                escape_html(w)
            );
        }
        warnings_html.push_str("</ul>");
    }

    let svg_telemetry = render_telemetry_svg(&report.telemetry_series);
    let svg_radar = render_radar_svg(report);
    let mem_section = render_memory_html(report);
    let disk_section = render_disk_html(report);
    let net_section = render_net_html(report);
    let env_rows = render_envelope_rows(report);
    let pct = |metric| format_metric(metric, true, |v| format!("{v:.1}%"));
    let psi_io_str = pct(report.disk.psi_io_some_pct);
    let mut disk_title = format!(
        "{} · {} · System I/O PSI {} (during disk test)",
        report.disk.engine, report.disk.queue_depth, psi_io_str,
    );
    if let Some(reason) = &report.disk.engine_fallback_reason {
        let _ = write!(disk_title, " · Fallback: native-direct-mt ({reason})");
    }

    let profile_badge = resolve_run_profile(report);

    REPORT_TEMPLATE
        .replace("{{TITLE_SUFFIX}}", &escape_html(&env.timestamp_utc))
        .replace("{{PROFILE_BADGE}}", &escape_html(&profile_badge))
        .replace("{{TOOL_VERSION}}", &escape_html(&env.tool_version))
        .replace("{{TIMESTAMP_UTC}}", &escape_html(&env.timestamp_utc))
        .replace("{{PRNG_SEED}}", &format!("{:#010x}", env.prng_seed))
        .replace("{{BINARY_SHA_SHORT}}", &escape_html(&short_hash(&env.binary_sha256)))
        .replace("{{MODE_BADGE}}", mode_badge)
        .replace("{{PRIVACY_BADGE}}", privacy_badge)
        .replace("{{ISOLATION_BADGE}}", &escape_html(&iso_badge))
        .replace("{{VERDICT_COLOR}}", tier_color)
        .replace(
            "{{VERDICT_CLASS}}",
            if report.verdict.downgraded { "downgraded" } else { "" },
        )
        .replace("{{VERDICT_TITLE}}", &escape_html(&report.verdict.final_title))
        .replace("{{TIER_NAME}}", &escape_html(&report.verdict.tier_name))
        .replace("{{RECOMMENDED_USES}}", &escape_html(&report.verdict.recommended_uses))
        .replace("{{WARNINGS_HTML}}", &warnings_html)
        .replace("{{SCORE_LABEL}}", &escape_html(&cpu.score_label))
        .replace("{{SC_SCORE}}", &format_optional_number(Some(cpu.single_core_score), |v| format!("{v:.1}")))
        .replace("{{MC_SCORE}}", &format_optional_number(Some(cpu.multi_core_score), |v| format!("{v:.1}")))
        .replace("{{CPU_THREADS}}", &cpu.threads_used.to_string())
        .replace(
            "{{STEAL_SUMMARY}}",
            &format!("{} / {}", pct(st.avg_steal_pct), pct(st.p95_steal_pct)),
        )
        .replace("{{DECAY_SUMMARY}}", &pct(cpu.burst_to_sustained_decay_pct))
        .replace("{{FLOOR_SUMMARY}}", &pct(st.sustained_p95_floor_drop_pct))
        .replace("{{SVG_TELEMETRY}}", &svg_telemetry)
        .replace("{{SVG_RADAR}}", &svg_radar)
        .replace("{{DISK_ENGINE}}", &escape_html(&disk_title))
        .replace("{{MEMORY_SECTION}}", &mem_section)
        .replace("{{DISK_SECTION}}", &disk_section)
        .replace("{{NET_SECTION}}", &net_section)
        .replace("{{ENVELOPE_ROWS}}", &env_rows)
}

fn format_optional_number(value: Option<f64>, format: impl FnOnce(f64) -> String) -> String {
    value.filter(|v| v.is_finite()).map_or_else(|| "N/A".into(), format)
}

fn downsample_telemetry(series: &[TelemetryPoint]) -> Vec<(u64, Option<f64>, Option<f64>)> {
    let len = series.len();
    let points = len.min(MAX_SVG_POINTS);
    (0..points)
        .map(|i| {
            let window = &series[i * len / points..(i + 1) * len / points];
            let peak_steal = window
                .iter()
                .filter_map(|p| p.steal_pct.value())
                .filter(|v| v.is_finite())
                .reduce(f64::max);
            let (total, interval) = window
                .iter()
                .filter_map(|p| {
                    p.ops_score
                        .value()
                        .filter(|ops| ops.is_finite())
                        .map(|ops| (ops, p.interval_us.max(1) as f64))
                })
                .fold((0.0, 0.0), |(total, interval), (ops, us)| {
                    (total + ops * us, interval + us)
                });
            (
                window.last().unwrap().elapsed_ms,
                peak_steal,
                (interval > 0.0 && total.is_finite()).then(|| total / interval),
            )
        })
        .collect()
}

fn render_telemetry_svg(series: &[TelemetryPoint]) -> String {
    let w = 480.0f64;
    let h = 220.0f64;
    let pad_l = 44.0f64;
    let pad_r = 38.0f64;
    let pad_t = 18.0f64;
    let pad_b = 30.0f64;
    let plot_w = w - pad_l - pad_r;
    let plot_h = h - pad_t - pad_b;

    if series.is_empty() {
        return format!(
            "<svg viewBox=\"0 0 {w} {h}\"><text x=\"240\" y=\"110\" text-anchor=\"middle\" fill=\"#93a3c8\" font-size=\"13\">No telemetry samples recorded</text></svg>"
        );
    }

    let raw_count = series.len();
    let plotted = downsample_telemetry(series);
    let peak_ops = plotted
        .iter()
        .filter_map(|(_, _, ops)| *ops)
        .reduce(f64::max);
    let peak_steal = plotted
        .iter()
        .filter_map(|(_, steal, _)| *steal)
        .reduce(f64::max);
    let ops_scale = peak_ops.unwrap_or(0.0).max(1.0) * 1.15;
    let steal_scale = peak_steal.unwrap_or(0.0).max(20.0);
    let elapsed = series.last().unwrap().elapsed_ms.max(1) as f64;
    let y_steal = |v: f64| pad_t + plot_h * (1.0 - (v / steal_scale).clamp(0.0, 1.0));

    let mut ops_path = String::new();
    let mut steal_bars = String::new();
    let mut consecutive_ops = false;
    let bar_w = (plot_w / plotted.len() as f64 * 0.55).clamp(2.0, 26.0);
    for (ms, steal, ops) in plotted {
        let x = pad_l + (ms as f64 / elapsed) * plot_w;
        if let Some(ops) = ops {
            let y = pad_t + plot_h * (1.0 - (ops / ops_scale).clamp(0.0, 1.0));
            let cmd = if consecutive_ops { 'L' } else { 'M' };
            let _ = write!(ops_path, "{cmd}{x:.1},{y:.1} ");
        }
        consecutive_ops = ops.is_some();

        if let Some(steal) = steal {
            let y = y_steal(steal);
            let bottom = pad_t + plot_h;
            let height = (bottom - y).max(1.0);
            let color = if steal > 5.0 { "#ef4444" } else { "#f59e0b" };
            let _ = write!(
                steal_bars,
                r#"<rect x="{:.1}" y="{:.1}" width="{bar_w:.1}" height="{height:.1}" fill="{color}" fill-opacity="0.38" rx="1.5"/>"#,
                x - bar_w / 2.0,
                bottom - height,
            );
        }
    }
    let ops_label = peak_ops.map_or_else(
        || "Throughput N/A".to_string(),
        |v| format!("Throughput (max {v:.0})"),
    );
    let steal_label = peak_steal.map_or_else(
        || "%Steal N/A".to_string(),
        |v| format!("%Steal (max {v:.0}%)"),
    );
    let warn_y = y_steal(5.0);
    format!(
        "<svg viewBox=\"0 0 {w} {h}\" role=\"img\" aria-label=\"Telemetry Chart\">\
         <line x1=\"{pad_l}\" y1=\"{pad_t}\" x2=\"{pad_l}\" y2=\"{b}\" stroke=\"#334155\" stroke-width=\"1\"/>\
         <line x1=\"{pad_l}\" y1=\"{b}\" x2=\"{r}\" y2=\"{b}\" stroke=\"#334155\" stroke-width=\"1\"/>\
         <line x1=\"{pad_l}\" y1=\"{warn_y:.1}\" x2=\"{r}\" y2=\"{warn_y:.1}\" stroke=\"#ef4444\" stroke-dasharray=\"4 3\" stroke-width=\"1\"/>\
         <text x=\"{r}\" y=\"{wl:.1}\" text-anchor=\"end\" fill=\"#ef4444\" font-size=\"10\">5% Steal Threshold</text>\
         {steal_bars}\
         <path fill=\"none\" stroke=\"#60a5fa\" stroke-width=\"2.4\" d=\"{ops_path}\"/>\
         <text x=\"{pad_l}\" y=\"12\" fill=\"#60a5fa\" font-size=\"10\">{ops_label}</text>\
         <text x=\"{r}\" y=\"12\" text-anchor=\"end\" fill=\"#f59e0b\" font-size=\"10\">{steal_label}</text>\
         <text x=\"{mid}\" y=\"{lbl_y}\" text-anchor=\"middle\" fill=\"#93a3c8\" font-size=\"10\">Elapsed Seconds (Samples: {raw_count})</text>\
         </svg>",
        b = pad_t + plot_h,
        r = pad_l + plot_w,
        wl = (warn_y - 3.0).max(12.0),
        mid = pad_l + plot_w / 2.0,
        lbl_y = h - 8.0
    )
}

fn render_radar_svg(report: &ReportV1) -> String {
    let cx = 200.0f64;
    let cy = 112.0f64;
    let radius = 78.0f64;

    let sc_norm = (report.cpu.single_core_score / 2800.0).clamp(0.08, 1.0);
    let ideal_mc = report.cpu.single_core_score * (report.cpu.threads_used.max(1) as f64);
    let mc_eff = if ideal_mc > 0.0 {
        (report.cpu.multi_core_score / ideal_mc).clamp(0.1, 1.0)
    } else {
        0.5
    };
    let cpu_health = report.verdict.scorecard.cpu.health;
    let stab_norm = match cpu_health {
        HealthStatus::Pass => 1.0,
        HealthStatus::Watch => 0.6,
        HealthStatus::Warn => 0.2,
        HealthStatus::Skip => 0.0,
    };
    let Some(disk_4k) = report
        .disk
        .blocks
        .iter()
        .find(|b| b.block_size == "4K")
        .filter(|_| report.disk.direct_io_effective)
    else {
        return "<p>Capability profile requires a direct 4K disk result.</p>".to_string();
    };
    let disk_norm = ((disk_4k.read_iops + disk_4k.write_iops) / 40_000.0).clamp(0.0, 1.0);

    let p_top = (cx, cy - radius * sc_norm);
    let p_right = (cx + radius * stab_norm, cy);
    let p_bottom = (cx, cy + radius * disk_norm);
    let p_left = (cx - radius * mc_eff, cy);

    let poly = format!(
        "{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}",
        p_top.0, p_top.1, p_right.0, p_right.1, p_bottom.0, p_bottom.1, p_left.0, p_left.1
    );

    let mut rings = String::new();
    for step in [0.33, 0.66, 1.0] {
        let r = radius * step;
        let _ = write!(
            rings,
            "<polygon points=\"{cx:.1},{t:.1} {ri:.1},{cy:.1} {cx:.1},{bo:.1} {le:.1},{cy:.1}\" fill=\"none\" stroke=\"#334155\" stroke-width=\"1\"/>",
            t = cy - r,
            ri = cx + r,
            bo = cy + r,
            le = cx - r
        );
    }

    format!(
        "<svg viewBox=\"0 0 400 220\" role=\"img\" aria-label=\"Capability Radar\">\
         {rings}\
         <line x1=\"{cx}\" y1=\"{t}\" x2=\"{cx}\" y2=\"{bo}\" stroke=\"#334155\" stroke-width=\"1\"/>\
         <line x1=\"{le}\" y1=\"{cy}\" x2=\"{ri}\" y2=\"{cy}\" stroke=\"#334155\" stroke-width=\"1\"/>\
         <polygon points=\"{poly}\" fill=\"#60a5fa\" fill-opacity=\"0.32\" stroke=\"#60a5fa\" stroke-width=\"2.2\"/>\
         <text x=\"{cx}\" y=\"20\" text-anchor=\"middle\" fill=\"#93a3c8\" font-size=\"11\">Single-Core ({sc:.0}%)</text>\
         <text x=\"378\" y=\"{cy}\" text-anchor=\"end\" fill=\"#93a3c8\" font-size=\"11\">CPU health ({health})</text>\
         <text x=\"{cx}\" y=\"212\" text-anchor=\"middle\" fill=\"#93a3c8\" font-size=\"11\">4K Disk I/O ({dk:.0}%)</text>\
         <text x=\"22\" y=\"{cy}\" text-anchor=\"start\" fill=\"#93a3c8\" font-size=\"11\">MC Scaling ({mc:.0}%)</text>\
         </svg>",
        t = cy - radius,
        bo = cy + radius,
        le = cx - radius,
        ri = cx + radius,
        sc = sc_norm * 100.0,
        health = cpu_health.as_str(),
        dk = disk_norm * 100.0,
        mc = mc_eff * 100.0
    )
}

fn render_memory_html(report: &ReportV1) -> String {
    let Some(mem) = &report.memory else {
        return String::new();
    };
    if let Some(reason) = &mem.skipped_reason {
        return format!(
            "<section class=\"card\"><h2>Memory Bandwidth &amp; Cache Latency</h2><p class=\"mono\">Skipped: {}</p></section>",
            escape_html(reason)
        );
    }
    let mut body = format!(
        r#"<section class="card"><h2>Memory bandwidth and working-set latency</h2>
        <p>{} threads · {} per array · {}</p>
        <p>Read {:.2} GB/s · Write {:.2} GB/s · Copy {:.2} GB/s</p>"#,
        mem.threads_used,
        mem.method.as_ref().map_or_else(|| format!("{} MiB", mem.buffer_mb), |method| format_bytes(method.bytes_per_bandwidth_array)),
        memory_bandwidth_scope(mem.l3_bypassed),
        mem.seq_read_gbps,
        mem.seq_write_gbps,
        mem.seq_copy_gbps,
    );
    if let Some(method) = &mem.method {
        let _ = write!(body, "<p>Allocation budget {} · Array target {} · DRAM target {}</p>",
            format_bytes(method.allocation_budget_bytes),
            method.bandwidth_target_array_bytes.map_or_else(|| "N/A".into(), format_bytes),
            format_bytes(method.dram_target_bytes));
        body.push_str("<table><thead><tr><th>Region</th><th>Working set</th><th>Median latency (range)</th><th>THP advice</th><th>PMD THP backing</th><th>Latency step</th></tr></thead><tbody>");
        for sample in &method.latency {
            let advice = format_metric(sample.thp_advice, true, |applied| if applied { "accepted" } else { "rejected" }.into());
            let change = sample.transition_ratio.map_or_else(|| "—".into(), |ratio| format!("{ratio:.2}x"));
            let _ = write!(body, "<tr><td>{}</td><td>{}</td><td>{:.2} ns ({:.2}–{:.2})</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                memory_region(sample.region), format_bytes(sample.working_set_bytes), sample.latency_ns, sample.min_latency_ns, sample.max_latency_ns, advice, thp_backing(sample), change);
        }
        body.push_str("</tbody></table>");
    } else {
        let _ = write!(body, "<p>L1 {} · L2 {} · L3 {} · DRAM {}</p>", memory_latency(mem.l1_lat_ns),
            memory_latency(mem.l2_lat_ns), memory_latency(mem.l3_lat_ns), memory_latency(mem.dram_lat_ns));
    }
    body.push_str("</section>");
    body
}

fn render_disk_html(report: &ReportV1) -> String {
    if let Some(reason) = &report.disk.skipped_reason {
        return format!("<p class=\"mono\">{}</p>", escape_html(reason));
    }
    let mut s = String::from(
        "<table><thead><tr><th>Block/QD</th><th class=\"num\">Read BW (IOPS)</th><th class=\"num\">Write BW (IOPS)</th><th class=\"num\">P50 Lat</th><th class=\"num\">P99 Lat</th></tr></thead><tbody>",
    );
    for b in &report.disk.blocks {
        let _ = write!(
            s,
            "<tr><td class=\"mono\">{}</td><td class=\"num\">{} ({})</td><td class=\"num\">{} ({})</td><td class=\"num\">{}</td><td class=\"num\">{}</td></tr>",
            escape_html(&crate::format::disk_workload(b)),
            format_bw_mbps(b.read_bw_mbps),
            format_iops(b.read_iops),
            format_bw_mbps(b.write_bw_mbps),
            format_iops(b.write_iops),
            format_lat_ms(b.latency_p50_ms),
            format_lat_ms(b.latency_p99_ms)
        );
    }
    s.push_str("</tbody></table>");
    if !report.disk.latency_4k.is_empty() {
        if let Some(qd1) = report.disk.latency_4k.iter().find(|probe| probe.iodepth == 1) {
            let _ = write!(s, "<p>4K QD1 P99: {}</p>", format_lat_ms(qd1.p99_ms));
        }
        s.push_str("<p>Direct 4K response (low queue depth)</p><table><thead><tr><th>QD</th><th>P50</th><th>P99</th><th>Operations</th></tr></thead><tbody>");
        for probe in &report.disk.latency_4k {
            let _ = write!(
                s,
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                probe.iodepth,
                format_lat_ms(probe.p50_ms),
                format_lat_ms(probe.p99_ms),
                probe.operations
            );
        }
        s.push_str("</tbody></table>");
    }

    s
}

fn render_net_html(report: &ReportV1) -> String {
    if report.network.offline_skipped {
        return "<p class=\"mono\">Offline-first policy active: zero external network requests executed.</p>".to_string();
    }
    let mut s = if report.network.has_throughput() {
        String::from(
            "<table><thead><tr><th>Region</th><th>Provider</th><th class=\"num\">Send</th><th class=\"num\">Recv</th><th class=\"num\">Retr</th><th class=\"num\">RTT</th><th>Status</th></tr></thead><tbody>",
        )
    } else {
        String::from(
            "<table><thead><tr><th>Region</th><th>Provider</th><th>Endpoint</th><th class=\"num\">TCP RTT</th><th>Status</th></tr></thead><tbody>",
        )
    };
    for n in &report.network.nodes {
        let rtt = n
            .rtt_ms
            .map(|v| format!("{v:.1} ms"))
            .unwrap_or_else(|| "--".to_string());
        if report.network.has_throughput() {
            let retr = n
                .retransmits
                .map(|v| v.to_string())
                .unwrap_or_else(|| "--".to_string());
            let _ = write!(
                s,
                "<tr><td>{}</td><td>{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td>{}</td></tr>",
                escape_html(&n.region),
                escape_html(&n.provider),
                format_net_mbps(n.send_mbps),
                format_net_mbps(n.recv_mbps),
                retr,
                rtt,
                escape_html(&n.status)
            );
        } else {
            let _ = write!(
                s,
                "<tr><td>{}</td><td>{}</td><td class=\"mono\">{}</td><td class=\"num\">{}</td><td>{}</td></tr>",
                escape_html(&n.region),
                escape_html(&n.provider),
                escape_html(&n.host),
                rtt,
                escape_html(&n.status)
            );
        }
    }
    s.push_str("</tbody></table>");
    s
}

fn render_envelope_rows(report: &ReportV1) -> String {
    let e = &report.envelope;
    let s = &report.system;
    let t = &report.timings;
    let timing_summary = if t.total_ms > 0 {
        format!(
            "Total {} (Preflight {}, CPU {}, Mem {}, Disk {}, Net {})",
            format_duration_ms(t.total_ms),
            format_duration_ms(t.preflight_ms),
            format_duration_ms(t.cpu_ms),
            if report.memory.as_ref().and_then(|m| m.skipped_reason.as_ref()).is_none()
                && report.memory.is_some()
            {
                format_duration_ms(t.memory_ms)
            } else {
                "skipped".to_string()
            },
            if report.disk.skipped_reason.is_some() {
                "skipped".to_string()
            } else {
                format_duration_ms(t.disk_ms)
            },
            if report.network.offline_skipped {
                "skipped".to_string()
            } else {
                format_duration_ms(t.network_ms)
            }
        )
    } else {
        "unavailable".to_string()
    };

    let mut rows: Vec<(&str, String)> = vec![
        ("Binary SHA256", e.binary_sha256.clone()),
        ("PRNG Seed", format!("{:#010x}", e.prng_seed)),
        ("Kernel / Arch", format!("{} ({})", e.kernel_release, e.arch)),
        ("Distro", s.distro.clone()),
        ("Host / Primary IP", format!("{} / {}", s.host.hostname, s.host.primary_ip.as_deref().unwrap_or("none"))),
        ("Cgroup CPU Quota", match e.cgroup_cpu_quota {
            Some(q) => format!("{q:.2} vCPU"),
            None if s.virt.cpu_quota_unlimited() => "unlimited".into(),
            None => "N/A".into(),
        }),
        ("CPU topology", cpu_topology(s)),
        ("CPU scaling", format_optional_number(report.cpu.scaling_ratio.or_else(|| {
            yabs_core::bench_model::CpuBenchResult::score_ratio(report.cpu.single_core_score, report.cpu.multi_core_score)
        }), |v| format!("{v:.2}x"))),
        ("CPU variance", format!("Single CV {} · Multi CV {}",
            format_optional_number(report.cpu.sc_cv_pct, |v| format!("{v:.1}%")),
            format_optional_number(report.cpu.mc_cv_pct, |v| format!("{v:.1}%")))),
        ("Effective Avail RAM", crate::format::format_available_memory(s.memory.effective_available_bytes)),
        ("Effective CPUset", e.cpuset_effective.clone()),
        ("Scaling Governor", e.scaling_governor.clone()),
        ("Mitigations Summary", s.cpu.mitigations_summary.clone()),
        ("Mitigations Digest", e.cpu_mitigations_hash.clone()),
        ("Observer Overhead", format_metric(e.observer_cpu_overhead_pct, true, |v| format!("{v:.4}%"))),
        (
            "Memory Bench",
            match &report.memory {
                Some(m) if m.skipped_reason.is_none() => format!(
                    "R {:.2} / W {:.2} / C {:.2} GB/s | L1 {} / L2 {} / L3 {} / DRAM {}",
                    m.seq_read_gbps,
                    m.seq_write_gbps,
                    m.seq_copy_gbps,
                    memory_latency(m.l1_lat_ns),
                    memory_latency(m.l2_lat_ns),
                    memory_latency(m.l3_lat_ns),
                    memory_latency(m.dram_lat_ns)
                ),
                _ => "skipped".to_string(),
            },
        ),
        ("Stage Timings", timing_summary),
        (
            "External Tools",
            if e.external_tools.is_empty() {
                "none (100% built-in)".to_string()
            } else {
                e.external_tools
                    .iter()
                    .map(|t| format!("{} [{} sha256:{}]", t.name, t.source, short_hash(&t.sha256)))
                    .collect::<Vec<_>>()
                    .join("; ")
            },
        ),
    ];
    rows.extend([
        ("Report Schema", report.schema_version.clone()),
        ("Suite Revision", report.suite_revision.to_string()),
        ("Clocksource", format_metric(s.clocksource.clone(), true, |value| value)),
    ]);
    rows.extend(virt_environment(&s.virt, true));
    rows.extend(virt_controls(&s.virt));
    rows.extend(s.cpu.mitigations.iter().map(|(name, status)| ("Kernel Mitigation", format!("{name} · {status}"))));
    if let Some(method) = &report.cpu.method {
        rows.extend([
            ("CPU Single Warm-up / Measured", format!("{} / {}", format_duration_ms(method.single_warmup_ms), format_duration_ms(method.single_window_ms))),
            ("CPU Multi Warm-up / Measured", format!("{} / {}", format_duration_ms(method.multi_warmup_ms), format_duration_ms(method.multi_window_ms))),
        ]);
    }
    let mut html = String::new();
    for (k, v) in rows {
        let _ = write!(
            html,
            "<tr><th>{}</th><td class=\"mono\">{}</td></tr>",
            escape_html(k),
            escape_html(&v)
        );
    }
    html
}

#[cfg(test)]
mod tests {
    use super::*;
    use yabs_core::metric::Metric;

    #[test]
    fn telemetry_svg_contains_threshold_and_downsamples_long_runs() {
        let mut pts = Vec::new();
        for i in 0..1205 {
            pts.push(TelemetryPoint {
                elapsed_ms: (i + 1) * 1000,
                interval_us: 1_000_000,
                steal_pct: Metric::Measured(if i == 500 { 14.0 } else { 0.5 }),
                ops_score: Metric::Measured(1800.0),
                avg_freq_mhz: Metric::Measured(2800),
                cgroup_throttled_ms: Metric::Measured(0.0),
            });
        }
        let svg = render_telemetry_svg(&pts);
        assert!(svg.contains("<svg"));
        assert!(svg.contains("5% Steal Threshold"));
        assert!(svg.contains("Samples: 1205"));
        assert_eq!(svg.matches("<rect ").count(), MAX_SVG_POINTS);
        assert!(!svg.contains("http://") && !svg.contains("https://"));
    }
}
