use crate::format::{escape_html, official_result_link};
use crate::terminal::{render_terminal_with_options, RenderOptions, TerminalView};
use std::fmt::Write;
use yabs_core::bench_model::ReportV1;

pub fn render_markdown(report: &ReportV1) -> String {
    let verdict = &report.verdict;
    let mut out = format!(
        "# yabs-ng audit\n\n{}\n\n{}\n\n",
        escape(&report.envelope.timestamp_utc),
        escape(&verdict.final_title),
    );
    let _ = writeln!(out, "| Area | Grade | Health |\n| --- | --- | --- |");
    for (area, score) in [
        ("CPU", &verdict.scorecard.cpu),
        ("Memory", &verdict.scorecard.memory),
        ("Disk", &verdict.scorecard.disk),
        ("Network", &verdict.scorecard.network),
    ] {
        let _ = writeln!(
            out,
            "| {area} | {} | {} |",
            score.grade,
            score.status_label()
        );
    }
    if !verdict.warnings.is_empty() || !verdict.watches.is_empty() {
        let _ = writeln!(out, "\n## Findings\n");
        for finding in verdict.warnings.iter().chain(&verdict.watches) {
            let _ = writeln!(out, "- {}", escape(finding));
        }
    }
    if let Some(url) = &report.cpu.result_url {
        let _ = writeln!(out, "\nOfficial Geekbench result · {}", official_result_link(url));
    }
    let audit = render_terminal_with_options(
        report,
        &[],
        RenderOptions {
            view: TerminalView::Audit,
            ..RenderOptions::plain_default()
        },
    );
    let fence = audit.split(|ch| ch != '~').map(str::len).max().unwrap_or(0) + 1;
    let fence = "~".repeat(fence.max(3));
    let _ = write!(
        out,
        "\n## Measurement details\n\n{fence}text\n{audit}{fence}\n"
    );
    out
}

fn escape(text: &str) -> String {
    escape_html(&text.replace(['\r', '\n'], " "))
        .replace('[', "&#91;")
        .replace(']', "&#93;")
        .replace('*', "&#42;")
        .replace('_', "&#95;")
        .replace('@', "&#64;")
}
