use std::io;
use std::net::IpAddr;
use std::path::Path;
use yabs_core::bench_model::{InterfaceMtu, LocalNetworkStack};
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::model::HostIdentity;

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

#[cfg(not(target_os = "macos"))]
fn active_mtu() -> Metric<Vec<InterfaceMtu>> {
    if !cfg!(target_os = "linux") {
        return Metric::Unavailable(UnavailReason::UnsupportedPlatform);
    }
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
    links.sort_by(|a, b| a.interface.cmp(&b.interface));
    Metric::Measured(links)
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
    links.sort_by(|a, b| a.interface.cmp(&b.interface));
    Metric::Measured(links)
}
