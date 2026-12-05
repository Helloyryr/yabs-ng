use std::fs;
use std::path::PathBuf;
use yabs_core::model::MemoryInfo;

#[derive(Debug, Clone, Default)]
pub struct CgroupSnapshot {
    pub v2_dir: Option<PathBuf>,
    pub cpu_quota_cores: Option<f64>,
    pub mem_limit_bytes: Option<u64>,
    pub mem_current_bytes: Option<u64>,
    pub cpuset_effective: Option<String>,
}

/// 从 /proc/self/cgroup 解析进程所属 cgroup v2 相对路径 (格式: "0::/some/slice")
pub fn parse_proc_self_cgroup_v2(content: &str) -> Option<String> {
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("0::") {
            return Some(rest.trim().to_string());
        }
    }
    None
}

/// 解析 cgroup v2 cpu.max ("200000 100000" -> Some(2.0), "max 100000" -> None)
pub fn parse_cgroup_cpu_max(content: &str) -> Option<f64> {
    let mut parts = content.split_whitespace();
    let quota_str = parts.next()?;
    if quota_str == "max" {
        return None;
    }
    let quota: f64 = quota_str.parse().ok()?;
    let period: f64 = parts.next()?.parse().ok()?;
    if period > 0.0 && quota > 0.0 {
        Some((quota / period * 100.0).round() / 100.0)
    } else {
        None
    }
}

/// 解析 /proc/meminfo 中的 MemTotal / MemAvailable / SwapTotal（单位转字节）
pub fn parse_proc_meminfo(content: &str) -> (u64, u64, u64) {
    let (mut total, mut avail, mut swap) = (0u64, 0u64, 0u64);
    for line in content.lines() {
        if let Some(v) = extract_meminfo_kib(line, "MemTotal:") {
            total = v * 1024;
        } else if let Some(v) = extract_meminfo_kib(line, "MemAvailable:") {
            avail = v * 1024;
        } else if let Some(v) = extract_meminfo_kib(line, "SwapTotal:") {
            swap = v * 1024;
        }
    }
    (total, avail, swap)
}

fn extract_meminfo_kib(line: &str, prefix: &str) -> Option<u64> {
    line.strip_prefix(prefix)?
        .split_whitespace()
        .next()?
        .parse::<u64>()
        .ok()
}

pub fn resolve_cgroup_v2_dir() -> Option<PathBuf> {
    let root = PathBuf::from("/sys/fs/cgroup");
    if !root.join("cgroup.controllers").exists() {
        return None;
    }
    if let Ok(raw) = fs::read_to_string("/proc/self/cgroup") {
        if let Some(rel) = parse_proc_self_cgroup_v2(&raw) {
            let trimmed = rel.trim_start_matches('/');
            if !trimmed.is_empty() {
                let nested = root.join(trimmed);
                if nested.join("cpu.stat").exists() {
                    return Some(nested);
                }
            }
        }
    }
    Some(root)
}

pub fn collect_cgroup_snapshot() -> CgroupSnapshot {
    let mut snap = CgroupSnapshot::default();
    let Some(dir) = resolve_cgroup_v2_dir() else {
        return snap;
    };

    snap.cpu_quota_cores = fs::read_to_string(dir.join("cpu.max"))
        .ok()
        .and_then(|s| parse_cgroup_cpu_max(&s));

    snap.mem_limit_bytes = fs::read_to_string(dir.join("memory.max"))
        .ok()
        .and_then(|s| {
            let t = s.trim();
            if t == "max" {
                None
            } else {
                t.parse::<u64>().ok()
            }
        });

    snap.mem_current_bytes = fs::read_to_string(dir.join("memory.current"))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok());

    snap.cpuset_effective = fs::read_to_string(dir.join("cpuset.cpus.effective"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    snap.v2_dir = Some(dir);
    snap
}

pub fn collect_memory_info(cg: &CgroupSnapshot) -> MemoryInfo {
    let (total_bytes, available_bytes, swap_total_bytes) = fs::read_to_string("/proc/meminfo")
        .map(|c| parse_proc_meminfo(&c))
        .unwrap_or((0, 0, 0));

    let cg_remaining = match (cg.mem_limit_bytes, cg.mem_current_bytes) {
        (Some(lim), Some(cur)) => Some(lim.saturating_sub(cur)),
        (Some(lim), None) => Some(lim),
        _ => None,
    };

    let effective_available_bytes = match (available_bytes, cg_remaining) {
        (0, Some(r)) => r,
        (a, Some(r)) => a.min(r),
        (a, None) => a,
    };

    MemoryInfo {
        total_bytes,
        available_bytes,
        swap_total_bytes,
        cgroup_limit_bytes: cg.mem_limit_bytes,
        cgroup_current_bytes: cg.mem_current_bytes,
        effective_available_bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_cgroup_fields() {
        assert_eq!(parse_cgroup_cpu_max("250000 100000\n"), Some(2.5));
        assert_eq!(parse_cgroup_cpu_max("max 100000\n"), None);
        assert_eq!(
            parse_proc_self_cgroup_v2("0::/system.slice/docker.service\n"),
            Some("/system.slice/docker.service".to_string())
        );
    }

    #[test]
    fn parse_meminfo_values() {
        let sample = "MemTotal:       4096000 kB\nMemFree:        100000 kB\nMemAvailable:   2048000 kB\nSwapTotal:      1048576 kB\n";
        let (t, a, s) = parse_proc_meminfo(sample);
        assert_eq!(t, 4096000 * 1024);
        assert_eq!(a, 2048000 * 1024);
        assert_eq!(s, 1048576 * 1024);
    }
}
