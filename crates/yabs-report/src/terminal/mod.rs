mod primitives;
mod sections;
mod table;
#[cfg(test)]
mod tests;

use crate::format::{format_utc_banner_time, resolve_run_profile};
use crate::style::{
    detect_color_enabled, detect_terminal_width, ColorMode, Styler, MAX_RENDER_WIDTH,
    MIN_RENDER_WIDTH, NARROW_MIN_WIDTH,
};
use primitives::is_full_audit_layout;
use yabs_core::bench_model::FullRunReport;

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
            width: MAX_RENDER_WIDTH,
            color: false,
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

pub fn render_terminal(report: &FullRunReport, artifacts: &[(&str, String)]) -> String {
    render_terminal_with_options(report, artifacts, RenderOptions::plain_default())
}

pub fn render_terminal_with_options(
    report: &FullRunReport,
    artifacts: &[(&str, String)],
    opts: RenderOptions,
) -> String {
    let compact = opts.width < MIN_RENDER_WIDTH;
    let width = if compact {
        opts.width.max(NARROW_MIN_WIDTH)
    } else {
        opts.width.clamp(MIN_RENDER_WIDTH, MAX_RENDER_WIDTH)
    };
    let st = Styler::new(opts.color);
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

    let run_profile = resolve_run_profile(report);
    let full_audit = is_full_audit_layout(&run_profile, !artifacts.is_empty());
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
    sections::system::render_system_or_envelope(&mut out, report, &ctx);
    sections::compute::render_cpu(&mut out, report, &ctx);
    sections::compute::render_memory(&mut out, report, &ctx);
    sections::io::render_disk(&mut out, report, &ctx);
    sections::io::render_network(&mut out, report, &ctx);
    sections::verdict::render_verdict_and_footer(&mut out, report, artifacts, &ctx);

    out
}
