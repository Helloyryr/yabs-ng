use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use yabs_sys::cgroup::{collect_cgroup_snapshot_from_root, collect_memory_info_from_root};
use yabs_sys::cpu::collect_cpu_info_from_root;
use yabs_sys::virt::collect_virt_info_from_root;

static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempRoot {
    dir: PathBuf,
}

impl TempRoot {
    fn new(tag: &str) -> Self {
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "yabs-sys-fixture-{tag}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp root");
        Self { dir }
    }

    fn path(&self) -> &Path {
        &self.dir
    }

    fn write(&self, rel: &str, content: &str) {
        let p = self.dir.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(&p, content).expect("write fixture file");
    }

    fn mkdir(&self, rel: &str) {
        fs::create_dir_all(self.dir.join(rel)).expect("create fixture dir");
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn cgroup_v2_nested_slice_inherits_strictest_ancestor_and_non_cpu0_cpuset() {
    let root = TempRoot::new("cgv2");
    root.write("sys/fs/cgroup/cgroup.controllers", "cpu memory cpuset io\n");
    root.write("proc/self/cgroup", "0::/system.slice/yabs.service\n");

    // 祖先 slice 比当前子 cgroup 更严格（2.0 vCPU / 4 GiB），验证向上合并取最小值
    root.write("sys/fs/cgroup/system.slice/cpu.max", "200000 100000\n");
    root.write("sys/fs/cgroup/system.slice/memory.max", "4294967296\n");
    root.write(
        "sys/fs/cgroup/system.slice/yabs.service/cpu.max",
        "400000 100000\n",
    );
    root.write("sys/fs/cgroup/system.slice/yabs.service/memory.max", "max\n");
    root.write(
        "sys/fs/cgroup/system.slice/yabs.service/memory.current",
        "1073741824\n",
    );
    root.write(
        "sys/fs/cgroup/system.slice/yabs.service/cpuset.cpus.effective",
        "2-5\n",
    );
    root.write(
        "sys/fs/cgroup/system.slice/yabs.service/cpu.stat",
        "usage_usec 1000\nnr_throttled 0\nthrottled_usec 0\n",
    );

    root.write(
        "proc/meminfo",
        "MemTotal:       16777216 kB\nMemAvailable:   12582912 kB\nSwapTotal:             0 kB\n",
    );

    let mut cpuinfo = String::new();
    for i in 0..8 {
        cpuinfo.push_str(&format!(
            "processor\t: {i}\nmodel name\t: AMD EPYC 9V45 96-Core Processor\nflags\t\t: fpu aes avx2 avx512f\n\n"
        ));
    }
    root.write("proc/cpuinfo", &cpuinfo);
    // cpuset 从 cpu2 开始，验证 cpufreq 读取 cpu2 而非硬编码 cpu0
    root.write(
        "sys/devices/system/cpu/cpu2/cpufreq/cpuinfo_max_freq",
        "3700000\n",
    );
    root.write(
        "sys/devices/system/cpu/cpu2/cpufreq/scaling_governor",
        "schedutil\n",
    );
    root.write("sys/devices/system/node/online", "0-1\n");
    root.write(
        "sys/devices/system/cpu/vulnerabilities/meltdown",
        "Not affected\n",
    );
    root.write(
        "sys/devices/system/cpu/vulnerabilities/spectre_v2",
        "Mitigation: Enhanced / Automatic IBRS\n",
    );
    root.write(
        "sys/devices/system/cpu/vulnerabilities/retbleed",
        "Vulnerable\n",
    );

    let cg = collect_cgroup_snapshot_from_root(root.path());
    assert_eq!(cg.cpu_quota_cores, Some(2.0));
    assert_eq!(cg.mem_limit_bytes, Some(4 * 1024 * 1024 * 1024));
    assert_eq!(cg.mem_current_bytes, Some(1024 * 1024 * 1024));
    assert_eq!(cg.cpuset_effective.as_deref(), Some("2-5"));

    let mem = collect_memory_info_from_root(root.path(), &cg);
    assert_eq!(mem.effective_available_bytes, 3 * 1024 * 1024 * 1024);

    let cpu = collect_cpu_info_from_root(root.path(), "x86_64", cg.cpuset_effective.as_deref());
    assert_eq!(cpu.model_name, "AMD EPYC 9V45 96-Core Processor");
    assert_eq!(cpu.logical_cores, 8);
    assert_eq!(cpu.available_cpus, vec![2, 3, 4, 5]);
    assert_eq!(cpu.max_freq_mhz, Some(3700));
    assert_eq!(cpu.scaling_governor, "schedutil");
    assert_eq!(cpu.numa_nodes, vec![0, 1]);
    assert!(cpu.aes_supported && cpu.avx2_supported && cpu.avx512_supported);
    assert_eq!(cpu.mitigations_summary, "1 mitigated, 1 vuln [retbleed]");
    assert!(cpu.mitigations_hash.starts_with("sha256:"));
}

#[test]
fn cgroup_v1_container_bind_mount_and_unlimited_mem_sentinel() {
    let root = TempRoot::new("cgv1");
    // 不写 cgroup.controllers，走 cgroup v1 探测分支
    root.write(
        "proc/self/cgroup",
        "5:cpu,cpuacct:/docker/deadbeef\n4:memory:/docker/deadbeef\n2:cpuset:/docker/deadbeef\n",
    );
    // 模拟容器将控制器直接 bind-mount 到控制器根目录（不存在 /docker/deadbeef 子目录）
    root.write("sys/fs/cgroup/cpu,cpuacct/cpu.cfs_quota_us", "150000\n");
    root.write("sys/fs/cgroup/cpu,cpuacct/cpu.cfs_period_us", "100000\n");
    root.write("sys/fs/cgroup/cpu,cpuacct/cpu.stat", "nr_throttled 3\n");
    root.write(
        "sys/fs/cgroup/memory/memory.limit_in_bytes",
        "9223372036854771712\n",
    );
    root.write(
        "sys/fs/cgroup/memory/memory.usage_in_bytes",
        "536870912\n",
    );
    root.write("sys/fs/cgroup/cpuset/cpuset.cpus", "4,6-7\n");
    root.write(
        "proc/meminfo",
        "MemTotal:        8388608 kB\nMemAvailable:    6291456 kB\nSwapTotal:             0 kB\n",
    );

    let cg = collect_cgroup_snapshot_from_root(root.path());
    assert_eq!(cg.cpu_quota_cores, Some(1.5));
    assert_eq!(cg.mem_limit_bytes, None);
    assert_eq!(cg.cpuset_effective.as_deref(), Some("4,6-7"));
    assert_eq!(
        cg.v2_dir.as_deref(),
        Some(root.path().join("sys/fs/cgroup/cpu,cpuacct").as_path())
    );

    let mem = collect_memory_info_from_root(root.path(), &cg);
    assert_eq!(mem.effective_available_bytes, 6 * 1024 * 1024 * 1024);
}

#[test]
fn cpu_topology_respects_process_affinity_and_shared_smt_siblings() {
    let root = TempRoot::new("cpu-topology");
    root.write("proc/self/status", "Cpus_allowed_list:\t2-5\n");
    for (cpu, siblings) in [(2, "2,4"), (3, "3,5"), (4, "2,4"), (5, "3,5")] {
        root.write(
            &format!("sys/devices/system/cpu/cpu{cpu}/topology/thread_siblings_list"),
            siblings,
        );
    }
    let cpu = collect_cpu_info_from_root(root.path(), "x86_64", Some("0-7"));
    assert_eq!(cpu.available_cpus, vec![2, 3, 4, 5]);
    assert_eq!(cpu.physical_cores, Some(2));
}

#[test]
fn arm64_midr_cpu_device_tree_virt_and_oversell_signals() {
    let root = TempRoot::new("arm64");
    let mut cpuinfo = String::new();
    for i in 0..4 {
        cpuinfo.push_str(&format!(
            "processor\t: {i}\nFeatures\t: fp asimd evtstrm aes pmull crc32 sve\nCPU implementer\t: 0x41\nCPU part\t: 0xd49\n\n"
        ));
    }
    root.write("proc/cpuinfo", &cpuinfo);
    root.write("sys/devices/system/cpu/online", "0-3\n");
    root.write(
        "proc/device-tree/compatible",
        "linux,dummy-virt\0qemu,virt\0",
    );
    root.mkdir("sys/bus/virtio/drivers/virtio_balloon");
    root.write("sys/kernel/mm/ksm/run", "1\n");

    let cpu = collect_cpu_info_from_root(root.path(), "aarch64", None);
    assert_eq!(cpu.model_name, "ARM Neoverse N2 (Hetzner CAX / Cobalt)");
    assert_eq!(cpu.logical_cores, 4);
    assert!(cpu.aes_supported && cpu.neon_supported && cpu.sve_supported && cpu.crc32_supported);
    assert!(!cpu.avx2_supported && !cpu.avx512_supported);

    let virt = collect_virt_info_from_root(root.path());
    assert_eq!(virt.hypervisor, "KVM/ARM-Virt");
    assert!(!virt.is_container);
    assert!(virt.virtio_balloon_present);
    assert!(virt.ksm_enabled);
    assert_eq!(
        virt.oversell_signals,
        vec!["virtio_balloon active", "KSM enabled"]
    );
}

#[test]
fn openvz_lxc_and_docker_container_detection_fixtures() {
    let ovz = TempRoot::new("openvz");
    ovz.write("proc/user_beancounters", "Version: 2.5\n");
    let v_ovz = collect_virt_info_from_root(ovz.path());
    assert_eq!(v_ovz.hypervisor, "OpenVZ");
    assert!(v_ovz.is_container);

    let lxc = TempRoot::new("lxc");
    lxc.write("proc/1/environ", "PATH=/usr/bin\0container=lxc\0");
    let v_lxc = collect_virt_info_from_root(lxc.path());
    assert_eq!(v_lxc.hypervisor, "Container");
    assert!(v_lxc.is_container);

    let docker = TempRoot::new("docker");
    docker.write(".dockerenv", "");
    let v_doc = collect_virt_info_from_root(docker.path());
    assert_eq!(v_doc.hypervisor, "Container");
    assert!(v_doc.is_container);
}

#[test]
fn unprivileged_missing_dmi_and_empty_root_fall_back_gracefully() {
    let vm = TempRoot::new("unpriv-vm");
    vm.write(
        "proc/cpuinfo",
        "processor\t: 0\nmodel name\t: Common KVM processor\nflags\t\t: fpu aes hypervisor\n",
    );
    let v_vm = collect_virt_info_from_root(vm.path());
    assert_eq!(v_vm.hypervisor, "VM (unprivileged DMI)");
    assert!(!v_vm.is_container);

    let empty = TempRoot::new("empty");
    let cg = collect_cgroup_snapshot_from_root(empty.path());
    assert!(cg.v2_dir.is_none());
    assert!(cg.cpu_quota_cores.is_none());
    assert!(cg.mem_limit_bytes.is_none());

    let mem = collect_memory_info_from_root(empty.path(), &cg);
    assert_eq!(mem.total_bytes, 0);
    assert_eq!(mem.effective_available_bytes, 0);

    let cpu = collect_cpu_info_from_root(empty.path(), "x86_64", None);
    assert_eq!(cpu.scaling_governor, "unknown");
    assert_eq!(cpu.mitigations_summary, "unavailable");
    assert_eq!(cpu.mitigations_hash, "unavailable");
    assert_eq!(cpu.numa_nodes, vec![0]);

    let v_empty = collect_virt_info_from_root(empty.path());
    assert_eq!(v_empty.hypervisor, "Unknown");
    assert!(!v_empty.is_container);
}
