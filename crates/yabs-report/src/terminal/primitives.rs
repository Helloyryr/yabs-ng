use std::fmt::Write;
use crate::format::{render_sparkline_buckets};
use crate::style::{visible_width, Styler};
use unicode_width::UnicodeWidthChar;
use yabs_core::rating::{HealthStatus, SubScore};

pub(crate) fn compact_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn is_full_audit_layout(run_profile: &str, artifacts_present: bool) -> bool {
    run_profile.starts_with("Full") || artifacts_present
}

pub(crate) fn wrap_plain_text(text: &str, first_avail: usize, cont_avail: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut current_w = 0usize;
    let mut is_first = true;

    for word in text.split_whitespace() {
        let limit = if is_first { first_avail } else { cont_avail }.max(10);
        let word_w = visible_width(word);

        if current_w > 0 && current_w + 1 + word_w > limit {
            lines.push(std::mem::take(&mut current));
            current_w = 0;
            is_first = false;
        }

        let limit = if is_first { first_avail } else { cont_avail }.max(10);
        if word_w > limit {
            if current_w > 0 {
                lines.push(std::mem::take(&mut current));
                current_w = 0;
                is_first = false;
            }
            for ch in word.chars() {
                let cw = ch.width().unwrap_or(0);
                let cur_limit = if is_first { first_avail } else { cont_avail }.max(10);
                if current_w > 0 && current_w + cw > cur_limit {
                    lines.push(std::mem::take(&mut current));
                    current_w = 0;
                    is_first = false;
                }
                current.push(ch);
                current_w += cw;
            }
        } else {
            if current_w > 0 {
                current.push(' ');
                current_w += 1;
            }
            current.push_str(word);
            current_w += word_w;
        }
    }

    lines.push(current);
    lines
}

/// 按可见列宽折行带 ANSI SGR 样式的文本，跨行自动闭合与续接当前颜色码
pub(crate) fn wrap_ansi_text(text: &str, first_avail: usize, cont_avail: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    let mut cur_w = 0usize;
    let mut is_first = true;
    let mut active_sgr: Option<String> = None;

    let flush = |lines: &mut Vec<String>,
                 cur: &mut String,
                 cur_w: &mut usize,
                 is_first: &mut bool,
                 active_sgr: &Option<String>| {
        if active_sgr.is_some() {
            cur.push_str("\x1b[0m");
        }
        lines.push(std::mem::take(cur));
        *cur_w = 0;
        *is_first = false;
        if let Some(sgr) = active_sgr {
            cur.push_str(sgr);
        }
    };

    let update_sgr = |seq: &str, active_sgr: &mut Option<String>| {
        if seq == "\x1b[0m" || seq == "\x1b[m" {
            *active_sgr = None;
        } else if seq.ends_with('m') {
            *active_sgr = Some(seq.to_string());
        }
    };

    let mut first_word = true;
    for word in text.split(' ') {
        if word.is_empty() && first_word {
            continue;
        }
        first_word = false;
        if word.is_empty() {
            continue;
        }
        let word_w = visible_width(word);
        let limit = if is_first { first_avail } else { cont_avail }.max(10);

        if cur_w > 0 && cur_w + 1 + word_w > limit {
            flush(&mut lines, &mut cur, &mut cur_w, &mut is_first, &active_sgr);
        }

        let limit = if is_first { first_avail } else { cont_avail }.max(10);
        if word_w > limit {
            if cur_w > 0 {
                flush(&mut lines, &mut cur, &mut cur_w, &mut is_first, &active_sgr);
            }
            let mut chars = word.chars().peekable();
            while let Some(c) = chars.next() {
                if c == '\x1b' && chars.peek() == Some(&'[') {
                    let mut seq = String::from("\x1b[");
                    chars.next();
                    for sc in chars.by_ref() {
                        seq.push(sc);
                        if ('@'..='~').contains(&sc) {
                            break;
                        }
                    }
                    update_sgr(&seq, &mut active_sgr);
                    cur.push_str(&seq);
                } else {
                    let cw = c.width().unwrap_or(0);
                    let cur_limit = if is_first { first_avail } else { cont_avail }.max(10);
                    if cur_w > 0 && cur_w + cw > cur_limit {
                        flush(&mut lines, &mut cur, &mut cur_w, &mut is_first, &active_sgr);
                    }
                    cur.push(c);
                    cur_w += cw;
                }
            }
        } else {
            if cur_w > 0 {
                cur.push(' ');
                cur_w += 1;
            }
            let mut chars = word.chars().peekable();
            while let Some(c) = chars.next() {
                if c == '\x1b' && chars.peek() == Some(&'[') {
                    let mut seq = String::from("\x1b[");
                    chars.next();
                    for sc in chars.by_ref() {
                        seq.push(sc);
                        if ('@'..='~').contains(&sc) {
                            break;
                        }
                    }
                    update_sgr(&seq, &mut active_sgr);
                    cur.push_str(&seq);
                } else {
                    cur.push(c);
                }
            }
            cur_w += word_w;
        }
    }

    if active_sgr.is_some() && !cur.ends_with("\x1b[0m") {
        cur.push_str("\x1b[0m");
    }
    lines.push(cur);
    lines
}

pub(crate) fn style_profile_badge(st: Styler, profile: &str) -> String {
    let raw = format!("[{profile}]");
    if profile.starts_with("Full") {
        st.bold_yellow(&raw)
    } else if profile.starts_with("Custom") {
        st.bold_cyan(&raw)
    } else {
        st.bold_green(&raw)
    }
}

pub(crate) fn build_banner_title_line(
    inner_width: usize,
    st: Styler,
    version: &str,
    profile: &str,
    ts_utc: &str,
) -> String {
    let badge = style_profile_badge(st, profile);
    let left_base = format!(
        "  {} {} {}",
        st.bold_cyan("YABS-NG"),
        st.bold(&format!("v{version}")),
        badge
    );
    let right_ts = if ts_utc.is_empty() {
        String::new()
    } else {
        format!("{}  ", st.dim(ts_utc))
    };
    let right_w = visible_width(&right_ts);

    let full_sub = st.dim(" · Deterministic Linux Performance Instrument");
    let short_sub = st.dim(" · Linux Performance Instrument");

    let left =
        if visible_width(&left_base) + visible_width(&full_sub) + 2 + right_w <= inner_width {
            format!("{left_base}{full_sub}")
        } else if visible_width(&left_base) + visible_width(&short_sub) + 2 + right_w <= inner_width
        {
            format!("{left_base}{short_sub}")
        } else {
            left_base
        };

    if right_ts.is_empty() {
        return left;
    }
    let left_w = visible_width(&left);
    if left_w + 1 + right_w <= inner_width {
        let gap = inner_width - left_w - right_w;
        format!("{left}{}{right_ts}", " ".repeat(gap))
    } else {
        left
    }
}

pub(crate) fn write_banner_line(out: &mut String, width: usize, st: Styler, styled_content: &str) {
    let inner_width = width.saturating_sub(2);
    let vis = visible_width(styled_content);
    let pad = inner_width.saturating_sub(vis);
    let vbar = st.dim("│");
    let _ = writeln!(out, "{vbar}{styled_content}{}{vbar}", " ".repeat(pad));
}

pub(crate) fn write_section_header(out: &mut String, width: usize, compact: bool, st: Styler, title: &str) {
    if !compact {
        let _ = writeln!(out, "{}", st.bold_cyan(title));
        return;
    }
    for line in wrap_plain_text(title, width, width.saturating_sub(2)) {
        let _ = writeln!(out, "{}", st.bold_cyan(&line));
    }
}

pub(crate) fn write_kv_plain(
    out: &mut String,
    width: usize,
    compact: bool,
    st: Styler,
    label: &str,
    text: &str,
    style_val: impl Fn(&str) -> String,
) {
    if compact {
        let trimmed = label.trim();
        let pfx_plain = format!("  {trimmed}: ");
        let pfx_w = visible_width(&pfx_plain);
        let first_avail = width.saturating_sub(pfx_w).max(12);
        let cont_avail = width.saturating_sub(4).max(16);
        let lines = wrap_plain_text(text, first_avail, cont_avail);
        let pfx = format!("  {} ", st.dim(&format!("{trimmed}:")));
        for (i, line) in lines.into_iter().enumerate() {
            if i == 0 {
                let _ = writeln!(out, "{pfx}{}", style_val(&line));
            } else {
                let _ = writeln!(out, "    {}", style_val(&line));
            }
        }
        return;
    }

    let prefix_vis = 2 + visible_width(label) + 3;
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

pub(crate) fn write_kv_segments(
    out: &mut String,
    width: usize,
    compact: bool,
    st: Styler,
    label: &str,
    segments: &[String],
    sep_styled: &str,
) {
    if compact {
        let trimmed = label.trim();
        let pfx_plain = format!("  {trimmed}: ");
        let pfx_w = visible_width(&pfx_plain);
        let pfx = format!("  {} ", st.dim(&format!("{trimmed}:")));
        let first_avail = width.saturating_sub(pfx_w).max(12);
        let cont_avail = width.saturating_sub(4).max(16);
        let compact_sep = st.dim(" · ");
        let joined = segments.join(&compact_sep);
        let wrapped = wrap_ansi_text(&joined, first_avail, cont_avail);
        for (i, line) in wrapped.into_iter().enumerate() {
            if i == 0 {
                let _ = writeln!(out, "{pfx}{line}");
            } else {
                let _ = writeln!(out, "    {line}");
            }
        }
        return;
    }

    let prefix_vis = 2 + visible_width(label) + 3;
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

pub(crate) fn write_box_row(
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
    let label_w = visible_width(label);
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

pub(crate) fn write_box_segments(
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
    let label_w = visible_width(label);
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

pub(crate) fn format_subscore_badge(st: Styler, name: &str, sub: &SubScore) -> String {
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

pub(crate) fn render_colored_sparkline(values: &[f32], max_width: usize, st: Styler) -> String {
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

pub(crate) fn color_opt_metric(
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

pub(crate) fn color_metric(st: Styler, val: f64, warn_at: f64, crit_at: f64, suffix: &str) -> String {
    let raw = format!("{val:.1}{suffix}");
    if val >= crit_at {
        st.bold_red(&raw)
    } else if val >= warn_at {
        st.yellow(&raw)
    } else {
        st.green(&raw)
    }
}

pub(crate) fn color_net_status(st: Styler, status: &str) -> String {
    if status.starts_with("ok") || status.starts_with("rtt") {
        st.green(status)
    } else if status.contains("circuit") {
        st.bold_red(status)
    } else {
        st.yellow(status)
    }
}
