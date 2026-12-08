pub mod affinity;
pub mod preflight;

pub use yabs_pal::affinity::SysError;
pub use yabs_pal::{cgroup, cpu, identity, storage, virt};

use std::path::Path;
use yabs_core::envelope::MeasurementEnvelope;
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::model::SystemFingerprint;
use yabs_pal::{NativePlatform, Platform};

pub fn collect_system_fingerprint(workdir: &Path) -> SystemFingerprint {
    NativePlatform.fingerprint(workdir)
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
        cpuset_effective: if yabs_pal::affinity::supports_thread_pinning() {
            cpu::format_id_list(&fp.cpu.available_cpus)
        } else {
            "unavailable".into()
        },
        scaling_governor: fp.cpu.scaling_governor.clone(),
        numa_nodes: fp.cpu.numa_nodes.clone(),
        cpu_mitigations_hash: fp.cpu.mitigations_hash.clone(),
        external_tools: Vec::new(),
        redacted,
    }
}
