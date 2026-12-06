use crate::format::{
    format_bw_mbps, format_bytes, format_duration_ms, format_iops, format_lat_ms, format_net_mbps,
    format_retransmits, render_sparkline_buckets, short_hash,
};
use crate::style::{
    detect_color_enabled, detect_terminal_width, visible_width, ColorMode, Styler,
    MAX_RENDER_WIDTH, MIN_RENDER_WIDTH,
};
use std::fmt::Write;
use yabs_core::bench_model::FullRunReport;
use yabs_core::envelope::IsolationMode;
use yabs_core::rating::{HealthStatus, SubScore};

#[derive(Debug, Clone, Copy)]
pub struct RenderOptions {
    pub width: usize,
    pub color: bool,
}

impl RenderOptions {
    pub fn detect(color_mode: ColorMode) -> Self {
        Self {
            width: detect_terminal_width(),
            color: detect_color_enabled(color_mode),
        }
    }

    pub fn plain_default() -> Self {
        Self {
            width: MIN_RENDER_WIDTH,
            color: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Align {
    Left,
    Right,
}

fn wrap_plain_text(text: &str, first_avail: usize, cont_avail: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut is_first = true;

    for word in text.split_whitespace() {
        let limit = if is_first { first_avail } else { cont_avail }.max(16);
        let needed = if current.is_empty() {
            word.chars().count()
        } else {
            current.chars().count() + 1 + word.chars().count()
        };

        if !current.is_empty() && needed > limit {
            lines.push(std::mem::take(&mut current));
            is_first = false;
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }

    lines.push(current);
    lines
}

fn write_banner_line(out: &mut String, width: usize, st: Styler, styled_content: &str) {
    let inner_width = width.saturating_sub(2);
    let vis = visible_width(styled_content);
    let pad = inner_width.saturating_sub(vis);
    let vbar = st.dim("│");
    let _ = writeln!(out, "{vbar}{styled_content}{}{vbar}", " ".repeat(pad));
}

fn write_kv_plain(
    out: &mut String,
    width: usize,
    st: Styler,
    label: &str,
    text: &str,
    style_val: impl Fn(&str) -> String,
) {
    let prefix_vis = 2 + label.chars().count() + 3;
    let indent = " ".repeat(prefix_vis);
    let avail = width.saturating_sub(prefix_vis).max(20);
    let lines = wrap_plain_text(text, avail, avail);
    let pfx = format!("  {} ", st.dim(&format!("{label} :")));
    for (i, line) in lines.into_iter().enumerate() {
        if i == 0 {
            let _ = writeln!(out, "{pfx}{}", style_val(&line));
        } else {
            let _ = writeln!(out, "{indent}{}", style_val(&line));
        }
    }
}

fn write_kv_segments(
    out: &mut String,
    width: usize,
    st: Styler,
    label: &str,
    segments: &[String],
    sep_styled: &str,
) {
    let prefix_vis = 2 + label.chars().count() + 3;
    let indent = " ".repeat(prefix_vis);
    let avail = width.saturating_sub(prefix_vis).max(20);
    let pfx = format!("  {} ", st.dim(&format!("{label} :")));
    let sep_vis = visible_width(sep_styled);

    let mut line = String::new();
    let mut line_vis = 0usize;
    let mut first_line = true;

    for seg in segments {
        let seg_vis = visible_width(seg);
        let add_vis = if line_vis == 0 {
            seg_vis
        } else {
            sep_vis + seg_vis
        };

        if line_vis > 0 && line_vis + add_vis > avail {
            if first_line {
                let _ = writeln!(out, "{pfx}{line}");
                first_line = false;
            } else {
                let _ = writeln!(out, "{indent}{line}");
            }
            line.clear();
            line_vis = 0;
        }

        if line_vis > 0 {
            line.push_str(sep_styled);
            line_vis += sep_vis;
        }
        line.push_str(seg);
        line_vis += seg_vis;
    }

    if first_line {
        let _ = writeln!(out, "{pfx}{line}");
    } else {
        let _ = writeln!(out, "{indent}{line}");
    }
}

fn write_box_row(
    out: &mut String,
    width: usize,
    st: Styler,
    border_style: fn(&Styler, &str) -> String,
    label: &str,
    label_styled: &str,
    plain_text: &str,
    text_style: impl Fn(&str) -> String,
) {
    let box_w = width.saturating_sub(2);
    let inner_w = box_w.saturating_sub(4);
    let label_w = label.chars().count();
    let avail = inner_w.saturating_sub(label_w).max(16);
    let indent = " ".repeat(label_w);
    let vbar = border_style(&st, "│");

    let wrapped = wrap_plain_text(plain_text, avail, avail);
    for (i, chunk) in wrapped.into_iter().enumerate() {
        let left = if i == 0 {
            label_styled
        } else {
            indent.as_str()
        };
        let styled_chunk = text_style(&chunk);
        let content = format!("{left}{styled_chunk}");
        let pad = inner_w.saturating_sub(visible_width(&content));
        let _ = writeln!(out, "  {vbar} {content}{} {vbar}", " ".repeat(pad));
    }
}

fn write_box_segments(
    out: &mut String,
    width: usize,
    st: Styler,
    border_style: fn(&Styler, &str) -> String,
    label: &str,
    label_styled: &str,
    segments: &[String],
    sep_styled: &str,
) {
    let box_w = width.saturating_sub(2);
    let inner_w = box_w.saturating_sub(4);
    let label_w = label.chars().count();
    let avail = inner_w.saturating_sub(label_w).max(16);
    let indent = " ".repeat(label_w);
    let vbar = border_style(&st, "│");
    let sep_vis = visible_width(sep_styled);

    let mut line = String::new();
    let mut line_vis = 0usize;
    let mut first_line = true;

    let flush_line = |out: &mut String, left: &str, body: &str| {
        let content = format!("{left}{body}");
        let pad = inner_w.saturating_sub(visible_width(&content));
        let _ = writeln!(out, "  {vbar} {content}{} {vbar}", " ".repeat(pad));
    };

    for seg in segments {
        let seg_vis = visible_width(seg);
        let add_vis = if line_vis == 0 {
            seg_vis
        } else {
            sep_vis + seg_vis
        };

        if line_vis > 0 && line_vis + add_vis > avail {
            let left = if first_line {
                label_styled
            } else {
                indent.as_str()
            };
            flush_line(out, left, &line);
            first_line = false;
            line.clear();
            line_vis = 0;
        }

        if line_vis > 0 {
            line.push_str(sep_styled);
            line_vis += sep_vis;
        }
        line.push_str(seg);
        line_vis += seg_vis;
    }

    let left = if first_line {
        label_styled
    } else {
        indent.as_str()
    };
    flush_line(out, left, &line);
}

fn format_subscore_badge(st: Styler, name: &str, sub: &SubScore) -> String {
    let badge = if sub.health == HealthStatus::Skip {
        st.dim("[SKIP]")
    } else {
        let raw = format!("[{} · {}]", sub.grade.as_str(), sub.health.as_str());
        match sub.health {
            HealthStatus::Pass => st.bold_green(&raw),
            HealthStatus::Watch => st.bold_yellow(&raw),
            HealthStatus::Warn => st.bold_red(&raw),
            HealthStatus::Skip => st.dim(&raw),
        }
    };
    format!("{} {badge}", st.bold(name))
}

fn render_colored_sparkline(values: &[f32], max_width: usize, st: Styler) -> String {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let buckets = render_sparkline_buckets(values, max_width);
    if buckets.is_empty() {
        return st.dim("(no samples)");
    }
    let peak = buckets.iter().copied().fold(20.0f32, f32::max).max(1.0);
    let mut out = String::new();
    for v in buckets {
        let ratio = (v.max(0.0) / peak).clamp(0.0, 1.0);
        let ch = BARS[(ratio * 7.0).round() as usize].to_string();
        if v > 5.0 {
            out.push_str(&st.bold_red(&ch));
        } else if v > 1.5 {
            out.push_str(&st.yellow(&ch));
        } else {
            out.push_str(&st.green(&ch));
        }
    }
    out
}

fn render_table(
    out: &mut String,
    st: Styler,
    headers: &[(&str, Align, usize)],
    rows: &[Vec<String>],
) {
    let mut col_w: Vec<usize> = headers
        .iter()
        .map(|(title, _, min_w)| title.chars().count().max(*min_w))
        .collect();

    for row in rows {
        for (j, cell) in row.iter().enumerate() {
            if j < col_w.len() {
                col_w[j] = col_w[j].max(visible_width(cell));
            }
        }
    }

    let sep = st.dim(" │ ");

    let mut hdr_line = String::from("  ");
    for (j, (title, align, _)) in headers.iter().enumerate() {
        if j > 0 {
            hdr_line.push_str(&sep);
        }
        let pad = col_w[j].saturating_sub(title.chars().count());
        let styled = st.bold(title);
        match align {
            Align::Left => {
                hdr_line.push_str(&styled);
                hdr_line.push_str(&" ".repeat(pad));
            }
            Align::Right => {
                hdr_line.push_str(&" ".repeat(pad));
                hdr_line.push_str(&styled);
            }
        }
    }
    let _ = writeln!(out, "{hdr_line}");

    let mut div_raw = String::from("  ");
    for (j, &w) in col_w.iter().enumerate() {
        if j > 0 {
            div_raw.push_str("─┼─");
        }
        div_raw.push_str(&"─".repeat(w));
    }
    let _ = writeln!(out, "{}", st.dim(&div_raw));

    for row in rows {
        let mut line = String::from("  ");
        for (j, cell) in row.iter().enumerate() {
            if j >= col_w.len() {
                break;
            }
            if j > 0 {
                line.push_str(&sep);
            }
            let pad = col_w[j].saturating_sub(visible_width(cell));
            match headers[j].1 {
                Align::Left => {
                    line.push_str(cell);
                    line.push_str(&" ".repeat(pad));
                }
                Align::Right => {
                    line.push_str(&" ".repeat(pad));
                    line.push_str(cell);
                }
            }
        }
        let _ = writeln!(out, "{line}");
    }
}

pub fn render_terminal(report: &FullRunReport, artifacts: &[(&str, String)]) -> String {
    render_terminal_with_options(report, artifacts, RenderOptions::plain_default())
}

pub fn render_terminal_with_options(
    report: &FullRunReport,
    artifacts: &[(&str, String)],
    opts: RenderOptions,
) -> String {
    let width = opts.width.clamp(MIN_RENDER_WIDTH, MAX_RENDER_WIDTH);
    let st = Styler::new(opts.color);
    let mut out = String::with_capacity(4096);

    let env = &report.envelope;
    let sys = &report.system;
    let cpu = &report.cpu;
    let tel = &report.stability;
    let sep = st.dim(" │ ");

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

    // TOP BANNER
    let border = "─".repeat(width - 2);
    let _ = writeln!(out, "{}", st.dim(&format!("╭{border}╮")));
    let title_line = format!(
        "  {} {} · {}",
        st.bold_cyan("YABS-NG"),
        st.bold(&format!("v{:<6}", env.tool_version)),
        st.dim("Deterministic Linux Performance Instrument")
    );
    write_banner_line(&mut out, width, st, &title_line);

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
    write_banner_line(&mut out, width, st, &meta_line);
    let _ = writeln!(out, "{}", st.dim(&format!("╰{border}╯")));
    let _ = writeln!(out);

    // 1. MEASUREMENT ENVELOPE
    let _ = writeln!(
        out,
        "{}",
        st.bold_cyan("▸ MEASUREMENT ENVELOPE (Reproducibility Proof)")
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
    let ip_display = sys.host.primary_ip.as_deref().unwrap_or("offline/none");
    let mit_display = if sys.cpu.mitigations_summary.is_empty() {
        env.cpu_mitigations_hash.as_str()
    } else {
        sys.cpu.mitigations_summary.as_str()
    };

    write_kv_plain(
        &mut out,
        width,
        st,
        "Binary SHA256",
        &format!("{} (Runtime Self-Hashed)", short_hash(&env.binary_sha256)),
        |s| st.dim(s),
    );
    write_kv_segments(
        &mut out,
        width,
        st,
        "Isolation    ",
        &[
            iso_desc,
            format!(
                "Overhead: {}",
                st.cyan(&format!("{:.4}%", env.observer_cpu_overhead_pct))
            ),
        ],
        &sep,
    );
    write_kv_segments(
        &mut out,
        width,
        st,
        "Kernel / OS  ",
        &[
            format!("{} ({})", sys.kernel_release, sys.arch),
            sys.distro.clone(),
        ],
        &sep,
    );
    write_kv_segments(
        &mut out,
        width,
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
        &sep,
    );
    write_kv_segments(
        &mut out,
        width,
        st,
        "Governor/NUMA",
        &[env.scaling_governor.clone(), format!("NUMA {:?}", env.numa_nodes)],
        &sep,
    );
    write_kv_plain(&mut out, width, st, "Mitigations  ", mit_display, |s| {
        if s.contains("0 vuln") {
            st.green(s)
        } else if s.contains("vuln") {
            st.yellow(s)
        } else {
            st.dim(s)
        }
    });

    let mut host_segs = vec![
        st.dim(&sys.host.hostname),
        st.magenta(ip_display),
        sys.virt.hypervisor.clone(),
    ];
    if !sys.virt.oversell_signals.is_empty() {
        host_segs.push(st.yellow(&format!("[{}]", sys.virt.oversell_signals.join(", "))));
    }
    write_kv_segments(&mut out, width, st, "Host / Virt  ", &host_segs, &sep);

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
        write_kv_segments(&mut out, width, st, "External Bins", &tools_segs, &sep);
    }
    for note in &report.preflight.notes {
        write_kv_plain(&mut out, width, st, "Preflight    ", &format!("[!] {note}"), |s| {
            st.yellow(s)
        });
    }
    let _ = writeln!(out);

    // 2. CPU & STABILITY TELEMETRY
    let steals: Vec<f32> = report.telemetry_series.iter().map(|p| p.steal_pct).collect();
    let spark = render_colored_sparkline(&steals, 16, st);
    let flag_mark = |b: bool| if b { st.green("✔") } else { st.dim("✖") };
    let is_gb = cpu.score_label.starts_with("Geekbench");

    let suite_desc = if is_gb {
        format!("Official {} + 10s Jitter Probe", cpu.score_label)
    } else {
        "Seeded Deterministic Suite".to_string()
    };
    let _ = writeln!(
        out,
        "{}",
        st.bold_cyan(&format!(
            "▸ CPU BENCHMARK & STABILITY TELEMETRY ({} {})",
            format_duration_ms(cpu.duration_secs * 1000),
            suite_desc
        ))
    );
    write_kv_segments(
        &mut out,
        width,
        st,
        "Processor    ",
        &[
            format!("{} ({} logical)", st.bold(&sys.cpu.model_name), sys.cpu.logical_cores),
            format!("AES {}", flag_mark(sys.cpu.aes_supported)),
            format!("AVX2 {}", flag_mark(sys.cpu.avx2_supported)),
            format!("AVX-512 {}", flag_mark(sys.cpu.avx512_supported)),
        ],
        &sep,
    );
    write_kv_segments(
        &mut out,
        width,
        st,
        "Score        ",
        &[
            format!(
                "Single-Core {}",
                st.bold_cyan(&format!("{:.1}", cpu.single_core_score))
            ),
            format!(
                "Multi-Core {} ({}T) {}",
                st.bold_cyan(&format!("{:.1}", cpu.multi_core_score)),
                cpu.threads_used,
                st.dim(&format!("[{}]", cpu.score_label))
            ),
        ],
        &sep,
    );
    let probe_tag = if is_gb {
        format!(" {}", st.dim("[10s probe]"))
    } else {
        String::new()
    };
    let floor_styled = if tel.sustained_p95_floor_drop_pct > 30.0 {
        st.yellow(&format!("{:.1}", cpu.sustained_p95_floor_score))
    } else {
        st.cyan(&format!("{:.1}", cpu.sustained_p95_floor_score))
    };
    if cpu.burst_score > 0.0 {
        let decay_str = if cpu.burst_to_sustained_decay_pct < 0.05 {
            st.green("0.0% decay")
        } else if cpu.burst_to_sustained_decay_pct > 20.0 {
            st.bold_red(&format!("-{:.1}% decay", cpu.burst_to_sustained_decay_pct))
        } else {
            st.yellow(&format!("-{:.1}% decay", cpu.burst_to_sustained_decay_pct))
        };
        write_kv_segments(
            &mut out,
            width,
            st,
            "Burst vs Sust",
            &[
                format!(
                    "{} -> P50 {}",
                    st.cyan(&format!("{:.1}", cpu.burst_score)),
                    st.cyan(&format!("{:.1}", cpu.sustained_p50_score))
                ),
                format!("P95-Floor {floor_styled} ({decay_str}){probe_tag}"),
            ],
            &sep,
        );
    } else if cpu.sustained_p50_score > 0.0 {
        write_kv_segments(
            &mut out,
            width,
            st,
            "Sustained    ",
            &[
                format!("P50 {}", st.cyan(&format!("{:.1}", cpu.sustained_p50_score))),
                format!("P95-Floor {floor_styled}{probe_tag}"),
            ],
            &sep,
        );
    }
    if let Some(url) = &cpu.result_url {
        write_kv_plain(&mut out, width, st, "Result URL   ", url, |s| st.cyan(s));
    }

    let steal_avg_s = color_metric(st, tel.avg_steal_pct, 2.0, 5.0, "%");
    let steal_p95_s = color_metric(st, tel.p95_steal_pct, 5.0, 10.0, "%");
    let steal_peak_s = color_metric(st, tel.max_steal_pct.max(tel.p95_steal_pct), 5.0, 10.0, "%");
    let steal_gt5_s = color_metric(st, tel.steal_over_5_time_pct, 5.0, 15.0, "%");
    write_kv_segments(
        &mut out,
        width,
        st,
        "%Steal (1Hz) ",
        &[
            format!("{spark}  Avg {steal_avg_s}"),
            format!("P95 {steal_p95_s}"),
            format!("Peak {steal_peak_s}"),
            format!("{steal_gt5_s} time > 5%"),
        ],
        &sep,
    );
    write_kv_segments(
        &mut out,
        width,
        st,
        "Throttling   ",
        &[
            format!(
                "cgroup {}",
                color_metric(st, tel.cgroup_throttled_pct, 2.0, 5.0, "%")
            ),
            format!(
                "CPU PSI {}",
                color_opt_metric(st, tel.psi_cpu_some_pct, 5.0, 10.0, "%")
            ),
            format!(
                "Mem PSI {}",
                color_opt_metric(st, tel.psi_mem_some_pct, 2.0, 5.0, "%")
            ),
            format!(
                "Freq drop {}",
                color_metric(st, tel.freq_drop_pct, 8.0, 15.0, "%")
            ),
        ],
        &sep,
    );
    let _ = writeln!(out);

    // 3. MEMORY BANDWIDTH & CACHE LATENCY
    if let Some(mem) = &report.memory {
        let _ = writeln!(
            out,
            "{}",
            st.bold_cyan(&format!("▸ MEMORY BANDWIDTH & CACHE LATENCY ({})", mem.engine))
        );
        if let Some(reason) = &mem.skipped_reason {
            let _ = writeln!(out, "  {} {}", st.dim("Skipped:"), st.yellow(reason));
        } else {
            write_kv_segments(
                &mut out,
                width,
                st,
                "Throughput   ",
                &[
                    format!("Read {}", st.cyan(&format!("{:.2} GB/s", mem.seq_read_gbps))),
                    format!(
                        "Write {}",
                        st.cyan(&format!("{:.2} GB/s", mem.seq_write_gbps))
                    ),
                    format!(
                        "Copy {} {}",
                        st.bold_cyan(&format!("{:.2} GB/s", mem.seq_copy_gbps)),
                        st.dim(&format!("({}T, {} MiB)", mem.threads_used, mem.buffer_mb))
                    ),
                ],
                &sep,
            );
            let dram_str = format!("{:.1} ns", mem.dram_lat_ns);
            let dram_styled = if mem.dram_lat_ns > 130.0 {
                st.bold_red(&dram_str)
            } else if mem.dram_lat_ns > 85.0 {
                st.yellow(&dram_str)
            } else {
                st.green(&dram_str)
            };
            write_kv_segments(
                &mut out,
                width,
                st,
                "Latency      ",
                &[
                    format!("L1 {}", st.cyan(&format!("{:.2} ns", mem.l1_lat_ns))),
                    format!("L2 {}", st.cyan(&format!("{:.2} ns", mem.l2_lat_ns))),
                    format!("L3 {}", st.cyan(&format!("{:.2} ns", mem.l3_lat_ns))),
                    format!("DRAM {dram_styled}"),
                ],
                &sep,
            );
        }
        let _ = writeln!(out);
    }

    // 4. DISK I/O
    let direct_label = if report.disk.direct_io_effective {
        st.green("Direct-IO ON")
    } else {
        st.yellow("Buffered fallback")
    };
    let psi_io_styled = color_opt_metric(st, report.disk.psi_io_some_pct, 10.0, 20.0, "%");
    let _ = writeln!(
        out,
        "{}",
        st.bold_cyan(&format!("▸ DISK I/O ({})", report.disk.engine))
    );
    write_kv_segments(
        &mut out,
        width,
        st,
        "Profile      ",
        &[
            report.disk.queue_depth.clone(),
            format!("{} MiB", report.disk.test_file_size_mb),
            direct_label,
            format!("PSI I/O {psi_io_styled}"),
        ],
        &sep,
    );
    if let Some(reason) = &report.disk.skipped_reason {
        let _ = writeln!(out, "  {} {}", st.dim("Skipped:"), st.yellow(reason));
    } else if report.disk.blocks.is_empty() {
        let _ = writeln!(out, "  {}", st.dim("No disk results recorded."));
    } else {
        let rows: Vec<Vec<String>> = report
            .disk
            .blocks
            .iter()
            .map(|b| {
                let r_bw = format!(
                    "{} {}",
                    st.cyan(&format_bw_mbps(b.read_bw_mbps)),
                    st.dim(&format!("({})", format_iops(b.read_iops)))
                );
                let w_bw = format!(
                    "{} {}",
                    st.cyan(&format_bw_mbps(b.write_bw_mbps)),
                    st.dim(&format!("({})", format_iops(b.write_iops)))
                );
                let p50 = format_lat_ms(b.latency_p50_ms);
                let p99_raw = format_lat_ms(b.latency_p99_ms);
                let p99 = if b.latency_p99_ms > 500.0 {
                    st.bold_red(&p99_raw)
                } else if b.latency_p99_ms > 150.0 {
                    st.yellow(&p99_raw)
                } else {
                    st.green(&p99_raw)
                };
                vec![st.bold(&b.block_size), r_bw, w_bw, p50, p99]
            })
            .collect();
        render_table(
            &mut out,
            st,
            &[
                ("Block", Align::Left, 5),
                ("Read BW (IOPS)", Align::Left, 18),
                ("Write BW (IOPS)", Align::Left, 18),
                ("P50 Lat", Align::Right, 8),
                ("P99 Lat", Align::Right, 8),
            ],
            &rows,
        );
    }
    let _ = writeln!(out);

    // 5. NETWORK
    if report.network.offline_skipped {
        let _ = writeln!(
            out,
            "{} {}",
            st.bold_cyan("▸ NETWORK"),
            st.dim("(Skipped in offline mode; pass --net or --full to enable)")
        );
    } else if report.network.iperf3_used {
        let _ = writeln!(
            out,
            "{}",
            st.bold_cyan("▸ NETWORK THROUGHPUT (Failover Probe + iperf3 -P 8 Dual-Stack)")
        );
        let rows: Vec<Vec<String>> = report
            .network
            .nodes
            .iter()
            .map(|n| {
                let rtt = n
                    .rtt_ms
                    .map(|v| format!("{v:.1} ms"))
                    .unwrap_or_else(|| "--".to_string());
                let retr_raw = format_retransmits(n.retransmits);
                let retr = match n.retransmits {
                    Some(v) if v >= 15_000 => st.bold_red(&retr_raw),
                    Some(v) if v >= 2_000 => st.yellow(&retr_raw),
                    _ => st.dim(&retr_raw),
                };
                let status = color_net_status(st, &n.status);
                vec![
                    st.bold(&n.region),
                    n.provider.clone(),
                    st.cyan(&format_net_mbps(n.send_mbps)),
                    st.cyan(&format_net_mbps(n.recv_mbps)),
                    retr,
                    rtt,
                    status,
                ]
            })
            .collect();
        render_table(
            &mut out,
            st,
            &[
                ("Region", Align::Left, 7),
                ("Provider", Align::Left, 8),
                ("Send", Align::Right, 8),
                ("Recv", Align::Right, 8),
                ("Retr", Align::Right, 5),
                ("RTT", Align::Right, 8),
                ("Status", Align::Left, 6),
            ],
            &rows,
        );
    } else {
        let _ = writeln!(
            out,
            "{}",
            st.bold_cyan("▸ NETWORK FAILOVER PROBE (Concurrent Dual-Stack TCP Health)")
        );
        if let Some(note) = &report.network.note {
            write_kv_plain(&mut out, width, st, "Note         ", note, |s| st.dim(s));
        }
        let rows: Vec<Vec<String>> = report
            .network
            .nodes
            .iter()
            .map(|n| {
                let rtt = n
                    .rtt_ms
                    .map(|v| st.cyan(&format!("{v:.1} ms")))
                    .unwrap_or_else(|| st.dim("--"));
                vec![
                    st.bold(&n.region),
                    n.provider.clone(),
                    st.dim(&n.host),
                    rtt,
                    color_net_status(st, &n.status),
                ]
            })
            .collect();
        render_table(
            &mut out,
            st,
            &[
                ("Region", Align::Left, 7),
                ("Provider", Align::Left, 8),
                ("Endpoint", Align::Left, 24),
                ("TCP RTT", Align::Right, 8),
                ("Status", Align::Left, 8),
            ],
            &rows,
        );
    }
    let _ = writeln!(out);

    // 6. FINAL VERDICT (holistic 4-dimension scorecard at the end of the report)
    let _ = writeln!(out, "{}", st.bold_cyan("▸ FINAL VERDICT"));
    let box_border = "─".repeat(width - 4);
    let has_watches = !report.verdict.watches.is_empty();
    let box_style_fn: fn(&Styler, &str) -> String = if report.verdict.downgraded {
        Styler::red
    } else if has_watches {
        Styler::yellow
    } else {
        Styler::green
    };
    let _ = writeln!(out, "  {}", box_style_fn(&st, &format!("╭{box_border}╮")));

    let sc = &report.verdict.scorecard;
    let sc_segs = vec![
        format_subscore_badge(st, "CPU", &sc.cpu),
        format_subscore_badge(st, "MEM", &sc.memory),
        format_subscore_badge(st, "DISK", &sc.disk),
        format_subscore_badge(st, "NET", &sc.network),
    ];
    write_box_segments(
        &mut out,
        width,
        st,
        box_style_fn,
        "SCORECARD : ",
        &st.bold("SCORECARD : "),
        &sc_segs,
        &sep,
    );

    let title_style = |s: &str| {
        if report.verdict.downgraded {
            st.bold_red(s)
        } else if has_watches {
            st.bold_yellow(s)
        } else {
            st.bold_green(s)
        }
    };
    write_box_row(
        &mut out,
        width,
        st,
        box_style_fn,
        "PROFILE   : ",
        &st.dim("PROFILE   : "),
        &report.verdict.final_title,
        title_style,
    );

    for (i, w) in report.verdict.warnings.iter().enumerate() {
        let lbl = format!("Alert {:<3} : ", i + 1);
        write_box_row(
            &mut out,
            width,
            st,
            box_style_fn,
            &lbl,
            &st.bold_red(&lbl),
            w,
            |s| st.red(s),
        );
    }
    for (i, w) in report.verdict.watches.iter().enumerate() {
        let lbl = format!("Watch {:<3} : ", i + 1);
        write_box_row(
            &mut out,
            width,
            st,
            box_style_fn,
            &lbl,
            &st.bold_yellow(&lbl),
            w,
            |s| st.yellow(s),
        );
    }
    write_box_row(
        &mut out,
        width,
        st,
        box_style_fn,
        "Advice    : ",
        &st.dim("Advice    : "),
        &report.verdict.recommended_uses,
        |s| s.to_string(),
    );
    let _ = writeln!(out, "  {}", box_style_fn(&st, &format!("╰{box_border}╯")));

    // 7. EXECUTION TIMING
    if report.timings.total_ms > 0 {
        let t = &report.timings;
        let mem_t = match &report.memory {
            Some(m) if m.skipped_reason.is_none() => st.cyan(&format_duration_ms(t.memory_ms)),
            _ => st.dim("skipped"),
        };
        let disk_t = if report.disk.skipped_reason.is_some() {
            st.dim("skipped")
        } else {
            st.cyan(&format_duration_ms(t.disk_ms))
        };
        let net_t = if report.network.offline_skipped {
            st.dim("skipped")
        } else {
            st.cyan(&format_duration_ms(t.network_ms))
        };
        let _ = writeln!(out);
        let _ = writeln!(out, "{}", st.bold_cyan("▸ EXECUTION TIMING"));
        let timing_segs = vec![
            format!("Total {}", st.bold(&format_duration_ms(t.total_ms))),
            format!("Preflight {}", st.dim(&format_duration_ms(t.preflight_ms))),
            format!("CPU {}", st.cyan(&format_duration_ms(t.cpu_ms))),
            format!("Mem {mem_t}"),
            format!("Disk {disk_t}"),
            format!("Net {net_t}"),
        ];
        write_kv_segments(&mut out, width, st, "Elapsed      ", &timing_segs, &sep);
    }

    if !artifacts.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "{}", st.bold_cyan("▸ ARTIFACTS GENERATED"));
        for (kind, path) in artifacts {
            let lbl = format!("• {:<15}", kind);
            write_kv_plain(&mut out, width, st, &lbl, path, |s| st.dim(s));
        }
    }

    out
}

fn color_opt_metric(
    st: Styler,
    val: Option<f64>,
    warn_at: f64,
    crit_at: f64,
    suffix: &str,
) -> String {
    match val {
        Some(v) => color_metric(st, v, warn_at, crit_at, suffix),
        None => st.dim("N/A"),
    }
}

fn color_metric(st: Styler, val: f64, warn_at: f64, crit_at: f64, suffix: &str) -> String {
    let raw = format!("{val:.1}{suffix}");
    if val >= crit_at {
        st.bold_red(&raw)
    } else if val >= warn_at {
        st.yellow(&raw)
    } else {
        st.green(&raw)
    }
}

fn color_net_status(st: Styler, status: &str) -> String {
    if status.starts_with("ok") || status.starts_with("rtt") {
        st.green(status)
    } else if status.contains("circuit") {
        st.bold_red(status)
    } else {
        st.yellow(status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yabs_core::rating::Grade;

    #[test]
    fn banner_and_closed_verdict_box_align_at_any_adaptive_width() {
        for width in [78usize, 96usize] {
            for color in [false, true] {
                let st = Styler::new(color);
                let mut s = String::new();
                let border = "─".repeat(width - 2);
                let _ = writeln!(s, "{}", st.dim(&format!("╭{border}╮")));
                write_banner_line(
                    &mut s,
                    width,
                    st,
                    &format!("  {} · Deterministic Instrument", st.bold_cyan("YABS-NG v0.5.1")),
                );
                let _ = writeln!(s, "{}", st.dim(&format!("╰{border}╯")));

                let box_b = "─".repeat(width - 4);
                let _ = writeln!(s, "  {}", st.yellow(&format!("╭{box_b}╮")));
                let segs = vec![
                    format_subscore_badge(
                        st,
                        "CPU",
                        &SubScore {
                            grade: Grade::A,
                            health: HealthStatus::Pass,
                            detail: String::new(),
                        },
                    ),
                    format_subscore_badge(
                        st,
                        "MEM",
                        &SubScore {
                            grade: Grade::B,
                            health: HealthStatus::Watch,
                            detail: String::new(),
                        },
                    ),
                    format_subscore_badge(
                        st,
                        "DISK",
                        &SubScore {
                            grade: Grade::B,
                            health: HealthStatus::Pass,
                            detail: String::new(),
                        },
                    ),
                    format_subscore_badge(
                        st,
                        "NET",
                        &SubScore {
                            grade: Grade::A,
                            health: HealthStatus::Warn,
                            detail: String::new(),
                        },
                    ),
                ];
                write_box_segments(
                    &mut s,
                    width,
                    st,
                    Styler::yellow,
                    "SCORECARD : ",
                    &st.bold("SCORECARD : "),
                    &segs,
                    &st.dim(" │ "),
                );
                write_box_row(
                    &mut s,
                    width,
                    st,
                    Styler::yellow,
                    "PROFILE   : ",
                    &st.dim("PROFILE   : "),
                    "High-End (Balanced) · [WARN] Severe Oversell + Net Congestion (Stability Downgraded)",
                    |txt| st.bold_red(txt),
                );
                let _ = writeln!(s, "  {}", st.yellow(&format!("╰{box_b}╯")));

                for line in s.lines() {
                    assert_eq!(
                        visible_width(line),
                        width,
                        "misaligned width={width} color={color}: {line}"
                    );
                }
            }
        }
    }

    #[test]
    fn dynamic_table_keeps_vertical_bars_aligned_with_long_providers_and_colors() {
        let st = Styler::new(true);
        let mut out = String::new();
        let rows = vec![
            vec![
                st.bold("EU-West"),
                "LongProviderName".to_string(),
                st.cyan("1.45 Gbps"),
                st.bold_red("23.6k"),
            ],
            vec![
                st.bold("AP-East"),
                "Leaseweb".to_string(),
                st.cyan("487 Mbps"),
                st.dim("12"),
            ],
        ];
        render_table(
            &mut out,
            st,
            &[
                ("Region", Align::Left, 7),
                ("Provider", Align::Left, 8),
                ("Send", Align::Right, 8),
                ("Retr", Align::Right, 5),
            ],
            &rows,
        );
        let widths: Vec<usize> = out.lines().map(visible_width).collect();
        assert!(widths.len() == 4);
        assert!(
            widths.iter().all(|&w| w == widths[0]),
            "table row widths diverged: {widths:?}\n{out}"
        );
    }
}
