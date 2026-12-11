use yabs_core::model::{PreflightPlan, SystemFingerprint};

const LITE_MEM_THRESHOLD_MIB: u64 = 1536;
const MIN_DISK_AVAIL_MIB: u64 = 96;

/// 严格按可用内存 / cgroup 限额与磁盘剩余空间生成执行计划（不按 CPU 架构一刀切降级 ARM64）
pub fn build_preflight_plan(fp: &SystemFingerprint) -> PreflightPlan {
    let mut notes = Vec::new();
    let mut degraded = false;

    let mut cpu_threads = fp.cpu.available_cpus.len().max(1);
    if let Some(quota) = fp.cgroup_cpu_quota {
        if quota > 0.0 {
            let quota_threads = quota.ceil().max(1.0) as usize;
            cpu_threads = cpu_threads.min(quota_threads);
        }
    }

    let eff_mem_mib = fp
        .memory
        .effective_available_bytes
        .map(|bytes| bytes / (1024 * 1024));
    let avail_disk_mib = fp.storage.workdir_avail_bytes / (1024 * 1024);
    // Darwin supplies a free-page floor. Reserve for the 1 MiB private CPU
    // scratchpads and runtime overhead without applying the Linux MemAvailable threshold.
    let darwin = fp.os.as_deref() == Some("macos");
    let lite_threshold = if darwin {
        (cpu_threads as u64).saturating_mul(4).max(64)
    } else {
        LITE_MEM_THRESHOLD_MIB
    };

    let (cpu_engine, mut disk_test_size_mb, disk_iodepth) = if let Some(eff_mem_mib) =
        eff_mem_mib.filter(|&mib| mib < lite_threshold)
    {
        degraded = true;
        let disk_mb = 256u64;
        if cpu_threads > 2 {
            cpu_threads = 2;
            let threshold = if darwin {
                format!("{lite_threshold} MiB")
            } else {
                "1.5 GiB".into()
            };
            notes.push(format!(
                "Low RAM ({eff_mem_mib} MiB < {threshold}) limits CPU workers to {cpu_threads}"
            ));
        }
        ("native_lite".to_string(), disk_mb, 16usize)
    } else {
        // 内存充裕（>= 1.5 GiB 或非 Linux 开发环境返回 0）：统一按 2048 MiB / QD=32 规划，不受 aarch64 歧视
        let target_mb = if darwin || eff_mem_mib.is_none_or(|mib| mib >= 2048) {
            2048u64
        } else {
            1024u64
        };
        ("native_full".to_string(), target_mb, 32usize)
    };

    // 根据工作目录实际可用空间自动收缩或跳过磁盘压测，防止打满根分区
    let mut skip_disk = avail_disk_mib == 0;
    if avail_disk_mib > 0 {
        let required_with_headroom = disk_test_size_mb.saturating_add(128);
        if avail_disk_mib < MIN_DISK_AVAIL_MIB {
            skip_disk = true;
            degraded = true;
            notes.push(format!(
                "Low disk space ({avail_disk_mib} MiB < {MIN_DISK_AVAIL_MIB} MiB) -> skipping disk test"
            ));
        } else if avail_disk_mib < required_with_headroom {
            let shrunk = avail_disk_mib.saturating_sub(128).min(avail_disk_mib / 2).min(disk_test_size_mb);
            notes.push(format!(
                "Limited disk space ({avail_disk_mib} MiB available) may reduce the disk workload"
            ));
            disk_test_size_mb = shrunk;
        }
    }

    if fp.storage.zfs_detected {
        if let Some(min_gb) = fp.storage.zfs_recommended_min_gb {
            let avail_gb = fp.storage.workdir_avail_bytes / (1024 * 1024 * 1024);
            if avail_gb < min_gb {
                notes.push(format!(
                    "ZFS free space ({avail_gb} GiB < {min_gb} GiB) -> disk scores may vary"
                ));
            }
        }
    }

    PreflightPlan {
        cpu_engine,
        cpu_threads,
        disk_test_size_mb,
        disk_iodepth,
        skip_disk,
        degraded,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yabs_core::model::{CpuInfo, HostIdentity, MemoryInfo, StorageInfo, VirtInfo};

    fn mock_fp(
        arch: &str,
        cores: usize,
        eff_mem_gib: u64,
        free_disk_gib: u64,
    ) -> SystemFingerprint {
        SystemFingerprint {
            host: HostIdentity::default(),
            distro: "Ubuntu 24.04 LTS".to_string(),
            os: None,
            kernel_release: "6.8.0".to_string(),
            clocksource: Default::default(),
            arch: arch.to_string(),
            uptime_secs: 3600,
            cpu: CpuInfo {
                model_name: "Test CPU".to_string(),
                logical_cores: cores,
                available_cpus: (0..cores).collect(),
                physical_cores: None,
                topology: None,
                max_freq_mhz: Some(3000),
                scaling_governor: "performance".to_string(),
                aes_supported: true,
                virt_extensions: false,
                avx2_supported: arch == "x86_64",
                avx512_supported: false,
                neon_supported: false,
                sve_supported: false,
                crc32_supported: false,
                numa_nodes: vec![0],
                mitigations_summary: "0 vuln".to_string(),
                mitigations_hash: "sha256:0000".to_string(),
                mitigations: Vec::new(),
            },
            memory: MemoryInfo {
                total_bytes: eff_mem_gib * 1024 * 1024 * 1024,
                available_bytes: eff_mem_gib * 1024 * 1024 * 1024,
                swap_total_bytes: 0,
                cgroup_limit_bytes: None,
                cgroup_current_bytes: None,
                effective_available_bytes: Some(eff_mem_gib * 1024 * 1024 * 1024),
            },
            storage: StorageInfo {
                total_local_disk_bytes: 50 * 1024 * 1024 * 1024,
                workdir_avail_bytes: free_disk_gib * 1024 * 1024 * 1024,
                zfs_detected: false,
                zfs_recommended_min_gb: None,
            },
            virt: VirtInfo {
                hypervisor: "KVM".to_string(),
                is_container: false,
                virtio_balloon_present: false,
                ksm_enabled: false,
                oversell_signals: Vec::new(),
                layers: None,
            },
            cgroup_cpu_quota: None,
            cgroup_v2_path: None,
        }
    }

    #[test]
    fn darwin_free_page_floor_only_limits_workers_for_small_budgets() {
        let mut fp = mock_fp("aarch64", 12, 24, 10);
        fp.os = Some("macos".into());
        fp.memory.effective_available_bytes = Some(300 * 1024 * 1024);
        assert_eq!(build_preflight_plan(&fp).cpu_threads, 12);
        fp.memory.effective_available_bytes = Some(20 * 1024 * 1024);
        assert_eq!(build_preflight_plan(&fp).cpu_threads, 2);
    }

    #[test]
    fn high_ram_arm64_server_gets_full_disk_size_and_qd32() {
        let fp = mock_fp("aarch64", 8, 16, 40);
        let plan = build_preflight_plan(&fp);
        assert_eq!(plan.cpu_engine, "native_full");
        assert_eq!(plan.disk_test_size_mb, 2048);
        assert_eq!(plan.disk_iodepth, 32);
        assert!(!plan.degraded);
    }

    #[test]
    fn low_ram_vps_degrades_gracefully_regardless_of_arch() {
        let fp = mock_fp("x86_64", 4, 1, 20);
        let plan = build_preflight_plan(&fp);
        assert_eq!(plan.cpu_engine, "native_lite");
        assert_eq!(plan.disk_test_size_mb, 256);
        assert_eq!(plan.disk_iodepth, 16);
        assert_eq!(plan.cpu_threads, 2);
        assert!(plan.degraded);
        assert_eq!(
            plan.notes,
            ["Low RAM (1024 MiB < 1.5 GiB) limits CPU workers to 2"]
        );
    }

    #[test]
    fn low_ram_does_not_claim_to_reduce_workers_already_at_the_limit() {
        let mut fp = mock_fp("x86_64", 1, 1, 20);
        fp.memory.effective_available_bytes = Some(256 << 20);
        let plan = build_preflight_plan(&fp);
        assert_eq!(plan.cpu_threads, 1);
        assert_eq!(plan.disk_test_size_mb, 256);
        assert!(plan.degraded);
        assert!(plan.notes.is_empty());

        fp.cpu.available_cpus = vec![0, 1, 2, 3];
        fp.cgroup_cpu_quota = Some(1.0);
        let plan = build_preflight_plan(&fp);
        assert_eq!(plan.cpu_threads, 1);
        assert!(plan.notes.iter().all(|note| !note.contains("Low RAM")));
    }
}
