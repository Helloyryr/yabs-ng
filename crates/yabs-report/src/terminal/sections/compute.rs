use crate::format::{
    cpu_reference_frequency, cpu_score_text, cpu_window_title, format_bytes, format_duration_ms,
    format_metric, format_threads, memory_bandwidth_scope, memory_latency, memory_latency_step,
    memory_region, memory_status, thp_backing,
};
use crate::terminal::primitives::{
    color_metric, compact_spaces, render_colored_sparkline, write_kv_plain, write_kv_segments,
    write_section_header,
};
use crate::terminal::table::{render_table_if_fits, Align};
use crate::terminal::RenderCtx;
use std::fmt::Write;
use yabs_core::bench_model::{Confidence, ReportV1};
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::rating::HealthStatus;

pub(crate) fn render_cpu(out: &mut String, report: &ReportV1, ctx: &RenderCtx) {
    let width = ctx.width;
    let compact = ctx.compact;
    let st = ctx.st;
    let sep = ctx.sep.as_str();
    let sys = &report.system;
    let macos = sys.os.as_deref() == Some("macos");
    let cpu = &report.cpu;
    let tel = &report.stability;

    // 2. CPU & STABILITY TELEMETRY
    let steals: Vec<f32> = report
        .telemetry_series
        .iter()
        .filter_map(|point| point.peak_steal().map(|v| v as f32))
        .collect();
    let metric = |v, warn, critical| {
        format_metric(v, ctx.full_audit, |pct| {
            color_metric(st, pct, warn, critical, "%")
        })
    };
    let flag_mark = |b: bool| if b { st.green("✔") } else { st.dim("✖") };
    let is_gb = cpu.score_label.starts_with("Geekbench");

    let suite_desc = cpu_window_title(report);
    write_section_header(
        out,
        width,
        compact,
        st,
        &format!("▸ CPU BENCHMARK & STABILITY TELEMETRY ({suite_desc})"),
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
            "AES {}{dot}AVX2 {}{dot}AVX-512 {}{dot}Virt {}",
            flag_mark(sys.cpu.aes_supported),
            flag_mark(sys.cpu.avx2_supported),
            flag_mark(sys.cpu.avx512_supported),
            flag_mark(sys.cpu.virt_extensions),
        )
    };
    let available = sys.cpu.available_cpus.len();
    let topology = if sys.cpu.topology.is_some() { crate::format::cpu_topology(sys) } else { sys.cpu.physical_cores.map_or_else(
        || format!("{available} logical available"),
        |physical| format!("{physical}P/{available}L available"),
    ) };
    let mut processor = vec![format!("{} ({topology})", st.bold(&clean_model))];
    processor.extend(cpu_reference_frequency(&sys.cpu));
    processor.push(flags_group);
    write_kv_segments(
        out,
        width,
        compact,
        st,
        "Processor    ",
        &processor,
        sep,
    );

    let multi_capped = report.multi_core_capped();
    let single_capped = report.cpu_budget_capped() && cpu.single_core_score <= 0.0;
    let score = |value, capped| {
        let text = cpu_score_text(value, capped, 1);
        if capped { st.dim(&text) } else { st.bold_cyan(&text) }
    };
    let single_score = score(cpu.single_core_score, single_capped);
    let multi_score = if multi_capped {
        score(cpu.multi_core_score, true)
    } else {
        format!(
            "{} ({}T)",
            score(cpu.multi_core_score, false),
            cpu.threads_used
        )
    };
    let mut scores = vec![
        format!("Single-Core {single_score}"),
        format!("Multi-Core {multi_score} {}", st.dim(&format!("[{}]", cpu.score_label))),
    ];
    if cpu.threads_used > 1 && !multi_capped {
        scores.push(cpu.scaling().map_or_else(|| "Scaling N/A".into(), |ratio| format!("{ratio:.2}x scaling")));
    }
    write_kv_segments(out, width, compact, st, "Score", &scores, sep);
    if let Some(subscores) = &cpu.subscores {
        write_kv_plain(out, width, compact, st, "Subscores", &crate::format::cpu_subscores(subscores), str::to_owned);
        if ctx.full_audit {
            render_kernels(out, report, ctx);
        }
    }


    let probe_tag = if is_gb {
        format!(" {}", st.dim("[10s probe]"))
    } else {
        String::new()
    };
    if let Some(p50) = cpu.sustained_p50_score.value() {
        let mut values = vec![format!("P50 {}", st.cyan(&format!("{p50:.1}")))];
        if let Some(floor) = cpu.sustained_p95_floor_score.value() {
            let mut label = format!("P95 floor {}", st.cyan(&format!("{floor:.1}")));
            if let Some(drop) = tel.sustained_p95_floor_drop_pct.value() {
                label.push_str(&format!(" ({drop:.1}% below P50)"));
            }
            values.push(label);
        } else if ctx.full_audit {
            values.push(format!(
                "P95 floor {}",
                format_metric(cpu.sustained_p95_floor_score, true, |v| format!("{v:.1}"))
            ));
        }
        if is_gb {
            values.push(probe_tag.trim().to_string());
        }
        write_kv_segments(out, width, compact, st, "Sustained    ", &values, sep);
    }
    if let Some(burst) = cpu.burst_score.value() {
        let decay = if (cpu.kernels.is_empty() && cpu.confidence == Some(Confidence::Noisy))
            || cpu.burst_to_sustained_decay_pct == Metric::Unavailable(UnavailReason::NotApplicable)
        {
            "N/A (early contention / noisy)".into()
        } else {
            format_metric(cpu.burst_to_sustained_decay_pct, true, |decay| format!("{decay:.1}%"))
        };
        write_kv_segments(
            out,
            width,
            compact,
            st,
            "CPU Trend    ",
            &[
                format!("Early mean {burst:.1}"),
                format!("Sustained decay {decay}"),
            ],
            sep,
        );
    }
    if let Some(method) = &cpu.method {
        write_kv_segments(
            out, width, compact, st, "CPU Windows",
            &[
                format!("Single warm-up {} / measured {}", format_duration_ms(method.single_warmup_ms), format_duration_ms(method.single_window_ms)),
                format!("Multi warm-up {} / measured {}", format_duration_ms(method.multi_warmup_ms), format_duration_ms(method.multi_window_ms)),
            ], sep,
        );
        let provenance: Vec<_> = [
            method.optimization_level.as_ref().map(|opt| format!("opt-level={opt}")),
            method.sha256_kernel.as_ref().map(|kernel| format!("SHA-256 {kernel}")),
        ].into_iter().flatten().collect();
        if !provenance.is_empty() {
            write_kv_segments(out, width, compact, st, "CPU build", &provenance, sep);
        }
        let pct = |value: Option<f64>| value.map_or_else(|| "N/A".into(), |v| format!("{v:.1}%"));
        if !method.single_slice_scores.is_empty() || !method.multi_slice_scores.is_empty() {
            write_kv_segments(out, width, compact, st, "CPU Variance", &[
                format!("Single CV {} / IQR {} / {} slices", pct(cpu.sc_cv_pct), pct(cpu.sc_iqr_pct), method.single_slice_scores.len()),
                format!("Multi CV {} / IQR {} / {} slices", pct(cpu.mc_cv_pct), pct(cpu.mc_iqr_pct), method.multi_slice_scores.len()),
                format!("Confidence {}", cpu.confidence.map_or("N/A", yabs_core::bench_model::Confidence::as_str)),
            ], sep);
        }
    }
    if let Some(url) = &cpu.result_url {
        write_kv_plain(out, width, compact, st, "Result URL   ", url, |s| {
            st.cyan(s)
        });
    }

    if !macos {
    let mut steal_segments = vec![format!("Avg {}", metric(tel.avg_steal_pct, 2.0, 5.0))];
    if !steals.is_empty() {
        if steals.len() >= 5 {
            steal_segments.insert(
                0,
                render_colored_sparkline(&steals, if compact { 12 } else { 16 }, st),
            );
        }
        if steals.len() >= 5 || ctx.full_audit {
            steal_segments.push(format!("P95 {}", metric(tel.p95_steal_pct, 5.0, 10.0)));
        }
        steal_segments.push(format!("Peak {}", metric(tel.max_steal_pct, 5.0, 10.0)));
        let units = if report.telemetry_series.iter().any(|point| point.sample_count.is_some()) {
            "buckets"
        } else {
            "samples"
        };
        steal_segments.push(format!("{} {units}", steals.len()));
    }
    write_kv_segments(
        out,
        width,
        compact,
        st,
        "Host steal",
        &steal_segments,
        sep,
    );
    let cpu_psi = format_metric(tel.psi_cpu_some_pct, ctx.full_audit, |v| {
        let raw = format!("{v:.1}%");
        if v >= 15.0 { st.bold_red(&raw) } else if v >= 5.0 { st.yellow(&raw) } else { st.green(&raw) }
    });
    let cpu_psi_styled = match tel.cpu_psi_basis {
        Some(yabs_core::rating::CpuPsiBasis::WindowTotal) => format!("{cpu_psi} (window total)"),
        Some(yabs_core::rating::CpuPsiBasis::Avg10) => format!("{cpu_psi} (avg10 fallback)"),
        None => cpu_psi,
    };
    let cgroup = metric(tel.cgroup_throttled_pct, 2.0, 10.0);
    let mut throttling = vec![format!("cgroup {cgroup}")];
    if let Some(multi) = tel.multi_core_cpu_psi_pct {
        for (label, value) in [("Idle PSI", tel.idle_cpu_psi_pct), ("SC PSI", tel.single_core_cpu_psi_pct), ("MC PSI", Some(multi))] {
            if let Some(value) = value {
                let saturated = label == "MC PSI" && tel.self_induced_cpu_psi == Some(true);
                let displayed = if saturated {
                    format_metric(value, ctx.full_audit, |v| format!("{v:.1}% (consistent with full load)"))
                } else {
                    metric(value, 5.0, 15.0)
                };
                throttling.push(format!("{label} {displayed}"));
            }
        }
        if tel.cpu_psi_basis == Some(yabs_core::rating::CpuPsiBasis::Avg10) {
            throttling.push(format!("System CPU PSI {cpu_psi_styled}"));
        }
    } else {
        throttling.push(format!("System CPU PSI {cpu_psi_styled}"));
    }
    if let Some(busy) = tel.idle_cpu_busy_pct {
        throttling.push(format!("Idle-window CPU busy {busy:.1}%"));
    }
    throttling.extend([
            format!("System Mem PSI {}", metric(tel.psi_mem_some_pct, 2.0, 5.0)),
            format!(
                "Freq drop {}",
                format_metric(tel.freq_drop_pct, ctx.full_audit, |pct| {
                    let raw = format!("{pct:.1}%");
                    if pct >= 35.0
                        || (pct >= 15.0
                            && report.verdict.scorecard.cpu.health == HealthStatus::Warn)
                    {
                        st.bold_red(&raw)
                    } else if pct >= 10.0
                        && report.verdict.scorecard.cpu.health != HealthStatus::Pass
                    {
                        st.yellow(&raw)
                    } else if pct >= 10.0 {
                        st.dim(&raw)
                    } else {
                        st.green(&raw)
                    }
                })
            ),
    ]);
    write_kv_segments(out, width, compact, st, "Throttling", &throttling, sep);
    }
    let _ = writeln!(out);
}

fn render_kernels(out: &mut String, report: &ReportV1, ctx: &RenderCtx) {
    let Some(first) = report.cpu.kernels.first() else { return };
    let single_threaded = report.cpu.threads_used == 1;
    let sustained_label = if single_threaded { "1T" } else { "MC" };
    write_kv_segments(out, ctx.width, ctx.compact, ctx.st, "CPU Rounds", &[
        format!("SC {}", first.single_round_ops_per_sec.len()),
        format!("{sustained_label} {}", first.multi_round_ops_per_sec.len()),
        format!("{} slices per round", 2 * report.cpu.kernels.len()),
    ], &ctx.sep);
    let headers = [
        ("Kernel", Align::Left, 0), ("Category", Align::Left, 0),
        ("SC", Align::Right, 0), (sustained_label, Align::Right, 0), ("Scaling", Align::Right, 0),
    ];
    let rows: Vec<_> = report.cpu.kernels.iter().map(|kernel| {
        let category = kernel.category.short_label();
        vec![
            kernel.id.clone(), category.into(), format!("{:.0}", kernel.single_score),
            kernel.multi_score.map_or_else(|| "–".into(), |score| format!("{score:.0}")),
            if single_threaded { "--".into() } else {
                kernel.multi_score.filter(|_| kernel.single_score > 0.0)
                    .map_or_else(|| "–".into(), |mc| format!("{:.2}x", mc / kernel.single_score))
            },
        ]
    }).collect();
    if !render_table_if_fits(out, ctx.st, &headers, &rows, ctx.width) {
        for row in rows {
            write_kv_segments(out, ctx.width, ctx.compact, ctx.st, &row[0], &[
                row[1].clone(), format!("SC {}", row[2]), format!("{sustained_label} {}", row[3]), row[4].clone(),
            ], &ctx.sep);
        }
    }
}

pub(crate) fn render_memory(out: &mut String, report: &ReportV1, ctx: &RenderCtx) {
    let width = ctx.width;
    let compact = ctx.compact;
    let st = ctx.st;
    let sep = ctx.sep.as_str();
    let Some(mem) = &report.memory else { return };

    write_section_header(out, width, compact, st, "▸ MEMORY BANDWIDTH & WORKING-SET LATENCY");
    if let Some(reason) = memory_status(report) {
        write_kv_plain(out, width, compact, st, "Bandwidth", reason, |s| st.dim(s));
    } else {
        write_kv_segments(out, width, compact, st, "Throughput", &[
            format!("Read {:.2} GB/s", mem.seq_read_gbps),
            format!("Write {:.2} GB/s", mem.seq_write_gbps),
            format!("Copy {:.2} GB/s", mem.seq_copy_gbps),
            format_threads(mem.threads_used),
        ], sep);
        write_kv_plain(out, width, compact, st, "Bandwidth", memory_bandwidth_scope(mem.l3_bypassed), |s| st.dim(s));
    }

    if let Some(method) = &mem.method {
        if let Some([read, write, copy]) = method.bandwidth_cv_pct {
            write_kv_segments(out, width, compact, st, "Bandwidth CV", &[
                format!("Read {read:.1}%"), format!("Write {write:.1}%"), format!("Copy {copy:.1}%"),
            ], sep);
        }
        write_kv_segments(out, width, compact, st, "Memory plan", &[
            format!("Budget {}", format_bytes(method.allocation_budget_bytes)),
            format!("Array {} (2 total {})", format_bytes(method.bytes_per_bandwidth_array), format_bytes(method.bytes_per_bandwidth_array.saturating_mul(2))),
            format!("Array target {}", method.bandwidth_target_array_bytes.map_or_else(|| "N/A".into(), format_bytes)),
            format!("DRAM target {}", format_bytes(method.dram_target_bytes)),
        ], sep);
        let cache = &method.cache;
        let cpu = method.latency_cpu.map_or_else(|| "unbound".to_string(), |cpu| format!("CPU {cpu}"));
        write_kv_segments(out, width, compact, st, "Cache scope", &[
            cpu,
            format!("{} {}", if report.system.os.as_deref() == Some("macos") { "Max cluster LLC" } else { "Local LLC" },
                cache.llc_bytes.map_or_else(|| "N/A".into(), format_bytes)),
            format!("Bandwidth LLC {}", method.bandwidth_llc_bytes.map_or_else(|| "N/A".into(), format_bytes)),
        ], sep);
        let macos = report.system.os.as_deref() == Some("macos");
        if macos {
            write_kv_plain(out, width, compact, st, "THP", "N/A (not applicable on macOS)", |text| st.dim(text));
        }
        for (index, point) in method.latency.iter().enumerate() {
            let advice = format_metric(point.thp_advice, true, |accepted| {
                if accepted { "accepted" } else { "rejected" }.into()
            });
            let mut segments = vec![
                format!("{} {} ({:.2} ns)", memory_region(method.latency_region(point)), format_bytes(point.working_set_bytes), point.latency_ns),
                format!("Range {:.2}–{:.2} ns", point.min_latency_ns, point.max_latency_ns),
            ];
            if !macos {
                segments.push(format!("THP advice {advice}"));
                segments.push(format!("PMD THP {}", thp_backing(point)));
            }
            if let Some(step) = memory_latency_step(method, index) {
                segments.push(format!("Latency step {step}"));
            }
            write_kv_segments(out, width, compact, st, "Pointer chase", &segments, sep);
        }
    } else {
        write_kv_segments(out, width, compact, st, "Latency", &[
            format!("L1 {}", memory_latency(mem.l1_lat_ns)),
            format!("L2 {}", memory_latency(mem.l2_lat_ns)),
            format!("L3 {}", memory_latency(mem.l3_lat_ns)),
            format!("DRAM {}", memory_latency(mem.dram_lat_ns)),
        ], sep);
    }
    let _ = writeln!(out);
}
