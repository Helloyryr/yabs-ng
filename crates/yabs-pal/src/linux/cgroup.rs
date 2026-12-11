use std::fs;
use std::path::{Path, PathBuf};
use yabs_core::model::MemoryInfo;

/// Linux cgroup v1 中未设置内存上限时，内核通常返回接近 i64::MAX 的页对齐大数；
/// 将 >= 1 EiB (2^60) 视为 unlimited，避免误判为有效限额。
const V1_UNLIMITED_MEM_THRESHOLD: u64 = 1u64 << 60;

#[derive(Debug, Clone, Default)]
pub struct CgroupSnapshot {
    /// 指向当前进程生效的 cpu 控制器目录（cgroup v2 路径或 v1 cpu/cpu,cpuacct 目录），供遥测热读取 cpu.stat
    pub v2_dir: Option<PathBuf>,
    pub cpu_quota_cores: Option<f64>,
    pub cpu_quota_unlimited: Option<bool>,
    pub mem_limit_bytes: Option<u64>,
    pub mem_current_bytes: Option<u64>,
    pub mem_headroom_bytes: Option<u64>,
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

/// 从 /proc/self/cgroup 解析指定 cgroup v1 控制器的相对路径 (格式: "<id>:<ctrl1,ctrl2>:<path>")
pub fn parse_proc_self_cgroup_v1(content: &str, controller: &str) -> Option<String> {
    for line in content.lines() {
        let mut parts = line.splitn(3, ':');
        let id = parts.next()?;
        let ctrls = parts.next()?;
        let path = parts.next()?;
        if id == "0" && ctrls.is_empty() {
            continue;
        }
        if ctrls.split(',').any(|c| c == controller) {
            return Some(path.trim().to_string());
        }
    }
    None
}

/// 解析 cgroup v2 cpu.max ("200000 100000" -> Some(2.0), "max 100000" -> None)
pub fn parse_cgroup_cpu_max(content: &str) -> Option<f64> {
    parse_cgroup_v2_quota(content).flatten()
}

fn parse_cgroup_v2_quota(content: &str) -> Option<Option<f64>> {
    let mut parts = content.split_whitespace();
    let quota = parts.next()?;
    let period: u64 = parts.next()?.parse().ok()?;
    if period == 0 {
        return None;
    }
    if quota == "max" {
        return Some(None);
    }
    let quota: u64 = quota.parse().ok()?;
    (quota > 0).then_some(Some(quota as f64 / period as f64))
}

/// 解析 cgroup v1 cpu.cfs_quota_us + cpu.cfs_period_us (-1 表示 unlimited)
pub fn parse_cgroup_v1_cpu_quota(quota_raw: &str, period_raw: &str) -> Option<f64> {
    let quota: i64 = quota_raw.trim().parse().ok()?;
    let period: i64 = period_raw.trim().parse().ok()?;
    if quota > 0 && period > 0 {
        Some(quota as f64 / period as f64)
    } else {
        None
    }
}

/// 解析 cgroup v1 memory.limit_in_bytes（过滤掉接近 i64::MAX 的无限制哨兵值）
pub fn parse_cgroup_v1_mem_limit(raw: &str) -> Option<u64> {
    let val: u64 = raw.trim().parse().ok()?;
    if val == 0 || val >= V1_UNLIMITED_MEM_THRESHOLD {
        None
    } else {
        Some(val)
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
    resolve_cgroup_v2_dir_from_root(Path::new("/"))
}

pub fn resolve_cgroup_v2_dir_from_root(fs_root: &Path) -> Option<PathBuf> {
    let root = fs_root.join("sys/fs/cgroup");
    if !root.join("cgroup.controllers").exists() {
        return None;
    }
    if let Ok(raw) = fs::read_to_string(fs_root.join("proc/self/cgroup")) {
        if let Some(rel) = parse_proc_self_cgroup_v2(&raw) {
            let trimmed = rel.trim_start_matches('/');
            if !trimmed.is_empty() {
                let nested = root.join(trimmed);
                if nested.is_dir() {
                    return Some(nested);
                }
            }
        }
    }
    Some(root)
}

fn resolve_cgroup_v1_controller_dir(
    fs_root: &Path,
    proc_cgroup: &str,
    controller: &str,
    mount_candidates: &[&str],
    probe_file: &str,
) -> Option<PathBuf> {
    let root = fs_root.join("sys/fs/cgroup");
    let rel = parse_proc_self_cgroup_v1(proc_cgroup, controller);

    for mount_name in mount_candidates {
        let base = root.join(mount_name);
        if !base.is_dir() {
            continue;
        }
        if let Some(ref r) = rel {
            let trimmed = r.trim_start_matches('/');
            if !trimmed.is_empty() {
                let nested = base.join(trimmed);
                if nested.join(probe_file).exists() {
                    return Some(nested);
                }
            }
        }
        // 容器内常将宿主子 cgroup 直接 bind-mount 到控制器根目录，此时直接读根目录即可
        if base.join(probe_file).exists() {
            return Some(base);
        }
    }
    None
}

fn collect_cgroup_v2_snapshot(fs_root: &Path, dir: PathBuf) -> CgroupSnapshot {
    let cg_root = fs_root.join("sys/fs/cgroup");
    let mut cpu_quota_cores: Option<f64> = None;
    let mut quota_dir = None;
    let mut unlimited_seen = false;
    let mut quota_unknown = false;
    let mut mem_limit_bytes: Option<u64> = None;
    let mut mem_headroom_bytes: Option<u64> = None;
    let mut usage_hidden = false;

    // 沿 cgroup v2 祖先链向上取最严格配额（适配 systemd slice 限额）
    let mut cursor = Some(dir.as_path());
    while let Some(curr) = cursor {
        match fs::read_to_string(curr.join("cpu.max")) {
            Ok(s) => match parse_cgroup_v2_quota(&s) {
                Some(Some(q)) => {
                    if cpu_quota_cores.is_none_or(|prev| q < prev) {
                        cpu_quota_cores = Some(q);
                        quota_dir = Some(curr.to_path_buf());
                    }
                }
                Some(None) => unlimited_seen = true,
                None => quota_unknown = true,
            },
            // The root and groups without a delegated CPU controller have no
            // cpu.max. Keep walking, since a parent may still apply a quota.
            Err(err) if err.kind() == std::io::ErrorKind::NotFound
                && (curr == cg_root || cpu_controller_not_delegated(curr)) =>
            {
                unlimited_seen = true;
            }
            _ => quota_unknown = true,
        }
        if let Ok(s) = fs::read_to_string(curr.join("memory.max")) {
            let t = s.trim();
            if t != "max" {
                if let Ok(lim) = t.parse::<u64>() {
                    mem_limit_bytes = Some(match mem_limit_bytes {
                        Some(prev) => prev.min(lim),
                        None => lim,
                    });
                    if let Some(usage) = read_u64(&curr.join("memory.current")) {
                        let remaining = lim.saturating_sub(usage);
                        mem_headroom_bytes = Some(mem_headroom_bytes.map_or(remaining, |old| old.min(remaining)));
                    } else {
                        usage_hidden = true;
                    }
                }
            }
        }
        if curr == cg_root {
            break;
        }
        cursor = curr.parent();
    }

    let mem_current_bytes = fs::read_to_string(dir.join("memory.current"))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok());

    let cpuset_effective = fs::read_to_string(dir.join("cpuset.cpus.effective"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    CgroupSnapshot {
        v2_dir: Some(quota_dir.unwrap_or(dir)),
        cpu_quota_cores,
        cpu_quota_unlimited: quota_unlimited(cpu_quota_cores, unlimited_seen, quota_unknown),
        mem_limit_bytes,
        mem_current_bytes,
        mem_headroom_bytes: if usage_hidden { None } else { mem_headroom_bytes },
        cpuset_effective,
    }
}

fn cpu_controller_not_delegated(dir: &Path) -> bool {
    let delegation = dir
        .parent()
        .and_then(|parent| fs::read_to_string(parent.join("cgroup.subtree_control")).ok())
        .or_else(|| fs::read_to_string(dir.join("cgroup.controllers")).ok());
    delegation.is_some_and(|list| !list.split_whitespace().any(|controller| controller == "cpu"))
}

fn quota_unlimited(limit: Option<f64>, unlimited_seen: bool, unknown: bool) -> Option<bool> {
    if limit.is_some() {
        Some(false)
    } else {
        (unlimited_seen && !unknown).then_some(true)
    }
}

fn collect_cgroup_v1_snapshot(fs_root: &Path) -> CgroupSnapshot {
    let mut snap = CgroupSnapshot::default();
    let proc_cg = fs::read_to_string(fs_root.join("proc/self/cgroup")).unwrap_or_default();

    if let Some(cpu_dir) = resolve_cgroup_v1_controller_dir(
        fs_root,
        &proc_cg,
        "cpu",
        &["cpu,cpuacct", "cpuacct,cpu", "cpu"],
        "cpu.cfs_quota_us",
    ) {
        let controllers = fs_root.join("sys/fs/cgroup");
        let mut unlimited_seen = false;
        let mut unknown = false;
        for path in cpu_dir.ancestors().take_while(|path| *path != controllers) {
            let quota = fs::read_to_string(path.join("cpu.cfs_quota_us")).ok();
            let period = fs::read_to_string(path.join("cpu.cfs_period_us")).ok();
            if let Some(q) = quota.as_deref().zip(period.as_deref()).and_then(|(q, p)| parse_cgroup_v1_cpu_quota(q, p)) {
                snap.cpu_quota_cores = Some(snap.cpu_quota_cores.map_or(q, |prev| prev.min(q)));
            } else if quota.as_deref().and_then(|q| q.trim().parse::<i64>().ok()).is_some_and(|q| q < 0) {
                unlimited_seen = true;
            } else {
                unknown = true;
            }
        }
        snap.cpu_quota_unlimited = quota_unlimited(snap.cpu_quota_cores, unlimited_seen, unknown);
        if cpu_dir.join("cpu.stat").exists() {
            snap.v2_dir = Some(cpu_dir);
        }
    }

    if let Some(mem_dir) = resolve_cgroup_v1_controller_dir(
        fs_root,
        &proc_cg,
        "memory",
        &["memory"],
        "memory.limit_in_bytes",
    ) {
        snap.mem_limit_bytes = fs::read_to_string(mem_dir.join("memory.limit_in_bytes"))
            .ok()
            .and_then(|s| parse_cgroup_v1_mem_limit(&s));
        snap.mem_current_bytes = fs::read_to_string(mem_dir.join("memory.usage_in_bytes"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok());
        let root = fs_root.join("sys/fs/cgroup");
        let mut usage_hidden = false;
        for path in mem_dir.ancestors().take_while(|path| *path != root) {
            let Some(limit) = fs::read_to_string(path.join("memory.limit_in_bytes"))
                .ok()
                .and_then(|raw| parse_cgroup_v1_mem_limit(&raw))
            else {
                continue;
            };
            snap.mem_limit_bytes = Some(snap.mem_limit_bytes.map_or(limit, |old| old.min(limit)));
            if let Some(usage) = read_u64(&path.join("memory.usage_in_bytes")) {
                let remaining = limit.saturating_sub(usage);
                snap.mem_headroom_bytes = Some(snap.mem_headroom_bytes.map_or(remaining, |old| old.min(remaining)));
            } else {
                usage_hidden = true;
            }
        }
        if usage_hidden {
            snap.mem_headroom_bytes = None;
        }
    }

    if let Some(cpuset_dir) = resolve_cgroup_v1_controller_dir(
        fs_root,
        &proc_cg,
        "cpuset",
        &["cpuset"],
        "cpuset.cpus",
    ) {
        let controllers = fs_root.join("sys/fs/cgroup");
        snap.cpuset_effective = cpuset_dir.ancestors().take_while(|path| *path != controllers)
            .flat_map(|path| ["cpuset.effective_cpus", "cpuset.cpus"].map(|name| path.join(name)))
            .find_map(|file| {
                let value = fs::read_to_string(file).ok()?;
                let cpus = value.trim();
                (!cpus.is_empty()).then(|| cpus.to_owned())
            });
    }

    snap
}

pub fn collect_cgroup_snapshot() -> CgroupSnapshot {
    collect_cgroup_snapshot_from_root(Path::new("/"))
}

pub fn collect_cgroup_snapshot_from_root(fs_root: &Path) -> CgroupSnapshot {
    if let Some(dir) = resolve_cgroup_v2_dir_from_root(fs_root) {
        collect_cgroup_v2_snapshot(fs_root, dir)
    } else {
        collect_cgroup_v1_snapshot(fs_root)
    }
}

pub fn collect_memory_info(cg: &CgroupSnapshot) -> MemoryInfo {
    collect_memory_info_from_root(Path::new("/"), cg)
}

pub fn collect_memory_info_from_root(fs_root: &Path, cg: &CgroupSnapshot) -> MemoryInfo {
    let meminfo = fs::read_to_string(fs_root.join("proc/meminfo")).unwrap_or_default();
    let (total_bytes, available_bytes, swap_total_bytes) = parse_proc_meminfo(&meminfo);
    let host_remaining = meminfo.lines()
        .find_map(|line| extract_meminfo_kib(line, "MemAvailable:")?.checked_mul(1024));

    let effective_available_bytes = match (host_remaining, cg.mem_headroom_bytes) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (_, None) if cg.mem_limit_bytes.is_some() => None,
        (host, group) => host.or(group),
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

fn read_u64(path: &Path) -> Option<u64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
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
    fn v2_leaf_without_cpu_controller_checks_ancestor_quotas() {
        use yabs_core::metric::{Metric, UnavailReason};

        let root = std::env::temp_dir().join(format!("yabs-cgroup-v2-fixture-{}", std::process::id()));
        let mount = root.join("sys/fs/cgroup");
        let parent = mount.join("system.slice");
        let leaf = parent.join("guest.scope");
        fs::create_dir_all(root.join("proc/self")).unwrap();
        fs::create_dir_all(&leaf).unwrap();
        fs::write(root.join("proc/self/cgroup"), "0::/system.slice/guest.scope\n").unwrap();
        fs::write(mount.join("cgroup.controllers"), "cpu memory\n").unwrap();
        fs::write(leaf.join("cgroup.controllers"), "memory\n").unwrap();
        fs::write(leaf.join("cpu.stat"), "usage_usec 12345\n").unwrap();
        fs::write(parent.join("cpu.max"), "max 100000\n").unwrap();

        let cg = collect_cgroup_snapshot_from_root(&root);
        assert_eq!(cg.cpu_quota_unlimited, Some(true));
        assert_eq!(cg.cpu_quota_cores, None);
        let layers = crate::virt::collect_with_cgroup(&root, &cg).layers.unwrap();
        assert_eq!(layers.resource_controls.cgroup_throttled_period_pct, Metric::Unavailable(UnavailReason::NoCpuQuota));
        fs::remove_file(leaf.join("cpu.stat")).unwrap();
        assert_eq!(collect_cgroup_snapshot_from_root(&root).cpu_quota_unlimited, Some(true));

        fs::write(parent.join("cpu.max"), "50000 100000\n").unwrap();
        fs::write(parent.join("cpu.stat"), "nr_periods 10\nnr_throttled 2\nthrottled_usec 700\n").unwrap();
        let cg = collect_cgroup_snapshot_from_root(&root);
        assert_eq!(cg.cpu_quota_cores, Some(0.5));
        assert_eq!(cg.cpu_quota_unlimited, Some(false));
        assert_eq!(cg.v2_dir.as_deref(), Some(parent.as_path()));
        let layers = crate::virt::collect_with_cgroup(&root, &cg).layers.unwrap();
        assert_eq!(layers.resource_controls.cgroup_throttled_period_pct, Metric::Measured(20.0));

        fs::write(parent.join("cpu.max"), "malformed\n").unwrap();
        assert_eq!(collect_cgroup_snapshot_from_root(&root).cpu_quota_unlimited, None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn parse_cgroup_v1_fields_for_rocky8_and_debian11() {
        let proc_cg = "\
11:memory:/docker/abcdef123456
6:cpuset:/
4:cpuacct,cpu:/system.slice/docker.service
1:name=systemd:/system.slice/docker.service
";
        assert_eq!(
            parse_proc_self_cgroup_v1(proc_cg, "cpu"),
            Some("/system.slice/docker.service".to_string())
        );
        assert_eq!(
            parse_proc_self_cgroup_v1(proc_cg, "memory"),
            Some("/docker/abcdef123456".to_string())
        );
        assert_eq!(parse_proc_self_cgroup_v1(proc_cg, "pids"), None);

        assert_eq!(parse_cgroup_v1_cpu_quota("150000\n", "100000\n"), Some(1.5));
        assert_eq!(parse_cgroup_v1_cpu_quota("-1\n", "100000\n"), None);

        assert_eq!(parse_cgroup_v1_mem_limit("536870912\n"), Some(536_870_912));
        // 9223372036854771712 (PAGE_ALIGNED i64::MAX) is cgroup v1 unlimited
        assert_eq!(parse_cgroup_v1_mem_limit("9223372036854771712\n"), None);
    }

    #[test]
    fn cgroup_v1_fixture_distinguishes_limits_from_unlimited_sentinels() {
        use yabs_core::metric::{Metric, UnavailReason};

        let root = std::env::temp_dir().join(format!("yabs-cgroup-v1-fixture-{}", std::process::id()));
        let cpu = root.join("sys/fs/cgroup/cpu,cpuacct/guest");
        let mem = root.join("sys/fs/cgroup/memory/guest");
        for dir in [root.join("proc/self"), cpu.clone(), mem.clone()] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(root.join("proc/self/cgroup"), "4:cpu,cpuacct:/guest\n5:memory:/guest\n").unwrap();
        fs::write(cpu.parent().unwrap().join("cpu.cfs_quota_us"), "-1\n").unwrap();
        fs::write(cpu.parent().unwrap().join("cpu.cfs_period_us"), "100000\n").unwrap();
        fs::write(cpu.join("cpu.cfs_quota_us"), "100000\n").unwrap();
        fs::write(cpu.join("cpu.cfs_period_us"), "100000\n").unwrap();
        let stat = "nr_periods 10\nnr_throttled 2\nthrottled_time 1500000\n";
        fs::write(cpu.join("cpu.stat"), stat).unwrap();
        fs::write(mem.join("memory.limit_in_bytes"), "536870912\n").unwrap();
        fs::write(mem.join("memory.usage_in_bytes"), "134217728\n").unwrap();

        let capped = collect_cgroup_snapshot_from_root(&root);
        assert_eq!(capped.cpu_quota_cores, Some(1.0));
        assert_eq!(capped.cpu_quota_unlimited, Some(false));
        assert_eq!(capped.mem_limit_bytes, Some(512 << 20));
        assert_eq!(capped.mem_headroom_bytes, Some(384 << 20));
        assert_eq!(capped.v2_dir.as_deref(), Some(cpu.as_path()));
        let capped_layers = crate::virt::collect_with_cgroup(&root, &capped).layers.unwrap();
        assert_eq!(capped_layers.resource_controls.cgroup_throttled_period_pct, Metric::Measured(20.0));
        assert_eq!(crate::telemetry::parse_cgroup_throttled_us(stat), Some(1500));

        fs::write(cpu.join("cpu.cfs_quota_us"), "-1\n").unwrap();
        fs::write(mem.join("memory.limit_in_bytes"), "9223372036854771712\n").unwrap();
        let unlimited = collect_cgroup_snapshot_from_root(&root);
        assert_eq!(unlimited.cpu_quota_cores, None);
        assert_eq!(unlimited.cpu_quota_unlimited, Some(true));
        assert_eq!(unlimited.mem_limit_bytes, None);
        let unlimited_layers = crate::virt::collect_with_cgroup(&root, &unlimited).layers.unwrap();
        assert_eq!(unlimited_layers.resource_controls.cgroup_throttled_period_pct,
            Metric::Unavailable(UnavailReason::NoCpuQuota));
        fs::remove_dir_all(root).unwrap();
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
