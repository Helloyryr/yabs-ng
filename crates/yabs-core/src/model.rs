use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HostIdentity {
    pub hostname: String,
    pub primary_ip: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_ip: Option<String>,
    #[serde(default)]
    pub ipv4_nat: bool,
    pub product_uuid: Option<String>,
    pub bios_serial: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuInfo {
    pub model_name: String,
    pub logical_cores: usize,
    pub available_cpus: Vec<usize>,
    /// Physical cores represented in the effective CPU affinity mask.
    #[serde(default)]
    pub physical_cores: Option<usize>,
    pub max_freq_mhz: Option<u32>,
    pub scaling_governor: String,
    pub aes_supported: bool,
    pub virt_extensions: bool,
    pub avx2_supported: bool,
    pub avx512_supported: bool,
    #[serde(default)]
    pub neon_supported: bool,
    #[serde(default)]
    pub sve_supported: bool,
    #[serde(default)]
    pub crc32_supported: bool,
    pub numa_nodes: Vec<u32>,
    #[serde(default)]
    pub mitigations_summary: String,
    pub mitigations_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryInfo {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub swap_total_bytes: u64,
    pub cgroup_limit_bytes: Option<u64>,
    pub cgroup_current_bytes: Option<u64>,
    pub effective_available_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageInfo {
    pub total_local_disk_bytes: u64,
    pub workdir_avail_bytes: u64,
    pub zfs_detected: bool,
    pub zfs_recommended_min_gb: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtInfo {
    pub hypervisor: String,
    pub is_container: bool,
    pub virtio_balloon_present: bool,
    pub ksm_enabled: bool,
    pub oversell_signals: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemFingerprint {
    #[serde(default)]
    pub host: HostIdentity,
    pub distro: String,
    pub kernel_release: String,
    pub arch: String,
    pub uptime_secs: u64,
    pub cpu: CpuInfo,
    pub memory: MemoryInfo,
    pub storage: StorageInfo,
    pub virt: VirtInfo,
    pub cgroup_cpu_quota: Option<f64>,
    pub cgroup_v2_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreflightPlan {
    pub cpu_engine: String, // "native_full" | "native_lite"
    pub cpu_threads: usize,
    pub disk_test_size_mb: u64,
    pub disk_iodepth: usize,
    pub skip_disk: bool,
    pub degraded: bool,
    pub notes: Vec<String>,
}
