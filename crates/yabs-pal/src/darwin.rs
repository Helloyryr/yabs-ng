use crate::{identity, pages, storage};
use std::ffi::CStr;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::model::{
    CpuInfo, CpuPerfLevel, CpuTopology, HypervisorKind, MemoryInfo, ResourceControls,
    SystemFingerprint, VirtInfo, VirtualizationLayers,
};

pub(super) fn fingerprint(workdir: &Path) -> SystemFingerprint {
    let arch = std::env::consts::ARCH;
    let version = sysctl_string(c"kern.osproductversion");
    let logical = sysctl_u64(c"hw.logicalcpu")
        .value()
        .and_then(|value| usize::try_from(value).ok())
        .filter(|&count| count > 0)
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |count| count.get()));
    let physical_count = |name| {
        sysctl_u64(name).and_then(|value| {
            usize::try_from(value)
                .ok()
                .filter(|&count| (1..=logical).contains(&count))
                .map_or(
                    Metric::Unavailable(UnavailReason::InvalidData),
                    Metric::Measured,
                )
        })
    };
    let physical = physical_count(c"hw.physicalcpu");
    let mut perf_levels = Vec::new();
    if arch == "aarch64" && sysctl_u64(c"hw.nperflevels").value() == Some(2) {
        if let (Some(p), Some(e)) = (
            physical_count(c"hw.perflevel0.physicalcpu").value(),
            physical_count(c"hw.perflevel1.physicalcpu").value(),
        ) {
            if physical.value() == Some(p + e) {
                perf_levels = vec![
                    CpuPerfLevel {
                        name: "P".into(),
                        physical_cores: p,
                    },
                    CpuPerfLevel {
                        name: "E".into(),
                        physical_cores: e,
                    },
                ];
            }
        }
    }
    let total = sysctl_u64(c"hw.memsize").value().unwrap_or_default();
    let available = physical_available_bytes(total);

    SystemFingerprint {
        host: identity::collect_host_identity(),
        distro: version.map_or_else(|| "macOS".into(), |version| format!("macOS {version}")),
        os: Some("macos".into()),
        kernel_release: identity::kernel_release(),
        clocksource: unsupported(),
        arch: arch.into(),
        uptime_secs: uptime_secs().unwrap_or_default(),
        load_avg: crate::load_average(),
        cpu: CpuInfo {
            model_name: sysctl_string(c"machdep.cpu.brand_string")
                .unwrap_or_else(|| format!("Unknown {arch} CPU")),
            logical_cores: logical,
            available_cpus: (0..logical).collect(),
            physical_cores: physical.value(),
            topology: Some(CpuTopology {
                logical_cpus: logical,
                physical_cores: physical,
                smt_active: physical.map(|p| p < logical),
                perf_levels,
            }),
            max_freq_mhz: sysctl_u64(c"hw.cpufrequency_max")
                .value()
                .filter(|&hz| hz >= 1_000_000)
                .and_then(|hz| u32::try_from(hz / 1_000_000).ok()),
            initial_freq_mhz: None,
            scaling_governor: "unavailable".into(),
            aes_supported: has_cpu_feature("aes"),
            virt_extensions: sysctl_u64(c"kern.hv_support").value() == Some(1),
            avx2_supported: has_cpu_feature("avx2"),
            avx512_supported: has_cpu_feature("avx512f"),
            neon_supported: has_cpu_feature("neon"),
            sve_supported: false,
            crc32_supported: has_cpu_feature("crc"),
            numa_nodes: Vec::new(),
            mitigations_summary: "unavailable".into(),
            mitigations_hash: "unavailable".into(),
            mitigations: Vec::new(),
        },
        memory: MemoryInfo {
            total_bytes: total,
            available_bytes: available.unwrap_or_default(),
            swap_total_bytes: swap_total_bytes().unwrap_or_default(),
            cgroup_limit_bytes: None,
            cgroup_current_bytes: None,
            effective_available_bytes: available,
        },
        storage: storage::collect_storage_info(workdir),
        virt: virtualization(),
        cgroup_cpu_quota: None,
        cgroup_v2_path: None,
    }
}

fn unsupported<T>() -> Metric<T> {
    Metric::Unavailable(UnavailReason::UnsupportedPlatform)
}

fn virtualization() -> VirtInfo {
    let hypervisor = sysctl_u64(c"kern.hv_vmm_present").and_then(|present| match present {
        0 => Metric::Measured(HypervisorKind::NoneDetected),
        1 => Metric::Measured(HypervisorKind::UnknownGuest),
        _ => Metric::Unavailable(UnavailReason::InvalidData),
    });
    VirtInfo {
        hypervisor: hypervisor
            .value()
            .map_or("Unknown", |kind| match kind {
                HypervisorKind::NoneDetected => "Bare-Metal",
                HypervisorKind::UnknownGuest => "Virtual Machine",
                other => other.as_str(),
            })
            .into(),
        is_container: false,
        virtio_balloon_present: false,
        ksm_enabled: false,
        oversell_signals: Vec::new(),
        layers: Some(VirtualizationLayers {
            containers: unsupported(),
            hypervisor,
            cloud: None,
            additional_cloud: None,
            resource_controls: ResourceControls {
                cgroup_cpu_unlimited: None,
                balloon_driver_present: unsupported(),
                balloon_reclaimed_bytes: unsupported(),
                ksm_enabled: unsupported(),
                ksm_sharing_pages: unsupported(),
                cgroup_throttled_period_pct: unsupported(),
            },
        }),
    }
}

fn sysctl_read(key: &CStr, bytes: &mut [u8]) -> Metric<usize> {
    let mut len = bytes.len();
    // SAFETY: the key is NUL terminated and bytes has len writable bytes.
    let result = unsafe {
        libc::sysctlbyname(
            key.as_ptr(),
            bytes.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if result == 0 && len <= bytes.len() {
        return Metric::Measured(len);
    }
    match std::io::Error::last_os_error().raw_os_error() {
        Some(libc::EACCES | libc::EPERM) => Metric::PermissionDenied,
        Some(libc::ENOENT | libc::ENOTSUP) => Metric::Unavailable(UnavailReason::KernelUnexposed),
        _ => Metric::Unavailable(UnavailReason::ReadFailed),
    }
}

pub(crate) fn sysctl_u64(key: &CStr) -> Metric<u64> {
    let mut bytes = [0; 8];
    sysctl_read(key, &mut bytes).and_then(|width| match width {
        // Darwin uses native-width values for several hardware selectors.
        4 => Metric::Measured(u32::from_ne_bytes(bytes[..4].try_into().unwrap()).into()),
        8 => Metric::Measured(u64::from_ne_bytes(bytes)),
        _ => Metric::Unavailable(UnavailReason::InvalidData),
    })
}

fn sysctl_string(key: &CStr) -> Option<String> {
    let mut bytes = [0; 256];
    let len = sysctl_read(key, &mut bytes).value()?;
    let value = CStr::from_bytes_until_nul(&bytes[..len])
        .ok()?
        .to_str()
        .ok()?
        .trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn uptime_secs() -> Option<u64> {
    let mut bytes = [0; std::mem::size_of::<libc::timeval>()];
    let len = sysctl_read(c"kern.boottime", &mut bytes).value()?;
    if len != bytes.len() {
        return None;
    }
    // Supported Darwin targets use a 64-bit time_t at the start of timeval.
    let boot = u64::try_from(i64::from_ne_bytes(bytes[..8].try_into().ok()?)).ok()?;
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs()
        .checked_sub(boot)
}

fn swap_total_bytes() -> Option<u64> {
    let mut bytes = [0; std::mem::size_of::<libc::xsw_usage>()];
    let len = sysctl_read(c"vm.swapusage", &mut bytes).value()?;
    (len == bytes.len()).then(|| u64::from_ne_bytes(bytes[..8].try_into().unwrap()))
}

fn physical_available_bytes(total: u64) -> Option<u64> {
    // Keep one send right per process. mach_host_self returns a new right on every call.
    static HOST_PORT: OnceLock<libc::mach_port_t> = OnceLock::new();
    // SAFETY: fetching the current host port has no pointer arguments.
    #[allow(deprecated)] // This Mach symbol is stable and already bound by libc.
    let host = *HOST_PORT.get_or_init(|| unsafe { libc::mach_host_self() });
    let mut count = libc::HOST_VM_INFO64_COUNT;
    // SAFETY: vm_statistics64 is a C struct of integer counts.
    let mut stats: libc::vm_statistics64 = unsafe { std::mem::zeroed() };
    // SAFETY: count describes the full writable stats buffer.
    let status = unsafe {
        libc::host_statistics64(
            host,
            libc::HOST_VM_INFO64,
            (&mut stats as *mut libc::vm_statistics64).cast(),
            &mut count,
        )
    };
    (status == libc::KERN_SUCCESS && count >= 3).then(|| {
        available_from_pages(
            u64::from(stats.free_count),
            u64::from(stats.inactive_count),
            pages::page_size() as u64,
            total,
        )
    })
}

fn available_from_pages(free: u64, inactive: u64, page_bytes: u64, total: u64) -> u64 {
    // Mach free_count already includes speculative pages. Inactive pages are
    // reclaimable candidates. Count each pool once and never exceed installed RAM.
    let bytes = free.saturating_add(inactive).saturating_mul(page_bytes);
    if total > 0 {
        bytes.min(total)
    } else {
        bytes
    }
}

#[cfg(target_arch = "aarch64")]
fn has_cpu_feature(feature: &str) -> bool {
    match feature {
        "aes" => std::arch::is_aarch64_feature_detected!("aes"),
        "neon" => std::arch::is_aarch64_feature_detected!("neon"),
        "crc" => std::arch::is_aarch64_feature_detected!("crc"),
        _ => false,
    }
}

#[cfg(target_arch = "x86_64")]
fn has_cpu_feature(feature: &str) -> bool {
    match feature {
        "aes" => std::arch::is_x86_feature_detected!("aes"),
        "avx2" => std::arch::is_x86_feature_detected!("avx2"),
        "avx512f" => std::arch::is_x86_feature_detected!("avx512f"),
        _ => false,
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
fn has_cpu_feature(_: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn darwin_available_memory_includes_inactive_pages_and_respects_physical_limit() {
        let page = 16 << 10;
        assert_eq!(
            available_from_pages(8000, 400_000, page, 24 << 30),
            408_000 * page
        );
        assert_eq!(available_from_pages(8000, 400_000, page, 4 << 30), 4 << 30);
    }

    #[test]
    fn native_fingerprint_exposes_darwin_basics_without_linux_telemetry() {
        let fingerprint = fingerprint(Path::new("."));
        assert_eq!(fingerprint.os.as_deref(), Some("macos"));
        assert!(fingerprint.cpu.logical_cores > 0);
        assert!(fingerprint.memory.total_bytes > 0);
        assert!(fingerprint.memory.effective_available_bytes.is_some());
        assert_eq!(fingerprint.clocksource, unsupported());
        assert_eq!(
            fingerprint
                .virt
                .layers
                .unwrap()
                .resource_controls
                .ksm_enabled,
            unsupported()
        );
    }
}
