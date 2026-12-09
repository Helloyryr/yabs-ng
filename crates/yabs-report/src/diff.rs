use std::fmt::Write;

use yabs_core::diff::{normalized_verdict_title, MetricDiff, Mode, ReportDiff, Severity, Status};
use yabs_core::rating::Verdict;

use crate::style::{detect_terminal_width, visible_width};
use crate::terminal::primitives::wrap_plain_text;

fn mode(diff: &ReportDiff<'_>) -> &'static str {
    match diff.mode {
        Mode::Compare => "Compare",
        Mode::Regression => "Regression",
    }
}

fn severity(level: Severity) -> &'static str {
    match level {
        Severity::Breaking => "BREAKING",
        Severity::Warn => "WARN",
        Severity::Info => "INFO",
    }
}

fn status(m: &MetricDiff) -> String {
    match m.status {
        Status::Unavailable => "N/A".into(),
        Status::Incomparable => format!(
            "INCOMPARABLE ({})",
            m.reason.as_deref().unwrap_or("different methods")
        ),
        Status::NoBaseline => "N/A (no % base)".into(),
        Status::Noise => "~ noise".into(),
        Status::Improved => "improved".into(),
        Status::Regression => "regression".into(),
        Status::Observed => "observed".into(),
    }
}

fn number(value: Option<f64>) -> String {
    let Some(value) = value else {
        return "N/A".into();
    };
    if value >= 1_000_000.0 || (0.0 < value && value < 0.01) {
        format!("{value:.1e}")
    } else {
        format!("{value:.2}")
    }
}

fn delta(m: &MetricDiff) -> String {
    m.delta_pct.map_or_else(
        || "N/A".into(),
        |d| {
            if d.abs() >= 100_000.0 {
                format!("{d:+.1e}%")
            } else {
                format!("{d:+.2}%")
            }
        },
    )
}

fn sanitized(s: &str, ascii: bool) -> String {
    s.chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
                ' '
            } else if ascii && !ch.is_ascii() {
                match ch {
                    '·' => '|',
                    '—' | '–' => '-',
                    _ => '?',
                }
            } else {
                ch
            }
        })
        .collect()
}

fn line(out: &mut String, text: &str, width: usize, ascii: bool) {
    for part in wrap_plain_text(&sanitized(text, ascii), width, width) {
        let _ = writeln!(out, "{part}");
    }
}

fn pad(text: &str, width: usize, right: bool) -> String {
    let spaces = " ".repeat(width.saturating_sub(visible_width(text)));
    if right {
        format!("{spaces}{text}")
    } else {
        format!("{text}{spaces}")
    }
}

fn verdict(v: &Verdict) -> String {
    let s = &v.scorecard;
    format!(
        "{} [CPU {} {}, MEM {} {}, DISK {} {}, NET {} {}]",
        normalized_verdict_title(v),
        s.cpu.grade.as_str(),
        s.cpu.status_label(),
        s.memory.grade.as_str(),
        s.memory.status_label(),
        s.disk.grade.as_str(),
        s.disk.status_label(),
        s.network.grade.as_str(),
        s.network.status_label()
    )
}

fn display_metrics(metrics: &[MetricDiff]) -> (Vec<&MetricDiff>, Option<String>) {
    let (omitted, visible): (Vec<_>, Vec<_>) = metrics.iter().partition(|metric| {
        metric.status == Status::Unavailable && metric.base.is_none() && metric.target.is_none()
    });
    if omitted.is_empty() {
        return (visible, None);
    }

    let groups: Vec<_> = [
        ("cpu.", "CPU"),
        ("memory.", "memory"),
        ("disk.", "disk"),
        ("network.", "network"),
        ("stability.", "stability telemetry"),
    ]
    .into_iter()
    .filter(|(prefix, _)| omitted.iter().any(|metric| metric.key.starts_with(prefix)))
    .map(|(_, group)| group)
    .collect();
    let count = omitted.len();
    let unit = if count == 1 { "metric" } else { "metrics" };
    let mut summary = format!("Omitted (both N/A): {count} {unit}");
    if !groups.is_empty() {
        let _ = write!(summary, " ({})", groups.join(", "));
    }
    (visible, Some(summary))
}

fn terminal_row(out: &mut String, left: &str, state: &str, width: usize, ascii: bool) {
    if visible_width(left) + visible_width(state) <= width {
        let _ = writeln!(out, "{left}{state}");
    } else {
        let _ = writeln!(out, "{}", left.trim_end());
        line(out, state, width, ascii);
    }
}

pub fn terminal(diff: &ReportDiff<'_>, ascii: bool) -> String {
    let width = detect_terminal_width();
    let divider = if ascii { "-" } else { "─" }.repeat(width);
    let arrow = if ascii { "->" } else { "→" };
    let separator = if ascii { "|" } else { "·" };
    let mut out = format!(
        "YABS-NG Diff {separator} {}\n{divider}\nEnvelope\n",
        mode(diff)
    );
    if diff.envelope_checks.is_empty() {
        out.push_str("No envelope differences\n");
    }
    for check in &diff.envelope_checks {
        line(
            &mut out,
            &format!(
                "[{}] {}  {} {arrow} {}",
                severity(check.severity),
                check.field,
                check.base,
                check.target
            ),
            width,
            ascii,
        );
    }
    let _ = writeln!(out, "\n{divider}");
    let (metrics, omitted) = display_metrics(&diff.metrics);
    if width >= 78 {
        let row = |label: &str, base: &str, target: &str, delta: &str| {
            format!(
                "{} {} {} {}  ",
                pad(label, 24, false),
                pad(base, 11, true),
                pad(target, 11, true),
                pad(delta, 11, true)
            )
        };
        let _ = writeln!(out, "{}Status", row("Metric", "Base", "Target", "Delta"));
        for m in metrics {
            let left = row(
                &format!("{} ({})", m.label, m.unit),
                &number(m.base),
                &number(m.target),
                &delta(m),
            );
            terminal_row(&mut out, &left, &status(m), width, ascii);
        }
    } else {
        let row = |base: &str, target: &str, delta: &str| {
            format!(
                "{} {} {}  ",
                pad(base, 9, true),
                pad(target, 10, true),
                pad(delta, 11, true)
            )
        };
        let _ = writeln!(out, "Metric\n{}Status", row("Base", "Target", "Delta"));
        for m in metrics {
            let _ = writeln!(out, "{} ({})", m.label, m.unit);
            let left = row(&number(m.base), &number(m.target), &delta(m));
            terminal_row(&mut out, &left, &status(m), width, ascii);
        }
    }

    if let Some(summary) = omitted {
        line(&mut out, &summary, width, ascii);
    }

    let _ = writeln!(
        out,
        "\n{divider}\nVerdict {separator} {}",
        if diff.verdict.changed {
            "changed"
        } else {
            "unchanged"
        }
    );
    line(
        &mut out,
        &format!("Base   {}", verdict(diff.verdict.base)),
        width,
        ascii,
    );
    line(
        &mut out,
        &format!("Target {}", verdict(diff.verdict.target)),
        width,
        ascii,
    );
    if diff.exit_reason != "ok" {
        line(
            &mut out,
            &format!("Exit {} ({})", diff.exit_code(), diff.exit_reason),
            width,
            ascii,
        );
    }
    out
}

fn escape_markdown(s: &str) -> String {
    let mut escaped = String::new();
    for ch in sanitized(s, false).chars() {
        match ch {
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '&' => escaped.push_str("&amp;"),
            '|' | '\\' | '`' | '[' | ']' | '_' | '*' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            _ => escaped.push(ch),
        }
    }
    escaped
}

pub fn markdown(diff: &ReportDiff<'_>) -> String {
    let mut out = format!("# YABS-NG Diff · {}\n\n## Envelope\n\n", mode(diff));
    if diff.envelope_checks.is_empty() {
        out.push_str("No envelope differences.\n");
    } else {
        out.push_str("| Level | Field | Base | Target |\n| --- | --- | --- | --- |\n");
        for c in &diff.envelope_checks {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} |",
                severity(c.severity),
                escape_markdown(c.field),
                escape_markdown(&c.base),
                escape_markdown(&c.target)
            );
        }
    }
    out.push_str("\n## Metrics\n\n| Metric | Base | Target | Delta | Status |\n| --- | ---: | ---: | ---: | --- |\n");
    let (metrics, omitted) = display_metrics(&diff.metrics);
    for m in metrics {
        let _ = writeln!(
            out,
            "| {} ({}) | {} | {} | {} | {} |",
            m.label,
            m.unit,
            number(m.base),
            number(m.target),
            delta(m),
            escape_markdown(&status(m))
        );
    }
    if let Some(summary) = omitted {
        let _ = writeln!(out, "\n{summary}");
    }
    let _ = writeln!(
        out,
        "\n## Verdict · {}\n\n- Base: {}\n- Target: {}",
        if diff.verdict.changed {
            "changed"
        } else {
            "unchanged"
        },
        escape_markdown(&verdict(diff.verdict.base)),
        escape_markdown(&verdict(diff.verdict.target))
    );
    if diff.exit_reason != "ok" {
        let _ = writeln!(out, "\nExit {} (`{}`)", diff.exit_code(), diff.exit_reason);
    }
    out
}
