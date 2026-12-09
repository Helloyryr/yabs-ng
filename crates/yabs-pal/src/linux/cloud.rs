use std::{fs, io::Read, path::Path};
use yabs_core::model::CloudProvider;

pub(super) struct CloudEvidence {
    pub provider: Option<CloudProvider>,
    pub additional: Option<&'static str>,
    pub nitro: bool,
}

pub(super) fn detect(root: &Path) -> CloudEvidence {
    let dmi = root.join("sys/class/dmi/id");
    let read = |name: &str| {
        fs::read_to_string(dmi.join(name))
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
    };
    let vendor = read("sys_vendor");
    let product = read("product_name");
    let bios = read("bios_vendor");
    let chassis = read("chassis_asset_tag");
    let board_tag = read("board_asset_tag");
    let board_vendor = read("board_vendor");
    let uuid = read("product_uuid");
    let identity = format!("{vendor} {product} {bios} {board_vendor}");
    let release = if root == Path::new("/") {
        crate::identity::kernel_release()
    } else {
        fs::read_to_string(root.join("proc/sys/kernel/osrelease")).unwrap_or_default()
    };
    let mut acpi = [0u8; 24];
    let acpi = fs::File::open(root.join("sys/firmware/acpi/tables/DSDT"))
        .and_then(|mut file| file.read_exact(&mut acpi))
        .ok()
        .filter(|_| &acpi[..4] == b"DSDT")
        .map(|_| String::from_utf8_lossy(&acpi[10..24]).to_ascii_lowercase())
        .unwrap_or_default();
    let aws_pci = fs::read_dir(root.join("sys/bus/pci/devices"))
        .ok()
        .is_some_and(|entries| {
            entries.flatten().any(|entry| {
                fs::read_to_string(entry.path().join("vendor"))
                    .ok()
                    .is_some_and(|id| id.trim().eq_ignore_ascii_case("0x1d0f"))
            })
        });
    let instance_id = board_tag.strip_prefix("i-").is_some_and(|id| {
        matches!(id.len(), 8 | 17) && id.bytes().all(|byte| byte.is_ascii_hexdigit())
    });
    let azure_tag = "7783-7084-3265-9085-8269-3286-77";
    let provider = if chassis == azure_tag
        || board_tag == azure_tag
        || (vendor.contains("microsoft corporation")
            && product == "virtual machine"
            && (release.contains("-azure") || identity.contains("azure") || acpi.contains("azure")))
    {
        Some(CloudProvider::Azure)
    } else if identity.contains("amazon ec2") || uuid.starts_with("ec2") || aws_pci || instance_id {
        Some(CloudProvider::Aws)
    } else if product.contains("google compute engine") || bios == "google" {
        Some(CloudProvider::GoogleCloud)
    } else {
        None
    };
    let additional = if provider.is_some() {
        None
    } else if chassis == "oraclecloud.com" {
        Some("Oracle Cloud")
    } else {
        [
            ("alibaba cloud", "Alibaba Cloud"),
            ("alibaba", "Alibaba Cloud"),
            ("tencent cloud", "Tencent Cloud"),
            ("tencent", "Tencent Cloud"),
            ("digitalocean", "DigitalOcean"),
            ("hetzner", "Hetzner"),
            ("vultr", "Vultr"),
            ("linode", "Linode/Akamai"),
            ("akamai", "Linode/Akamai"),
            ("ovh", "OVHcloud"),
        ]
        .into_iter()
        .find_map(|(needle, name)| identity.contains(needle).then_some(name))
    };
    CloudEvidence {
        provider,
        additional,
        nitro: instance_id || aws_pci,
    }
}
