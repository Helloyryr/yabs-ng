use crate::cgroup::{collect_cgroup_snapshot_from_root, CgroupSnapshot};
use std::fs;
use std::io::{self, Read};
use std::path::Path;
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::model::{
    CloudProvider, ContainerKind, HypervisorKind, ResourceControls, VirtInfo, VirtualizationLayers,
};

pub fn collect_virt_info() -> VirtInfo {
    collect_virt_info_from_root(Path::new("/"))
}

pub fn collect_virt_info_from_root(root: &Path) -> VirtInfo {
    collect_with_cgroup(root, &collect_cgroup_snapshot_from_root(root))
}

pub(crate) fn collect_with_cgroup(root: &Path, cg: &CgroupSnapshot) -> VirtInfo {
    let containers = detect_containers(root);
    let cloud = super::cloud::detect(root);
    let hypervisor = detect_hypervisor(root, &cloud);
    let virtio = presence(&root.join("sys/bus/virtio/drivers/virtio_balloon"));
    let xen_balloon = presence(&root.join("sys/devices/system/xen_memory/xen_memory0"));
    let balloon_driver_present = match (virtio, xen_balloon) {
        (Metric::Measured(true), _) | (_, Metric::Measured(true)) => Metric::Measured(true),
        (Metric::PermissionDenied, _) | (_, Metric::PermissionDenied) => Metric::PermissionDenied,
        (Metric::Measured(false), Metric::Measured(false)) => Metric::Measured(false),
        _ => Metric::Unavailable(UnavailReason::KernelUnexposed),
    };
    let balloon_reclaimed_bytes = balloon_bytes(root);
    let ksm = root.join("sys/kernel/mm/ksm");
    let ksm_enabled = read_parsed(&ksm.join("run"), |text| match text {
        "1" => Some(true),
        "0" | "2" => Some(false),
        _ => None,
    });
    let ksm_sharing_pages =
        read_parsed(&ksm.join("pages_sharing"), |text| text.parse::<u64>().ok());
    let cgroup_throttled_period_pct = if cg.cpu_quota_unlimited == Some(true) {
        Metric::Unavailable(UnavailReason::NoCpuQuota)
    } else {
        cg
            .v2_dir
            .as_ref()
            .map(|path| {
                read_parsed(&path.join("cpu.stat"), |text| {
                    Some(throttled_period_pct(text))
                })
                .and_then(|metric| metric)
            })
            .unwrap_or(Metric::Unavailable(UnavailReason::KernelUnexposed))
    };

    let mut oversell_signals = Vec::new();
    if balloon_reclaimed_bytes
        .value()
        .is_some_and(|bytes| bytes > 0)
    {
        oversell_signals.push("Memory balloon pages observed".to_string());
    }
    if ksm_sharing_pages.value().is_some_and(|pages| pages > 0) {
        oversell_signals.push("KSM page sharing observed".to_string());
    }
    let containers_found = match &containers {
        Metric::Measured(kinds) => kinds.as_slice(),
        _ => &[],
    };
    let legacy_hypervisor = if containers_found.contains(&ContainerKind::OpenVz) {
        "OpenVZ"
    } else if !containers_found.is_empty() {
        "Container"
    } else {
        hypervisor.value().map_or("Unknown", HypervisorKind::as_str)
    };
    VirtInfo {
        hypervisor: legacy_hypervisor.into(),
        is_container: !containers_found.is_empty(),
        virtio_balloon_present: virtio.value() == Some(true),
        ksm_enabled: ksm_enabled.value() == Some(true),
        oversell_signals,
        layers: Some(VirtualizationLayers {
            containers,
            hypervisor,
            cloud: cloud.provider,
            additional_cloud: cloud.additional.map(str::to_owned),
            resource_controls: ResourceControls {
                cgroup_cpu_unlimited: cg.cpu_quota_unlimited,
                balloon_driver_present,
                balloon_reclaimed_bytes,
                ksm_enabled,
                ksm_sharing_pages,
                cgroup_throttled_period_pct,
            },
        }),
    }
}

fn detect_containers(root: &Path) -> Metric<Vec<ContainerKind>> {
    let cgroups = root.join("proc/1/cgroup");
    let environ = root.join("proc/1/environ");
    let mounts = root.join("proc/self/mountinfo");
    let runtime = root.join("run/systemd/container");
    let mut kinds = Vec::new();
    let mut readable = false;
    let mut denied = false;
    let mut detected = |kind| {
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    };

    if root.join(".dockerenv").is_file() {
        detected(ContainerKind::Docker);
    }
    if root.join("run/.containerenv").is_file() {
        // Podman normally writes engine="podman-..."; an empty file does not identify a runtime.
        let engine = fs::read_to_string(root.join("run/.containerenv")).unwrap_or_default();
        if engine
            .lines()
            .any(|line| line.starts_with("engine=\"podman-"))
        {
            detected(ContainerKind::Podman);
        } else {
            detected(ContainerKind::Unknown);
        }
    }
    if (root.join("proc/user_beancounters").exists() || root.join("proc/vz").exists())
        && !root.join("proc/bc").exists()
    {
        detected(ContainerKind::OpenVz);
    }
    for file in [cgroups, environ, mounts, runtime] {
        match fs::read(&file) {
            Ok(bytes) => {
                readable = true;
                let text = String::from_utf8_lossy(&bytes);
                if file.ends_with("environ") || file.ends_with("container") {
                    let hint = if file.ends_with("environ") {
                        text.split('\0')
                            .find_map(|field| field.strip_prefix("container="))
                    } else {
                        Some(text.trim())
                    };
                    match hint {
                        Some("docker") => detected(ContainerKind::Docker),
                        Some("podman") => detected(ContainerKind::Podman),
                        Some("containerd") => detected(ContainerKind::Containerd),
                        Some("lxc" | "lxc-libvirt") => detected(ContainerKind::Lxc),
                        Some("systemd-nspawn") => detected(ContainerKind::SystemdNspawn),
                        Some(value) if !value.is_empty() => detected(ContainerKind::Unknown),
                        _ => {}
                    }
                } else {
                    let is_mountinfo = file.ends_with("mountinfo");
                    let signals = text.lines().filter(|line| {
                        !is_mountinfo
                            || matches!(
                                line.split_whitespace().nth(4),
                                Some("/" | "/etc/hostname" | "/etc/hosts")
                            )
                    });
                    for part in signals.flat_map(|line| {
                        line.split(|ch: char| ch == '/' || ch.is_whitespace() || ch == ':')
                    }) {
                        if part.starts_with("kubepods") {
                            detected(ContainerKind::Kubernetes);
                        } else if part == "docker"
                            || part.starts_with("docker-") && part.ends_with(".scope")
                        {
                            detected(ContainerKind::Docker);
                        } else if part.starts_with("libpod-") && part.ends_with(".scope") {
                            detected(ContainerKind::Podman);
                        } else if part == "containerd"
                            || part.starts_with("cri-containerd-") && part.ends_with(".scope")
                        {
                            detected(ContainerKind::Containerd);
                        } else if part == "lxc" || part.starts_with("lxc.payload.") {
                            detected(ContainerKind::Lxc);
                        } else if part.starts_with("machine-systemd") && part.contains("nspawn") {
                            detected(ContainerKind::SystemdNspawn);
                        }
                    }
                }
            }
            Err(err) if err.kind() == io::ErrorKind::PermissionDenied => denied = true,
            Err(_) => {}
        }
    }
    if kinds.len() > 1 {
        kinds.retain(|&kind| kind != ContainerKind::Unknown);
    }
    if !kinds.is_empty() || readable {
        Metric::Measured(kinds)
    } else if denied {
        Metric::PermissionDenied
    } else {
        Metric::Unavailable(UnavailReason::KernelUnexposed)
    }
}

fn detect_hypervisor(root: &Path, cloud: &super::cloud::CloudEvidence) -> Metric<HypervisorKind> {
    use HypervisorKind as Hv;
    let dmi = root.join("sys/class/dmi/id");
    let identity = ["product_name", "sys_vendor", "bios_vendor"]
        .into_iter()
        .filter_map(|file| fs::read_to_string(dmi.join(file)).ok())
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    let sys_hint = fs::read_to_string(root.join("sys/hypervisor/type"))
        .ok()
        .and_then(|name| hypervisor_hint(&name));
    let dt = fs::read(root.join("proc/device-tree/compatible")).unwrap_or_default();
    let dt_hint = String::from_utf8_lossy(&dt)
        .split('\0')
        .find_map(hypervisor_hint);
    let acpi_hint = read_acpi_hint(root);
    let cpuid = if root == Path::new("/") {
        cpuid_hypervisor()
    } else {
        None
    };
    let cpuinfo = read_parsed(&root.join("proc/cpuinfo"), cpuinfo_guest_flag);

    // CPUID describes the interface exposed to this guest. Prefer a specific
    // DMI model over a generic KVM/Hyper-V interface used for compatibility.
    let dmi_hint = hypervisor_hint(&identity);
    let exposed = sys_hint.or(match dmi_hint {
        Some(Hv::Vmware | Hv::VirtualBox | Hv::Bhyve | Hv::Parallels | Hv::Xen) => dmi_hint,
        _ => cpuid
            .filter(|kind| *kind != Hv::UnknownGuest)
            .or(dmi_hint)
            .or(dt_hint)
            .or(acpi_hint),
    });
    let is_metal = identity
        .split_whitespace()
        .any(|word| word.split('.').any(|part| part == "metal"));
    match (cloud.provider, exposed) {
        (Some(CloudProvider::Aws), Some(Hv::Kvm)) if cloud.nitro && !is_metal => {
            Metric::Measured(Hv::Nitro)
        }
        (_, Some(kind)) => Metric::Measured(kind),
        _ if cpuid.is_some() || cpuinfo.value() == Some(true) => Metric::Measured(Hv::UnknownGuest),
        _ if cpuinfo.value() == Some(false) || is_metal => Metric::Measured(Hv::NoneDetected),
        _ => cpuinfo.map(|_| Hv::NoneDetected),
    }
}

fn hypervisor_hint(raw: &str) -> Option<HypervisorKind> {
    use HypervisorKind as Hv;
    let name = raw.to_ascii_lowercase();
    if name.contains("xen") {
        Some(Hv::Xen)
    } else if name.contains("vmware") || name == "vmw   " {
        Some(Hv::Vmware)
    } else if name.contains("virtualbox") || name.contains("vbox") {
        Some(Hv::VirtualBox)
    } else if name.contains("bhyve") {
        Some(Hv::Bhyve)
    } else if name.contains("parallels") {
        Some(Hv::Parallels)
    } else if name.contains("hyper-v")
        || name.contains("microsoft hv")
        || name.contains("microsoft corporation") && name.contains("virtual machine")
    {
        Some(Hv::HyperV)
    } else if name.contains("kvm")
        || name.contains("qemu")
        || name.contains("bochs")
        || name.contains("google compute engine")
        || name.trim() == "bochsbxpc"
    {
        Some(Hv::Kvm)
    } else {
        None
    }
}

fn read_acpi_hint(root: &Path) -> Option<HypervisorKind> {
    let mut header = [0; 24];
    fs::File::open(root.join("sys/firmware/acpi/tables/DSDT"))
        .ok()?
        .read_exact(&mut header)
        .ok()?;
    if &header[..4] != b"DSDT" {
        return None;
    }
    hypervisor_hint(&String::from_utf8_lossy(&header[10..24]))
}

fn cpuinfo_guest_flag(cpuinfo: &str) -> Option<bool> {
    let mut x86_flags_read = false;
    for (key, flags) in cpuinfo.lines().filter_map(|line| line.split_once(':')) {
        let key = key.trim();
        if matches!(key, "flags" | "Features")
            && flags.split_whitespace().any(|flag| flag == "hypervisor")
        {
            return Some(true);
        }
        x86_flags_read |= key == "flags";
    }
    x86_flags_read.then_some(false)
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn cpuid_hypervisor() -> Option<HypervisorKind> {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::__cpuid;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::__cpuid;
    if __cpuid(1).ecx & (1 << 31) == 0 {
        return None;
    }
    let leaf = __cpuid(0x4000_0000);
    let mut signature = [0; 12];
    for (chunk, register) in signature
        .as_chunks_mut::<4>().0.iter_mut()
        .zip([leaf.ebx, leaf.ecx, leaf.edx])
    {
        chunk.copy_from_slice(&register.to_le_bytes());
    }
    hypervisor_hint(&String::from_utf8_lossy(&signature)).or(Some(HypervisorKind::UnknownGuest))
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
fn cpuid_hypervisor() -> Option<HypervisorKind> {
    None
}

fn throttled_period_pct(text: &str) -> Metric<f64> {
    let counter = |key| {
        text.lines().find_map(|line| {
            let mut fields = line.split_whitespace();
            if fields.next()? == key {
                fields.next()?.parse::<u64>().ok()
            } else {
                None
            }
        })
    };
    match (counter("nr_periods"), counter("nr_throttled")) {
        (Some(0), Some(0)) => Metric::Unavailable(UnavailReason::InsufficientSamples),
        (Some(periods), Some(throttled)) if throttled <= periods => {
            Metric::Measured(throttled as f64 / periods as f64 * 100.0)
        }
        (Some(_), Some(_)) => Metric::Unavailable(UnavailReason::InvalidData),
        _ => Metric::Unavailable(UnavailReason::KernelUnexposed),
    }
}

fn balloon_bytes(root: &Path) -> Metric<u64> {
    match read_parsed(&root.join("proc/meminfo"), |text| {
        let field = text
            .lines()
            .find_map(|line| line.strip_prefix("Balloon:"))?;
        field
            .split_whitespace()
            .next()?
            .parse::<u64>()
            .ok()?
            .checked_mul(1024)
    }) {
        measured @ Metric::Measured(_) => measured,
        _ => {
            let info = root.join("sys/devices/system/xen_memory/xen_memory0/info");
            read_parsed(&info.join("low_kb"), |value| value.parse::<u64>().ok()).and_then(|lo| {
                read_parsed(&info.join("high_kb"), |value| value.parse::<u64>().ok()).and_then(
                    |hi| {
                        lo.checked_add(hi)
                            .and_then(|kb| kb.checked_mul(1024))
                            .map_or(
                                Metric::Unavailable(UnavailReason::InvalidData),
                                Metric::Measured,
                            )
                    },
                )
            })
        }
    }
}

fn presence(path: &Path) -> Metric<bool> {
    match path.try_exists() {
        Ok(present) => Metric::Measured(present),
        Err(err) => read_error(err),
    }
}

pub(crate) fn read_parsed<T>(path: &Path, parse: impl FnOnce(&str) -> Option<T>) -> Metric<T> {
    match fs::read_to_string(path) {
        Ok(value) => parse(value.trim()).map_or(
            Metric::Unavailable(UnavailReason::KernelUnexposed),
            Metric::Measured,
        ),
        Err(err) => read_error(err),
    }
}

fn read_error<T>(err: io::Error) -> Metric<T> {
    match err.kind() {
        io::ErrorKind::NotFound => Metric::Unavailable(UnavailReason::KernelUnexposed),
        io::ErrorKind::PermissionDenied => Metric::PermissionDenied,
        _ => Metric::Unavailable(UnavailReason::ReadFailed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidepid_fixture_still_observes_container_markers_without_pid_one() {
        let root = std::env::temp_dir().join(format!("yabs-hidepid-fixture-{}", std::process::id()));
        fs::create_dir_all(root.join("proc/self")).unwrap();
        // hidepid=2 can hide PID 1 entirely while self/mountinfo remains readable.
        fs::write(root.join("proc/self/mountinfo"),
            "30 1 0:26 / /proc rw,nosuid - proc proc rw,hidepid=2\n").unwrap();
        fs::write(root.join(".dockerenv"), "").unwrap();
        let layers = collect_virt_info_from_root(&root).layers.unwrap();
        assert_eq!(layers.containers, Metric::Measured(vec![ContainerKind::Docker]));
        assert_eq!(layers.resource_controls.cgroup_throttled_period_pct,
            Metric::Unavailable(UnavailReason::KernelUnexposed));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn throttle_ratio_distinguishes_no_periods_from_zero_throttling() {
        assert_eq!(
            throttled_period_pct("nr_periods 10\nnr_throttled 0"),
            Metric::Measured(0.0)
        );
        assert_eq!(
            throttled_period_pct("nr_periods 10\nnr_throttled 2"),
            Metric::Measured(20.0)
        );
        assert_eq!(
            throttled_period_pct("nr_periods 0\nnr_throttled 0"),
            Metric::Unavailable(UnavailReason::InsufficientSamples)
        );
        assert_eq!(
            throttled_period_pct("nr_periods 1\nnr_throttled 2"),
            Metric::Unavailable(UnavailReason::InvalidData)
        );
    }

    #[test]
    fn checks_specific_hypervisor_signatures() {
        assert_eq!(
            hypervisor_hint("KVMKVMKVM\0\0\0"),
            Some(HypervisorKind::Kvm)
        );
        assert_eq!(
            hypervisor_hint("Microsoft Corporation Virtual Machine"),
            Some(HypervisorKind::HyperV)
        );
        assert_eq!(hypervisor_hint("Amazon EC2"), None);
        assert_eq!(hypervisor_hint("linux,dummy-virt"), None);
    }
}
