use crate::format::{execution_phases, format_duration_ms};
use crate::style::Styler;
use crate::terminal::primitives::{
    format_subscore_badge, write_box_row, write_box_segments, write_kv_plain, write_kv_segments,
    write_section_header,
};
use crate::terminal::table::render_verdict_compact;
use crate::terminal::RenderCtx;
use std::fmt::Write;
use yabs_core::bench_model::{ReportV1, StageState};

pub(crate) fn render_verdict(out: &mut String, report: &ReportV1, ctx: &RenderCtx) {
    let width = ctx.width;
    let compact = ctx.compact;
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
            write_box_row(out, width, st, box_style_fn, &st.bold_red(&lbl), w, |s| {
                st.red(s)
            });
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
            write_box_row(out, width, st, box_style_fn, &st.dim(&lbl), n, |s| {
                st.dim(s)
            });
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
}

pub(crate) fn render_timing(out: &mut String, report: &ReportV1, ctx: &RenderCtx) {
    let width = ctx.width;
    let compact = ctx.compact;
    let st = ctx.st;
    let sep = ctx.sep.as_str();
    // 7. EXECUTION TIMING (1-line dim footer in Quick mode vs full section in Full mode)
    let capped: Vec<_> = report
        .timings
        .stages
        .iter()
        .filter(|stage| stage.state == StageState::BudgetCapped)
        .map(|stage| stage.stage.as_str())
        .collect();
    if !capped.is_empty() {
        write_kv_plain(
            out,
            width,
            compact,
            st,
            "Wall-clock cap",
            &capped.join(", "),
            |text| st.yellow(text),
        );
    }
    if report.timings.total_ms > 0 {
        let total = format_duration_ms(report.timings.total_ms);
        let [pre_plain, cpu_plain, mem_plain, disk_plain, net_plain] = execution_phases(report);

        let _ = writeln!(out);
        write_section_header(out, width, compact, st, "▸ EXECUTION TIMING");
        let timing_segs = vec![
            format!("Total {}", st.bold(&total)),
            format!("Pre {}", st.dim(&pre_plain)),
            format!("CPU {}", st.cyan(&cpu_plain)),
            format!(
                "Mem {}",
                if mem_plain == "skip" {
                    st.dim("skip")
                } else {
                    st.cyan(&mem_plain)
                }
            ),
            format!(
                "Disk {}",
                if disk_plain == "skip" {
                    st.dim("skip")
                } else {
                    st.cyan(&disk_plain)
                }
            ),
            format!(
                "Net {}",
                if net_plain == "skip" {
                    st.dim("skip")
                } else {
                    st.cyan(&net_plain)
                }
            ),
        ];
        write_kv_segments(out, width, compact, st, "Elapsed      ", &timing_segs, sep);
    }
}

pub(crate) fn render_artifacts(out: &mut String, artifacts: &[(&str, String)], ctx: &RenderCtx) {
    let width = ctx.width;
    let compact = ctx.compact;
    let st = ctx.st;
    if !artifacts.is_empty() {
        let _ = writeln!(out);
        write_section_header(out, width, compact, st, "▸ ARTIFACTS GENERATED");
        for (kind, path) in artifacts {
            write_kv_plain(out, width, compact, st, kind, path, |s| st.dim(s));
        }
    }
}
