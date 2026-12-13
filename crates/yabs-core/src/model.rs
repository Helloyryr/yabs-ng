use crate::metric::Metric;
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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CpuInfo {
    pub model_name: String,
    pub logical_cores: usize,
    pub available_cpus: Vec<usize>,
    /// Physical cores represented in the effective CPU affinity mask.
    #[serde(default)]
    pub physical_cores: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topology: Option<CpuTopology>,
    pub max_freq_mhz: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_freq_mhz: Option<u32>,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mitigations: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuTopology {
    pub logical_cpus: usize,
    pub physical_cores: Metric<usize>,
    pub smt_active: Metric<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub perf_levels: Vec<CpuPerfLevel>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuPerfLevel {
    pub name: String,
    pub physical_cores: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MemoryInfo {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub swap_total_bytes: u64,
    pub cgroup_limit_bytes: Option<u64>,
    pub cgroup_current_bytes: Option<u64>,
    pub effective_available_bytes: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StorageInfo {
    pub total_local_disk_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workdir_total_bytes: Option<u64>,
    pub workdir_avail_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workdir_fs_type: Option<String>,
    pub zfs_detected: bool,
    pub zfs_recommended_min_gb: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VirtInfo {
    pub hypervisor: String,
    pub is_container: bool,
    pub virtio_balloon_present: bool,
    pub ksm_enabled: bool,
    pub oversell_signals: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layers: Option<VirtualizationLayers>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualizationLayers {
    /// Observed container/runtime types. The order does not imply nesting order.
    pub containers: Metric<Vec<ContainerKind>>,
    pub hypervisor: Metric<HypervisorKind>,
    pub cloud: Option<CloudProvider>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub additional_cloud: Option<String>,
    pub resource_controls: ResourceControls,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContainerKind {
    Docker,
    Podman,
    Containerd,
    Kubernetes,
    Lxc,
    OpenVz,
    SystemdNspawn,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HypervisorKind {
    NoneDetected,
    UnknownGuest,
    Kvm,
    HyperV,
    Nitro,
    Xen,
    Vmware,
    Bhyve,
    VirtualBox,
    Parallels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudProvider {
    Aws,
    Azure,
    GoogleCloud,
}

impl ContainerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Docker => "Docker",
            Self::Podman => "Podman",
            Self::Containerd => "containerd",
            Self::Kubernetes => "Kubernetes",
            Self::Lxc => "LXC",
            Self::OpenVz => "OpenVZ",
            Self::SystemdNspawn => "systemd-nspawn",
            Self::Unknown => "Unknown container runtime",
        }
    }
}

impl HypervisorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NoneDetected => "No hypervisor detected",
            Self::UnknownGuest => "Virtual machine (hypervisor unidentified)",
            Self::Kvm => "KVM",
            Self::HyperV => "Hyper-V",
            Self::Nitro => "Nitro",
            Self::Xen => "Xen",
            Self::Vmware => "VMware",
            Self::Bhyve => "bhyve",
            Self::VirtualBox => "VirtualBox",
            Self::Parallels => "Parallels",
        }
    }
}

impl CloudProvider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Aws => "AWS",
            Self::Azure => "Azure",
            Self::GoogleCloud => "Google Cloud",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceControls {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cgroup_cpu_unlimited: Option<bool>,
    pub balloon_driver_present: Metric<bool>,
    pub balloon_reclaimed_bytes: Metric<u64>,
    pub ksm_enabled: Metric<bool>,
    pub ksm_sharing_pages: Metric<u64>,
    /// Fraction of intervals throttled since the resolved cgroup was created.
    pub cgroup_throttled_period_pct: Metric<f64>,
}

impl VirtInfo {
    pub fn cpu_quota_unlimited(&self) -> bool {
        self.layers.as_ref().and_then(|layers| layers.resource_controls.cgroup_cpu_unlimited) == Some(true)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SystemFingerprint {
    #[serde(default)]
    pub host: HostIdentity,
    pub distro: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<String>,
    pub kernel_release: String,
    #[serde(default)]
    pub clocksource: Metric<String>,
    pub arch: String,
    pub uptime_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load_avg: Option<[f64; 3]>,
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
    /// Whether the disk benchmark was ruled out before execution.
    pub skip_disk: bool,
    pub degraded: bool,
    pub notes: Vec<String>,
}
