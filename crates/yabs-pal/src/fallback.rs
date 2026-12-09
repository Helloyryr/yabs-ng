use std::path::Path;

use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::model::{
    CpuInfo, CpuTopology, ResourceControls, SystemFingerprint, VirtInfo, VirtualizationLayers,
};

use crate::{identity, storage};

fn unsupported<T>() -> Metric<T> {
    Metric::Unavailable(UnavailReason::UnsupportedPlatform)
}

pub(super) fn fingerprint(workdir: &Path) -> SystemFingerprint {
    let arch = std::env::consts::ARCH;
    let os = std::env::consts::OS;
    let logical_cpus = std::thread::available_parallelism().map_or(1, usize::from);
    SystemFingerprint {
        host: identity::collect_host_identity(),
        distro: os.into(),
        os: Some(os.into()),
        kernel_release: identity::kernel_release(),
        clocksource: unsupported(),
        arch: arch.into(),
        cpu: CpuInfo {
            model_name: format!("Unknown {arch} processor"),
            logical_cores: logical_cpus,
            topology: Some(CpuTopology {
                logical_cpus,
                physical_cores: unsupported(),
                smt_active: unsupported(),
                perf_levels: Vec::new(),
            }),
            ..CpuInfo::default()
        },
        storage: storage::collect_storage_info(workdir),
        virt: VirtInfo {
            hypervisor: "Unavailable (unsupported platform)".into(),
            layers: Some(VirtualizationLayers {
                containers: unsupported(),
                hypervisor: unsupported(),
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
            ..VirtInfo::default()
        },
        ..SystemFingerprint::default()
    }
}
