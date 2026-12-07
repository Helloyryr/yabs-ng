use std::fmt::Write;
use crate::format::{format_duration_ms};
use crate::terminal::primitives::{color_metric, color_opt_metric, compact_spaces, render_colored_sparkline, write_kv_plain, write_kv_segments, write_section_header};
use yabs_core::bench_model::{FullRunReport};
use yabs_core::envelope::IsolationMode;
use yabs_core::rating::{HealthStatus};
use crate::terminal::RenderCtx;

pub(crate) fn render_cpu(out: &mut String, report: &FullRunReport, ctx: &RenderCtx) {
    let width = ctx.width;
    let compact = ctx.compact;
    let st = ctx.st;
    let sep = ctx.sep.as_str();
    let env = &report.envelope;
    let sys = &report.system;
    let cpu = &report.cpu;
    let tel = &report.stability;

    // 2. CPU & STABILITY TELEMETRY
    let steals: Vec<f32> = report.telemetry_series.iter().map(|p| p.steal_pct).collect();
    let spark = render_colored_sparkline(&steals, if compact { 12 } else { 16 }, st);
    let flag_mark = |b: bool| if b { st.green("✔") } else { st.dim("✖") };
    let is_gb = cpu.score_label.starts_with("Geekbench");

    let suite_desc = if is_gb {
        format!("Official {} + 10s Jitter Probe", cpu.score_label)
    } else {
        "Seeded Deterministic Suite".to_string()
    };
    write_section_header(
        out,
        width,
        compact,
        st,
        &format!(
            "▸ CPU BENCHMARK & STABILITY TELEMETRY ({} {})",
            format_duration_ms(cpu.duration_secs * 1000),
            suite_desc
        ),
    );

    // Group ISA flags into one cohesive segment to prevent single-flag widow wrapping
    let clean_model = compact_spaces(&sys.cpu.model_name);
    let dot = st.dim(" · ");
    let flags_group = if sys.arch == "aarch64" || sys.arch == "arm64" {
        format!(
            "AES {}{dot}NEON {}{dot}SVE {}{dot}CRC32 {}",
            flag_mark(sys.cpu.aes_supported),
            flag_mark(sys.cpu.neon_supported),
            flag_mark(sys.cpu.sve_supported),
            flag_mark(sys.cpu.crc32_supported),
        )
    } else if sys.arch.starts_with("riscv") {
        format!(
            "AES {}{dot}Virt {}",
            flag_mark(sys.cpu.aes_supported),
            flag_mark(sys.cpu.virt_extensions),
        )
    } else {
        format!(
            "AES {}{dot}AVX2 {}{dot}AVX-512 {}",
            flag_mark(sys.cpu.aes_supported),
            flag_mark(sys.cpu.avx2_supported),
            flag_mark(sys.cpu.avx512_supported),
        )
    };
    write_kv_segments(
        out,
        width,
        compact,
        st,
        "Processor    ",
        &[
            format!("{} ({} logical)", st.bold(&clean_model), sys.cpu.logical_cores),
            flags_group,
        ],
        sep,
    );

    write_kv_segments(
        out,
        width,
        compact,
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
        sep,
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
            out,
            width,
            compact,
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
            sep,
        );
    } else if cpu.sustained_p50_score > 0.0 && cpu.sustained_p95_floor_score > 0.0 {
        write_kv_segments(
            out,
            width,
            compact,
            st,
            "Sustained    ",
            &[
                format!("P50 {}", st.cyan(&format!("{:.1}", cpu.sustained_p50_score))),
                format!("P95-Floor {floor_styled}{probe_tag}"),
            ],
            sep,
        );
    } else if cpu.sustained_p50_score > 0.0 {
        write_kv_segments(
            out,
            width,
            compact,
            st,
            "Short Burst  ",
            &[
                format!("P50 {}", st.cyan(&format!("{:.1}", cpu.sustained_p50_score))),
                format!("P95-Floor {}", st.dim("N/A (<5s window)")),
            ],
            sep,
        );
    }
    if let Some(url) = &cpu.result_url {
        write_kv_plain(out, width, compact, st, "Result URL   ", url, |s| {
            st.cyan(s)
        });
    }

    let steal_avg_s = color_metric(st, tel.avg_steal_pct, 2.0, 5.0, "%");
    let steal_p95_s = color_metric(st, tel.p95_steal_pct, 5.0, 10.0, "%");
    let steal_peak_s = color_metric(
        st,
        tel.max_steal_pct.max(tel.p95_steal_pct),
        5.0,
        10.0,
        "%",
    );
    let steal_gt5_s = color_metric(st, tel.steal_over_5_time_pct, 5.0, 15.0, "%");
    write_kv_segments(
        out,
        width,
        compact,
        st,
        "%Steal (1Hz) ",
        &[
            format!("{spark}  Avg {steal_avg_s}"),
            format!("P95 {steal_p95_s}"),
            format!("Peak {steal_peak_s}"),
            format!("{steal_gt5_s} time > 5%"),
        ],
        sep,
    );
    let is_low_core = matches!(
        env.isolation_mode,
        IsolationMode::SharedCoreBestEffort { .. } | IsolationMode::LogicalSeparated { .. }
    ) || sys.cpu.available_cpus.len() <= 2;
    let cpu_psi_styled = match tel.psi_cpu_some_pct {
        Some(v) => {
            let raw = format!("{v:.1}%");
            if v > 15.0 && report.verdict.scorecard.cpu.health == HealthStatus::Warn {
                st.bold_red(&raw)
            } else if (!is_low_core && v > 10.0) || (is_low_core && v > 45.0) {
                st.yellow(&raw)
            } else {
                st.green(&raw)
            }
        }
        None => st.dim("N/A"),
    };
    write_kv_segments(
        out,
        width,
        compact,
        st,
        "Throttling   ",
        &[
            format!(
                "cgroup {}",
                color_metric(st, tel.cgroup_throttled_pct, 2.0, 5.0, "%")
            ),
            format!("CPU PSI {cpu_psi_styled}"),
            format!(
                "Mem PSI {}",
                color_opt_metric(st, tel.psi_mem_some_pct, 2.0, 5.0, "%")
            ),
            format!("Freq drop {}", {
                let raw = format!("{:.1}%", tel.freq_drop_pct);
                if tel.freq_drop_pct >= 35.0
                    || (tel.freq_drop_pct >= 15.0
                        && report.verdict.scorecard.cpu.health == HealthStatus::Warn)
                {
                    st.bold_red(&raw)
                } else if tel.freq_drop_pct >= 10.0
                    && report.verdict.scorecard.cpu.health != HealthStatus::Pass
                {
                    st.yellow(&raw)
                } else if tel.freq_drop_pct >= 10.0 {
                    st.dim(&raw)
                } else {
                    st.green(&raw)
                }
            }),
        ],
        sep,
    );
    let _ = writeln!(out);
}

pub(crate) fn render_memory(out: &mut String, report: &FullRunReport, ctx: &RenderCtx) {
    let width = ctx.width;
    let compact = ctx.compact;
    let st = ctx.st;
    let sep = ctx.sep.as_str();

    // 3. MEMORY BANDWIDTH & CACHE LATENCY
    if let Some(mem) = &report.memory {
        write_section_header(
            out,
            width,
            compact,
            st,
            &format!("▸ MEMORY BANDWIDTH & CACHE LATENCY ({})", mem.engine),
        );
        if let Some(reason) = &mem.skipped_reason {
            write_kv_plain(out, width, compact, st, "Skipped      ", reason, |s| {
                st.dim(s)
            });
        } else {
            write_kv_segments(
                out,
                width,
                compact,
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
                        if mem.l3_bypassed == Some(false) {
                            format!(
                                "{}{}{}",
                                st.dim(&format!("({}T, {}M·", mem.threads_used, mem.buffer_mb)),
                                st.yellow("L3-fit"),
                                st.dim(")")
                            )
                        } else {
                            st.dim(&format!("({}T, {} MiB)", mem.threads_used, mem.buffer_mb))
                        }
                    ),
                ],
                sep,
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
                out,
                width,
                compact,
                st,
                "Latency      ",
                &[
                    format!("L1 {}", st.cyan(&format!("{:.2} ns", mem.l1_lat_ns))),
                    format!("L2 {}", st.cyan(&format!("{:.2} ns", mem.l2_lat_ns))),
                    format!("L3 {}", st.cyan(&format!("{:.2} ns", mem.l3_lat_ns))),
                    format!("DRAM {dram_styled}"),
                ],
                sep,
            );
        }
        let _ = writeln!(out);
    }
}
