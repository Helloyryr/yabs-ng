use crate::metric::{deserialize_legacy_metric, Metric};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum IsolationMode {
    SharedLightweight {
        reason: String,
    },
    StrictPinned {
        harness_cpu: usize,
        workload_cpus: Vec<usize>,
    },
    LogicalSeparated {
        harness_cpu: usize,
    },
    SharedCoreBestEffort {
        reason: String,
    },
}

impl IsolationMode {
    pub fn harness_cpu(&self) -> Option<usize> {
        match self {
            Self::StrictPinned { harness_cpu, .. } | Self::LogicalSeparated { harness_cpu } => {
                Some(*harness_cpu)
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolProvenance {
    pub name: String,
    pub source: String, // "local-path", "package-manager", "fetched-static", etc.
    pub sha256: String,
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeasurementEnvelope {
    pub tool_version: String,
    #[serde(default)]
    pub run_profile: String,
    pub binary_sha256: String,
    pub prng_seed: u64,
    pub timestamp_utc: String,
    pub kernel_release: String,
    pub arch: String,
    pub isolation_mode: IsolationMode,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub observer_cpu_overhead_pct: Metric<f64>,
    pub cgroup_cpu_quota: Option<f64>,
    pub cgroup_mem_limit_bytes: Option<u64>,
    pub cpuset_effective: String,
    pub scaling_governor: String,
    pub numa_nodes: Vec<u32>,
    pub cpu_mitigations_hash: String,
    #[serde(default)]
    pub external_tools: Vec<ToolProvenance>,
    pub redacted: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EnvelopeDrift {
    pub field: &'static str,
    pub baseline: String,
    pub current: String,
    pub severity: &'static str,
}

pub fn diff_envelopes(
    base: &MeasurementEnvelope,
    curr: &MeasurementEnvelope,
) -> Vec<EnvelopeDrift> {
    let mut drifts = Vec::new();
    let mut check = |field: &'static str, a: String, b: String, severity: &'static str| {
        if a != b {
            drifts.push(EnvelopeDrift {
                field,
                baseline: a,
                current: b,
                severity,
            });
        }
    };

    check("binary_sha256", base.binary_sha256.clone(), curr.binary_sha256.clone(), "BREAKING");
    check("prng_seed", format!("{:#x}", base.prng_seed), format!("{:#x}", curr.prng_seed), "BREAKING");
    check("cgroup_cpu_quota", format!("{:?}", base.cgroup_cpu_quota), format!("{:?}", curr.cgroup_cpu_quota), "BREAKING");
    if !base.run_profile.is_empty() && !curr.run_profile.is_empty() {
        check("run_profile", base.run_profile.clone(), curr.run_profile.clone(), "WARN");
    }
    check("scaling_governor", base.scaling_governor.clone(), curr.scaling_governor.clone(), "WARN");
    check("kernel_release", base.kernel_release.clone(), curr.kernel_release.clone(), "WARN");
    check("cpu_mitigations", base.cpu_mitigations_hash.clone(), curr.cpu_mitigations_hash.clone(), "WARN");
    check("cpuset_effective", base.cpuset_effective.clone(), curr.cpuset_effective.clone(), "INFO");
    if base.external_tools != curr.external_tools {
        drifts.push(EnvelopeDrift {
            field: "external_tools",
            baseline: format!("{} tools", base.external_tools.len()),
            current: format!("{} tools", curr.external_tools.len()),
            severity: "WARN",
        });
    }
    drifts
}
