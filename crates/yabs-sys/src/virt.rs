use std::fs;
use std::path::Path;
use yabs_core::model::VirtInfo;

pub fn classify_dmi_strings(product: &str, vendor: &str) -> String {
    let combined = format!("{product} {vendor}").to_ascii_lowercase();
    if combined.contains("kvm") || combined.contains("qemu") {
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
    } else if combined.trim().is_empty() {
        "Unknown".to_string()
    } else {
        "BareMetal".to_string()
    }
}

pub fn collect_virt_info() -> VirtInfo {
    let is_container = Path::new("/.dockerenv").exists()
        || Path::new("/run/.containerenv").exists()
        || fs::read_to_string("/proc/1/environ")
            .map(|e| e.contains("container=lxc") || e.contains("container=podman"))
            .unwrap_or(false);

    let product = fs::read_to_string("/sys/class/dmi/id/product_name").unwrap_or_default();
    let vendor = fs::read_to_string("/sys/class/dmi/id/sys_vendor").unwrap_or_default();

    let mut hypervisor = if is_container {
        "Container".to_string()
    } else {
        classify_dmi_strings(&product, &vendor)
    };

    // 若 DMI 不可读（如 ARM 云主机无 SMBIOS），检查 /proc/device-tree/compatible
    if hypervisor == "Unknown" {
        if let Ok(dt) = fs::read_to_string("/proc/device-tree/compatible") {
            if dt.to_ascii_lowercase().contains("qemu") || dt.to_ascii_lowercase().contains("virt") {
                hypervisor = "KVM/ARM-Virt".to_string();
            }
        }
    }

    let virtio_balloon_present = Path::new("/sys/bus/virtio/drivers/virtio_balloon").exists();
    let ksm_enabled = fs::read_to_string("/sys/kernel/mm/ksm/run")
        .map(|s| s.trim() == "1")
        .unwrap_or(false);

    let mut oversell_signals = Vec::new();
    if virtio_balloon_present {
        oversell_signals.push("virtio_balloon 内存气球驱动活跃".to_string());
    }
    if ksm_enabled {
        oversell_signals.push("KSM 内存页合并已开启".to_string());
    }

    VirtInfo {
        hypervisor,
        is_container,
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
}
