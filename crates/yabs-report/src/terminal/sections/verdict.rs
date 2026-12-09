use std::fmt::Write;
use crate::format::{format_duration_ms};
use crate::style::{Styler};
use crate::terminal::primitives::{format_subscore_badge, wrap_plain_text, write_box_row, write_box_segments, write_kv_plain, write_kv_segments, write_section_header};
use crate::terminal::table::{render_verdict_compact};
use yabs_core::bench_model::{ReportV1};
use crate::terminal::RenderCtx;

pub(crate) fn render_verdict_and_footer(out: &mut String, report: &ReportV1, artifacts: &[(&str, String)], ctx: &RenderCtx) {
    let width = ctx.width;
    let compact = ctx.compact;
    let full_audit = ctx.full_audit;
    let st = ctx.st;
    let sep = ctx.sep.as_str();

    // 6. FINAL VERDICT (holistic 4-dimension scorecard at the end of the report)
    write_section_header(out, width, compact, st, "▸ FINAL VERDICT");
    if compact {
        render_verdict_compact(out, width, st, &report.verdict);
    } else {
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
            out,
            width,
            st,
            box_style_fn,
            &st.bold("SCORECARD : "),
            &sc_segs,
            sep,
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
            out,
            width,
            st,
            box_style_fn,
            &st.dim("PROFILE   : "),
            &report.verdict.final_title,
            title_style,
        );

        for (i, w) in report.verdict.warnings.iter().enumerate() {
            let lbl = format!("Alert {:<3} : ", i + 1);
            write_box_row(
                out,
                width,
                st,
                box_style_fn,
                &st.bold_red(&lbl),
                w,
                |s| st.red(s),
            );
        }
        for (i, w) in report.verdict.watches.iter().enumerate() {
            let lbl = format!("Watch {:<3} : ", i + 1);
            write_box_row(
                out,
                width,
                st,
                box_style_fn,
                &st.bold_yellow(&lbl),
                w,
                |s| st.yellow(s),
            );
        }
        for (i, n) in report.verdict.notes.iter().enumerate() {
            let lbl = format!("Note {:<4} : ", i + 1);
            write_box_row(
                out,
                width,
                st,
                box_style_fn,
                &st.dim(&lbl),
                n,
                |s| st.dim(s),
            );
        }
        write_box_row(
            out,
            width,
            st,
            box_style_fn,
            &st.dim("Advice    : "),
            &report.verdict.recommended_uses,
            |s| s.to_string(),
        );
        let _ = writeln!(out, "  {}", box_style_fn(&st, &format!("╰{box_border}╯")));
    }

    // 7. EXECUTION TIMING (1-line dim footer in Quick mode vs full section in Full mode)
    let capped: Vec<_> = report.timings.stages.iter()
        .filter(|stage| stage.state == yabs_core::bench_model::StageState::BudgetCapped)
        .map(|stage| stage.stage.as_str()).collect();
    if !capped.is_empty() {
        write_kv_plain(out, width, compact, st, "Wall-clock cap", &capped.join(", "), |text| st.yellow(text));
    }
    if report.timings.total_ms > 0 {
        let t = &report.timings;
        let mem_plain = match &report.memory {
            Some(m) if m.skipped_reason.is_none() => format_duration_ms(t.memory_ms),
            _ => "skip".to_string(),
        };
        let disk_plain = if report.disk.skipped_reason.is_some() {
            "skip".to_string()
        } else {
            format_duration_ms(t.disk_ms)
        };
        let net_plain = if report.network.offline_skipped {
            "skip".to_string()
        } else {
            format_duration_ms(t.network_ms)
        };

        if full_audit {
            let _ = writeln!(out);
            write_section_header(out, width, compact, st, "▸ EXECUTION TIMING");
            let timing_segs = vec![
                format!("Total {}", st.bold(&format_duration_ms(t.total_ms))),
                format!("Pre {}", st.dim(&format_duration_ms(t.preflight_ms))),
                format!("CPU {}", st.cyan(&format_duration_ms(t.cpu_ms))),
                format!("Mem {}", if mem_plain == "skip" { st.dim("skip") } else { st.cyan(&mem_plain) }),
                format!("Disk {}", if disk_plain == "skip" { st.dim("skip") } else { st.cyan(&disk_plain) }),
                format!("Net {}", if net_plain == "skip" { st.dim("skip") } else { st.cyan(&net_plain) }),
            ];
            write_kv_segments(
                out,
                width,
                compact,
                st,
                "Elapsed      ",
                &timing_segs,
                sep,
            );
        } else {
            let footer = format!(
                "Elapsed {} (CPU {} · Mem {mem_plain} · Disk {disk_plain} · Net {net_plain}) · pass --full for audit",
                format_duration_ms(t.total_ms),
                format_duration_ms(t.cpu_ms),
            );
            for line in wrap_plain_text(&footer, width.saturating_sub(2), width.saturating_sub(4)) {
                let _ = writeln!(out, "  {}", st.dim(&line));
            }
        }
    }

    if !artifacts.is_empty() {
        let _ = writeln!(out);
        write_section_header(out, width, compact, st, "▸ ARTIFACTS GENERATED");
        for (kind, path) in artifacts {
            write_kv_plain(out, width, compact, st, kind, path, |s| st.dim(s));
        }
    }
}
