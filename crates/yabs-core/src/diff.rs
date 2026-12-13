use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

use crate::bench_model::{Confidence, DiskEngineTier, NativeCpuKernel, NetworkNodeProbe, ReportV1};
use crate::model::{ContainerKind, HypervisorKind, VirtInfo};
use crate::rating::{HealthStatus, ScoreScale, Verdict};

const DEFAULT_NOISE_PCT: f64 = 3.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Compare,
    Regression,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Severity {
    Breaking,
    Warn,
    Info,
}

#[derive(Debug, Serialize)]
pub struct EnvelopeCheck {
    pub field: &'static str,
    pub severity: Severity,
    pub base: String,
    pub target: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Unavailable,
    Incomparable,
    NoBaseline,
    Noise,
    Improved,
    Regression,
    Observed,
}

#[derive(Debug, Serialize)]
pub struct MetricDiff {
    pub key: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub base: Option<f64>,
    pub target: Option<f64>,
    pub delta_pct: Option<f64>,
    pub noise_band_pct: Option<f64>,
    pub status: Status,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct VerdictDiff<'a> {
    pub base: &'a Verdict,
    pub target: &'a Verdict,
    pub changed: bool,
}

#[derive(Debug, Serialize)]
pub struct ReportDiff<'a> {
    pub mode: Mode,
    pub envelope_checks: Vec<EnvelopeCheck>,
    pub metrics: Vec<MetricDiff>,
    pub verdict: VerdictDiff<'a>,
    pub significant_regressions: Vec<&'static str>,
    pub regression_threshold_pct: Option<f64>,
    pub exit_reason: &'static str,
}

impl ReportDiff<'_> {
    pub fn exit_code(&self) -> u8 {
        match self.exit_reason {
            "regression_threshold_met" => 2,
            "breaking_envelope" => 1,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy)]
enum Rule {
    Higher(f64),
    Lower(f64),
    Observe,
}

fn metric(
    identity: (&'static str, &'static str, &'static str),
    values: (Option<f64>, Option<f64>),
    rule: Rule,
    blocking_reason: Option<&str>,
) -> MetricDiff {
    let (key, label, unit) = identity;
    let base = values.0.filter(|v| v.is_finite() && *v >= 0.0);
    let target = values.1.filter(|v| v.is_finite() && *v >= 0.0);
    let noise_band_pct = match rule {
        Rule::Higher(noise) | Rule::Lower(noise) => Some(noise),
        Rule::Observe => None,
    };
    let mut result = MetricDiff {
        key,
        label,
        unit,
        base,
        target,
        delta_pct: None,
        noise_band_pct,
        status: Status::Unavailable,
        reason: blocking_reason.map(str::to_owned),
    };
    if blocking_reason.is_some() {
        result.status = Status::Incomparable;
    } else if let Some((base, target)) = base.zip(target) {
        if base == 0.0 && target == 0.0 {
            result.delta_pct = Some(0.0);
            result.status = if noise_band_pct.is_some() {
                Status::Noise
            } else {
                Status::Observed
            };
        } else if base == 0.0 {
            result.status = Status::NoBaseline;
            result.reason = Some("percentage undefined with a zero base".into());
        } else {
            let delta = (target - base) / base * 100.0;
            if delta.is_finite() {
                result.delta_pct = Some(delta);
                result.status = match rule {
                    Rule::Observe => Status::Observed,
                    Rule::Higher(noise) | Rule::Lower(noise) if delta.abs() <= noise => {
                        Status::Noise
                    }
                    Rule::Higher(_) if delta < 0.0 => Status::Regression,
                    Rule::Lower(_) if delta > 0.0 => Status::Regression,
                    _ => Status::Improved,
                };
            } else {
                result.status = Status::NoBaseline;
                result.reason = Some("percentage exceeds the representable range".into());
            }
        }
    }
    result
}

fn noise(a: Option<f64>, b: Option<f64>) -> f64 {
    a.zip(b)
        .filter(|(a, b)| *a >= 0.0 && *b >= 0.0)
        .map(|(a, b)| 2.0 * a.hypot(b))
        .filter(|v| v.is_finite())
        .unwrap_or(DEFAULT_NOISE_PCT)
}

fn score_scale(r: &ReportV1) -> ScoreScale {
    r.cpu.effective_score_scale()
}

fn cpu_suite_compatible(base: &ReportV1, target: &ReportV1) -> bool {
    base.suite_revision == target.suite_revision
        || [base, target].into_iter().all(|report| {
            (7..=9).contains(&report.suite_revision)
                && score_scale(report) == ScoreScale::NativeIndex
        })
}

fn cpu_block(base: &ReportV1, target: &ReportV1) -> Option<String> {
    if !cpu_suite_compatible(base, target) {
        if [base.suite_revision, target.suite_revision].into_iter()
            .any(|revision| revision >= crate::bench_model::NATIVE_V2_REVISION)
            && [base, target].into_iter().any(|report| score_scale(report) == ScoreScale::NativeIndex)
        {
            return Some(format!("CPU benchmark suite changed (rev {} vs {})", base.suite_revision, target.suite_revision));
        }
        return Some(format!(
            "suite rev {} vs {}",
            base.suite_revision, target.suite_revision
        ));
    }
    if score_scale(base) != score_scale(target) {
        return Some("different CPU score scales".into());
    }
    if base.cpu.unoptimized_native_workload() || target.cpu.unoptimized_native_workload() {
        return Some("unoptimized CPU build".into());
    }
    if known_difference(v3_calibration(base), v3_calibration(target)) {
        return Some("different Native v3 CPU calibrations".into());
    }
    if known_difference(cpu_kernel(base), cpu_kernel(target)) {
        return Some("different native CPU kernels".into());
    }
    if known_difference(native_profile(base), native_profile(target)) {
        return Some("different native CPU workload profiles".into());
    }
    if virt_conflict(base, target) {
        return Some("different virtualization stacks".into());
    }
    None
}

fn cpu_kernel(report: &ReportV1) -> Option<NativeCpuKernel> {
    report.cpu.method.as_ref()?.native_kernel
}

fn v3_calibration(report: &ReportV1) -> Option<&str> {
    if report.suite_revision != crate::bench_model::NATIVE_V3_REVISION
        || score_scale(report) != ScoreScale::NativeIndex
    {
        return None;
    }
    let (weights, _) = report
        .cpu
        .score_label
        .strip_prefix("Native v3 · ")?
        .split_once(" · ")?;
    matches!(weights, "40/25/35" | "50/30/20").then_some(weights)
}

fn native_profile(report: &ReportV1) -> Option<&str> {
    let profile = report.preflight.cpu_engine.as_str();
    (score_scale(report) == ScoreScale::NativeIndex
        && matches!(profile, "native_full" | "native_lite"))
    .then_some(profile)
}

fn known_difference<T: PartialEq>(a: Option<T>, b: Option<T>) -> bool {
    a.zip(b).is_some_and(|(a, b)| a != b)
}

fn cpu_cores(report: &ReportV1) -> (Option<usize>, Option<usize>) {
    let cpu = &report.system.cpu;
    let physical = cpu
        .topology
        .as_ref()
        .and_then(|topology| topology.physical_cores.value())
        .or(cpu.physical_cores)
        .filter(|&count| count > 0);
    let logical = cpu
        .topology
        .as_ref()
        .map(|topology| topology.logical_cpus)
        .filter(|&count| count > 0)
        .or_else(|| (cpu.logical_cores > 0).then_some(cpu.logical_cores));
    (physical, logical)
}

fn different_cores(base: &ReportV1, target: &ReportV1) -> bool {
    let (bp, bl) = cpu_cores(base);
    let (tp, tl) = cpu_cores(target);
    known_difference(bp, tp) || known_difference(bl, tl)
}

fn thread_count(report: &ReportV1) -> Option<usize> {
    (report.cpu.threads_used > 0).then_some(report.cpu.threads_used)
}

fn disk_tier(report: &ReportV1, size: &str) -> Option<DiskEngineTier> {
    let disk = &report.disk;
    let block = disk.blocks.iter().find(|block| block.block_size == size)?;
    let tier = block.engine_tier.unwrap_or(disk.engine_tier);
    (tier != DiskEngineTier::Unknown).then_some(tier)
}

fn disk_io_mode(report: &ReportV1) -> &'static str {
    let disk = &report.disk;
    if !disk.direct_io_effective
        && report.preflight.notes.iter().any(|note| {
            note.contains("tmpfs disk benchmark")
                || note.contains("is on tmpfs (in-memory)")
                || note.contains("tmpfs disk workload")
        })
    {
        "tmpfs (buffered)"
    } else if disk.blocks.is_empty() {
        "N/A"
    } else if disk.direct_io_effective {
        "direct"
    } else {
        "buffered (page cache)"
    }
}

fn disk_block(base: &ReportV1, target: &ReportV1, size: &str) -> Option<&'static str> {
    let a = disk_io_mode(base);
    let b = disk_io_mode(target);
    if a == "tmpfs (buffered)" || b == "tmpfs (buffered)" {
        Some("tmpfs results include memory filesystem effects")
    } else if a != b && a != "N/A" && b != "N/A" {
        Some("different disk I/O modes")
    } else if known_difference(disk_tier(base, size), disk_tier(target, size)) {
        Some("different disk engine tiers")
    } else if virt_conflict(base, target) {
        Some("different virtualization stacks")
    } else {
        None
    }
}

fn positive(v: f64) -> Option<f64> {
    (v > 0.0 && v.is_finite()).then_some(v)
}

fn pair(
    base: &ReportV1,
    target: &ReportV1,
    read: impl Fn(&ReportV1) -> Option<f64>,
) -> (Option<f64>, Option<f64>) {
    (read(base), read(target))
}

type NetKey<'a> = (&'a str, &'a str, &'a str, u16, &'a str);

fn net_key(n: &NetworkNodeProbe) -> NetKey<'_> {
    let name = n
        .engine
        .as_deref()
        .unwrap_or(if n.recv_mbps.is_some() || n.send_mbps.is_some() {
            "iperf3"
        } else {
            "tcp"
        });
    (&n.region, &n.provider, &n.host, n.port, name)
}

fn network_values<'a>(
    report: &'a ReportV1,
    read: &impl Fn(&NetworkNodeProbe) -> Option<f64>,
) -> BTreeMap<NetKey<'a>, f64> {
    if report.network.offline_skipped {
        return BTreeMap::new();
    }
    report
        .network
        .nodes
        .iter()
        .filter(|node| node.reachable)
        .filter_map(|node| Some((net_key(node), read(node).and_then(positive)?)))
        .collect()
}

fn network_delta(
    base: &ReportV1,
    target: &ReportV1,
    mode: Mode,
    rule: Rule,
    read: impl Fn(&NetworkNodeProbe) -> Option<f64>,
) -> ((Option<f64>, Option<f64>), Rule) {
    let base = network_values(base, &read);
    let target = network_values(target, &read);
    if mode == Mode::Regression && !base.is_empty() && !target.is_empty() {
        let matched = base
            .iter()
            .filter_map(|(key, &a)| target.get(key).map(|&b| (a, b)));
        let (a, b) = matched.unzip();
        return ((median(a), median(b)), rule);
    }
    let matched = base.keys().eq(target.keys());
    let a = median(base.into_values().collect());
    let b = median(target.into_values().collect());
    ((a, b), if matched { rule } else { Rule::Observe })
}

fn median(mut samples: Vec<f64>) -> Option<f64> {
    samples.sort_by(f64::total_cmp);
    let n = samples.len();
    let high = *samples.get(n / 2)?;
    Some(if n.is_multiple_of(2) {
        high / 2.0 + samples[n / 2 - 1] / 2.0
    } else {
        high
    })
}

fn metrics(base: &ReportV1, target: &ReportV1, mode: Mode) -> Vec<MetricDiff> {
    let b = &base.cpu;
    let t = &target.cpu;
    let cpu_block = cpu_block(base, target);
    let multi_block = cpu_block.as_deref().or_else(|| {
        (known_difference(thread_count(base), thread_count(target))
            || different_cores(base, target))
        .then_some("different CPU topology or worker count")
    });
    let faster = Rule::Higher(DEFAULT_NOISE_PCT);
    let lower = Rule::Lower(DEFAULT_NOISE_PCT);
    let mut rows = vec![
        metric(
            ("cpu.single_core", "CPU Single-Core", "pts"),
            (positive(b.single_core_score), positive(t.single_core_score)),
            Rule::Higher(noise(b.sc_cv_pct, t.sc_cv_pct)),
            cpu_block.as_deref(),
        ),
        metric(
            ("cpu.multi_core", "CPU Multi-Core", "pts"),
            pair(base, target, |report| {
                (!report.multi_core_capped())
                    .then(|| positive(report.cpu.multi_core_score))
                    .flatten()
            }),
            Rule::Higher(noise(b.mc_cv_pct, t.mc_cv_pct)),
            multi_block,
        ),
    ];
    let mut add = |id, values, rule| rows.push(metric(id, values, rule, None));
    add(
        ("memory.read", "Mem Read", "GB/s"),
        pair(base, target, |r| positive(r.memory.as_ref()?.seq_read_gbps)),
        faster,
    );
    add(
        ("memory.write", "Mem Write", "GB/s"),
        pair(base, target, |r| {
            positive(r.memory.as_ref()?.seq_write_gbps)
        }),
        faster,
    );
    add(
        ("memory.copy", "Mem Copy", "GB/s"),
        pair(base, target, |r| positive(r.memory.as_ref()?.seq_copy_gbps)),
        faster,
    );
    add(
        ("memory.dram_latency", "Mem DRAM Latency", "ns"),
        pair(base, target, |r| positive(r.memory.as_ref()?.dram_lat_ns?)),
        lower,
    );
    let mut add_disk = |id, values: (Option<f64>, Option<f64>), rule, size| {
        let reason = if values.0.is_some() && values.1.is_some() {
            disk_block(base, target, size)
        } else {
            None
        };
        rows.push(metric(id, values, rule, reason));
    };
    add_disk(
        ("disk.4k_read_iops", "Disk 4K Read", "IOPS"),
        pair(base, target, |r| {
            positive(
                r.disk
                    .blocks
                    .iter()
                    .find(|b| b.block_size == "4K")?
                    .read_iops,
            )
        }),
        faster,
        "4K",
    );
    add_disk(
        ("disk.4k_write_iops", "Disk 4K Write", "IOPS"),
        pair(base, target, |r| {
            positive(
                r.disk
                    .blocks
                    .iter()
                    .find(|b| b.block_size == "4K")?
                    .write_iops,
            )
        }),
        faster,
        "4K",
    );
    add_disk(
        ("disk.4k_qd1_p99", "Disk 4K QD1 P99", "ms"),
        pair(base, target, |r| {
            r.disk
                .latency_4k
                .iter()
                .find(|p| p.iodepth == 1 && p.operations > 0)
                .map(|p| p.p99_ms)
        }),
        lower,
        "4K",
    );
    add_disk(
        ("disk.1m_read", "Disk 1M Read", "MB/s"),
        pair(base, target, |r| {
            positive(
                r.disk
                    .blocks
                    .iter()
                    .find(|b| b.block_size == "1M")?
                    .read_bw_mbps,
            )
        }),
        faster,
        "1M",
    );
    add_disk(
        ("disk.1m_write", "Disk 1M Write", "MB/s"),
        pair(base, target, |r| {
            positive(
                r.disk
                    .blocks
                    .iter()
                    .find(|b| b.block_size == "1M")?
                    .write_bw_mbps,
            )
        }),
        faster,
        "1M",
    );
    let mut add = |id, values, rule| rows.push(metric(id, values, rule, None));
    let mut add_network = |id, read: fn(&NetworkNodeProbe) -> Option<f64>, rule| {
        let (values, rule) = network_delta(base, target, mode, rule, read);
        add(id, values, rule);
    };
    add_network(
        ("network.rtt", "Net Median RTT", "ms"),
        |n| n.rtt.as_ref().map(|s| s.p50_ms).or(n.rtt_ms),
        lower,
    );
    add_network(
        ("network.download", "Net Median Down", "Mbps"),
        |n| n.recv_mbps,
        faster,
    );
    add_network(
        ("network.upload", "Net Median Up", "Mbps"),
        |n| n.send_mbps,
        faster,
    );
    add(
        ("stability.steal", "Avg Steal", "%"),
        pair(base, target, |r| r.stability.avg_steal_pct.value()),
        Rule::Observe,
    );
    add(
        ("stability.cpu_psi", "CPU PSI", "%"),
        pair(base, target, |r| r.stability.psi_cpu_some_pct.value()),
        Rule::Observe,
    );
    add(
        ("stability.throttled", "CPU Throttled", "%"),
        pair(base, target, |r| r.stability.cgroup_throttled_pct.value()),
        Rule::Observe,
    );
    add(
        ("stability.freq_drop", "Freq Drop", "%"),
        pair(base, target, |r| r.stability.freq_drop_pct.value()),
        Rule::Observe,
    );
    add(
        ("stability.sustained_floor_drop", "Sustained P95 Drop", "%"),
        pair(base, target, |r| {
            r.stability.sustained_p95_floor_drop_pct.value()
        }),
        Rule::Observe,
    );
    rows
}

fn format_isolation(r: &ReportV1) -> String {
    use crate::envelope::IsolationMode::*;
    match &r.envelope.isolation_mode {
        StrictPinned { workload_cpus, .. } => {
            format!("strict pinned ({} workload CPUs)", workload_cpus.len())
        }
        LogicalSeparated { .. } => "logical separation".into(),
        SharedLightweight { .. } => "shared/lightweight".into(),
        SharedCoreBestEffort { .. } => "shared core".into(),
    }
}

fn observed_hypervisor(virt: &VirtInfo) -> Option<HypervisorKind> {
    use HypervisorKind::*;
    if let Some(kind) = virt.layers.as_ref().and_then(|layers| layers.hypervisor.value()) {
        return (kind != UnknownGuest).then_some(kind);
    }
    match virt.hypervisor.trim().to_ascii_lowercase().as_str() {
        "bare-metal" | "no hypervisor detected" => Some(NoneDetected),
        "kvm" => Some(Kvm),
        "hyper-v" => Some(HyperV),
        "nitro" => Some(Nitro),
        "xen" => Some(Xen),
        "vmware" => Some(Vmware),
        "bhyve" => Some(Bhyve),
        "virtualbox" => Some(VirtualBox),
        "parallels" => Some(Parallels),
        _ => None,
    }
}

fn observed_containers(virt: &VirtInfo) -> Option<&[ContainerKind]> {
    match &virt.layers.as_ref()?.containers {
        crate::metric::Metric::Measured(kinds) => Some(kinds),
        _ => None,
    }
}

fn observed_container_types(virt: &VirtInfo) -> Option<BTreeSet<&'static str>> {
    let kinds = observed_containers(virt)?;
    if kinds.contains(&ContainerKind::Unknown) {
        return None;
    }
    Some(kinds.iter().map(|kind| kind.as_str()).collect())
}

fn observed_container_presence(virt: &VirtInfo) -> Option<bool> {
    observed_containers(virt)
        .map(|kinds| !kinds.is_empty())
        .or_else(|| virt.is_container.then_some(true))
}

fn virt_conflict(base: &ReportV1, target: &ReportV1) -> bool {
    let a = &base.system.virt;
    let b = &target.system.virt;
    known_difference(observed_hypervisor(a), observed_hypervisor(b))
        || known_difference(observed_container_presence(a), observed_container_presence(b))
        || known_difference(observed_container_types(a), observed_container_types(b))
        || a.layers.as_ref().zip(b.layers.as_ref()).is_some_and(|(a, b)| {
            known_difference(a.cloud, b.cloud)
                || known_difference(a.additional_cloud.as_deref(), b.additional_cloud.as_deref())
        })
}

fn virt(r: &ReportV1) -> String {
    let v = &r.system.virt;
    let measured = v.layers.as_ref().and_then(|layers| layers.hypervisor.value());
    let hypervisor = match measured.or_else(|| observed_hypervisor(v)) {
        Some(kind) => kind.as_str(),
        None => v.hypervisor.as_str(),
    };
    if let Some(layers) = &v.layers {
        let mut parts = vec![hypervisor.to_owned()];
        if let crate::metric::Metric::Measured(containers) = &layers.containers {
            let mut names: Vec<_> = containers
                .iter()
                .map(|container| container.as_str())
                .collect();
            names.sort_unstable();
            names.dedup();
            parts.extend(names.into_iter().map(String::from));
        } else if v.is_container {
            parts.push("container".into());
        }
        if let Some(cloud) = layers.cloud {
            parts.push(cloud.as_str().into());
        }
        if let Some(cloud) = &layers.additional_cloud {
            parts.push(cloud.clone());
        }
        return parts.join(" / ");
    }
    format!(
        "{}{}",
        hypervisor,
        if v.is_container { " / container" } else { "" }
    )
}

fn memory_set(r: &ReportV1) -> String {
    r.memory
        .as_ref()
        .filter(|m| m.skipped_reason.is_none())
        .map_or_else(
            || "N/A".into(),
            |m| {
                let Some(method) = &m.method else {
                    return format!("{} MiB buffer, {}T", m.buffer_mb, m.threads_used);
                };
                let largest = method
                    .latency
                    .iter()
                    .map(|p| p.working_set_bytes)
                    .max()
                    .unwrap_or(0);
                format!(
                    "{} B/array, {} B latency, {}T",
                    method.bytes_per_bandwidth_array, largest, m.threads_used
                )
            },
        )
}

fn adaptive(r: &ReportV1) -> String {
    r.disk.adaptive_profile.as_ref().map_or_else(
        || "N/A".into(),
        |p| {
            format!(
                "{} {} -> {} MiB{}{}",
                p.speed_class,
                p.requested_mib,
                p.actual_mib,
                if p.adaptive_downscaled {
                    " (downscaled)"
                } else {
                    ""
                },
                if p.space_limited {
                    " (space limited)"
                } else {
                    ""
                }
            )
        },
    )
}

fn quality(r: &ReportV1) -> String {
    let verdict = &r.verdict;
    let cards = &verdict.scorecard;
    let marked = [
        ("CPU", &cards.cpu),
        ("MEM", &cards.memory),
        ("DISK", &cards.disk),
        ("NET", &cards.network),
    ]
    .into_iter()
    .filter(|(_, s)| matches!(s.health, HealthStatus::Watch | HealthStatus::Warn))
    .map(|(name, score)| format!("{name} {}", score.status_label()));
    let mut findings: Vec<String> = marked.collect();
    if r.cpu.confidence == Some(Confidence::Noisy) {
        findings.push("noisy CPU samples".into());
    }
    if !verdict.warnings.is_empty() || !verdict.watches.is_empty() {
        findings.push(format!(
            "{} warnings, {} watches",
            verdict.warnings.len(),
            verdict.watches.len()
        ));
    }
    if r.timings.budget_capped == Some(true) {
        findings.push("wall-clock budget capped".into());
    }
    if findings.is_empty() {
        "no warning markers".into()
    } else {
        findings.join(", ")
    }
}

fn reachable_endpoints(report: &ReportV1) -> BTreeSet<NetKey<'_>> {
    report
        .network
        .nodes
        .iter()
        .filter(|node| node.reachable)
        .map(net_key)
        .collect()
}

fn envelope(base: &ReportV1, target: &ReportV1, mode: Mode) -> Vec<EnvelopeCheck> {
    let mut checks = Vec::new();
    let mut check = |field, severity, a: String, b: String| {
        if a != b {
            checks.push(EnvelopeCheck {
                field,
                severity,
                base: a,
                target: b,
            });
        }
    };
    use Severity::{Breaking, Info, Warn};
    let host_check = if mode == Mode::Regression { Warn } else { Info };
    check(
        "suite_revision",
        if cpu_suite_compatible(base, target) {
            Warn
        } else {
            Breaking
        },
        base.suite_revision.to_string(),
        target.suite_revision.to_string(),
    );
    check(
        "score_scale",
        Breaking,
        format!("{:?}", score_scale(base)),
        format!("{:?}", score_scale(target)),
    );
    for (name, severity, a, b) in [
        (
            "schema_version",
            Info,
            &base.schema_version,
            &target.schema_version,
        ),
        ("arch", Warn, &base.system.arch, &target.system.arch),
        (
            "cpu_model",
            host_check,
            &base.system.cpu.model_name,
            &target.system.cpu.model_name,
        ),
        (
            "kernel",
            Info,
            &base.system.kernel_release,
            &target.system.kernel_release,
        ),
        ("distro", Info, &base.system.distro, &target.system.distro),
        (
            "run_profile",
            Warn,
            &base.envelope.run_profile,
            &target.envelope.run_profile,
        ),
        (
            "timestamp_utc",
            Info,
            &base.envelope.timestamp_utc,
            &target.envelope.timestamp_utc,
        ),
    ] {
        check(name, severity, a.clone(), b.clone());
    }
    check(
        "isolation_mode",
        Warn,
        format_isolation(base),
        format_isolation(target),
    );
    let virt_severity = if virt_conflict(base, target) { Warn } else { Info };
    check("virt_stack", virt_severity, virt(base), virt(target));
    check(
        "disk_engine",
        Warn,
        base.disk.result_engine().into(),
        target.disk.result_engine().into(),
    );
    let describe_tiers = |report: &ReportV1| {
        report
            .disk
            .blocks
            .iter()
            .filter_map(|block| {
                let size = block.block_size.as_str();
                Some((size.to_owned(), disk_tier(report, size)?))
            })
            .collect::<BTreeMap<_, _>>()
            .into_iter()
            .map(|(size, tier)| format!("{size} {tier:?}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let common_tier_differs = base.disk.blocks.iter().any(|block| {
        let size = block.block_size.as_str();
        known_difference(disk_tier(base, size), disk_tier(target, size))
    });
    if common_tier_differs {
        check(
            "disk_engine_tier",
            Warn,
            describe_tiers(base),
            describe_tiers(target),
        );
    }
    let base_disk_mode = disk_io_mode(base);
    let target_disk_mode = disk_io_mode(target);
    if base_disk_mode != target_disk_mode
        && (base_disk_mode == "tmpfs (buffered)"
            || target_disk_mode == "tmpfs (buffered)"
            || (base_disk_mode != "N/A" && target_disk_mode != "N/A"))
    {
        check(
            "disk_io_mode",
            Warn,
            base_disk_mode.into(),
            target_disk_mode.into(),
        );
    }
    let kernel = |report| {
        cpu_kernel(report)
            .map_or("N/A", NativeCpuKernel::as_str)
            .to_owned()
    };
    if known_difference(cpu_kernel(base), cpu_kernel(target)) {
        check("cpu_native_kernel", Warn, kernel(base), kernel(target));
    }
    if known_difference(native_profile(base), native_profile(target)) {
        let profile = |report| native_profile(report).unwrap_or("N/A").to_owned();
        check("cpu_workload_profile", Warn, profile(base), profile(target));
    }
    if different_cores(base, target) {
        let cores = |report| {
            let (physical, logical) = cpu_cores(report);
            let count =
                |value: Option<usize>| value.map_or_else(|| "N/A".into(), |n| n.to_string());
            format!("{} physical / {} logical", count(physical), count(logical))
        };
        check("cpu_cores", Warn, cores(base), cores(target));
    }
    check(
        "mem_working_set",
        Warn,
        memory_set(base),
        memory_set(target),
    );
    check(
        "disk_working_set",
        Warn,
        format!("{} MiB", base.disk.test_file_size_mb),
        format!("{} MiB", target.disk.test_file_size_mb),
    );
    check("adaptive_profile", Warn, adaptive(base), adaptive(target));
    check(
        "cpu_threads",
        Warn,
        base.cpu.threads_used.to_string(),
        target.cpu.threads_used.to_string(),
    );
    check(
        "cpu_window",
        Warn,
        format!("{} s", base.cpu.duration_secs),
        format!("{} s", target.cpu.duration_secs),
    );
    check(
        "cpu_optimization",
        Warn,
        base.cpu.optimization_level().unwrap_or("N/A").into(),
        target.cpu.optimization_level().unwrap_or("N/A").into(),
    );
    let disk_access = |r: &ReportV1| {
        r.disk
            .blocks
            .iter()
            .map(|b| {
                format!(
                    "{} {:?} QD{}",
                    b.block_size,
                    b.access_pattern,
                    b.effective_iodepth.unwrap_or(r.disk.effective_iodepth)
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    check("disk_access", Warn, disk_access(base), disk_access(target));
    if base_disk_mode == "tmpfs (buffered)" && base_disk_mode == target_disk_mode {
        checks.push(EnvelopeCheck {
            field: "disk_io_mode",
            severity: Warn,
            base: base_disk_mode.into(),
            target: target_disk_mode.into(),
        });
    }
    let net_a = reachable_endpoints(base);
    let net_b = reachable_endpoints(target);
    if net_a != net_b {
        let describe = |keys: &BTreeSet<NetKey<'_>>| {
            keys.iter()
                .map(|(region, provider, host, port, engine)| {
                    format!("{region}/{provider} {host}:{port} ({engine})")
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        checks.push(EnvelopeCheck {
            field: "network_endpoints",
            severity: Warn,
            base: describe(&net_a),
            target: describe(&net_b),
        });
    }
    let a = quality(base);
    let b = quality(target);
    if a != b {
        checks.push(EnvelopeCheck {
            field: "measurement_quality",
            severity: Warn,
            base: a,
            target: b,
        });
    }
    checks.sort_by_key(|c| match c.severity {
        Breaking => 0,
        Warn => 1,
        Info => 2,
    });
    checks
}

pub fn normalized_verdict_title(verdict: &Verdict) -> String {
    verdict
        .final_title
        .split(|ch: char| {
            ch.is_whitespace()
                || ch.is_control()
                || matches!(ch, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn verdict_changed(base: &Verdict, target: &Verdict) -> bool {
    let badges = |verdict: &Verdict| {
        let card = &verdict.scorecard;
        [&card.cpu, &card.memory, &card.disk, &card.network]
            .map(|score| (score.grade, score.status_label()))
    };
    normalized_verdict_title(base) != normalized_verdict_title(target)
        || badges(base) != badges(target)
}

pub fn compare<'a>(
    base: &'a ReportV1,
    target: &'a ReportV1,
    mode: Mode,
    threshold_pct: Option<f64>,
    fail_on_drift: bool,
) -> ReportDiff<'a> {
    let envelope_checks = envelope(base, target, mode);
    let metrics = metrics(base, target, mode);
    let significant_regressions: Vec<_> = metrics
        .iter()
        .filter(|m| m.status == Status::Regression)
        .map(|m| m.key)
        .collect();
    let exit_reason = if threshold_pct.is_some_and(|threshold| {
        metrics.iter().any(|m| {
            m.status == Status::Regression
                && m.delta_pct.is_some_and(|delta| delta.abs() >= threshold)
        })
    }) {
        "regression_threshold_met"
    } else if fail_on_drift
        && envelope_checks
            .iter()
            .any(|check| check.severity == Severity::Breaking)
    {
        "breaking_envelope"
    } else {
        "ok"
    };
    ReportDiff {
        mode,
        envelope_checks,
        metrics,
        significant_regressions,
        verdict: VerdictDiff {
            base: &base.verdict,
            target: &target.verdict,
            changed: verdict_changed(&base.verdict, &target.verdict),
        },
        regression_threshold_pct: threshold_pct,
        exit_reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> ReportV1 {
        serde_json::from_str(include_str!("../../../schema/fixtures/linux-kvm.json")).unwrap()
    }

    #[test]
    fn audited_native_suite_revisions_warn_but_stay_comparable() {
        let mut base = report();
        let mut target = base.clone();
        base.suite_revision = 7;
        target.suite_revision = 9;
        let diff = compare(&base, &target, Mode::Regression, Some(1.0), true);
        assert_eq!(diff.exit_code(), 0);
        assert!(diff
            .envelope_checks
            .iter()
            .any(|check| check.field == "suite_revision" && check.severity == Severity::Warn));
        assert_eq!(diff.metrics[0].status, Status::Noise);
    }

    #[test]
    fn absent_legacy_topology_and_kernel_do_not_invent_drift() {
        let base = report();
        let mut target = base.clone();
        target.cpu.method = None;
        target.system.cpu.physical_cores = None;
        target.system.cpu.topology = None;
        let diff = compare(&base, &target, Mode::Compare, None, false);
        assert!(!diff
            .envelope_checks
            .iter()
            .any(|check| matches!(check.field, "cpu_native_kernel" | "cpu_cores")));
        assert!(diff.metrics[0].delta_pct.is_some());
    }

    #[test]
    fn engine_tier_blocks_only_disk_workloads_with_changed_provenance() {
        let base = report();
        let mut target = base.clone();
        target
            .disk
            .blocks
            .iter_mut()
            .find(|block| block.block_size == "4K")
            .unwrap()
            .engine_tier = Some(DiskEngineTier::NativeMt);
        let diff = compare(&base, &target, Mode::Regression, Some(1.0), false);
        let by_key = |key| {
            diff.metrics
                .iter()
                .find(|metric| metric.key == key)
                .unwrap()
        };
        assert_eq!(by_key("disk.4k_read_iops").status, Status::Incomparable);
        assert_ne!(by_key("disk.1m_read").status, Status::Incomparable);
        assert_eq!(diff.metrics[0].status, Status::Noise);
    }
}
