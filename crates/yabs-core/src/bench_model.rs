use crate::envelope::MeasurementEnvelope;
use crate::model::{PreflightPlan, SystemFingerprint};
use crate::rating::{StabilityTelemetry, Verdict};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StageTimings {
    pub preflight_ms: u64,
    pub cpu_ms: u64,
    #[serde(default)]
    pub memory_ms: u64,
    pub disk_ms: u64,
    pub network_ms: u64,
    pub total_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryPoint {
    pub elapsed_ms: u32,
    pub steal_pct: f32,
    pub ops_score: f64,
    pub avg_freq_mhz: u32,
    pub cgroup_throttled_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuBenchResult {
    pub engine: String,
    /// Honest scale identifier: "Native Index" | "Geekbench 6" | "Geekbench 7"
    pub score_label: String,
    pub threads_used: usize,
    pub single_core_ops_per_sec: f64,
    pub multi_core_ops_per_sec: f64,
    pub single_core_score: f64,
    pub multi_core_score: f64,
    pub burst_score: f64,
    pub sustained_p50_score: f64,
    /// 95% stability floor (5th percentile of throughput: 95% of seconds stayed >= this value)
    pub sustained_p95_floor_score: f64,
    pub burst_to_sustained_decay_pct: f64,
    pub duration_secs: u64,
    pub telemetry_samples: usize,
    #[serde(default)]
    pub result_url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MemoryBenchResult {
    pub engine: String,
    pub threads_used: usize,
    pub buffer_mb: u64,
    pub seq_read_gbps: f64,
    pub seq_write_gbps: f64,
    /// STREAM Copy convention: 2 * bytes_per_array / elapsed (total memory bus traffic)
    pub seq_copy_gbps: f64,
    pub l1_lat_ns: f64,
    pub l2_lat_ns: f64,
    pub l3_lat_ns: f64,
    pub dram_lat_ns: f64,
    #[serde(default)]
    pub l3_bypassed: Option<bool>,
    pub skipped_reason: Option<String>,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskBlockResult {
    pub block_size: String,
    pub read_bw_mbps: f64,
    pub write_bw_mbps: f64,
    pub read_iops: f64,
    pub write_iops: f64,
    pub latency_p50_ms: f64,
    pub latency_p99_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskBenchResult {
    pub engine: String,
    pub queue_depth: String,
    #[serde(default)]
    pub effective_iodepth: usize,
    #[serde(default)]
    pub engine_tier: DiskEngineTier,
    pub test_file_size_mb: u64,
    pub direct_io_requested: bool,
    pub direct_io_effective: bool,
    #[serde(default)]
    pub psi_io_some_pct: Option<f64>,
    pub skipped_reason: Option<String>,
    pub blocks: Vec<DiskBlockResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkNodeProbe {
    pub region: String,
    pub provider: String,
    pub host: String,
    pub port: u16,
    pub reachable: bool,
    pub rtt_ms: Option<f64>,
    pub send_mbps: Option<f64>,
    pub recv_mbps: Option<f64>,
    pub retransmits: Option<u64>,
    #[serde(default)]
    pub send_retransmits: Option<u64>,
    #[serde(default)]
    pub recv_retransmits: Option<u64>,
    pub failover_used: bool,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkBenchResult {
    pub offline_skipped: bool,
    pub iperf3_used: bool,
    pub note: Option<String>,
    pub nodes: Vec<NetworkNodeProbe>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FullRunReport {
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
