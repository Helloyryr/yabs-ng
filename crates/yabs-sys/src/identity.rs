use sha2::{Digest, Sha256};
use std::ffi::CStr;
use std::fs::File;
use std::io::Read;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn to_hex(bytes: &[u8]) -> String {
    const LUT: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(LUT[(b >> 4) as usize] as char);
        out.push(LUT[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn sha256_bytes(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    to_hex(&hasher.finalize())
}

/// 运行时对自身可执行文件做流式 SHA256，证明本次测试所用的工具身份
pub fn self_binary_sha256() -> String {
    let path = match std::env::current_exe() {
        Ok(p) => p,
        Err(_) => return "unavailable".to_string(),
    };
    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(_) => return "unavailable".to_string(),
    };
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65_536];
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buf[..n]),
            Err(_) => return "unavailable".to_string(),
        }
    }
    to_hex(&hasher.finalize())
}

#[cfg(unix)]
pub fn kernel_release() -> String {
    // SAFETY: utsname is a plain C struct safe to zero-initialize and pass to uname(2)
    unsafe {
        let mut uts: libc::utsname = std::mem::zeroed();
        if libc::uname(&mut uts) == 0 {
            return CStr::from_ptr(uts.release.as_ptr())
                .to_string_lossy()
                .into_owned();
        }
    }
    "unknown".to_string()
}

#[cfg(not(unix))]
pub fn kernel_release() -> String {
    "unknown".to_string()
}

pub fn utc_now_rfc3339() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    unix_secs_to_rfc3339(secs)
}

/// 零外部依赖的 RFC-3339 UTC 格式化（Howard Hinnant civil-from-days 算法）
pub fn unix_secs_to_rfc3339(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}Z")
}


/// 纯本地采集主机标识（绝不发起任何外网请求），供 yabs-privacy 默认脱敏或审计使用
pub fn collect_host_identity() -> yabs_core::model::HostIdentity {
    let hostname = read_hostname();
    let primary_ip = detect_local_route_ip();
    let product_uuid = read_trimmed("/sys/class/dmi/id/product_uuid");
    let bios_serial = read_trimmed("/sys/class/dmi/id/product_serial")
        .or_else(|| read_trimmed("/sys/class/dmi/id/board_serial"));

    yabs_core::model::HostIdentity {
        hostname,
        primary_ip,
        product_uuid,
        bios_serial,
    }
}

fn read_trimmed(path: &str) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(unix)]
fn read_hostname() -> String {
    let mut buf = [0u8; 256];
    // SAFETY: gethostname writes at most buf.len() bytes into buf
    unsafe {
        if libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) == 0 {
            buf[255] = 0;
            return CStr::from_ptr(buf.as_ptr() as *const libc::c_char)
                .to_string_lossy()
                .into_owned();
        }
    }
    read_trimmed("/etc/hostname").unwrap_or_else(|| "unknown-host".to_string())
}

#[cfg(not(unix))]
fn read_hostname() -> String {
    "unknown-host".to_string()
}

/// 仅通过内核路由表查询默认出站网卡 IP（UDP connect 不发送任何网络数据包，离线安全；支持纯 IPv6-only 回退）
fn detect_local_route_ip() -> Option<String> {
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("192.0.2.1:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                return Some(addr.ip().to_string());
            }
        }
    }
    if let Ok(sock) = std::net::UdpSocket::bind("[::]:0") {
        if sock.connect("[2001:db8::1]:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                return Some(addr.ip().to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc3339_known_epochs() {
        assert_eq!(unix_secs_to_rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(unix_secs_to_rfc3339(1_767_225_600), "2026-01-01T00:00:00Z");
    }

    #[test]
    fn self_hash_is_valid_sha256_hex() {
        let h = self_binary_sha256();
        assert_eq!(h.len(), 64);
        assert!(h.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
