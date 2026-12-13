pub(crate) mod primitives;
mod sections;
mod simple;
mod table;
#[cfg(test)]
mod tests;

use crate::format::{format_utc_banner_time, network_mode, resolve_run_profile};
use crate::style::{
    detect_color_enabled, detect_terminal_width, visible_width, ColorMode, Styler, TerminalPalette, TERMINAL_PALETTE, MAX_RENDER_WIDTH,
    MIN_RENDER_WIDTH, NARROW_MIN_WIDTH,
};
use serde::{Deserialize, Serialize};
use unicode_width::UnicodeWidthChar;
use yabs_core::bench_model::ReportV1;
use yabs_core::rating::{HealthStatus, SubScore};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RenderOptions {
    pub width: usize,
    pub color: bool,
    pub view: TerminalView,
    pub ascii: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TerminalView {
    #[default]
    Auto,
    Simple,
    Audit,
}

impl TerminalView {
    fn is_audit(self, run_profile: &str) -> bool {
        match self {
            Self::Auto => run_profile.starts_with("Full") || run_profile == "Soak",
            Self::Simple => false,
            Self::Audit => true,
        }
    }
}

impl RenderOptions {
    pub fn detect(color_mode: ColorMode) -> Self {
        Self {
            width: detect_terminal_width(),
            color: detect_color_enabled(color_mode),
            view: TerminalView::Auto,
            ascii: false,
        }
    }

    /// Resolve the report view for status lines written after the terminal report.
    pub fn for_report(mut self, report: &ReportV1) -> Self {
        self.view = if self.view.is_audit(&resolve_run_profile(report)) {
            TerminalView::Audit
        } else {
            TerminalView::Simple
        };
        self
    }

    pub fn plain_default() -> Self {
        Self {
            width: MAX_RENDER_WIDTH,
            color: false,
            view: TerminalView::Auto,
            ascii: false,
        }
    }
}

pub(crate) struct RenderCtx {
    pub(crate) width: usize,
    pub(crate) compact: bool,
    pub(crate) full_audit: bool,
    pub(crate) st: Styler,
    pub(crate) sep: String,
    pub(crate) run_profile: String,
    pub(crate) ts_banner: String,
    pub(crate) uploaded: bool,
    pub(crate) mode_str: &'static str,
    pub(crate) privacy_str: &'static str,
}

pub fn render_terminal(report: &ReportV1, artifacts: &[(&str, String)]) -> String {
    render_terminal_with_options(report, artifacts, RenderOptions::plain_default())
}

pub fn render_terminal_with_options(
    report: &ReportV1,
    artifacts: &[(&str, String)],
    opts: RenderOptions,
) -> String {
    render_sections(report, artifacts, opts).full_text()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LayoutHint {
    Single,
    Tabs,
}

#[derive(Debug, Serialize)]
pub struct TerminalSection {
    pub id: &'static str,
    pub label: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub badge: Option<&'static str>,
    pub ansi: String,
}

#[derive(Debug, Serialize)]
pub struct TerminalSnapshot {
    pub version: u8,
    pub width: usize,
    pub layout_hint: LayoutHint,
    pub palette: TerminalPalette,
    pub header_ansi: String,
    pub verdict_ansi: String,
    pub sections: Vec<TerminalSection>,
    pub full_ansi: String,
}

struct RenderedSections {
    width: usize,
    header: String,
    details: Vec<TerminalSection>,
    verdict: String,
    timing: String,
    footer: String,
}

impl RenderedSections {
    fn full_text(&self) -> String {
        let mut text = self.header.clone();
        for section in &self.details {
            text.push_str(&section.ansi);
        }
        text.push_str(&self.verdict);
        text.push_str(&self.timing);
        text.push_str(&self.footer);
        text
    }
}

/// Render a share snapshot from an already redacted report, using the same
/// section renderers as stdout and omitting local artifact paths.
pub fn render_terminal_view(report: &ReportV1, opts: RenderOptions) -> TerminalSnapshot {
    let mut rendered = render_sections(report, &[], opts);
    let full_ansi = rendered.full_text();
    rendered.details.retain(|section| {
        !section.ansi.trim().is_empty()
            && match section.id {
                "memory" => report.memory.is_some(),
                "disk" => !report.preflight.skip_disk,
                "network" => !report.network.offline_skipped,
                _ => true,
            }
    });
    let effective_sections = rendered.details.len();
    let timing = rendered.timing + &rendered.footer;
    if !timing.trim().is_empty() {
        rendered.details.push(TerminalSection {
            id: "timing",
            label: "Timing",
            badge: None,
            ansi: timing,
        });
    }
    let layout_hint = if effective_sections <= 3 || full_ansi.lines().count() <= 45 {
        LayoutHint::Single
    } else {
        LayoutHint::Tabs
    };
    TerminalSnapshot {
        version: 1,
        width: rendered.width,
        layout_hint,
        palette: TERMINAL_PALETTE,
        header_ansi: rendered.header,
        verdict_ansi: rendered.verdict,
        sections: rendered.details,
        full_ansi,
    }
}

/// Keep a share URL on one line and wrap longer status text under its label.
pub fn render_share_status(label: &str, value: &str, opts: RenderOptions) -> String {
    use std::fmt::Write;
    let width = opts.width.clamp(NARROW_MIN_WIDTH, MAX_RENDER_WIDTH);
    let label_width = match opts.view {
        TerminalView::Audit => primitives::AUDIT_LABEL_WIDTH,
        TerminalView::Auto | TerminalView::Simple => primitives::SIMPLE_LABEL_WIDTH,
    };
    let prefix = if visible_width(label) <= label_width {
        format!("  {label:label_width$}: ")
    } else {
        format!("  {label} : ")
    };
    let mut out = String::new();
    let prefix_width = visible_width(&prefix);
    if prefix_width + visible_width(value) <= width {
        let _ = writeln!(out, "{prefix}{value}");
    } else if label == "Delete token file" {
        let available = width - prefix_width;
        for (index, line) in primitives::wrap_plain_text(value, available, available).iter().enumerate() {
            if index == 0 {
                let _ = writeln!(out, "{prefix}{line}");
            } else {
                let _ = writeln!(out, "{:prefix_width$}{line}", "");
            }
        }
    } else {
        let _ = writeln!(out, "{}", prefix.trim_end());
        if value.contains(char::is_whitespace) {
            for line in primitives::wrap_plain_text(value, width - 2, width - 2) {
                let _ = writeln!(out, "  {line}");
            }
        } else {
            let _ = writeln!(out, "  {value}");
        }
    }
    if opts.ascii { ascii_report(&out) } else { out }
}

fn render_sections(
    report: &ReportV1,
    artifacts: &[(&str, String)],
    opts: RenderOptions,
) -> RenderedSections {
    let compact = opts.width < MIN_RENDER_WIDTH;
    let width = if compact {
        opts.width.max(NARROW_MIN_WIDTH)
    } else {
        opts.width.clamp(MIN_RENDER_WIDTH, MAX_RENDER_WIDTH)
    };
    let st = Styler::new(opts.color && !opts.ascii);

    let env = &report.envelope;
    let cpu = &report.cpu;
    let uploaded = cpu.engine.contains("--upload") || cpu.result_url.is_some();
    let mode_str = network_mode(report);
    let privacy_str = if env.redacted { "Redacted" } else { "Unredacted" };

    let run_profile = resolve_run_profile(report);
    let full_audit = opts.view.is_audit(&run_profile);
    let ts_banner = format_utc_banner_time(&env.timestamp_utc);

    let ctx = RenderCtx {
        width,
        compact,
        full_audit,
        st,
        sep: st.dim(" │ "),
        run_profile,
        ts_banner,
        uploaded,
        mode_str,
        privacy_str,
    };

    let render = |renderer: fn(&mut String, &ReportV1, &RenderCtx)| {
        let mut text = String::new();
        renderer(&mut text, report, &ctx);
        if opts.ascii { ascii_report(&text) } else { text }
    };
    let mut footer = String::new();
    let (details, verdict, timing) = if full_audit {
        let card = &report.verdict.scorecard;
        let section = |id, label, score: Option<&SubScore>, renderer| TerminalSection {
            id,
            label,
            badge: score.filter(|score| score.health != HealthStatus::Skip).map(SubScore::status_label),
            ansi: render(renderer),
        };
        sections::verdict::render_artifacts(&mut footer, artifacts, &ctx);
        (
            vec![
                section("system", "System", None, sections::system::render_envelope),
                section("cpu", "CPU", Some(&card.cpu), sections::compute::render_cpu),
                section("memory", "Memory", Some(&card.memory), sections::compute::render_memory),
                section("disk", "Disk", Some(&card.disk), sections::io::render_disk),
                section("network", "Network", Some(&card.network), sections::io::render_network),
            ],
            render(sections::verdict::render_verdict),
            render(sections::verdict::render_timing),
        )
    } else {
        simple::render_footer(&mut footer, artifacts, &ctx);
        (
            vec![TerminalSection {
                id: "summary",
                label: "Performance Summary",
                badge: None,
                ansi: render(simple::render_summary),
            }],
            render(simple::render_verdict),
            render(simple::render_timing),
        )
    };
    RenderedSections {
        width,
        header: render(sections::system::render_banner),
        details,
        verdict,
        timing,
        footer: if opts.ascii { ascii_report(&footer) } else { footer },
    }
}

fn ascii_report(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    for ch in text.chars() {
        let replacement = match ch {
            '\n' | '\t' => ch,
            ch if ch.is_ascii_graphic() || ch == ' ' => ch,
            '╭' | '╮' | '╰' | '╯' | '┌' | '┐' | '└' | '┘' | '┼' | '┤' | '├' | '┬' | '┴' => '+',
            '─' | '—' | '–' => '-',
            '│' => '|',
            '▸' | '→' => '>',
            '·' | '…' => '.',
            '✔' | '✓' => '+',
            '✖' => 'x',
            '▁' | '▂' => '.',
            '▃' | '▄' => '-',
            '▅' | '▆' => '=',
            '▇' | '█' => '#',
            _ => {
                output.extend(std::iter::repeat_n('?', ch.width().unwrap_or(0)));
                continue;
            }
        };
        output.push(replacement);
    }
    output
}
