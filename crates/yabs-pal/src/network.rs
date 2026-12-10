use std::io;
use std::net::IpAddr;
use std::path::Path;
use yabs_core::bench_model::{InterfaceMtu, LocalNetworkStack};
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::model::HostIdentity;

#[cfg(target_os = "macos")]
#[path = "network/darwin.rs"]
mod darwin;

pub fn observe(host: &HostIdentity) -> LocalNetworkStack {
    let outbound_ips = [host.primary_ip.as_ref(), host.secondary_ip.as_ref()]
        .into_iter()
        .flatten()
        .filter_map(|ip| ip.parse::<IpAddr>().ok())
        .collect::<Vec<_>>();
    LocalNetworkStack {
        congestion_control: sysctl_file(Path::new("/proc/sys/net/ipv4/tcp_congestion_control")),
        default_qdisc: sysctl_file(Path::new("/proc/sys/net/core/default_qdisc")),
        active_mtu: active_mtu(),
        ipv4_route: route_observation(outbound_ips.iter().any(IpAddr::is_ipv4)),
        ipv6_route: route_observation(outbound_ips.iter().any(IpAddr::is_ipv6)),
    }
}

// The fingerprint only records successful local route lookups. A rejected
// lookup in a sandbox is indistinguishable from a missing route here.
fn route_observation(found: bool) -> Metric<bool> {
    if found {
        Metric::Measured(true)
    } else {
        Metric::Unavailable(UnavailReason::NotApplicable)
    }
}

fn sysctl_file(path: &Path) -> Metric<String> {
    if !cfg!(target_os = "linux") {
        return Metric::Unavailable(UnavailReason::UnsupportedPlatform);
    }
    match std::fs::read_to_string(path) {
        Ok(value) if !value.trim().is_empty() => Metric::Measured(value.trim().to_owned()),
        Ok(_) => Metric::Unavailable(UnavailReason::InvalidData),
        Err(error) => unavailable(error),
    }
}

fn unavailable<T>(error: io::Error) -> Metric<T> {
    match error.kind() {
        io::ErrorKind::PermissionDenied => Metric::PermissionDenied,
        io::ErrorKind::NotFound => Metric::Unavailable(UnavailReason::KernelUnexposed),
        _ => Metric::Unavailable(UnavailReason::ReadFailed),
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn is_egress_interface(name: &str) -> bool {
    name != "lo" && ![
        "docker", "br-", "veth", "virbr", "cni", "flannel", "cali", "podman", "tailscale", "wg",
    ].iter().any(|prefix| name.starts_with(prefix))
}

#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn select_egress_mtu(mut links: Vec<InterfaceMtu>, defaults: &[String]) -> Vec<InterfaceMtu> {
    if links.iter().any(|link| defaults.contains(&link.interface)) {
        links.retain(|link| defaults.contains(&link.interface));
    } else {
        links.retain(|link| is_egress_interface(&link.interface));
    }
    links.sort_by(|a, b| a.interface.cmp(&b.interface));
    links.dedup_by(|a, b| a.interface == b.interface);
    links
}

#[cfg(any(target_os = "linux", test))]
fn linux_default_interface(routes: &str, ipv6: bool) -> Option<String> {
    // Linux's route tables list metrics in decimal for IPv4 and hex for IPv6.
    routes
        .lines()
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            let (interface, metric, flags) = if ipv6 {
                if fields.len() < 10
                    || fields[0] != "00000000000000000000000000000000"
                    || fields[1] != "00"
                    || fields[3] != "00"
                {
                    return None;
                }
                (fields[9], u32::from_str_radix(fields[5], 16).ok()?, fields[8])
            } else {
                if fields.len() < 8 || fields[1] != "00000000" || fields[7] != "00000000" {
                    return None;
                }
                (fields[0], fields[6].parse().ok()?, fields[3])
            };
            const UP: u32 = 0x0001;
            const REJECT: u32 = 0x0200;
            let flags = u32::from_str_radix(flags, 16).ok()?;
            (is_egress_interface(interface) && flags & (UP | REJECT) == UP)
                .then_some((metric, interface))
        })
        .min()
        .map(|(_, interface)| interface.to_owned())
}

#[cfg(any(target_os = "linux", test))]
fn linux_egress_defaults(ipv4_routes: &str, ipv6_routes: &str) -> Vec<String> {
    [linux_default_interface(ipv4_routes, false), linux_default_interface(ipv6_routes, true)]
        .into_iter().flatten().collect()
}

#[cfg(target_os = "linux")]
fn active_mtu() -> Metric<Vec<InterfaceMtu>> {
    let defaults = linux_egress_defaults(
        &std::fs::read_to_string("/proc/net/route").unwrap_or_default(),
        &std::fs::read_to_string("/proc/net/ipv6_route").unwrap_or_default(),
    );
    let entries = match std::fs::read_dir("/sys/class/net") {
        Ok(entries) => entries,
        Err(error) => return unavailable(error),
    };
    let mut links = Vec::new();
    for entry in entries.flatten() {
        if entry.file_name() == "lo" {
            continue;
        }
        let path = entry.path();
        let up = std::fs::read_to_string(path.join("flags"))
            .ok()
            .and_then(|s| u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok())
            .is_some_and(|flags| flags & 1 != 0);
        if let Some(mtu) = std::fs::read_to_string(path.join("mtu"))
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .filter(|_| up)
        {
            links.push(InterfaceMtu {
                interface: entry.file_name().to_string_lossy().into(),
                mtu,
            });
        }
    }
    Metric::Measured(select_egress_mtu(links, &defaults))
}

#[cfg(target_os = "macos")]
fn active_mtu() -> Metric<Vec<InterfaceMtu>> {
    use std::ffi::CStr;
    let mut first = std::ptr::null_mut();
    // SAFETY: getifaddrs initializes the pointer to an owned interface list.
    if unsafe { libc::getifaddrs(&mut first) } != 0 {
        return unavailable(io::Error::last_os_error());
    }
    let mut links = Vec::new();
    let mut cursor = first;
    // SAFETY: the linked list and associated records are valid until freeifaddrs.
    unsafe {
        while let Some(entry) = cursor.as_ref() {
            if entry.ifa_flags & (libc::IFF_UP | libc::IFF_LOOPBACK) as u32 == libc::IFF_UP as u32
                && entry
                    .ifa_addr
                    .as_ref()
                    .is_some_and(|a| a.sa_family as i32 == libc::AF_LINK)
                && !entry.ifa_data.is_null()
                && !entry.ifa_name.is_null()
            {
                links.push(InterfaceMtu {
                    interface: CStr::from_ptr(entry.ifa_name)
                        .to_string_lossy()
                        .into_owned(),
                    mtu: (*entry.ifa_data.cast::<libc::if_data>()).ifi_mtu,
                });
            }
            cursor = entry.ifa_next;
        }
        libc::freeifaddrs(first);
    }
    let defaults: Vec<_> = [libc::AF_INET, libc::AF_INET6]
        .into_iter()
        .filter_map(darwin::default_interface)
        .collect();
    Metric::Measured(select_egress_mtu(links, &defaults))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn active_mtu() -> Metric<Vec<InterfaceMtu>> {
    Metric::Unavailable(UnavailReason::UnsupportedPlatform)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_the_live_default_route_for_each_address_family() {
        let ipv4 = "Iface Destination Gateway Flags RefCnt Use Metric Mask\n\
                    eth2 00000000 0100000A 0003 0 0 200 00000000\n\
                    eth0 00000000 0100000A 0003 0 0 100 00000000\n\
                    docker0 00000000 0100000A 0203 0 0 1 00000000\n\
                    cni0 00000000 00000000 0001 0 0 0 0000FFFF";
        let ipv6 = "\
00000000000000000000000000000000 00 00000000000000000000000000000000 00 fe800000000000000000000000000001 00000064 00000000 00000000 00000003 eth1\n\
00000000000000000000000000000000 00 00000000000000000000000000000000 00 00000000000000000000000000000000 00000000 00000000 00000000 00200200 lo";
        let defaults = [linux_default_interface(ipv4, false).unwrap(), linux_default_interface(ipv6, true).unwrap()];
        let links = |names: &[&str]| names.iter().map(|name| InterfaceMtu { interface: (*name).into(), mtu: 1500 }).collect();
        let selected = select_egress_mtu(links(&["docker0", "eth2", "eth1", "eth0", "eth0"]), &defaults);
        assert_eq!(selected.iter().map(|link| link.interface.as_str()).collect::<Vec<_>>(), ["eth0", "eth1"]);
        let fallback = select_egress_mtu(links(&["lo", "docker0", "br-deadbeef", "veth0", "virbr1", "cni0", "flannel.1",
            "cali0", "podman0", "tailscale0", "wg0", "en0"]), &[]);
        assert_eq!(fallback.len(), 1);
        assert_eq!(fallback[0].interface, "en0");
    }

    #[test]
    fn ipv6_only_default_selects_eth0_mtu_and_ignores_virtual_routes() {
        let ipv4 = "Iface Destination Gateway Flags RefCnt Use Metric Mask\n\
                    eth1 0000000A 00000000 0001 0 0 0 000000FF";
        let ipv6 = "\
00000000000000000000000000000000 00 00000000000000000000000000000000 00 fe800000000000000000000000000001 00000001 00000000 00000000 00000003 docker0\n\
00000000000000000000000000000000 00 00000000000000000000000000000000 00 fe800000000000000000000000000001 00000002 00000000 00000000 00000003 lo\n\
00000000000000000000000000000000 00 00000000000000000000000000000000 00 fe800000000000000000000000000001 00000064 00000000 00000000 00000003 eth0";
        let defaults = linux_egress_defaults(ipv4, ipv6);
        assert_eq!(defaults, ["eth0"]);
        let selected = select_egress_mtu(
            vec![InterfaceMtu { interface: "eth1".into(), mtu: 9000 },
                 InterfaceMtu { interface: "eth0".into(), mtu: 1420 }],
            &defaults,
        );
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].interface, "eth0");
        assert_eq!(selected[0].mtu, 1420);
    }
}
