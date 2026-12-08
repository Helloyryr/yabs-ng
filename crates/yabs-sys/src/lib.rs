pub mod affinity;
pub mod cgroup;
pub mod cpu;
pub mod identity;
pub mod preflight;
pub mod storage;
pub mod virt;

use std::fs;
use std::path::Path;
use thiserror::Error;
use yabs_core::envelope::MeasurementEnvelope;
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::model::SystemFingerprint;

#[derive(Debug, Error)]
pub enum SysError {
    #[error("CPU id {0} exceeds kernel CPU_SETSIZE")]
    InvalidCpuId(usize),
    #[error("sched_setaffinity failed: {0}")]
    AffinityFailed(#[source] std::io::Error),
}

pub fn collect_system_fingerprint(workdir: &Path) -> SystemFingerprint {
    let cg = cgroup::collect_cgroup_snapshot();
    let cpu_info = cpu::collect_cpu_info(cg.cpuset_effective.as_deref());
    let memory = cgroup::collect_memory_info(&cg);
    let storage_info = storage::collect_storage_info(workdir);
    let virt_info = virt::collect_with_cgroup(Path::new("/"), &cg);

    let distro = read_os_pretty_name();
    let uptime_secs = fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok())
        .map(|v| v as u64)
        .unwrap_or(0);

    SystemFingerprint {
        host: identity::collect_host_identity(),
        distro,
        kernel_release: identity::kernel_release(),
        clocksource: virt::read_parsed(
            Path::new("/sys/devices/system/clocksource/clocksource0/current_clocksource"),
            |value| (!value.is_empty()).then(|| value.to_string()),
        ),
        arch: std::env::consts::ARCH.to_string(),
        uptime_secs,
        cpu: cpu_info,
        memory,
        storage: storage_info,
        virt: virt_info,
        cgroup_cpu_quota: cg.cpu_quota_cores,
        cgroup_v2_path: cg.v2_dir.map(|p| p.to_string_lossy().into_owned()),
    }
}

pub fn build_envelope(
    tool_version: &str,
    prng_seed: u64,
    redacted: bool,
    fp: &SystemFingerprint,
) -> MeasurementEnvelope {
    let isolation_mode = affinity::plan_isolation(&fp.cpu.available_cpus, false);
    MeasurementEnvelope {
        run_profile: String::new(),
        tool_version: tool_version.to_string(),
        binary_sha256: identity::self_binary_sha256(),
        prng_seed,
        timestamp_utc: identity::utc_now_rfc3339(),
        kernel_release: fp.kernel_release.clone(),
        arch: fp.arch.clone(),
        isolation_mode,
        observer_cpu_overhead_pct: Metric::Unavailable(UnavailReason::NotApplicable),
        cgroup_cpu_quota: fp.cgroup_cpu_quota,
        cgroup_mem_limit_bytes: fp.memory.cgroup_limit_bytes,
        cpuset_effective: cpu::format_id_list(&fp.cpu.available_cpus),
        scaling_governor: fp.cpu.scaling_governor.clone(),
        numa_nodes: fp.cpu.numa_nodes.clone(),
        cpu_mitigations_hash: fp.cpu.mitigations_hash.clone(),
        external_tools: Vec::new(),
        redacted,
    }
}

fn read_os_pretty_name() -> String {
    if let Ok(content) = fs::read_to_string("/etc/os-release") {
        for line in content.lines() {
            if let Some(rest) = line.strip_prefix("PRETTY_NAME=") {
                return rest.trim_matches('"').to_string();
            }
        }
    }
    format!("{} (non-Linux)", std::env::consts::OS)
}
