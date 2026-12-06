pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    const TIB: f64 = GIB * 1024.0;

    let b = bytes as f64;
    if bytes == 0 {
        "N/A".to_string()
    } else if b >= TIB {
        format!("{:.2} TiB", b / TIB)
    } else if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MiB", b / MIB)
    } else {
        format!("{:.0} KiB", b / KIB)
    }
}

pub fn format_iops(iops: f64) -> String {
    if iops >= 1_000_000.0 {
        format!("{:.2}M", iops / 1_000_000.0)
    } else if iops >= 1_000.0 {
        format!("{:.1}k", iops / 1_000.0)
    } else {
        format!("{:.0}", iops)
    }
}

pub fn format_bw_mbps(mbps: f64) -> String {
    if mbps >= 1_000.0 {
        format!("{:.2} GB/s", mbps / 1_000.0)
    } else {
        format!("{:.2} MB/s", mbps)
    }
}

pub fn format_lat_ms(ms: f64) -> String {
    if ms >= 1_000.0 {
        format!("{:.2} s", ms / 1_000.0)
    } else {
        format!("{:.2} ms", ms)
    }
}

pub fn format_duration_ms(ms: u64) -> String {
    if ms < 1_000 {
        format!("{ms}ms")
    } else if ms < 60_000 {
        format!("{:.1}s", ms as f64 / 1_000.0)
    } else {
        let total_secs = ms / 1_000;
        let mins = total_secs / 60;
        let secs = total_secs % 60;
        if mins >= 60 {
            format!("{}h {:02}m {:02}s", mins / 60, mins % 60, secs)
        } else {
            format!("{mins}m {secs:02}s")
        }
    }
}

pub fn format_net_mbps(mbps: Option<f64>) -> String {
    match mbps {
        Some(v) if v >= 1_000.0 => format!("{:.2} Gbps", v / 1_000.0),
        Some(v) => format!("{:.0} Mbps", v),
        None => "--".to_string(),
    }
}

/// 紧凑格式化重传数，>= 10,000 自动切换为 k 单位（如 23.6k），防止网络表格溢出
pub fn format_retransmits(retr: Option<u64>) -> String {
    match retr {
        Some(v) if v >= 1_000_000 => format!("{:.1}M", v as f64 / 1_000_000.0),
        Some(v) if v >= 10_000 => format!("{:.1}k", v as f64 / 1_000.0),
        Some(v) => v.to_string(),
        None => "--".to_string(),
    }
}

pub fn short_hash(hash: &str) -> String {
    if hash.len() > 16 {
        format!("{}...{}", &hash[..8], &hash[hash.len() - 4..])
    } else {
        hash.to_string()
    }
}

/// 将 1Hz %steal 序列做峰值保留分桶（Max-Pooling），返回定长桶值供纯文本/彩色波形共用
pub fn render_sparkline_buckets(values: &[f32], max_width: usize) -> Vec<f32> {
    if values.is_empty() {
        return Vec::new();
    }
    if max_width > 0 && values.len() > max_width {
        let n = values.len();
        (0..max_width)
            .map(|i| {
                let start = i * n / max_width;
                let end = ((i + 1) * n / max_width).max(start + 1).min(n);
                values[start..end].iter().copied().fold(0.0f32, f32::max)
            })
            .collect()
    } else {
        values.to_vec()
    }
}

pub fn render_sparkline(values: &[f32], max_width: usize) -> String {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let buckets = render_sparkline_buckets(values, max_width);
    if buckets.is_empty() {
        return "(no samples)".to_string();
    }
    let peak = buckets.iter().copied().fold(20.0f32, f32::max).max(1.0);
    buckets
        .iter()
        .map(|&v| {
            let ratio = (v.max(0.0) / peak).clamp(0.0, 1.0);
            let idx = (ratio * 7.0).round() as usize;
            BARS[idx]
        })
        .collect()
}

pub fn escape_html(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting_and_escaping_helpers() {
        assert_eq!(format_bytes(4 * 1024 * 1024 * 1024), "4.00 GiB");
        assert_eq!(format_iops(36_400.0), "36.4k");
        assert_eq!(format_bw_mbps(1940.0), "1.94 GB/s");
        assert_eq!(format_net_mbps(Some(1450.0)), "1.45 Gbps");
        assert_eq!(format_net_mbps(Some(812.3)), "812 Mbps");
        assert_eq!(format_retransmits(Some(9_999)), "9999");
        assert_eq!(format_retransmits(Some(23_649)), "23.6k");
        assert_eq!(format_retransmits(Some(1_250_000)), "1.2M");
        assert_eq!(format_lat_ms(3.61), "3.61 ms");
        assert_eq!(format_lat_ms(10_804.53), "10.80 s");
        assert_eq!(format_duration_ms(240), "240ms");
        assert_eq!(format_duration_ms(18_420), "18.4s");
        assert_eq!(format_duration_ms(1_205_000), "20m 05s");
        assert_eq!(format_duration_ms(3_725_000), "1h 02m 05s");
        assert_eq!(render_sparkline(&[0.0, 10.0, 20.0], 16), "▁▅█");
        assert_eq!(escape_html("<script>&\"'"), "&lt;script&gt;&amp;&quot;&#39;");
    }

    #[test]
    fn sparkline_downsamples_long_runs_preserving_spikes() {
        let mut samples = vec![0.0f32; 1205];
        samples[600] = 25.0;
        let spark = render_sparkline(&samples, 16);
        assert_eq!(spark.chars().count(), 16);
        assert!(spark.contains('█'), "max-pooling must preserve the steal spike");
    }
}
