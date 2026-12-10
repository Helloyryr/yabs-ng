pub(crate) mod primitives;
mod sections;
mod simple;
mod table;
#[cfg(test)]
mod tests;

use crate::format::{format_utc_banner_time, resolve_run_profile};
use crate::style::{
    detect_color_enabled, detect_terminal_width, ColorMode, Styler, MAX_RENDER_WIDTH,
    MIN_RENDER_WIDTH, NARROW_MIN_WIDTH,
};
use unicode_width::UnicodeWidthChar;
use yabs_core::bench_model::ReportV1;

#[derive(Debug, Clone, Copy)]
pub struct RenderOptions {
    pub width: usize,
    pub color: bool,
    pub view: TerminalView,
    pub ascii: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TerminalView {
    #[default]
    Auto,
    Simple,
    Audit,
}

impl TerminalView {
    fn is_audit(self, run_profile: &str) -> bool {
        match self {
            Self::Auto => run_profile.starts_with("Full"),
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
    let compact = opts.width < MIN_RENDER_WIDTH;
    let width = if compact {
        opts.width.max(NARROW_MIN_WIDTH)
    } else {
        opts.width.clamp(MIN_RENDER_WIDTH, MAX_RENDER_WIDTH)
    };
    let st = Styler::new(opts.color && !opts.ascii);
    let mut out = String::with_capacity(4096);

    let env = &report.envelope;
    let cpu = &report.cpu;
    let uploaded = cpu.engine.contains("--upload") || cpu.result_url.is_some();
    let mode_str = if report.network.offline_skipped {
        if uploaded {
            "Local-GB (GB-Upload)"
        } else {
            "Offline-First (No-Upload)"
        }
    } else if report.network.used_iperf3() && report.network.used_http() {
        if uploaded { "Net-Hybrid (GB-Upload)" } else { "Net-Hybrid" }
    } else if report.network.used_iperf3() {
        if uploaded {
            "Net-iperf3 (GB-Upload)"
        } else {
            "Net-iperf3 (No-Upload)"
        }
    } else if report.network.has_throughput() {
        "Net-HTTP(S)"
    } else if uploaded {
        "Net-RTT (GB-Upload)"
    } else {
        "Net-RTT (No-Upload)"
    };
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

    sections::system::render_banner(&mut out, report, &ctx);
    if full_audit {
        sections::system::render_envelope(&mut out, report, &ctx);
        sections::compute::render_cpu(&mut out, report, &ctx);
        sections::compute::render_memory(&mut out, report, &ctx);
        sections::io::render_disk(&mut out, report, &ctx);
        sections::io::render_network(&mut out, report, &ctx);
        sections::verdict::render_verdict_and_footer(&mut out, report, artifacts, &ctx);
    } else {
        simple::render(&mut out, report, artifacts, &ctx);
    }

    if opts.ascii { ascii_report(&out) } else { out }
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
