use std::fs;
use std::path::Path;
use yabs_core::model::VirtInfo;

pub fn classify_dmi_strings(product: &str, vendor: &str) -> String {
    let combined = format!("{product} {vendor}").to_ascii_lowercase();
    if combined.contains("kvm") || combined.contains("qemu") || combined.contains("bochs") {
        "KVM".to_string()
    } else if combined.contains("vmware") {
        "VMware".to_string()
    } else if combined.contains("microsoft") || combined.contains("hyper-v") {
        "Hyper-V".to_string()
    } else if combined.contains("xen") {
        "Xen".to_string()
    } else if combined.contains("amazon ec2") {
        "AWS-Nitro/KVM".to_string()
    } else if combined.contains("google compute") {
        "GCP-KVM".to_string()
    } else if combined.contains("virtualbox") {
        "VirtualBox".to_string()
    } else if combined.contains("bhyve") {
        "bhyve".to_string()
    } else if combined.contains("parallels") {
        "Parallels".to_string()
    } else if combined.trim().is_empty() {
        "Unknown".to_string()
    } else {
        "BareMetal".to_string()
    }
}

pub fn cpuinfo_has_hypervisor_flag(cpuinfo: &str) -> bool {
    for line in cpuinfo.lines() {
        if let Some((key, val)) = line.split_once(':') {
            let k = key.trim();
            if k == "flags" || k == "Features" {
                if val.split_whitespace().any(|f| f == "hypervisor") {
                    return true;
                }
            }
        }
    }
    false
}

pub fn detect_virt_from_signals(
    is_openvz: bool,
    is_container: bool,
    dmi_product: &str,
    dmi_vendor: &str,
    device_tree_compat: Option<&str>,
    sys_hypervisor_type: Option<&str>,
    cpuinfo: &str,
) -> (String, bool) {
    if is_openvz {
        return ("OpenVZ".to_string(), true);
    }
    if is_container {
        return ("Container".to_string(), true);
    }

    let mut hypervisor = classify_dmi_strings(dmi_product, dmi_vendor);

    // 若 DMI 不可读（如 ARM 云主机无 SMBIOS），检查 /proc/device-tree/compatible
    if hypervisor == "Unknown" {
        if let Some(dt) = device_tree_compat {
            let low = dt.to_ascii_lowercase();
            if low.contains("xen") {
                hypervisor = "Xen/ARM".to_string();
            } else if low.contains("qemu") || low.contains("virt") {
                hypervisor = "KVM/ARM-Virt".to_string();
            }
        }
    }

    // 检查 /sys/hypervisor/type（如 Xen PV/HVM）
    if hypervisor == "Unknown" {
        if let Some(ht) = sys_hypervisor_type {
            let trimmed = ht.trim();
            if trimmed.eq_ignore_ascii_case("xen") {
                hypervisor = "Xen".to_string();
            } else if !trimmed.is_empty() {
                hypervisor = trimmed.to_string();
            }
        }
    }

    // 非 root 权限下 /sys/class/dmi/id/* 往往不可读，结合 /proc/cpuinfo hypervisor 标志位兜底
    if hypervisor == "Unknown" && cpuinfo_has_hypervisor_flag(cpuinfo) {
        hypervisor = "VM (unprivileged DMI)".to_string();
    }

    (hypervisor, false)
}

pub fn collect_virt_info() -> VirtInfo {
    collect_virt_info_from_root(Path::new("/"))
}

pub fn collect_virt_info_from_root(root: &Path) -> VirtInfo {
    let is_openvz = (root.join("proc/user_beancounters").exists() || root.join("proc/vz").exists())
        && !root.join("proc/bc").exists();

    let cgroup_container = fs::read_to_string(root.join("proc/1/cgroup"))
        .map(|c| {
            c.contains("docker")
                || c.contains("kubepods")
                || c.contains("containerd")
                || c.contains("/lxc/")
        })
        .unwrap_or(false);

    let is_container = is_openvz
        || root.join(".dockerenv").exists()
        || root.join("run/.containerenv").exists()
        || cgroup_container
        || fs::read_to_string(root.join("proc/1/environ"))
            .map(|e| {
                e.contains("container=lxc")
                    || e.contains("container=podman")
                    || e.contains("container=docker")
            })
            .unwrap_or(false);

    let product = fs::read_to_string(root.join("sys/class/dmi/id/product_name")).unwrap_or_default();
    let vendor = fs::read_to_string(root.join("sys/class/dmi/id/sys_vendor"))
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| fs::read_to_string(root.join("sys/class/dmi/id/bios_vendor")).ok())
        .unwrap_or_default();
    let dt_compat = fs::read_to_string(root.join("proc/device-tree/compatible")).ok();
    let sys_hv = fs::read_to_string(root.join("sys/hypervisor/type")).ok();
    let cpuinfo = fs::read_to_string(root.join("proc/cpuinfo")).unwrap_or_default();

    let (hypervisor, detected_container) = detect_virt_from_signals(
        is_openvz,
        is_container,
        &product,
        &vendor,
        dt_compat.as_deref(),
        sys_hv.as_deref(),
        &cpuinfo,
    );

    let virtio_balloon_present = root.join("sys/bus/virtio/drivers/virtio_balloon").exists();
    let ksm_enabled = fs::read_to_string(root.join("sys/kernel/mm/ksm/run"))
        .map(|s| s.trim() == "1")
        .unwrap_or(false);

    let mut oversell_signals = Vec::new();
    if virtio_balloon_present {
        oversell_signals.push("virtio_balloon active".to_string());
    }
    if ksm_enabled {
        oversell_signals.push("KSM enabled".to_string());
    }

    VirtInfo {
        hypervisor,
        is_container: detected_container,
        virtio_balloon_present,
        ksm_enabled,
        oversell_signals,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dmi_classification_works() {
        assert_eq!(classify_dmi_strings("Standard PC (Q35)", "QEMU"), "KVM");
        assert_eq!(classify_dmi_strings("Google Compute Engine", "Google"), "GCP-KVM");
        assert_eq!(classify_dmi_strings("PowerEdge R750", "Dell Inc."), "BareMetal");
    }

    #[test]
    fn detects_openvz_and_unprivileged_cpuinfo_hypervisor_fallback() {
        let (hv_vz, is_c) = detect_virt_from_signals(true, true, "", "", None, None, "");
        assert_eq!(hv_vz, "OpenVZ");
        assert!(is_c);

        let sample_cpuinfo = "processor\t: 0\nflags\t\t: fpu vme aes avx2 hypervisor\n";
        let (hv_nr, is_c2) =
            detect_virt_from_signals(false, false, "", "", None, None, sample_cpuinfo);
        assert_eq!(hv_nr, "VM (unprivileged DMI)");
        assert!(!is_c2);

        let (hv_xen, _) =
            detect_virt_from_signals(false, false, "", "", None, Some("xen\n"), "");
        assert_eq!(hv_xen, "Xen");
    }
}
