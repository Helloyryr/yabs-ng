pub mod cgroup;
mod cloud;
pub mod cpu;
pub mod virt;

#[cfg(target_os = "linux")]
pub(super) fn fingerprint(workdir: &std::path::Path) -> yabs_core::model::SystemFingerprint {
    use crate::{identity, storage};
    use std::fs;
    use std::path::Path;
    use yabs_core::model::SystemFingerprint;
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
        os: Some(std::env::consts::OS.into()),
        kernel_release: identity::kernel_release(),
        clocksource: virt::read_parsed(
            Path::new("/sys/devices/system/clocksource/clocksource0/current_clocksource"),
            |value| (!value.is_empty()).then(|| value.to_string()),
        ),
        arch: std::env::consts::ARCH.to_string(),
        uptime_secs,
        load_avg: crate::load_average(),
        cpu: cpu_info,
        memory,
        storage: storage_info,
        virt: virt_info,
        cgroup_cpu_quota: cg.cpu_quota_cores,
        cgroup_v2_path: cg.v2_dir.map(|p| p.to_string_lossy().into_owned()),
    }
}

#[cfg(target_os = "linux")]
fn read_os_pretty_name() -> String {
    use std::fs;
    if let Ok(content) = fs::read_to_string("/etc/os-release") {
        for line in content.lines() {
            if let Some(rest) = line.strip_prefix("PRETTY_NAME=") {
                return rest.trim_matches('"').to_string();
            }
        }
    }
    std::env::consts::OS.to_owned()
}
