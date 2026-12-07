use crate::format::{
    format_bw_mbps, format_bytes, format_duration_ms, format_host_ip_display, format_iops,
    format_lat_ms, format_net_mbps, format_retransmits, format_utc_banner_time,
    render_sparkline_buckets, resolve_run_profile, short_hash,
};
use crate::style::{
    detect_color_enabled, detect_terminal_width, visible_width, ColorMode, Styler,
    MAX_RENDER_WIDTH, MIN_RENDER_WIDTH, NARROW_MIN_WIDTH,
};
use std::fmt::Write;
use unicode_width::UnicodeWidthChar;
use yabs_core::bench_model::{DiskBlockResult, FullRunReport, NetworkNodeProbe};
use yabs_core::envelope::IsolationMode;
use yabs_core::rating::{HealthStatus, SubScore, Verdict};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Align {
    Left,
    Right,
}

fn compact_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_full_audit_layout(run_profile: &str, artifacts_present: bool) -> bool {
    run_profile.starts_with("Full") || artifacts_present
}

fn wrap_plain_text(text: &str, first_avail: usize, cont_avail: usize) -> Vec<String> {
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
fn wrap_ansi_text(text: &str, first_avail: usize, cont_avail: usize) -> Vec<String> {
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

fn style_profile_badge(st: Styler, profile: &str) -> String {
    let raw = format!("[{profile}]");
    if profile.starts_with("Full") {
        st.bold_yellow(&raw)
    } else if profile.starts_with("Custom") {
        st.bold_cyan(&raw)
    } else {
        st.bold_green(&raw)
    }
}

fn build_banner_title_line(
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

fn write_banner_line(out: &mut String, width: usize, st: Styler, styled_content: &str) {
    let inner_width = width.saturating_sub(2);
    let vis = visible_width(styled_content);
    let pad = inner_width.saturating_sub(vis);
    let vbar = st.dim("│");
    let _ = writeln!(out, "{vbar}{styled_content}{}{vbar}", " ".repeat(pad));
}

fn write_section_header(out: &mut String, width: usize, compact: bool, st: Styler, title: &str) {
    if !compact {
        let _ = writeln!(out, "{}", st.bold_cyan(title));
        return;
    }
    for line in wrap_plain_text(title, width, width.saturating_sub(2)) {
        let _ = writeln!(out, "{}", st.bold_cyan(&line));
    }
}

fn write_kv_plain(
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

fn write_kv_segments(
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

fn write_box_row(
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

fn write_box_segments(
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

fn format_subscore_badge(st: Styler, name: &str, sub: &SubScore) -> String {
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

fn render_colored_sparkline(values: &[f32], max_width: usize, st: Styler) -> String {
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

/// 渲染自适应列宽表格；提供 target_width 时按列权重舒展对齐右边界，消除“头尾宽、中间窄”的割裂感
fn render_table(
    out: &mut String,
    st: Styler,
    headers: &[(&str, Align, usize)],
    rows: &[Vec<String>],
    target_width: Option<usize>,
) {
    let mut col_w: Vec<usize> = headers
        .iter()
        .map(|(title, _, min_w)| visible_width(title).max(*min_w))
        .collect();

    for row in rows {
        for (j, cell) in row.iter().enumerate() {
            if j < col_w.len() {
                col_w[j] = col_w[j].max(visible_width(cell));
            }
        }
    }

    if let Some(tw) = target_width {
        let inner_target = tw.saturating_sub(2);
        let sep_total = headers.len().saturating_sub(1) * 3;
        let natural_inner: usize = col_w.iter().sum::<usize>() + sep_total;
        if natural_inner < inner_target && headers.len() > 1 {
            let extra = inner_target - natural_inner;
            let weights: Vec<usize> = (1..headers.len())
                .map(|j| if headers[j].1 == Align::Left { 2 } else { 1 })
                .collect();
            let total_w: usize = weights.iter().sum::<usize>().max(1);
            for (idx, &w) in weights.iter().enumerate() {
                col_w[idx + 1] += (extra * w) / total_w;
            }
            let new_inner: usize = col_w.iter().sum::<usize>() + sep_total;
            let mut rem = inner_target.saturating_sub(new_inner);
            let mut pos = 1usize;
            while rem > 0 {
                col_w[pos] += 1;
                rem -= 1;
                pos += 1;
                if pos >= col_w.len() {
                    pos = 1;
                }
            }
        }
    }

    let sep = st.dim(" │ ");

    let mut hdr_line = String::from("  ");
    for (j, (title, align, _)) in headers.iter().enumerate() {
        if j > 0 {
            hdr_line.push_str(&sep);
        }
        let pad = col_w[j].saturating_sub(visible_width(title));
        let styled = st.bold(title);
        match align {
            Align::Left => {
                hdr_line.push_str(&styled);
                hdr_line.push_str(&" ".repeat(pad));
            }
            Align::Right => {
                hdr_line.push_str(&" ".repeat(pad));
                hdr_line.push_str(&styled);
            }
        }
    }
    let _ = writeln!(out, "{hdr_line}");

    let mut div_raw = String::from("  ");
    for (j, &w) in col_w.iter().enumerate() {
        if j > 0 {
            div_raw.push_str("─┼─");
        }
        div_raw.push_str(&"─".repeat(w));
    }
    let _ = writeln!(out, "{}", st.dim(&div_raw));

    for row in rows {
        let mut line = String::from("  ");
        for (j, cell) in row.iter().enumerate() {
            if j >= col_w.len() {
                break;
            }
            if j > 0 {
                line.push_str(&sep);
            }
            let pad = col_w[j].saturating_sub(visible_width(cell));
            match headers[j].1 {
                Align::Left => {
                    line.push_str(cell);
                    line.push_str(&" ".repeat(pad));
                }
                Align::Right => {
                    line.push_str(&" ".repeat(pad));
                    line.push_str(cell);
                }
            }
        }
        let _ = writeln!(out, "{line}");
    }
}

fn render_disk_compact_cards(out: &mut String, width: usize, st: Styler, blocks: &[DiskBlockResult]) {
    let avail = width.saturating_sub(4).max(16);
    for b in blocks {
        let r_line = format!(
            "R {} {}",
            st.cyan(&format_bw_mbps(b.read_bw_mbps)),
            st.dim(&format!("({})", format_iops(b.read_iops)))
        );
        let w_line = format!(
            "W {} {}",
            st.cyan(&format_bw_mbps(b.write_bw_mbps)),
            st.dim(&format!("({})", format_iops(b.write_iops)))
        );
        let p99_raw = format_lat_ms(b.latency_p99_ms);
        let p99 = if b.latency_p99_ms > 500.0 {
            st.bold_red(&p99_raw)
        } else if b.latency_p99_ms > 150.0 {
            st.yellow(&p99_raw)
        } else {
            st.green(&p99_raw)
        };
        let lat_line = format!(
            "Lat P50 {} {} P99 {}",
            format_lat_ms(b.latency_p50_ms),
            st.dim("·"),
            p99
        );
        let _ = writeln!(out, "  {}", st.bold(&b.block_size));
        for body in [r_line, w_line, lat_line] {
            for wrapped in wrap_ansi_text(&body, avail, avail) {
                let _ = writeln!(out, "    {wrapped}");
            }
        }
    }
}

fn render_net_compact_cards(
    out: &mut String,
    width: usize,
    st: Styler,
    iperf3_used: bool,
    nodes: &[NetworkNodeProbe],
) {
    let avail = width.saturating_sub(4).max(16);
    for n in nodes {
        let hdr = format!(
            "{} {} {} [{}]",
            st.bold(&n.region),
            st.dim("·"),
            n.provider,
            color_net_status(st, &n.status)
        );
        for wrapped in wrap_ansi_text(&hdr, width.saturating_sub(2).max(16), avail) {
            let _ = writeln!(out, "  {wrapped}");
        }
        let rtt = n
            .rtt_ms
            .map(|v| format!("{v:.1} ms"))
            .unwrap_or_else(|| "--".to_string());
        if iperf3_used {
            let retr_raw = format_retransmits(n.retransmits);
            let retr = match n.retransmits {
                Some(v) if v >= 15_000 => st.bold_red(&retr_raw),
                Some(v) if v >= 2_000 => st.yellow(&retr_raw),
                _ => st.dim(&retr_raw),
            };
            let bw = format!(
                "Send {} {} Recv {}",
                st.cyan(&format_net_mbps(n.send_mbps)),
                st.dim("·"),
                st.cyan(&format_net_mbps(n.recv_mbps))
            );
            let meta = format!("Retr {retr} {} RTT {rtt}", st.dim("·"));
            for body in [bw, meta] {
                for wrapped in wrap_ansi_text(&body, avail, avail) {
                    let _ = writeln!(out, "    {wrapped}");
                }
            }
        } else {
            let body = format!("{} {} RTT {}", st.dim(&n.host), st.dim("·"), st.cyan(&rtt));
            for wrapped in wrap_ansi_text(&body, avail, avail) {
                let _ = writeln!(out, "    {wrapped}");
            }
        }
    }
}

fn render_verdict_compact(out: &mut String, width: usize, st: Styler, verdict: &Verdict) {
    let has_watches = !verdict.watches.is_empty();
    let accent_fn: fn(&Styler, &str) -> String = if verdict.downgraded {
        Styler::red
    } else if has_watches {
        Styler::yellow
    } else {
        Styler::green
    };

    let rule = accent_fn(&st, &"─".repeat(width));
    let bar = accent_fn(&st, "┃");
    let avail = width.saturating_sub(2).max(16);

    let _ = writeln!(out, "{rule}");
    let sc = &verdict.scorecard;
    let sc_line = [
        format_subscore_badge(st, "CPU", &sc.cpu),
        format_subscore_badge(st, "MEM", &sc.memory),
        format_subscore_badge(st, "DISK", &sc.disk),
        format_subscore_badge(st, "NET", &sc.network),
    ]
    .join(" ");
    for line in wrap_ansi_text(&sc_line, avail, avail) {
        let _ = writeln!(out, "{bar} {line}");
    }

    let title_styled = if verdict.downgraded {
        st.bold_red(&verdict.final_title)
    } else if has_watches {
        st.bold_yellow(&verdict.final_title)
    } else {
        st.bold_green(&verdict.final_title)
    };
    for line in wrap_ansi_text(&title_styled, avail, avail) {
        let _ = writeln!(out, "{bar} {line}");
    }

    for (i, w) in verdict.warnings.iter().enumerate() {
        let raw = format!("{} {}", st.bold_red(&format!("Alert {}:", i + 1)), st.red(w));
        for line in wrap_ansi_text(&raw, avail, avail) {
            let _ = writeln!(out, "{bar} {line}");
        }
    }
    for (i, w) in verdict.watches.iter().enumerate() {
        let raw = format!(
            "{} {}",
            st.bold_yellow(&format!("Watch {}:", i + 1)),
            st.yellow(w)
        );
        for line in wrap_ansi_text(&raw, avail, avail) {
            let _ = writeln!(out, "{bar} {line}");
        }
    }

    let advice = format!("{} {}", st.dim("Advice:"), verdict.recommended_uses);
    for line in wrap_ansi_text(&advice, avail, avail) {
        let _ = writeln!(out, "{bar} {line}");
    }
    let _ = writeln!(out, "{rule}");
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
    let sys = &report.system;
    let cpu = &report.cpu;
    let tel = &report.stability;
    let sep = st.dim(" │ ");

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

    // TOP BANNER (standard closed box vs narrow compact header)
    if compact {
        let rule = st.dim(&"─".repeat(width));
        let _ = writeln!(out, "{rule}");
        let badge = style_profile_badge(st, &run_profile);
        let hdr = if ts_banner.is_empty() {
            format!(
                "{} {} {badge}",
                st.bold_cyan("YABS-NG"),
                st.bold(&format!("v{}", env.tool_version))
            )
        } else {
            format!(
                "{} {} {badge} {} {}",
                st.bold_cyan("YABS-NG"),
                st.bold(&format!("v{}", env.tool_version)),
                st.dim("·"),
                st.dim(&ts_banner)
            )
        };
        for line in wrap_ansi_text(&hdr, width, width) {
            let _ = writeln!(out, "{line}");
        }
        let mode_styled = if uploaded {
            st.yellow(mode_str)
        } else {
            st.green(mode_str)
        };
        let priv_styled = if env.redacted {
            st.cyan(privacy_str)
        } else {
            st.yellow(privacy_str)
        };
        let meta = format!(
            "{} {} {} {} {} {} {}",
            st.dim("Mode:"),
            mode_styled,
            st.dim("·"),
            st.dim("Privacy:"),
            priv_styled,
            st.dim("·"),
            st.dim(&format!("Seed {:#010x}", env.prng_seed))
        );
        for line in wrap_ansi_text(&meta, width, width) {
            let _ = writeln!(out, "{line}");
        }
        let _ = writeln!(out, "{rule}");
        let _ = writeln!(out);
    } else {
        let border = "─".repeat(width - 2);
        let _ = writeln!(out, "{}", st.dim(&format!("╭{border}╮")));
        let title_line = build_banner_title_line(
            width - 2,
            st,
            &env.tool_version,
            &run_profile,
            &ts_banner,
        );
        write_banner_line(&mut out, width, st, &title_line);

        let mode_styled = if uploaded {
            st.yellow(&format!("{:<25}", mode_str))
        } else {
            st.green(&format!("{:<25}", mode_str))
        };
        let priv_styled = if env.redacted {
            st.cyan(&format!("{:<10}", privacy_str))
        } else {
            st.yellow(&format!("{:<10}", privacy_str))
        };
        let meta_line = format!(
            "  {} {}{}{} {}{}{} {}",
            st.dim("Mode:"),
            mode_styled,
            sep,
            st.dim("Privacy:"),
            priv_styled,
            sep,
            st.dim("Seed:"),
            st.dim(&format!("{:#010x}", env.prng_seed))
        );
        write_banner_line(&mut out, width, st, &meta_line);
        let _ = writeln!(out, "{}", st.dim(&format!("╰{border}╯")));
        let _ = writeln!(out);
    }

    // 1. SYSTEM SUMMARY (Quick) vs FULL MEASUREMENT ENVELOPE (Full)
    let ip_display = format_host_ip_display(&sys.host);
    let mit_display = if sys.cpu.mitigations_summary.is_empty() {
        env.cpu_mitigations_hash.as_str()
    } else {
        sys.cpu.mitigations_summary.as_str()
    };
    let mem_pressure_active = tel.psi_mem_some_pct.unwrap_or(0.0) > 2.0
        || report.verdict.scorecard.memory.health == HealthStatus::Warn;

    if full_audit {
        write_section_header(
            &mut out,
            width,
            compact,
            st,
            "▸ MEASUREMENT ENVELOPE (Reproducibility Proof)",
        );
        let iso_desc = match &env.isolation_mode {
            IsolationMode::StrictPinned {
                harness_cpu,
                workload_cpus,
            } => format!(
                "StrictPinned (Harness CPU {}, Workload {} cores)",
                harness_cpu,
                workload_cpus.len()
            ),
            IsolationMode::LogicalSeparated { harness_cpu } => {
                format!("LogicalSeparated (Harness CPU {})", harness_cpu)
            }
            IsolationMode::SharedCoreBestEffort { .. } => "SharedCoreBestEffort (1 vCPU)".to_string(),
        };
        let quota_str = match env.cgroup_cpu_quota {
            Some(q) => format!("{:.2} vCPU", q),
            None => "unlimited".to_string(),
        };
        let mem_lim = match env.cgroup_mem_limit_bytes {
            Some(b) => format_bytes(b),
            None => "unlimited".to_string(),
        };

        write_kv_plain(
            &mut out,
            width,
            compact,
            st,
            "Binary SHA256",
            &format!("{} (Runtime Self-Hashed)", short_hash(&env.binary_sha256)),
            |s| st.dim(s),
        );
        write_kv_segments(
            &mut out,
            width,
            compact,
            st,
            "Isolation    ",
            &[
                iso_desc,
                format!(
                    "Overhead: {}",
                    st.cyan(&format!("{:.4}%", env.observer_cpu_overhead_pct))
                ),
            ],
            &sep,
        );
        write_kv_segments(
            &mut out,
            width,
            compact,
            st,
            "Kernel / OS  ",
            &[
                format!("{} ({})", sys.kernel_release, sys.arch),
                sys.distro.clone(),
            ],
            &sep,
        );
        write_kv_segments(
            &mut out,
            width,
            compact,
            st,
            "Cgroup Quota ",
            &[
                format!("CPU {} (cpuset {})", quota_str, env.cpuset_effective),
                format!(
                    "Mem {} (Avail {})",
                    mem_lim,
                    st.cyan(&format_bytes(sys.memory.effective_available_bytes))
                ),
            ],
            &sep,
        );
        write_kv_segments(
            &mut out,
            width,
            compact,
            st,
            "Governor/NUMA",
            &[env.scaling_governor.clone(), format!("NUMA {:?}", env.numa_nodes)],
            &sep,
        );
        write_kv_plain(&mut out, width, compact, st, "Mitigations  ", mit_display, |s| {
            if s.contains("0 vuln") {
                st.green(s)
            } else if s.contains("vuln") {
                st.yellow(s)
            } else {
                st.dim(s)
            }
        });

        let virt_display = if sys.virt.oversell_signals.is_empty() {
            sys.virt.hypervisor.clone()
        } else {
            let compact_sigs: Vec<&str> = sys
                .virt
                .oversell_signals
                .iter()
                .map(|s| match s.as_str() {
                    "virtio_balloon active" => "balloon",
                    "KSM enabled" => "KSM",
                    other => other,
                })
                .collect();
            let sig = format!("[{}]", compact_sigs.join(", "));
            let sig_styled = if mem_pressure_active {
                st.yellow(&sig)
            } else {
                st.dim(&sig)
            };
            format!("{} {sig_styled}", sys.virt.hypervisor)
        };
        let host_segs = vec![
            st.dim(&sys.host.hostname),
            st.magenta(&ip_display),
            virt_display,
        ];
        write_kv_segments(&mut out, width, compact, st, "Host / Virt  ", &host_segs, &sep);

        if !env.external_tools.is_empty() {
            let tools_segs: Vec<String> = env
                .external_tools
                .iter()
                .map(|t| {
                    let tag = if t.verified {
                        st.green("verified")
                    } else {
                        st.yellow("unpinned")
                    };
                    format!("{} ({tag}, {})", t.name, st.dim(&short_hash(&t.sha256)))
                })
                .collect();
            write_kv_segments(
                &mut out,
                width,
                compact,
                st,
                "External Bins",
                &tools_segs,
                &sep,
            );
        }
    } else {
        // Quick mode: crisp 3–4 line SYSTEM overview so the whole report fits in one screenshot
        write_section_header(&mut out, width, compact, st, "▸ SYSTEM");
        write_kv_segments(
            &mut out,
            width,
            compact,
            st,
            "OS / Kernel  ",
            &[
                sys.distro.clone(),
                format!("{} ({})", sys.kernel_release, sys.arch),
            ],
            &sep,
        );

        let mut host_segs = vec![st.magenta(&ip_display), sys.virt.hypervisor.clone()];
        if !sys.virt.oversell_signals.is_empty() && mem_pressure_active {
            host_segs.push(st.yellow(&format!("[{}]", sys.virt.oversell_signals.join(", "))));
        }
        write_kv_segments(&mut out, width, compact, st, "Host / Virt  ", &host_segs, &sep);

        let iso_short = match &env.isolation_mode {
            IsolationMode::StrictPinned { .. } => "StrictPinned",
            IsolationMode::LogicalSeparated { .. } => "LogicalSep",
            IsolationMode::SharedCoreBestEffort { .. } => "Shared-1vCPU",
        };
        let mut res_segs = Vec::new();
        if let Some(q) = env.cgroup_cpu_quota {
            res_segs.push(format!("Quota {:.2} vCPU", q));
        }
        let ram_avail = format_bytes(sys.memory.effective_available_bytes);
        let ram_str = if let Some(lim) = env.cgroup_mem_limit_bytes {
            format!("RAM {} / {}", st.cyan(&ram_avail), format_bytes(lim))
        } else if sys.memory.total_bytes > 0 {
            format!(
                "RAM {} avail / {}",
                st.cyan(&ram_avail),
                format_bytes(sys.memory.total_bytes)
            )
        } else {
            format!("RAM {} avail", st.cyan(&ram_avail))
        };
        res_segs.push(ram_str);
        if sys.storage.total_local_disk_bytes > 0 {
            res_segs.push(format!("Disk {}", format_bytes(sys.storage.total_local_disk_bytes)));
        }
        res_segs.push(st.dim(iso_short));
        write_kv_segments(&mut out, width, compact, st, "Resources    ", &res_segs, &sep);

        if mit_display.contains("vuln") && !mit_display.contains("0 vuln") {
            write_kv_plain(&mut out, width, compact, st, "Mitigations  ", mit_display, |s| {
                st.yellow(s)
            });
        }
    }

    for note in &report.preflight.notes {
        write_kv_plain(
            &mut out,
            width,
            compact,
            st,
            "Preflight    ",
            &format!("[!] {note}"),
            |s| st.yellow(s),
        );
    }
    let _ = writeln!(out);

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
        &mut out,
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
        &mut out,
        width,
        compact,
        st,
        "Processor    ",
        &[
            format!("{} ({} logical)", st.bold(&clean_model), sys.cpu.logical_cores),
            flags_group,
        ],
        &sep,
    );

    write_kv_segments(
        &mut out,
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
        &sep,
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
            &mut out,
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
            &sep,
        );
    } else if cpu.sustained_p50_score > 0.0 {
        write_kv_segments(
            &mut out,
            width,
            compact,
            st,
            "Sustained    ",
            &[
                format!("P50 {}", st.cyan(&format!("{:.1}", cpu.sustained_p50_score))),
                format!("P95-Floor {floor_styled}{probe_tag}"),
            ],
            &sep,
        );
    }
    if let Some(url) = &cpu.result_url {
        write_kv_plain(&mut out, width, compact, st, "Result URL   ", url, |s| {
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
        &mut out,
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
        &sep,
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
        &mut out,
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
                if tel.freq_drop_pct >= 30.0
                    || (tel.freq_drop_pct >= 15.0
                        && report.verdict.scorecard.cpu.health == HealthStatus::Warn)
                {
                    st.bold_red(&raw)
                } else if tel.freq_drop_pct >= 10.0 {
                    st.yellow(&raw)
                } else {
                    st.green(&raw)
                }
            }),
        ],
        &sep,
    );
    let _ = writeln!(out);

    // 3. MEMORY BANDWIDTH & CACHE LATENCY
    if let Some(mem) = &report.memory {
        write_section_header(
            &mut out,
            width,
            compact,
            st,
            &format!("▸ MEMORY BANDWIDTH & CACHE LATENCY ({})", mem.engine),
        );
        if let Some(reason) = &mem.skipped_reason {
            write_kv_plain(&mut out, width, compact, st, "Skipped      ", reason, |s| {
                st.dim(s)
            });
        } else {
            write_kv_segments(
                &mut out,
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
                &sep,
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
                &mut out,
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
                &sep,
            );
        }
        let _ = writeln!(out);
    }

    // 4. DISK I/O
    if let Some(reason) = &report.disk.skipped_reason {
        let line = format!(
            "{} {}",
            st.bold_cyan("▸ DISK I/O"),
            st.dim(&format!("({reason})"))
        );
        if compact {
            for wrapped in wrap_ansi_text(&line, width, width.saturating_sub(2)) {
                let _ = writeln!(out, "{wrapped}");
            }
        } else {
            let _ = writeln!(out, "{line}");
        }
    } else {
        let direct_label = if report.disk.direct_io_effective {
            st.green("Direct-IO ON")
        } else {
            st.yellow("Direct-IO OFF (Page Cache)")
        };
        let max_disk_p99 = report
            .disk
            .blocks
            .iter()
            .map(|b| b.latency_p99_ms)
            .fold(0.0f64, f64::max);
        let disk_4k_p99 = report
            .disk
            .blocks
            .iter()
            .find(|b| b.block_size == "4K")
            .map(|b| b.latency_p99_ms)
            .unwrap_or(0.0);
        let psi_io_styled = match report.disk.psi_io_some_pct {
            Some(v) => {
                let raw = format!("{v:.1}%");
                if max_disk_p99 > 500.0 || (v > 20.0 && max_disk_p99 > 100.0) {
                    st.bold_red(&raw)
                } else if max_disk_p99 > 150.0
                    || disk_4k_p99 > 25.0
                    || (v > 15.0 && max_disk_p99 > 80.0)
                {
                    st.yellow(&raw)
                } else {
                    st.green(&raw)
                }
            }
            None => st.dim("N/A"),
        };
        write_section_header(
            &mut out,
            width,
            compact,
            st,
            &format!("▸ DISK I/O ({})", report.disk.engine),
        );
        write_kv_segments(
            &mut out,
            width,
            compact,
            st,
            "Profile      ",
            &[
                report.disk.queue_depth.clone(),
                format!("{} MiB", report.disk.test_file_size_mb),
                direct_label,
                format!("PSI I/O {psi_io_styled}"),
            ],
            &sep,
        );
        if report.disk.blocks.is_empty() {
            let _ = writeln!(out, "  {}", st.dim("No disk results recorded."));
        } else if compact {
            render_disk_compact_cards(&mut out, width, st, &report.disk.blocks);
        } else {
            let rows: Vec<Vec<String>> = report
                .disk
                .blocks
                .iter()
                .map(|b| {
                    let r_bw = format!(
                        "{} {}",
                        st.cyan(&format_bw_mbps(b.read_bw_mbps)),
                        st.dim(&format!("({})", format_iops(b.read_iops)))
                    );
                    let w_bw = format!(
                        "{} {}",
                        st.cyan(&format_bw_mbps(b.write_bw_mbps)),
                        st.dim(&format!("({})", format_iops(b.write_iops)))
                    );
                    let p50 = format_lat_ms(b.latency_p50_ms);
                    let p99_raw = format_lat_ms(b.latency_p99_ms);
                    let p99 = if b.latency_p99_ms > 500.0 {
                        st.bold_red(&p99_raw)
                    } else if b.latency_p99_ms > 150.0 {
                        st.yellow(&p99_raw)
                    } else {
                        st.green(&p99_raw)
                    };
                    vec![st.bold(&b.block_size), r_bw, w_bw, p50, p99]
                })
                .collect();
            render_table(
                &mut out,
                st,
                &[
                    ("Block", Align::Left, 5),
                    ("Read BW (IOPS)", Align::Left, 18),
                    ("Write BW (IOPS)", Align::Left, 18),
                    ("P50 Lat", Align::Right, 8),
                    ("P99 Lat", Align::Right, 8),
                ],
                &rows,
                Some(width),
            );
        }
    }
    let _ = writeln!(out);

    // 5. NETWORK
    if report.network.offline_skipped {
        let line = format!(
            "{} {}",
            st.bold_cyan("▸ NETWORK"),
            st.dim("(Skipped in offline mode; pass --net or --full to enable)")
        );
        if compact {
            for wrapped in wrap_ansi_text(&line, width, width.saturating_sub(2)) {
                let _ = writeln!(out, "{wrapped}");
            }
        } else {
            let _ = writeln!(out, "{line}");
        }
    } else if report.network.iperf3_used {
        write_section_header(
            &mut out,
            width,
            compact,
            st,
            "▸ NETWORK THROUGHPUT (Failover Probe + iperf3 -P 8 Dual-Stack)",
        );
        if compact {
            render_net_compact_cards(&mut out, width, st, true, &report.network.nodes);
        } else {
            let rows: Vec<Vec<String>> = report
                .network
                .nodes
                .iter()
                .map(|n| {
                    let rtt = n
                        .rtt_ms
                        .map(|v| format!("{v:.1} ms"))
                        .unwrap_or_else(|| "--".to_string());
                    let retr_raw = format_retransmits(n.retransmits);
                    let retr = match n.retransmits {
                        Some(v) if v >= 15_000 => st.bold_red(&retr_raw),
                        Some(v) if v >= 2_000 => st.yellow(&retr_raw),
                        _ => st.dim(&retr_raw),
                    };
                    let status = color_net_status(st, &n.status);
                    vec![
                        st.bold(&n.region),
                        n.provider.clone(),
                        st.cyan(&format_net_mbps(n.send_mbps)),
                        st.cyan(&format_net_mbps(n.recv_mbps)),
                        retr,
                        rtt,
                        status,
                    ]
                })
                .collect();
            render_table(
                &mut out,
                st,
                &[
                    ("Region", Align::Left, 7),
                    ("Provider", Align::Left, 8),
                    ("Send", Align::Right, 8),
                    ("Recv", Align::Right, 8),
                    ("Retr", Align::Right, 5),
                    ("RTT", Align::Right, 8),
                    ("Status", Align::Left, 6),
                ],
                &rows,
                Some(width),
            );
        }
    } else {
        write_section_header(
            &mut out,
            width,
            compact,
            st,
            "▸ NETWORK FAILOVER PROBE (Concurrent Dual-Stack TCP Health)",
        );
        if let Some(note) = &report.network.note {
            write_kv_plain(&mut out, width, compact, st, "Note         ", note, |s| {
                st.dim(s)
            });
        }
        if compact {
            render_net_compact_cards(&mut out, width, st, false, &report.network.nodes);
        } else {
            let rows: Vec<Vec<String>> = report
                .network
                .nodes
                .iter()
                .map(|n| {
                    let rtt = n
                        .rtt_ms
                        .map(|v| st.cyan(&format!("{v:.1} ms")))
                        .unwrap_or_else(|| st.dim("--"));
                    vec![
                        st.bold(&n.region),
                        n.provider.clone(),
                        st.dim(&n.host),
                        rtt,
                        color_net_status(st, &n.status),
                    ]
                })
                .collect();
            render_table(
                &mut out,
                st,
                &[
                    ("Region", Align::Left, 7),
                    ("Provider", Align::Left, 8),
                    ("Endpoint", Align::Left, 24),
                    ("TCP RTT", Align::Right, 8),
                    ("Status", Align::Left, 8),
                ],
                &rows,
                Some(width),
            );
        }
    }
    let _ = writeln!(out);

    // 6. FINAL VERDICT (holistic 4-dimension scorecard at the end of the report)
    write_section_header(&mut out, width, compact, st, "▸ FINAL VERDICT");
    if compact {
        render_verdict_compact(&mut out, width, st, &report.verdict);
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
            &mut out,
            width,
            st,
            box_style_fn,
            "SCORECARD : ",
            &st.bold("SCORECARD : "),
            &sc_segs,
            &sep,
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
            &mut out,
            width,
            st,
            box_style_fn,
            "PROFILE   : ",
            &st.dim("PROFILE   : "),
            &report.verdict.final_title,
            title_style,
        );

        for (i, w) in report.verdict.warnings.iter().enumerate() {
            let lbl = format!("Alert {:<3} : ", i + 1);
            write_box_row(
                &mut out,
                width,
                st,
                box_style_fn,
                &lbl,
                &st.bold_red(&lbl),
                w,
                |s| st.red(s),
            );
        }
        for (i, w) in report.verdict.watches.iter().enumerate() {
            let lbl = format!("Watch {:<3} : ", i + 1);
            write_box_row(
                &mut out,
                width,
                st,
                box_style_fn,
                &lbl,
                &st.bold_yellow(&lbl),
                w,
                |s| st.yellow(s),
            );
        }
        write_box_row(
            &mut out,
            width,
            st,
            box_style_fn,
            "Advice    : ",
            &st.dim("Advice    : "),
            &report.verdict.recommended_uses,
            |s| s.to_string(),
        );
        let _ = writeln!(out, "  {}", box_style_fn(&st, &format!("╰{box_border}╯")));
    }

    // 7. EXECUTION TIMING (1-line dim footer in Quick mode vs full section in Full mode)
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
            write_section_header(&mut out, width, compact, st, "▸ EXECUTION TIMING");
            let timing_segs = vec![
                format!("Total {}", st.bold(&format_duration_ms(t.total_ms))),
                format!("Pre {}", st.dim(&format_duration_ms(t.preflight_ms))),
                format!("CPU {}", st.cyan(&format_duration_ms(t.cpu_ms))),
                format!("Mem {}", if mem_plain == "skip" { st.dim("skip") } else { st.cyan(&mem_plain) }),
                format!("Disk {}", if disk_plain == "skip" { st.dim("skip") } else { st.cyan(&disk_plain) }),
                format!("Net {}", if net_plain == "skip" { st.dim("skip") } else { st.cyan(&net_plain) }),
            ];
            write_kv_segments(
                &mut out,
                width,
                compact,
                st,
                "Elapsed      ",
                &timing_segs,
                &sep,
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
        write_section_header(&mut out, width, compact, st, "▸ ARTIFACTS GENERATED");
        for (kind, path) in artifacts {
            let lbl = if compact {
                kind.to_string()
            } else {
                format!("• {:<15}", kind)
            };
            write_kv_plain(&mut out, width, compact, st, &lbl, path, |s| st.dim(s));
        }
    }

    out
}

fn color_opt_metric(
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

fn color_metric(st: Styler, val: f64, warn_at: f64, crit_at: f64, suffix: &str) -> String {
    let raw = format!("{val:.1}{suffix}");
    if val >= crit_at {
        st.bold_red(&raw)
    } else if val >= warn_at {
        st.yellow(&raw)
    } else {
        st.green(&raw)
    }
}

fn color_net_status(st: Styler, status: &str) -> String {
    if status.starts_with("ok") || status.starts_with("rtt") {
        st.green(status)
    } else if status.contains("circuit") {
        st.bold_red(status)
    } else {
        st.yellow(status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yabs_core::rating::{Grade, Scorecard, Tier};

    #[test]
    fn banner_and_closed_verdict_box_align_at_any_adaptive_width() {
        for width in [78usize, 88usize] {
            for color in [false, true] {
                let st = Styler::new(color);
                let mut s = String::new();
                let border = "─".repeat(width - 2);
                let _ = writeln!(s, "{}", st.dim(&format!("╭{border}╮")));
                let title = build_banner_title_line(
                    width - 2,
                    st,
                    "0.7.0",
                    "Full·GB6",
                    "2026-12-06 14:10 UTC",
                );
                write_banner_line(&mut s, width, st, &title);
                let _ = writeln!(s, "{}", st.dim(&format!("╰{border}╯")));

                let box_b = "─".repeat(width - 4);
                let _ = writeln!(s, "  {}", st.yellow(&format!("╭{box_b}╮")));
                let segs = vec![
                    format_subscore_badge(
                        st,
                        "CPU",
                        &SubScore {
                            grade: Grade::A,
                            health: HealthStatus::Pass,
                            detail: String::new(),
                        },
                    ),
                    format_subscore_badge(
                        st,
                        "MEM",
                        &SubScore {
                            grade: Grade::B,
                            health: HealthStatus::Watch,
                            detail: String::new(),
                        },
                    ),
                    format_subscore_badge(
                        st,
                        "DISK",
                        &SubScore {
                            grade: Grade::B,
                            health: HealthStatus::Pass,
                            detail: String::new(),
                        },
                    ),
                    format_subscore_badge(
                        st,
                        "NET",
                        &SubScore {
                            grade: Grade::Rtt,
                            health: HealthStatus::Pass,
                            detail: String::new(),
                        },
                    ),
                ];
                write_box_segments(
                    &mut s,
                    width,
                    st,
                    Styler::yellow,
                    "SCORECARD : ",
                    &st.bold("SCORECARD : "),
                    &segs,
                    &st.dim(" │ "),
                );
                write_box_row(
                    &mut s,
                    width,
                    st,
                    Styler::yellow,
                    "PROFILE   : ",
                    &st.dim("PROFILE   : "),
                    "High-End (Balanced) · [WARN] Severe Oversell + Net Congestion (稳定性降级)",
                    |txt| st.bold_red(txt),
                );
                let _ = writeln!(s, "  {}", st.yellow(&format!("╰{box_b}╯")));

                for line in s.lines() {
                    assert_eq!(
                        visible_width(line),
                        width,
                        "misaligned width={width} color={color}: {line}"
                    );
                }
            }
        }
    }

    #[test]
    fn dynamic_table_keeps_vertical_bars_aligned_with_cjk_and_colors() {
        let st = Styler::new(true);
        let mut out = String::new();
        let rows = vec![
            vec![
                st.bold("EU-West"),
                "法兰克福节点".to_string(),
                st.cyan("1.45 Gbps"),
                st.bold_red("23.6k"),
            ],
            vec![
                st.bold("AP-East"),
                "Leaseweb".to_string(),
                st.cyan("487 Mbps"),
                st.dim("12"),
            ],
        ];
        render_table(
            &mut out,
            st,
            &[
                ("Region", Align::Left, 7),
                ("Provider", Align::Left, 8),
                ("Send", Align::Right, 8),
                ("Retr", Align::Right, 5),
            ],
            &rows,
            Some(88),
        );
        let widths: Vec<usize> = out.lines().map(visible_width).collect();
        assert_eq!(widths.len(), 4);
        assert!(
            widths.iter().all(|&w| w == 88),
            "fitted table row widths diverged from 88: {widths:?}\n{out}"
        );
    }

    #[test]
    fn quick_vs_full_layout_detection_works() {
        assert!(!is_full_audit_layout("Quick", false));
        assert!(!is_full_audit_layout("Custom", false));
        assert!(is_full_audit_layout("Full", false));
        assert!(is_full_audit_layout("Full·GB6", false));
        assert!(is_full_audit_layout("Quick", true));
    }

    #[test]
    fn narrow_compact_cards_never_overflow_terminal_width() {
        let blocks = vec![DiskBlockResult {
            block_size: "4K".to_string(),
            read_bw_mbps: 115.49,
            write_bw_mbps: 115.33,
            read_iops: 28_200.0,
            write_iops: 28_150.0,
            latency_p50_ms: 0.09,
            latency_p99_ms: 0.48,
        }];
        let nodes = vec![NetworkNodeProbe {
            region: "EU-West".to_string(),
            provider: "Clouvider".to_string(),
            host: "lon.speedtest.clouvider.net".to_string(),
            port: 5200,
            reachable: true,
            rtt_ms: Some(134.8),
            send_mbps: Some(440.0),
            recv_mbps: Some(279.0),
            retransmits: Some(17_600),
            send_retransmits: Some(9_000),
            recv_retransmits: Some(8_600),
            failover_used: false,
            status: "ok/v4".to_string(),
        }];
        let verdict = Verdict {
            tier: Tier::MidRange,
            tier_name: "Mid-Range / Balanced".to_string(),
            short_label: "Mid-Range".to_string(),
            archetype: "Balanced".to_string(),
            scorecard: Scorecard {
                cpu: SubScore {
                    grade: Grade::B,
                    health: HealthStatus::Pass,
                    detail: "SC 1350".to_string(),
                },
                memory: SubScore {
                    grade: Grade::B,
                    health: HealthStatus::Watch,
                    detail: "42.0 GB/s".to_string(),
                },
                disk: SubScore {
                    grade: Grade::A,
                    health: HealthStatus::Pass,
                    detail: "4K 28.2k".to_string(),
                },
                network: SubScore {
                    grade: Grade::B,
                    health: HealthStatus::Warn,
                    detail: "440 Mbps".to_string(),
                },
            },
            downgraded: true,
            final_title: "Mid-Range (Balanced) · [WARN] Net Congestion (Stability Downgraded)"
                .to_string(),
            warnings: vec!["Heavy TCP retransmissions observed during iperf3 (peak 17600 retr)".to_string()],
            watches: vec!["Elevated memory latency (DRAM 138.0 ns)".to_string()],
            recommended_uses: "Web apps, microservices, staging; verify WAN peering first".to_string(),
        };

        for width in [44usize, 56usize] {
            for color in [false, true] {
                let st = Styler::new(color);
                let mut out = String::new();
                render_disk_compact_cards(&mut out, width, st, &blocks);
                render_net_compact_cards(&mut out, width, st, true, &nodes);
                render_verdict_compact(&mut out, width, st, &verdict);
                assert!(!out.contains('╭'), "compact mode must not draw closed boxes");
                for line in out.lines() {
                    let vw = visible_width(line);
                    assert!(
                        vw <= width,
                        "compact line exceeded width={width} (got {vw}, color={color}): {line}"
                    );
                }
            }
        }
    }
}
