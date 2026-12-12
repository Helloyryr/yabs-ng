use super::manifest::{Manifest, Node, Protocol};
pub(super) use crate::net_mirrors::core_regions;
use crate::net_mirrors::default_regional_mirrors;

pub(super) fn http_sources() -> Vec<Node> {
    [
        (
            "Global",
            "Cloudflare (anycast)",
            "https://speed.cloudflare.com/__down?bytes=25000000",
            Some("https://speed.cloudflare.com/__up"),
        ),
        (
            "EU-Central",
            "Hetzner (Falkenstein)",
            "https://fsn1-speed.hetzner.com/100MB.bin",
            None,
        ),
        (
            "US-West",
            "Vultr (Los Angeles)",
            "https://lax-ca-us-ping.vultr.com/vultr.com.100MB.bin",
            None,
        ),
        (
            "EU-West",
            "OVHcloud (Roubaix)",
            "https://lil1-rbx.speedtest.network.ovh.net/files/100Mb.dat",
            None,
        ),
    ]
    .into_iter()
    .map(|(region, provider, url, upload_url)| Node {
        region: region.into(),
        provider: provider.into(),
        protocol: Protocol::Https,
        host: None,
        port: None,
        port_max: None,
        url: Some(url.into()),
        upload_url: upload_url.map(str::to_owned),
        ipv4: None,
        ipv6: None,
    })
    .collect()
}

pub(super) fn regional_sources(reduced: bool) -> Vec<Node> {
    default_regional_mirrors(reduced)
        .into_iter()
        .flatten()
        .map(|node| Node {
            region: node.region.into(),
            provider: node.provider.into(),
            protocol: Protocol::Iperf3,
            host: Some(node.host.into()),
            port: Some(node.port_min),
            port_max: Some(node.port_max),
            url: None,
            upload_url: None,
            ipv4: Some(node.ipv4),
            ipv6: Some(node.ipv6),
        })
        .collect()
}

pub fn builtin_net_manifest() -> Manifest {
    let mut nodes = http_sources();
    nodes.extend(regional_sources(false));
    Manifest { version: 1, nodes }
}
