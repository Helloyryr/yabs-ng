use std::fmt::Write;
use crate::format::{format_bw_mbps, format_iops, format_lat_ms, format_retransmits, net_direction, net_ip_label, net_region, net_status};
use crate::style::{visible_width, Styler};
use crate::terminal::primitives::{color_net_status, format_subscore_badge, wrap_ansi_text};
use yabs_core::bench_model::{DiskBlockResult, NetworkNodeProbe};
use yabs_core::rating::{Verdict};

/// 渲染自适应列宽表格；提供 target_width 时按列权重舒展对齐右边界，消除“头尾宽、中间窄”的割裂感
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Align {
    Left,
    Right,
}

fn column_widths(
    headers: &[(&str, Align, usize)],
    rows: &[Vec<String>],
) -> Vec<usize> {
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
    col_w
}

fn required_width(headers: &[(&str, Align, usize)], rows: &[Vec<String>], separator: &str) -> usize {
    2 + column_widths(headers, rows).iter().sum::<usize>()
        + headers.len().saturating_sub(1) * visible_width(separator)
}

pub(crate) fn render_spaced_table_if_fits(
    out: &mut String,
    st: Styler,
    headers: &[(&str, Align, usize)],
    rows: &[Vec<String>],
    width: usize,
) -> bool {
    if required_width(headers, rows, " │ ") > width {
        return false;
    }
    render_table_with_separators(out, st, headers, rows, Some(width), (" │ ", "─┼─"));
    true
}

pub(crate) fn render_table_if_fits(
    out: &mut String,
    st: Styler,
    headers: &[(&str, Align, usize)],
    rows: &[Vec<String>],
    width: usize,
) -> bool {
    for separators in [(" │ ", "─┼─"), (" │", "─┼"), ("│", "┼")] {
        if required_width(headers, rows, separators.0) <= width {
            render_table_with_separators(out, st, headers, rows, Some(width), separators);
            return true;
        }
    }
    false
}

fn render_table_with_separators(
    out: &mut String,
    st: Styler,
    headers: &[(&str, Align, usize)],
    rows: &[Vec<String>],
    target_width: Option<usize>,
    (separator, divider): (&str, &str),
) {
    let mut col_w = column_widths(headers, rows);

    if let Some(tw) = target_width {
        let inner_target = tw.saturating_sub(2);
        let sep_total = headers.len().saturating_sub(1) * visible_width(separator);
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

    let sep = st.dim(separator);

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
    let _ = writeln!(out, "{}", hdr_line.trim_end());

    let mut div_raw = String::from("  ");
    for (j, &w) in col_w.iter().enumerate() {
        if j > 0 {
            div_raw.push_str(divider);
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
        let _ = writeln!(out, "{}", line.trim_end());
    }
}

pub(crate) fn render_disk_compact_cards(out: &mut String, width: usize, st: Styler, blocks: &[DiskBlockResult]) {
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
        let p99 = format_lat_ms(b.latency_p99_ms);
        let total = format!(
            "Total {} ({})", st.cyan(&format_bw_mbps(b.read_bw_mbps + b.write_bw_mbps)),
            format_iops(b.read_iops + b.write_iops),
        );
        let lat_line = format!(
            "Lat P50 {} {} P99 {}",
            format_lat_ms(b.latency_p50_ms),
            st.dim("·"),
            p99
        );
        let block = crate::format::disk_workload(b);
        let _ = writeln!(out, "  {}", st.bold(&block));
        for body in [r_line, w_line, total, lat_line] {
            for wrapped in wrap_ansi_text(&body, avail, avail) {
                let _ = writeln!(out, "    {wrapped}");
            }
        }
    }
}

pub(crate) fn render_net_compact_cards(
    out: &mut String,
    width: usize,
    st: Styler,
    iperf3_used: bool,
    nodes: &[NetworkNodeProbe],
) {
    let avail = width.saturating_sub(4).max(16);
    for n in nodes {
        let hdr = format!(
            "{} {} {} [{}] [{}]",
            st.bold(net_region(n)),
            st.dim("·"),
            n.provider,
            net_ip_label(n),
            color_net_status(st, net_status(n))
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
                st.cyan(&net_direction(n, n.send_mbps, n.send_failure)),
                st.dim("·"),
                st.cyan(&net_direction(n, n.recv_mbps, n.recv_failure))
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

pub(crate) fn render_verdict_compact(out: &mut String, width: usize, st: Styler, verdict: &Verdict) {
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
    for (i, n) in verdict.notes.iter().enumerate() {
        let raw = format!("{} {}", st.dim(&format!("Note {}:", i + 1)), st.dim(n));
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
