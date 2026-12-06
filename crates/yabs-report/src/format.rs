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

pub fn format_net_mbps(mbps: Option<f64>) -> String {
    match mbps {
        Some(v) if v >= 1_000.0 => format!("{:.2} Gbps", v / 1_000.0),
        Some(v) => format!("{:.0} Mbps", v),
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

pub fn render_sparkline(values: &[f32]) -> String {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    if values.is_empty() {
        return "(no samples)".to_string();
    }
    let peak = values.iter().copied().fold(20.0f32, f32::max).max(1.0);
    values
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
        assert_eq!(format_lat_ms(3.61), "3.61 ms");
        assert_eq!(format_lat_ms(10_804.53), "10.80 s");
        assert_eq!(render_sparkline(&[0.0, 10.0, 20.0]), "▁▅█");
        assert_eq!(escape_html("<script>&\"'"), "&lt;script&gt;&amp;&quot;&#39;");
    }
}
