use yabs_core::model::{PreflightPlan, SystemFingerprint};

pub const LOW_MEM_THRESHOLD_BYTES: u64 = 1536 * 1024 * 1024; // 1.5 GiB
const MIN_DISK_BYTES_STD: u64 = 2 * 1024 * 1024 * 1024;      // 2.0 GiB
const MIN_DISK_BYTES_LITE: u64 = 512 * 1024 * 1024;          // 512 MiB

/// 启动前智能资源感知：结合 MemAvailable 与 cgroup 剩余配额自动优雅降级，防止 OOM 跑死机器
pub fn build_preflight_plan(fp: &SystemFingerprint) -> PreflightPlan {
    let mut threads = fp.cpu.available_cpus.len().max(1);
    if let Some(quota) = fp.cgroup_cpu_quota {
        let quota_threads = quota.ceil().max(1.0) as usize;
        threads = threads.min(quota_threads);
    }

    let is_edge_arch = matches!(fp.arch.as_str(), "aarch64" | "arm" | "riscv64");
    let mut plan = PreflightPlan {
        cpu_engine: "native_full".to_string(),
        cpu_threads: threads,
        disk_test_size_mb: if is_edge_arch { 512 } else { 2048 },
        disk_iodepth: 64,
        skip_disk: false,
        degraded: false,
        notes: Vec::new(),
    };

    // 内存 / cgroup 配额低于 1.5 GiB 时自动切换轻量模式
    if fp.memory.effective_available_bytes > 0
        && fp.memory.effective_available_bytes < LOW_MEM_THRESHOLD_BYTES
    {
        plan.degraded = true;
        plan.cpu_engine = "native_lite".to_string();
        if plan.cpu_threads > 2 {
            plan.cpu_threads = (plan.cpu_threads / 2).max(1);
        }
        plan.disk_test_size_mb = 256;
        plan.disk_iodepth = 16;
        plan.notes.push(format!(
            "Effective available RAM/cgroup quota ({} MiB) < 1536 MiB; degraded to lite mode (threads={}, disk={} MiB)",
            fp.memory.effective_available_bytes / (1024 * 1024),
            plan.cpu_threads,
            plan.disk_test_size_mb
        ));
    }

    // 磁盘可用空间防护
    let min_disk = if plan.degraded || is_edge_arch {
        MIN_DISK_BYTES_LITE
    } else {
        MIN_DISK_BYTES_STD
    };
    if fp.storage.workdir_avail_bytes > 0 && fp.storage.workdir_avail_bytes < min_disk {
        plan.skip_disk = true;
        plan.notes.push(format!(
            "Available disk space ({} MiB) < {} MiB; skipping disk benchmark",
            fp.storage.workdir_avail_bytes / (1024 * 1024),
            min_disk / (1024 * 1024)
        ));
    }

    // ZFS spa_asize_inflation 空间膨胀预警
    if let Some(min_gb) = fp.storage.zfs_recommended_min_gb {
        let avail_gb = fp.storage.workdir_avail_bytes / (1024 * 1024 * 1024);
        if avail_gb < min_gb {
            plan.notes.push(format!(
                "ZFS detected with free space ({avail_gb} GiB) below spa_asize_inflation threshold ({min_gb} GiB); disk scores may be inaccurate"
            ));
        }
    }

    plan
}
