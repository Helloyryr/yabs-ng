use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use yabs_core::bench_model::FullRunReport;
use yabs_core::model::SystemFingerprint;

/// 保留归属网段语义，隐藏具体主机位：IPv4 -> /24，IPv6 -> /48
pub fn redact_ip(raw: &str) -> String {
    match raw.trim().parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => {
            let [a, b, c, _] = v4.octets();
            format!("{}/24 (redacted)", Ipv4Addr::new(a, b, c, 0))
        }
        Ok(IpAddr::V6(v6)) => {
            let s = v6.segments();
            format!("{}/48 (redacted)", Ipv6Addr::new(s[0], s[1], s[2], 0, 0, 0, 0, 0))
        }
        Err(_) => "[REDACTED_IP]".to_string(),
    }
}

pub fn looks_like_uuid(raw: &str) -> bool {
    let b = raw.trim().as_bytes();
    if b.len() != 36 {
        return false;
    }
    for (i, &ch) in b.iter().enumerate() {
        let is_dash = matches!(i, 8 | 13 | 18 | 23);
        if is_dash {
            if ch != b'-' {
                return false;
            }
        } else if !ch.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

pub fn redact_identifier(raw: &str, label: &str) -> String {
    if looks_like_uuid(raw) {
        "[REDACTED_UUID]".to_string()
    } else {
        format!("[REDACTED_{label}]")
    }
}

/// 若 cgroup 路径中包含长十六进制容器 ID 或租户标识，仅保留层级语义并脱敏敏感段
pub fn redact_cgroup_path(path: &str) -> String {
    if path == "/sys/fs/cgroup" {
        return path.to_string();
    }
    let parts: Vec<String> = path
        .split('/')
        .map(|seg| {
            let hex_len = seg.chars().filter(|c| c.is_ascii_hexdigit()).count();
            if seg.len() >= 16 && hex_len * 2 >= seg.len() {
                "[REDACTED_ID]".to_string()
            } else {
                seg.to_string()
            }
        })
        .collect();
    parts.join("/")
}

pub fn redact_system_fingerprint(fp: &mut SystemFingerprint) {
    fp.host.hostname = "[REDACTED_HOST]".to_string();
    fp.host.primary_ip = fp.host.primary_ip.as_deref().map(redact_ip);
    fp.host.secondary_ip = fp.host.secondary_ip.as_deref().map(redact_ip);
    fp.host.product_uuid = fp
        .host
        .product_uuid
        .as_deref()
        .map(|v| redact_identifier(v, "UUID"));
    fp.host.bios_serial = fp
        .host
        .bios_serial
        .as_deref()
        .map(|v| redact_identifier(v, "SERIAL"));
    fp.cgroup_v2_path = fp.cgroup_v2_path.as_deref().map(redact_cgroup_path);
}

pub fn redact_full_report(report: &mut FullRunReport) {
    report.envelope.redacted = true;
    redact_system_fingerprint(&mut report.system);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_ipv4_and_ipv6_preserving_prefix() {
        assert_eq!(redact_ip("203.0.113.42"), "203.0.113.0/24 (redacted)");
        assert_eq!(
            redact_ip("2001:db8:abcd:1234::99"),
            "2001:db8:abcd::/48 (redacted)"
        );
        assert_eq!(redact_ip("not-an-ip"), "[REDACTED_IP]");
    }

    #[test]
    fn redacts_uuid_serial_and_container_cgroup() {
        assert_eq!(
            redact_identifier("550e8400-e29b-41d4-a716-446655440000", "SERIAL"),
            "[REDACTED_UUID]"
        );
        assert_eq!(
            redact_identifier("SN-99887766", "SERIAL"),
            "[REDACTED_SERIAL]"
        );
        assert_eq!(
            redact_cgroup_path("/sys/fs/cgroup/system.slice/docker-a1b2c3d4e5f60718293a.scope"),
            "/sys/fs/cgroup/system.slice/[REDACTED_ID]"
        );
    }
}
