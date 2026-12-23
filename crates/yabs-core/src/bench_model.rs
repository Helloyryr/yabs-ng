use crate::envelope::{IsolationMode, MeasurementEnvelope};
use crate::metric::{deserialize_legacy_metric, Metric, UnavailReason};
use crate::model::{PreflightPlan, SystemFingerprint};
use crate::rating::{ScoreScale, StabilityTelemetry, Verdict};
use serde::{Deserialize, Serialize};

pub const REPORT_SCHEMA_VERSION: &str = "1.4.0";
// Revisions 8 and 9 changed memory, telemetry, disk and network methods.
// The Native Index workload and scale remain compatible across revisions 7–9.
pub const NATIVE_V2_REVISION: u32 = 10;
pub const NATIVE_V3_REVISION: u32 = 11;
pub const SUITE_REVISION: u32 = NATIVE_V3_REVISION;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StageTimings {
    pub preflight_ms: u64,
    pub cpu_ms: u64,
    #[serde(default)]
    pub memory_ms: u64,
    pub disk_ms: u64,
    pub network_ms: u64,
    pub total_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_capped: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stages: Vec<StageExecution>,
}

impl StageTimings {
    pub fn stage_state(&self, name: &str) -> Option<StageState> {
        self.stages.iter().rev().find(|stage| stage.stage == name).map(|stage| stage.state)
    }

    pub fn has_budget_cap(&self) -> bool {
        self.budget_capped == Some(true)
            || self.stages.iter().any(|stage| stage.state == StageState::BudgetCapped)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageExecution {
    pub stage: String,
    pub state: StageState,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StageState {
    Completed,
    Skipped,
    BudgetCapped,
    Failed,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TelemetryPoint {
    pub elapsed_ms: u64,
    #[serde(default)]
    pub interval_us: u64,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub steal_pct: Metric<f64>,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub ops_score: Metric<f64>,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub avg_freq_mhz: Metric<u32>,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub cgroup_throttled_ms: Metric<f64>,
    /// Number of raw points represented by an aggregated bucket.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample_count: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peak_steal_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ops_score_floor: Option<f64>,
}

impl TelemetryPoint {
    pub fn peak_steal(&self) -> Option<f64> {
        self.peak_steal_pct.or(self.steal_pct.value())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CpuBenchResult {
    pub engine: String,
    /// Honest scale identifier: "Native Index" | "Geekbench 6" | "Geekbench 7"
    pub score_label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score_scale: Option<ScoreScale>,
    pub threads_used: usize,
    pub single_core_ops_per_sec: f64,
    pub multi_core_ops_per_sec: f64,
    pub single_core_score: f64,
    pub multi_core_score: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scaling_ratio: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sc_cv_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mc_cv_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sc_iqr_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mc_iqr_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<Confidence>,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub burst_score: Metric<f64>,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub sustained_p50_score: Metric<f64>,
    /// 95% stability floor (5th percentile of throughput: 95% of seconds stayed >= this value)
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub sustained_p95_floor_score: Metric<f64>,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub burst_to_sustained_decay_pct: Metric<f64>,
    pub duration_secs: u64,
    pub telemetry_samples: usize,
    /// Measured native jitter window appended to official Geekbench runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jitter_probe_window_ms: Option<u64>,
    #[serde(default)]
    pub result_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<CpuMethod>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscores: Option<CpuSubscores>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kernels: Vec<CpuKernelResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuSubscores {
    pub int_single: f64,
    pub fp_single: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_single: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub int_multi: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fp_multi: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_multi: Option<f64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CpuKernelCategory {
    Integer,
    FloatingPoint,
    AiSimd,
}

impl CpuKernelCategory {
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Integer => "Int",
            Self::FloatingPoint => "FP",
            Self::AiSimd => "AI",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuKernelResult {
    pub id: String,
    pub category: CpuKernelCategory,
    pub single_ops_per_sec: f64,
    pub single_score: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multi_ops_per_sec: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multi_score: Option<f64>,
    pub checksum: String,
    pub single_round_ops_per_sec: Vec<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub multi_round_ops_per_sec: Vec<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CpuMethod {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_kernel: Option<NativeCpuKernel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optimization_level: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256_kernel: Option<String>,
    pub single_warmup_ms: u64,
    pub multi_warmup_ms: u64,
    pub single_window_ms: u64,
    pub multi_window_ms: u64,
    pub multi_throughput_cv_pct: Metric<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub single_slice_scores: Vec<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub multi_slice_scores: Vec<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Confidence {
    High,
    Moderate,
    Noisy,
}

impl Confidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::High => "High",
            Self::Moderate => "Moderate",
            Self::Noisy => "Noisy",
        }
    }

    pub fn from_cv(cv: f64) -> Self {
        if cv >= 15.0 {
            Self::Noisy
        } else if cv >= 8.0 {
            Self::Moderate
        } else {
            Self::High
        }
    }
}

pub const LONG_CPU_WINDOW_MS: u64 = 45_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuObservationWindow {
    Sustained(u64),
    SingleCore(u64),
}

impl CpuObservationWindow {
    pub fn is_long(self) -> bool {
        matches!(self, Self::Sustained(ms) if ms >= LONG_CPU_WINDOW_MS)
    }

    pub fn label(self) -> String {
        let (ms, scope) = match self {
            Self::Sustained(ms) => (ms, "sustained"),
            Self::SingleCore(ms) => (ms, "single-core"),
        };
        let tenths = ms.saturating_add(50) / 100;
        let duration = if tenths.is_multiple_of(10) {
            (tenths / 10).to_string()
        } else {
            format!("{}.{:01}", tenths / 10, tenths % 10)
        };
        format!("{duration}s {scope} window")
    }
}

impl CpuBenchResult {
    pub fn observation_window(&self) -> Option<CpuObservationWindow> {
        if let Some(ms) = self.jitter_probe_window_ms.filter(|&ms| ms > 0) {
            return Some(CpuObservationWindow::Sustained(ms));
        }
        let method = self.method.as_ref()?;
        if self.multi_core_score > 0.0 && method.multi_window_ms > 0 {
            Some(CpuObservationWindow::Sustained(method.multi_window_ms))
        } else if self.single_core_score > 0.0 && method.single_window_ms > 0 {
            Some(CpuObservationWindow::SingleCore(method.single_window_ms))
        } else {
            None
        }
    }

    pub fn scaling(&self) -> Option<f64> {
        if self.threads_used <= 1 {
            return None;
        }
        self.scaling_ratio.or_else(|| Self::score_ratio(self.single_core_score, self.multi_core_score))
    }

    pub fn max_cv_pct(&self) -> Option<f64> {
        [self.sc_cv_pct, self.mc_cv_pct].into_iter().flatten().reduce(f64::max)
    }

    /// Confidence in the point estimate. Keep the observed CV intact for
    /// audit, diff significance, and the independent jitter/steal warnings.
    pub fn measurement_confidence(&self, floor_drop: Option<f64>) -> Option<Confidence> {
        let cv = self.max_cv_pct()?;
        let iqr = [self.sc_iqr_pct, self.mc_iqr_pct].into_iter().flatten().reduce(f64::max);
        let floor_drop = floor_drop.or_else(|| {
            let p50 = self.sustained_p50_score.value()?;
            let floor = self.sustained_p95_floor_score.value()?;
            (p50 > 0.0).then(|| (p50 - floor) * 100.0 / p50)
        });
        if cv >= 15.0 || iqr.is_some_and(|v| v >= 20.0) || floor_drop.is_some_and(|v| v >= 30.0) {
            return Some(Confidence::Noisy);
        }
        if iqr.is_some_and(|v| v >= 10.0) || floor_drop.is_some_and(|v| v >= 20.0) {
            return Some(Confidence::Moderate);
        }
        let narrow = |value: Option<f64>| value.is_some_and(|v| v <= 2.0);
        let isolated = self.sc_cv_pct.is_some_and(|v| v >= 8.0)
            && narrow(self.sc_iqr_pct)
            && narrow(self.mc_iqr_pct)
            && self.mc_cv_pct.is_some_and(|v| v < 3.0)
            && floor_drop.is_some_and(|v| v <= 5.0);
        Some(if isolated { Confidence::High } else { Confidence::from_cv(cv) })
    }

    pub fn effective_score_scale(&self) -> ScoreScale {
        self.score_scale.unwrap_or(match self.score_label.as_str() {
            "Geekbench 5" => ScoreScale::Geekbench5,
            "Geekbench 6" => ScoreScale::Geekbench6,
            "Geekbench 7" => ScoreScale::Geekbench7,
            _ => ScoreScale::NativeIndex,
        })
    }

    pub fn optimization_level(&self) -> Option<&str> {
        self.method.as_ref()?.optimization_level.as_deref()
    }

    pub fn unoptimized_native_workload(&self) -> bool {
        self.optimization_level() == Some("0")
    }

    pub fn score_ratio(single: f64, multi: f64) -> Option<f64> {
        let ratio = multi / single;
        (single > 0.0 && multi > 0.0 && ratio.is_finite()).then(|| (ratio * 100.0).round() / 100.0)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NativeCpuKernel {
    Scalar,
    Avx2Fma,
    Avx2FmaVnni,
    Avx512Vnni,
    Neon,
}

impl NativeCpuKernel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Scalar => "Scalar",
            Self::Avx2Fma => "AVX2",
            Self::Avx2FmaVnni => "AVX2+FMA+VNNI",
            Self::Avx512Vnni => "AVX-512 VNNI",
            Self::Neon => "NEON",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MemoryBenchResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unavailable_reason: Option<crate::metric::UnavailReason>,
    pub engine: String,
    pub threads_used: usize,
    pub buffer_mb: u64,
    pub seq_read_gbps: f64,
    pub seq_write_gbps: f64,
    /// STREAM Copy convention: 2 * bytes_per_array / elapsed (total memory bus traffic)
    pub seq_copy_gbps: f64,
    pub l1_lat_ns: Option<f64>,
    pub l2_lat_ns: Option<f64>,
    pub l3_lat_ns: Option<f64>,
    pub dram_lat_ns: Option<f64>,
    #[serde(default)]
    pub l3_bypassed: Option<bool>,
    pub skipped_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<MemoryMethod>,
}

impl MemoryBenchResult {
    pub fn has_latency_samples(&self) -> bool {
        self.method.as_ref().map_or_else(
            || [self.l1_lat_ns, self.l2_lat_ns, self.l3_lat_ns, self.dram_lat_ns]
                .into_iter().flatten().any(|ns| ns.is_finite() && ns > 0.0),
            |method| method.latency.iter().any(|sample| sample.latency_ns.is_finite() && sample.latency_ns > 0.0),
        )
    }

    pub fn budget_cap_reason(&self) -> &'static str {
        if self.has_latency_samples() {
            "Memory wall-clock budget reached; latency samples retained"
        } else {
            "Memory wall-clock budget reached (no samples completed)"
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheGeometry {
    pub l1d_bytes: Option<u64>,
    pub l2_bytes: Option<u64>,
    pub llc_bytes: Option<u64>,
    pub llc_level: Option<u8>,
}

impl CacheGeometry {
    pub fn cache_region(&self, bytes: u64) -> Option<MemoryRegion> {
        if self.l1d_bytes.is_some_and(|limit| bytes <= limit) {
            Some(MemoryRegion::L1)
        } else if matches!((self.l1d_bytes, self.l2_bytes), (Some(l1), Some(l2)) if bytes > l1 && bytes <= l2) {
            Some(MemoryRegion::L2)
        } else if matches!((self.l2_bytes, self.llc_bytes), (Some(l2), Some(llc)) if bytes > l2 && bytes <= llc) {
            Some(MemoryRegion::Llc)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryRegion {
    L1,
    L2,
    Llc,
    Dram,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryLatencySample {
    pub working_set_bytes: u64,
    pub region: Option<MemoryRegion>,
    pub latency_ns: f64,
    pub min_latency_ns: f64,
    pub max_latency_ns: f64,
    /// A sustained step up from the previous working set at comparable page backing.
    pub transition_ratio: Option<f64>,
    pub thp_advice: Metric<bool>,
    /// PMD-sized anonymous THP observed after warmup and before timed sampling.
    pub thp_pmd_bytes_before: Metric<u64>,
    /// PMD-sized anonymous THP observed after the timed windows.
    pub thp_pmd_bytes: Metric<u64>,
}

impl MemoryLatencySample {
    pub fn stable_pmd_bytes(&self) -> Option<u64> {
        let before = self.thp_pmd_bytes_before.value()?;
        (self.thp_pmd_bytes.value() == Some(before)).then_some(before)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryMethod {
    pub available_memory_bytes: Option<u64>,
    pub allocation_budget_bytes: u64,
    pub dram_target_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pmd_alignment_bytes: Option<u64>,
    pub bytes_per_bandwidth_array: u64,
    /// Population CV across complete rounds, in read/write/copy order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bandwidth_cv_pct: Option<[f64; 3]>,
    pub bandwidth_llc_bytes: Option<u64>,
    pub bandwidth_target_array_bytes: Option<u64>,
    pub latency_cpu: Option<usize>,
    pub cache: CacheGeometry,
    pub latency: Vec<MemoryLatencySample>,
}

impl MemoryMethod {
    /// Confirm cache coverage from the streaming buffers and, near the target,
    /// from a completed pointer-chase measurement beyond the local LLC.
    pub fn bandwidth_cache_bypassed(&self) -> Option<bool> {
        let target = self.bandwidth_target_array_bytes.filter(|&bytes| bytes > 0)?;
        if self.bytes_per_bandwidth_array >= target {
            return Some(true);
        }
        // Keep page and headroom rounding within 5% of the per-array target.
        if self.bytes_per_bandwidth_array < target - target / 20 {
            return Some(false);
        }
        let beyond_llc = self.cache.llc_bytes
            .filter(|&bytes| bytes > 0)
            .and_then(|bytes| bytes.checked_mul(2))
            .is_some_and(|min_bytes| {
                self.latency.iter().any(|sample| {
                    sample.working_set_bytes >= min_bytes
                        && sample.latency_ns.is_finite()
                        && sample.latency_ns > 0.0
                })
            });
        Some(beyond_llc)
    }

    pub fn latency_region(&self, point: &MemoryLatencySample) -> Option<MemoryRegion> {
        if point.region == Some(MemoryRegion::Dram) {
            return point.region;
        }
        let bytes = point.working_set_bytes;
        let region = self.cache.cache_region(bytes);
        // Some hypervisors advertise more L2 than the measured latency supports.
        if region == Some(MemoryRegion::L2)
            && bytes >= 2 * 1024 * 1024
            && point.latency_ns.is_finite()
            && point.latency_ns >= 20.0
            && self.latency.iter().any(|baseline| {
                baseline.working_set_bytes == 128 * 1024
                    && baseline.latency_ns.is_finite()
                    && baseline.latency_ns > 0.0
                    && point.latency_ns >= 3.0 * baseline.latency_ns
            })
        {
            return Some(if self.cache.llc_bytes.is_some_and(|llc| bytes > llc) {
                MemoryRegion::Dram
            } else {
                MemoryRegion::Llc
            });
        }
        // Historical reports could also label 2 MiB as L2 without known geometry.
        region.or_else(|| point.region.filter(|region| *region != MemoryRegion::L2))
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum DiskEngineTier {
    FioAsync,
    NativeUring,
    NativeMt,
    FioPsync,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DiskAccessPattern {
    Random,
    Sequential,
}

impl DiskAccessPattern {
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Random => "Rand",
            Self::Sequential => "Seq",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskBlockResult {
    pub block_size: String,
    pub read_bw_mbps: f64,
    pub write_bw_mbps: f64,
    pub read_iops: f64,
    pub write_iops: f64,
    pub latency_p50_ms: f64,
    pub latency_p99_ms: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_iodepth: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_tier: Option<DiskEngineTier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_pattern: Option<DiskAccessPattern>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskLatencyProbe {
    pub iodepth: usize,
    pub p50_ms: f64,
    pub p99_ms: f64,
    pub operations: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskBenchResult {
    pub engine: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_fallback_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unavailable_reason: Option<crate::metric::UnavailReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adaptive_profile: Option<DiskAdaptiveProfile>,
    pub queue_depth: String,
    #[serde(default)]
    pub effective_iodepth: usize,
    #[serde(default)]
    pub engine_tier: DiskEngineTier,
    pub test_file_size_mb: u64,
    pub direct_io_requested: bool,
    pub direct_io_effective: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_io_psi_pct: Option<Metric<f64>>,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub psi_io_some_pct: Metric<f64>,
    pub skipped_reason: Option<String>,
    pub blocks: Vec<DiskBlockResult>,
    #[serde(default)]
    pub latency_4k: Vec<DiskLatencyProbe>,
}

impl DiskBenchResult {
    /// Historical reports can lack per-block provenance. Use their recorded
    /// title unless every workload declares which native engine produced it.
    pub fn result_engine(&self) -> &str {
        use DiskEngineTier::{NativeMt, NativeUring};
        if self.blocks.is_empty()
            || !self.blocks.iter().all(|block| matches!(block.engine_tier, Some(NativeMt | NativeUring)))
        {
            return &self.engine;
        }
        let uring = self.blocks.iter().filter(|block| block.engine_tier == Some(NativeUring)).count();
        if uring == self.blocks.len() {
            "native-io_uring (incompressible-chacha8)"
        } else if uring != 0 {
            "native mixed engines (see per-block results)"
        } else if self.direct_io_effective {
            "native-direct-mt (incompressible-chacha8)"
        } else {
            "native-buffered-mt (incompressible-chacha8)"
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskAdaptiveProfile {
    pub requested_mib: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub low_ram_scaled_from_mib: Option<u64>,
    pub actual_mib: u64,
    pub estimated_write_mbps: Metric<f64>,
    pub estimated_read_iops: Metric<f64>,
    pub speed_class: String,
    pub adaptive_downscaled: bool,
    pub space_limited: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetworkNodeProbe {
    pub region: String,
    pub provider: String,
    pub host: String,
    pub port: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_family: Option<NetworkIpFamily>,
    pub reachable: bool,
    pub rtt_ms: Option<f64>,
    pub send_mbps: Option<f64>,
    pub recv_mbps: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_failure: Option<NetworkTransferFailure>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recv_failure: Option<NetworkTransferFailure>,
    pub retransmits: Option<u64>,
    /// Higher of the two directional estimates, in retransmits per 100 data segments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retransmit_pct: Option<f64>,
    #[serde(default)]
    pub send_retransmits: Option<u64>,
    #[serde(default)]
    pub recv_retransmits: Option<u64>,
    pub failover_used: bool,
    /// Candidate iperf3 mirrors actually probed for this result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirrors_tried: Option<u16>,
    /// Every candidate in this regional iperf3 pool finished as unreachable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub all_mirrors_unreachable: Option<bool>,
    /// Additional ports probed after a public server reported that it was busy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busy_retries: Option<u16>,
    /// Port that produced the retained throughput, including partial results.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port_used: Option<u16>,
    /// Structured iperf3 diagnostics, without raw stderr or resolved addresses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iperf3_diagnostics: Option<Iperf3Diagnostics>,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rtt: Option<TcpRttStats>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NetworkIpFamily {
    Ipv4,
    Ipv6,
}

impl From<std::net::IpAddr> for NetworkIpFamily {
    fn from(ip: std::net::IpAddr) -> Self {
        if ip.to_canonical().is_ipv4() { Self::Ipv4 } else { Self::Ipv6 }
    }
}

impl NetworkNodeProbe {
    pub fn iperf3_path(&self) -> String {
        let region = self.region.trim();
        let provider = self.provider.trim();
        if region.is_empty() || region.contains(char::is_control) {
            "an iperf3 path".into()
        } else if provider.is_empty() || provider.contains(char::is_control) {
            region.into()
        } else {
            format!("{region} ({provider})")
        }
    }

    pub fn is_default_http_primary(&self) -> bool {
        self.region == "Global" && self.provider.eq_ignore_ascii_case("Cloudflare (anycast)")
    }

    pub fn is_download_only(&self) -> bool {
        self.reachable && self.send_mbps.is_none() && self.recv_mbps.is_some()
            && (self.send_failure == Some(NetworkTransferFailure::NotConfigured)
                || self.status == "ok (download-only)")
    }

    pub fn is_download_only_fallback(&self) -> bool {
        self.failover_used && self.is_download_only()
    }

    pub fn used_http(&self) -> bool {
        matches!(self.engine.as_deref(), Some("http" | "https"))
    }

    pub fn is_busy_iperf3_pool(&self) -> bool {
        self.engine.as_deref() == Some("iperf3") && self.status.eq_ignore_ascii_case("busy")
    }

    pub fn has_tcp_rtt(&self) -> bool {
        self.rtt_ms.is_some() || self.rtt.is_some()
    }
}

pub const IPERF3_MISSING_NOTE: &str = "iperf3 not installed. Regional tests skipped. Install iperf3 or use --fetch-tools.";

pub const DOWNLOAD_ONLY_FALLBACK_NOTE: &str = "download-only fallback (upload not configured)";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkTransferFailure {
    Failed,
    Busy,
    Timeout,
    Unavailable,
    NotConfigured,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Iperf3Diagnostics {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connect: Option<Iperf3FailureDetail>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send: Option<Iperf3FailureDetail>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recv: Option<Iperf3FailureDetail>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Iperf3FailureDetail {
    Busy,
    Budget,
    Timeout,
    Refused,
    Reset,
    Dns,
    NoRoute,
    Control,
    Connect,
    Client,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TcpRttStats {
    pub min_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub jitter_ms: f64,
    pub attempts: u8,
    pub failures: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalNetworkStack {
    pub congestion_control: Metric<String>,
    pub default_qdisc: Metric<String>,
    pub active_mtu: Metric<Vec<InterfaceMtu>>,
    pub ipv4_route: Metric<bool>,
    pub ipv6_route: Metric<bool>,
}

impl LocalNetworkStack {
    pub fn has_dual_stack(&self) -> bool {
        self.ipv4_route.value() == Some(true) && self.ipv6_route.value() == Some(true)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterfaceMtu {
    pub interface: String,
    pub mtu: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetworkBenchResult {
    pub offline_skipped: bool,
    pub iperf3_used: bool,
    pub note: Option<String>,
    pub nodes: Vec<NetworkNodeProbe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unverified: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_stack: Option<LocalNetworkStack>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_source: Option<NetworkManifestSource>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkManifestSource {
    Remote,
    Builtin,
    Custom,
}

impl NetworkManifestSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Remote => "remote",
            Self::Builtin => "builtin",
            Self::Custom => "custom",
        }
    }
}

impl NetworkBenchResult {
    pub fn iperf3_rates(&self) -> impl Iterator<Item = (&NetworkNodeProbe, f64)> {
        self.nodes.iter()
            .filter(|node| node.reachable && node.engine.as_deref() == Some("iperf3"))
            .filter_map(|node| {
                let pct = node.retransmit_pct?;
                (pct.is_finite() && pct >= 0.0).then_some((node, pct))
            })
    }

    pub fn peak_retransmission(&self) -> Option<(&NetworkNodeProbe, f64)> {
        self.iperf3_rates().max_by(|a, b| a.1.total_cmp(&b.1))
    }

    pub fn used_iperf3(&self) -> bool {
        self.iperf3_used || self.nodes.iter().any(|node| node.engine.as_deref() == Some("iperf3"))
    }

    pub fn used_http(&self) -> bool {
        self.nodes.iter().any(NetworkNodeProbe::used_http)
    }

    pub fn has_throughput(&self) -> bool {
        self.iperf3_used || self.nodes.iter().any(|node| node.send_mbps.is_some() || node.recv_mbps.is_some())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportV1 {
    #[serde(default)]
    pub schema_version: String,
    #[serde(default)]
    pub tool_version: String,
    #[serde(default)]
    pub suite_revision: u32,
    pub envelope: MeasurementEnvelope,
    pub system: SystemFingerprint,
    pub preflight: PreflightPlan,
    pub cpu: CpuBenchResult,
    #[serde(default)]
    pub memory: Option<MemoryBenchResult>,
    pub stability: StabilityTelemetry,
    #[serde(default)]
    pub telemetry_series: Vec<TelemetryPoint>,
    pub verdict: Verdict,
    pub disk: DiskBenchResult,
    pub network: NetworkBenchResult,
    #[serde(default)]
    pub timings: StageTimings,
}

/// Rust source compatibility alias used by earlier yabs-ng clients.
pub type FullRunReport = ReportV1;

impl ReportV1 {
    pub fn cpu_budget_capped(&self) -> bool {
        self.timings.stage_state("cpu") == Some(StageState::BudgetCapped)
    }

    pub fn multi_core_capped(&self) -> bool {
        self.cpu_budget_capped() && self.cpu.method.as_ref().map_or(
            self.cpu.multi_core_score <= 0.0,
            |method| method.multi_window_ms == 0 || method.multi_slice_scores.is_empty(),
        )
    }

    pub fn disk_budget_capped(&self) -> bool {
        self.disk.unavailable_reason == Some(UnavailReason::BudgetExceeded)
            || ["disk_probe", "disk"].into_iter().any(|phase| {
                self.timings.stage_state(phase) == Some(StageState::BudgetCapped)
            })
    }

    pub fn is_shared_low_core(&self) -> bool {
        self.system.cpu.available_cpus.len() <= 7
            && !matches!(self.envelope.isolation_mode, IsolationMode::StrictPinned { .. })
    }

    /// Empty versions are historical unversioned reports. A reader can replay
    /// their known fields, but suite compatibility is checked separately.
    pub fn supports_schema_version(version: &str) -> bool {
        fn decimal_component(component: &str) -> bool {
            !component.is_empty()
                && (component == "0" || !component.starts_with('0'))
                && component.bytes().all(|byte| byte.is_ascii_digit())
        }

        if version.is_empty() {
            return true;
        }
        let mut parts = version.split('.');
        matches!((parts.next(), parts.next(), parts.next(), parts.next()),
            (Some("1"), Some(minor), Some(patch), None)
                if decimal_component(minor) && decimal_component(patch)
        )
    }
}
