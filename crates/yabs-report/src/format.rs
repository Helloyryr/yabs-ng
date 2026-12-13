use yabs_core::bench_model::{
    DiskAccessPattern, DiskBenchResult, DiskEngineTier, MemoryLatencySample, MemoryMethod, NetworkBenchResult,
    NetworkIpFamily, NetworkNodeProbe, NetworkTransferFailure, ReportV1, StageState,
    DOWNLOAD_ONLY_FALLBACK_NOTE, IPERF3_MISSING_NOTE,
};
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::model::{CpuInfo, SystemFingerprint};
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

pub(crate) fn cpu_window_title(report: &ReportV1) -> String {
    let cpu = &report.cpu;
    if report.cpu_budget_capped() {
        return cpu.method.as_ref().map_or_else(|| "Capped".into(), |method| {
            format!(
                "Capped · {} SC / {} MC",
                format_duration_ms(method.single_window_ms),
                format_duration_ms(method.multi_window_ms)
            )
        });
    }
    let duration = format_duration_ms(cpu.duration_secs * 1000);
    if cpu.score_label.starts_with("Geekbench") {
        let probe = cpu.observation_window().map_or_else(|| "10s Jitter Probe".into(), |window| window.label());
        format!("{duration} Official {} + {probe}", cpu.score_label)
    } else {
        cpu.observation_window().map_or_else(
            || format!("{duration} Seeded Deterministic Suite"),
            |window| window.label(),
        )
    }
}

pub(crate) fn cpu_subscores(scores: &yabs_core::bench_model::CpuSubscores) -> String {
    let mut text = format!("Int {:.0} · FP {:.0}", scores.int_single, scores.fp_single);
    if let Some(ai) = scores.ai_single {
        text.push_str(&format!(" · AI {ai:.0}"));
    }
    if let (Some(int), Some(fp)) = (scores.int_multi, scores.fp_multi) {
        text.push_str(&format!(" (Multi Int {int:.0} · FP {fp:.0}"));
        if let Some(ai) = scores.ai_multi {
            text.push_str(&format!(" · AI {ai:.0}"));
        }
        text.push(')');
    }
    text
}

pub(crate) fn cpu_score_text(score: f64, capped: bool, precision: usize) -> String {
    if capped {
        "N/A (capped)".into()
    } else if score.is_finite() {
        format!("{score:.precision$}")
    } else {
        "N/A".into()
    }
}

pub(crate) fn execution_phases(report: &ReportV1) -> [String; 5] {
    let timings = &report.timings;
    let recorded = |name| timings.stages.iter().rev().find(|stage| stage.stage == name)
        .map_or(0, |stage| stage.elapsed_ms);
    let phase = |name, millis: u64, legacy_skip| {
        let state = timings.stage_state(name);
        let elapsed = format_duration_ms(millis.max(recorded(name)));
        if state == Some(StageState::BudgetCapped) || (name == "disk" && report.disk_budget_capped()) {
            format!("{elapsed} (capped)")
        } else if state == Some(StageState::Skipped) || (state.is_none() && legacy_skip) {
            "skip".into()
        } else {
            elapsed
        }
    };
    [
        phase("preflight", timings.preflight_ms, false),
        phase("cpu", timings.cpu_ms, false),
        phase("memory", timings.memory_ms, report.memory.as_ref().is_none_or(|m| m.skipped_reason.is_some())),
        phase(
            "disk",
            timings.disk_ms.max(recorded("disk_probe").saturating_add(recorded("disk"))),
            report.disk.skipped_reason.is_some(),
        ),
        phase("network", timings.network_ms, report.network.offline_skipped),
    ]
}

pub(crate) fn memory_status(report: &ReportV1) -> Option<&str> {
    let memory = report.memory.as_ref()?;
    let reason = memory.skipped_reason.as_deref();
    let capped = report.timings.stage_state("memory") == Some(StageState::BudgetCapped)
        || memory.unavailable_reason == Some(UnavailReason::BudgetExceeded)
        || reason.is_some_and(|text| text.starts_with("Memory wall-clock budget reached"));
    if capped && (reason.is_some() || memory.seq_copy_gbps <= 0.0) {
        Some(memory.budget_cap_reason())
    } else {
        reason
    }
}

pub(crate) fn memory_latency_step(method: &MemoryMethod, index: usize) -> Option<String> {
    let sample = &method.latency[index];
    if index == 0 {
        return sample.transition_ratio.map(|ratio| format!("{ratio:.2}x"));
    }
    // An observed tier-to-tier gap can be useful even when PMD backing was
    // different or unavailable. Keep it distinct from a verified transition.
    let previous = &method.latency[index - 1];
    let ratio = sample.transition_ratio.or_else(|| {
        let effective_step = sample.working_set_bytes > previous.working_set_bytes
            && method.latency_region(previous)? != method.latency_region(sample)?
            && previous.max_latency_ns.is_finite() && previous.max_latency_ns > 0.0
            && sample.min_latency_ns.is_finite() && sample.min_latency_ns >= previous.max_latency_ns * 1.25
            && previous.latency_ns.is_finite() && previous.latency_ns > 0.0;
        let ratio = sample.latency_ns / previous.latency_ns;
        (effective_step && ratio.is_finite() && ratio >= 1.25).then_some(ratio)
    })?;
    let coverage = |point: &MemoryLatencySample| {
        (point.working_set_bytes >= (2 << 20)).then_some(())?;
        let bytes = point.stable_pmd_bytes()?.min(point.working_set_bytes);
        Some(bytes as f64 / point.working_set_bytes as f64)
    };
    let backing_changed = coverage(previous).zip(coverage(sample))
        .is_some_and(|(a, b)| (a - b).abs() >= 0.25);
    let note = if backing_changed { " (page backing may differ)" } else { "" };
    Some(format!("{ratio:.2}x{note}"))
}

pub(crate) fn disk_random_mix(disk: &DiskBenchResult) -> Option<&'static str> {
    (!disk.blocks.is_empty() && disk.blocks.iter().all(|block| {
        block.access_pattern != Some(DiskAccessPattern::Sequential)
    })).then_some("50/50 randrw")
}

pub(crate) fn network_mode(report: &ReportV1) -> &'static str {
    let uploaded = report.cpu.engine.contains("--upload") || report.cpu.result_url.is_some();
    if report.network.offline_skipped {
        if uploaded { "Local-GB (GB-Upload)" } else { "Offline-First (No-Upload)" }
    } else if report.network.used_iperf3() && report.network.used_http() {
        if uploaded { "Net-Hybrid (GB-Upload)" } else { "Net-Hybrid" }
    } else if report.network.used_iperf3() && report.network.has_throughput() {
        if uploaded { "Net-iperf3 (GB-Upload)" } else { "Net-iperf3" }
    } else if report.network.has_throughput() {
        "Net-HTTP(S)"
    } else if uploaded {
        "Net-RTT (GB-Upload)"
    } else {
        "Net-RTT"
    }
}

pub(crate) fn show_network_throughput(network: &NetworkBenchResult) -> bool {
    network.has_throughput() || (network.used_http() && network.used_iperf3())
}

pub(crate) fn official_result_link(url: &str) -> String {
    let text = escape_html(url);
    if url.starts_with("https://browser.geekbench.com/")
        && !url.chars().any(|ch| ch.is_control() || ch.is_whitespace())
    {
        format!("<a href=\"{text}\">{text}</a>")
    } else {
        text
    }
}

pub(crate) fn profile_badge(report: &ReportV1, profile: &str, audit: bool) -> String {
    if profile == "Soak" {
        return profile.into();
    }
    let full = profile.starts_with("Full");
    if full && (report.timings.has_budget_cap() || report.disk_budget_capped()) {
        return "Full · Capped".into();
    }
    if let Some(geekbench) = report.cpu.effective_score_scale().geekbench_label() {
        return if audit { format!("Audit · {geekbench}") } else { geekbench.into() };
    }
    if audit {
        if full && report.preflight.cpu_engine == "native_lite" && !report.disk.blocks.is_empty() {
            return "Full · Low RAM".into();
        }
        let memory_measured = report.memory.is_some() && memory_status(report).is_none();
        let disk_measured = !report.disk.blocks.is_empty() || !report.disk.latency_4k.is_empty();
        if !memory_measured || !disk_measured {
            let mut modules = vec!["CPU"];
            if memory_measured { modules.push("Mem"); }
            if disk_measured { modules.push("Disk"); }
            if !report.network.offline_skipped { modules.push("Net"); }
            let scope = if modules.len() == 1 { "CPU-Only".into() } else { modules.join(" + ") };
            return format!("Audit · {scope}");
        }
        return if profile == "Full" { profile.into() } else { format!("Audit · {profile}") };
    }
    if report.memory.is_none()
        && report.verdict.scorecard.disk.health == yabs_core::rating::HealthStatus::Skip
        && report.network.offline_skipped
    {
        "CPU-Only".into()
    } else if full {
        "Standard".into()
    } else {
        "Quick".into()
    }
}

pub fn format_net_mbps(mbps: Option<f64>) -> String {
    match mbps {
        Some(v) if v >= 1_000.0 => format!("{:.2} Gbps", v / 1_000.0),
        Some(v) => format!("{:.0} Mbps", v),
        None => "--".to_string(),
    }
}

pub(crate) fn format_threads(threads: usize) -> String {
    match threads {
        1 => "1 thread".into(),
        _ => format!("{threads} threads"),
    }
}

pub(crate) fn net_region(node: &NetworkNodeProbe) -> &str {
    if node.is_default_http_primary() {
        "Global (Anycast)"
    } else {
        &node.region
    }
}

pub(crate) fn net_status(node: &NetworkNodeProbe) -> &'static str {
    if node.is_download_only_fallback() {
        return "download-only";
    }
    let has_rtt = node.has_tcp_rtt();
    match node.status.as_str() {
        status if status.starts_with("ok") || status.starts_with("rtt") => "ok",
        status if status.starts_with("partial") => "partial",
        "Busy" | "busy" => "busy",
        "Timeout" | "timeout" => "timeout",
        "Failed" | "failed" => "failed",
        "unreachable" => "unreachable",
        _ if has_rtt => "failed",
        _ => "unreachable",
    }
}

pub(crate) fn disk_fallback_note(disk: &DiskBenchResult) -> Option<String> {
    let reason = disk.engine_fallback_reason.as_deref()?;
    let engine = disk.result_engine();
    let used_mt = disk.blocks.iter().any(|block| block.engine_tier == Some(DiskEngineTier::NativeMt))
        || (!disk.blocks.is_empty() && engine.starts_with("native-direct-mt"));
    Some(if used_mt {
        let target = if disk.direct_io_effective { "native-direct-mt" } else { "native-buffered-mt" };
        format!("Fallback: {target} from native-io_uring ({reason})")
    } else {
        reason.into()
    })
}

pub(crate) fn iperf3_note(note: &str) -> bool {
    note.contains(IPERF3_MISSING_NOTE)
        || note.contains("iperf3 source:")
        || note.contains("iperf3 auto-install")
        || note.contains("iperf3 failover:")
        || note.contains("Network probe budget exhausted")
}

pub(crate) fn net_note(network: &NetworkBenchResult) -> Option<&str> {
    let note = network.note.as_deref();
    if note.is_some_and(iperf3_note) {
        return note;
    }
    if network.nodes.iter().any(NetworkNodeProbe::is_download_only_fallback) {
        Some(DOWNLOAD_ONLY_FALLBACK_NOTE)
    } else if !network.has_throughput() {
        note
    } else {
        None
    }
}

pub(crate) fn net_direction(
    node: &NetworkNodeProbe,
    mbps: Option<f64>,
    failure: Option<NetworkTransferFailure>,
) -> String {
    use NetworkTransferFailure::{Busy, Failed, NotConfigured, Timeout, Unavailable};
    if mbps.is_some() {
        return format_net_mbps(mbps);
    }
    // Older reports have only an aggregate status and two optional measurements.
    let failure = failure.or_else(|| {
        (node.send_mbps.is_some() || node.recv_mbps.is_some()).then_some(match node.status.as_str() {
            "Busy" => Busy,
            "Timeout" => Timeout,
            "ok (download-only)" => NotConfigured,
            _ => Failed,
        })
    });
    match failure {
        Some(Busy) => "N/A (busy)",
        Some(Timeout) => "N/A (timeout)",
        Some(Failed) => "N/A (failed)",
        Some(Unavailable) => "N/A (unavailable)",
        Some(NotConfigured) => "N/A (not configured)",
        None => "--",
    }
    .into()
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

/// 将 %steal 序列做峰值保留分桶（Max-Pooling），返回定长桶值供纯文本/彩色波形共用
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

pub fn format_host_ip_display(host: &yabs_core::model::HostIdentity) -> String {
    fn strip_redacted(s: &str) -> (&str, bool) {
        match s.strip_suffix(" (redacted)") {
            Some(core) => (core, true),
            None => (s, false),
        }
    }

    match (&host.primary_ip, &host.secondary_ip) {
        (Some(p), Some(s)) => {
            let (p_core, p_red) = strip_redacted(p);
            let (s_core, s_red) = strip_redacted(s);
            let nat_tag = if host.ipv4_nat { " (NAT)" } else { "" };
            if p_red || s_red {
                format!("{p_core}{nat_tag} + {s_core} (redacted)")
            } else {
                format!("{p_core}{nat_tag} + {s_core}")
            }
        }
        (Some(p), None) => {
            let (p_core, p_red) = strip_redacted(p);
            match (host.ipv4_nat, p_red) {
                (true, true) => format!("{p_core} (NAT, redacted)"),
                (true, false) => format!("{p_core} (NAT)"),
                (false, true) => format!("{p_core} (redacted)"),
                (false, false) => p_core.to_string(),
            }
        }
        (None, Some(s)) => s.clone(),
        (None, None) => "offline/none".to_string(),
    }
}

/// 将 RFC-3339 时间戳格式化为论坛友好型紧凑 UTC（YYYY-MM-DD HH:MM UTC）
pub fn format_utc_banner_time(rfc3339: &str) -> String {
    let s = rfc3339.trim();
    if s.is_empty() {
        return String::new();
    }
    if s.len() >= 16 && s.as_bytes()[10] == b'T' {
        return format!("{} {} UTC", &s[..10], &s[11..16]);
    }
    s.to_string()
}

/// 优先读取信封中记录的 run_profile；兼容旧 JSON 报告时按时长与评分口径自动推断
pub fn resolve_run_profile(report: &yabs_core::bench_model::ReportV1) -> String {
    let explicit = report.envelope.run_profile.trim();
    if !explicit.is_empty() {
        return explicit.to_string();
    }
    let base = if report.cpu.duration_secs >= 25 {
        "Full"
    } else {
        "Quick"
    };
    if report.cpu.score_label.starts_with("Geekbench 7") {
        format!("{base}·GB7")
    } else if report.cpu.score_label.starts_with("Geekbench 6") {
        format!("{base}·GB6")
    } else if report.cpu.score_label.starts_with("Geekbench 5") {
        format!("{base}·GB5")
    } else {
        base.to_string()
    }
}

pub(crate) fn format_metric<T>(
    metric: Metric<T>,
    audit: bool,
    value: impl FnOnce(T) -> String,
) -> String {
    match metric {
        Metric::Measured(v) => value(v),
        _ if !audit => "N/A".into(),
        Metric::PermissionDenied => "N/A (permission denied)".into(),
        Metric::Unavailable(reason) => format!(
            "N/A ({})",
            match reason {
                UnavailReason::KernelUnexposed => "not exposed",
                UnavailReason::UnsupportedPlatform => "unsupported platform",
                UnavailReason::ReadFailed => "read failed",
                UnavailReason::InvalidData => "invalid data",
                UnavailReason::CounterReset => "counter reset",
                UnavailReason::InsufficientSamples => "too few samples",
                UnavailReason::NoCpuQuota => "no CPU quota",
                UnavailReason::InsufficientMemory => "insufficient memory",
                UnavailReason::InsufficientDiskSpace => "insufficient disk space",
                UnavailReason::BudgetExceeded => "wall-clock budget reached",
                UnavailReason::NotApplicable => "not applicable",
            }
        ),
    }
}

pub(crate) fn memory_latency(value: Option<f64>) -> String {
    value.filter(|ns| *ns > 0.0).map_or_else(|| "N/A".to_string(), |ns| format!("{ns:.2} ns"))
}

pub(crate) fn memory_region(region: Option<yabs_core::bench_model::MemoryRegion>) -> &'static str {
    use yabs_core::bench_model::MemoryRegion;
    match region {
        Some(MemoryRegion::L1) => "L1d",
        Some(MemoryRegion::L2) => "L2",
        Some(MemoryRegion::Llc) => "LLC",
        Some(MemoryRegion::Dram) => "DRAM working set",
        None => "Working set",
    }
}

pub(crate) fn memory_bandwidth_scope(bypasses_llc: Option<bool>) -> &'static str {
    match bypasses_llc {
        Some(true) => "Cache bypass supported by working-set size",
        Some(false) => "Cache may contribute",
        None => "Cache coverage unknown",
    }
}

pub(crate) fn thp_backing(sample: &yabs_core::bench_model::MemoryLatencySample) -> String {
    let after = format_observed_bytes(sample.thp_pmd_bytes);
    if sample.thp_pmd_bytes_before == sample.thp_pmd_bytes {
        after
    } else {
        format!("{} → {after}", format_observed_bytes(sample.thp_pmd_bytes_before))
    }
}

fn format_observed_bytes(metric: Metric<u64>) -> String {
    format_metric(metric, true, |bytes| {
        if bytes == 0 { "0 B observed".to_string() } else { format_bytes(bytes) }
    })
}

pub(crate) fn format_available_memory(bytes: Option<u64>) -> String {
    bytes.map_or_else(|| "N/A".into(), |bytes| {
        if bytes == 0 { "0 B".into() } else { format_bytes(bytes) }
    })
}

pub(crate) fn cpu_reference_frequency(cpu: &CpuInfo) -> Option<String> {
    if let Some(max) = cpu.max_freq_mhz.filter(|&mhz| mhz > 0) {
        Some(format!("{max} MHz max"))
    } else {
        cpu.initial_freq_mhz.map(|mhz| format!("{mhz} MHz initial"))
    }
}

pub(crate) fn ram_capacity(system: &SystemFingerprint) -> [String; 3] {
    let memory = &system.memory;
    [
        format_bytes(memory.total_bytes),
        format_available_memory((memory.total_bytes != 0 || memory.available_bytes != 0).then_some(memory.available_bytes)),
        format_available_memory((memory.total_bytes != 0 || memory.swap_total_bytes != 0).then_some(memory.swap_total_bytes)),
    ]
}

pub(crate) fn workdir_capacity(system: &SystemFingerprint) -> [String; 3] {
    let storage = &system.storage;
    [
        format_available_memory(storage.workdir_total_bytes),
        format_available_memory((storage.workdir_total_bytes.is_some() || storage.workdir_avail_bytes != 0).then_some(storage.workdir_avail_bytes)),
        storage.workdir_fs_type.as_deref().unwrap_or("N/A").into(),
    ]
}

pub(crate) fn uptime(system: &SystemFingerprint) -> String {
    match system.uptime_secs {
        0 => "N/A".into(),
        secs if secs >= 86400 => format!("{}d {}h {}m", secs / 86400, secs / 3600 % 24, secs / 60 % 60),
        secs => format_duration_ms(secs * 1000),
    }
}

pub(crate) fn load_average(system: &SystemFingerprint) -> String {
    system.load_avg.map_or_else(|| "N/A".into(), |[one, five, fifteen]| format!("{one:.2} / {five:.2} / {fifteen:.2}"))
}

pub(crate) fn net_ip_label(node: &NetworkNodeProbe) -> &'static str {
    match node.ip_family {
        Some(NetworkIpFamily::Ipv4) => "v4",
        Some(NetworkIpFamily::Ipv6) => "v6",
        None => "--",
    }
}

pub(crate) fn disk_workload(block: &yabs_core::bench_model::DiskBlockResult) -> String {
    let mut label = block.block_size.clone();
    if let Some(pattern) = block.access_pattern {
        label.push(' ');
        label.push_str(pattern.short_label());
    }
    if let Some(depth) = block.effective_iodepth {
        label.push_str(&format!(" / QD{depth}"));
    }
    label
}

pub(crate) fn virt_environment(virt: &yabs_core::model::VirtInfo, audit: bool) -> Vec<(&'static str, String)> {
    let Some(layers) = &virt.layers else {
        return vec![("Environment", virt.hypervisor.clone())];
    };
    let containers = format_metric(layers.containers.clone(), audit, |kinds| {
        if kinds.is_empty() {
            "None detected".to_string()
        } else {
            use yabs_core::model::ContainerKind::*;
            let kubernetes = kinds.contains(&Kubernetes);
            let docker = kinds.contains(&Docker);
            let podman = kinds.contains(&Podman);
            let containerd = kinds.contains(&Containerd);
            kinds.iter().filter_map(|kind| match *kind {
                Kubernetes if audit && containerd => Some("Kubernetes (containerd)"),
                Kubernetes if audit && docker => Some("Kubernetes (Docker)"),
                Kubernetes if audit && podman => Some("Kubernetes (Podman)"),
                Docker | Podman | Containerd if kubernetes => None,
                Docker if audit && containerd => Some("Docker (via containerd)"),
                Containerd if docker || podman => None,
                other => Some(other.as_str()),
            }).collect::<Vec<_>>().join(", ")
        }
    });
    let hypervisor = format_metric(layers.hypervisor, audit, |kind| {
        use yabs_core::model::HypervisorKind;
        match (kind, virt.hypervisor.as_str()) {
            (HypervisorKind::NoneDetected, "Bare-Metal") => "Bare-Metal",
            (HypervisorKind::UnknownGuest, "Virtual Machine") => "Virtual Machine",
            _ => kind.as_str(),
        }.to_owned()
    });
    let mut facts = vec![("Containers", containers), ("Hypervisor", hypervisor)];
    if let Some(cloud) = layers.cloud {
        facts.push(("Cloud", cloud.as_str().to_string()));
    } else if let Some(cloud) = &layers.additional_cloud {
        facts.push(("Cloud", cloud.clone()));
    }
    facts
}

pub(crate) fn cpu_topology(system: &yabs_core::model::SystemFingerprint) -> String {
    let cpu = &system.cpu;
    let logical = cpu.topology.as_ref().map_or(cpu.available_cpus.len(), |topology| topology.logical_cpus);
    if logical == 0 {
        return "topology unavailable".into();
    }
    let physical = cpu.topology.as_ref().map_or(cpu.physical_cores, |topology| topology.physical_cores.value());
    if let Some(topology) = cpu.topology.as_ref().filter(|t| !t.perf_levels.is_empty()) {
        let levels = topology.perf_levels.iter().map(|level| format!("{}{}", level.physical_cores, level.name))
            .collect::<Vec<_>>().join("+");
        format!("{logical} cores, {levels}")
    } else if system.os.as_deref() == Some("macos") && physical == Some(logical) {
        format!("{logical} cores")
    } else if let Some(physical) = physical {
        format!("{logical} vCPU, {physical}P/{logical}L")
    } else {
        format!("{logical} vCPU")
    }
}

pub(crate) fn virt_controls(virt: &yabs_core::model::VirtInfo) -> Vec<(&'static str, String)> {
    let Some(layers) = &virt.layers else { return Vec::new() };
    let controls = &layers.resource_controls;
    let on_off = |metric| format_metric(metric, true, |on| if on { "Yes" } else { "No" }.to_string());
    vec![
        ("Balloon driver", on_off(controls.balloon_driver_present)),
        ("Balloon bytes", format_observed_bytes(controls.balloon_reclaimed_bytes)),
        ("KSM scanning", on_off(controls.ksm_enabled)),
        ("KSM sharing pages", format_metric(controls.ksm_sharing_pages, true, |pages| pages.to_string())),
        ("Cgroup periods", format_metric(controls.cgroup_throttled_period_pct, true, |pct| format!("{pct:.1}%"))),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latency_step_discloses_only_measured_large_page_backing_changes() {
        use yabs_core::bench_model::MemoryRegion;
        let report: ReportV1 =
            serde_json::from_str(include_str!("../../../schema/fixtures/linux-kvm.json")).unwrap();
        let mut method = report.memory.unwrap().method.unwrap();
        method.cache.l1d_bytes = Some(32 << 10);
        method.cache.l2_bytes = Some(128 << 10);
        method.cache.llc_bytes = Some(2 << 20);
        let sample = |bytes, region, latency, pmd| MemoryLatencySample {
            working_set_bytes: bytes,
            region: Some(region),
            latency_ns: latency,
            min_latency_ns: latency,
            max_latency_ns: latency,
            transition_ratio: None,
            thp_pmd_bytes: pmd,
            thp_pmd_bytes_before: pmd,
            thp_advice: Metric::Measured(true),
        };
        method.latency = vec![
            sample(128 << 10, MemoryRegion::L2, 5.0, Metric::Measured(0)),
            sample(2 << 20, MemoryRegion::Llc, 50.0, Metric::Measured(2 << 20)),
            sample(8 << 20, MemoryRegion::Dram, 100.0, Metric::Measured(2 << 20)),
        ];
        assert_eq!(memory_latency_step(&method, 1).as_deref(), Some("10.00x"));
        assert_eq!(memory_latency_step(&method, 2).as_deref(), Some("2.00x (page backing may differ)"));
        method.latency[2].thp_pmd_bytes_before = Metric::Measured(0);
        assert_eq!(memory_latency_step(&method, 2).as_deref(), Some("2.00x"));
        method.latency[2].thp_pmd_bytes = Metric::Measured(8 << 20);
        method.latency[2].thp_pmd_bytes_before = Metric::Measured(8 << 20);
        assert_eq!(memory_latency_step(&method, 2).as_deref(), Some("2.00x"));
    }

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

    #[test]
    fn formats_dual_stack_nat_and_ipv6_display_cleanly() {
        use yabs_core::model::HostIdentity;

        let nat_v6 = HostIdentity {
            primary_ip: Some("100.75.200.0/24 (redacted)".to_string()),
            secondary_ip: Some("2a01:4f8:c17::/48 (redacted)".to_string()),
            ipv4_nat: true,
            ..Default::default()
        };
        assert_eq!(
            format_host_ip_display(&nat_v6),
            "100.75.200.0/24 (NAT) + 2a01:4f8:c17::/48 (redacted)"
        );

        let nat_only = HostIdentity {
            primary_ip: Some("192.168.31.0/24 (redacted)".to_string()),
            ipv4_nat: true,
            ..Default::default()
        };
        assert_eq!(
            format_host_ip_display(&nat_only),
            "192.168.31.0/24 (NAT, redacted)"
        );

        let pub_v4 = HostIdentity {
            primary_ip: Some("104.168.87.0/24 (redacted)".to_string()),
            ..Default::default()
        };
        assert_eq!(format_host_ip_display(&pub_v4), "104.168.87.0/24 (redacted)");
    }

    #[test]
    fn formats_compact_utc_banner_timestamp() {
        assert_eq!(
            format_utc_banner_time("2026-12-06T14:10:59Z"),
            "2026-12-06 14:10 UTC"
        );
        assert_eq!(format_utc_banner_time(""), "");
    }
}
