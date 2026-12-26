use std::fs;
use std::path::PathBuf;
use yabs_core::bench_model::{
    CpuBenchResult, DiskBenchResult, DiskBlockResult, DiskEngineTier, ReportV1,
    MemoryBenchResult, NetworkBenchResult, NetworkIpFamily, NetworkNodeProbe, StageTimings, TelemetryPoint,
};
use yabs_core::envelope::{IsolationMode, MeasurementEnvelope, ToolProvenance};
use yabs_core::metric::Metric;
use yabs_core::model::{
    CpuInfo, HostIdentity, MemoryInfo, PreflightPlan, StorageInfo, SystemFingerprint, VirtInfo,
};
use yabs_core::rating::{
    Grade, HealthStatus, Scorecard, StabilityTelemetry, SubScore, Tier, Verdict,
};
use yabs_report::style::visible_width;
use yabs_report::terminal::{render_share_status, render_terminal_with_options, RenderOptions, TerminalView};

// A snapshot renders a fixed report, including the version used to produce it.
// Banner text and padding depend on the width of this value.
const FIXTURE_TOOL_VERSION: &str = "0.8.2";

fn snapshot_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("snapshots")
        .join(name)
}

fn assert_snapshot(name: &str, actual: &str) {
    let path = snapshot_path(name);
    if std::env::var("UPDATE_SNAPSHOTS").as_deref() == Ok("1") {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create snapshots dir");
        }
        fs::write(&path, actual).expect("write snapshot");
        return;
    }

    let expected = fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "missing snapshot {} ({e}); run with UPDATE_SNAPSHOTS=1 cargo test -p yabs-report --test terminal_snapshots",
            path.display()
        )
    });

    if actual != expected {
        let exp_lines: Vec<&str> = expected.lines().collect();
        let act_lines: Vec<&str> = actual.lines().collect();
        let max_len = exp_lines.len().max(act_lines.len());
        let mut first_diff = String::new();
        for i in 0..max_len {
            let e = exp_lines.get(i).copied().unwrap_or("<EOF>");
            let a = act_lines.get(i).copied().unwrap_or("<EOF>");
            if e != a {
                first_diff = format!(
                    "first diff at line {}:\n  expected: {:?}\n  actual  : {:?}",
                    i + 1,
                    e,
                    a
                );
                break;
            }
        }
        panic!("snapshot mismatch for {name}\n{first_diff}");
    }
}

#[test]
fn delete_token_path_hanging_indent() {
    let path = "private-report-artifacts/MockShare01.delete-token (chmod 600, keep private)";
    for width in [50, 88] {
        let output = render_share_status("Delete token", path, RenderOptions {
            width, view: TerminalView::Audit, ..RenderOptions::plain_default()
        });
        let lines: Vec<_> = output.lines().collect();
        let indent = lines[0].find(':').unwrap() + 2;
        assert!(lines.len() > 1);
        assert!(lines[1..].iter().all(|line| line.starts_with(&" ".repeat(indent))));
        assert!(lines.iter().all(|line| visible_width(line) <= width));
        assert_snapshot(&format!("delete_token_{width}.txt"), &output);
    }
}

fn quick_pass_fixture() -> ReportV1 {
    ReportV1 {
        schema_version: yabs_core::bench_model::REPORT_SCHEMA_VERSION.into(),
        tool_version: FIXTURE_TOOL_VERSION.into(),
        suite_revision: 9,
        envelope: MeasurementEnvelope {
            tool_version: FIXTURE_TOOL_VERSION.into(),
            run_profile: "Quick".to_string(),
            binary_sha256: "088570f3111122223333444455556666777788889999aaaabbbbccccdddd572b"
                .to_string(),
            prng_seed: 0x5941_4253,
            timestamp_utc: "2026-12-07T02:00:00Z".to_string(),
            kernel_release: "6.12.38+deb13-amd64".to_string(),
            arch: "x86_64".to_string(),
            isolation_mode: IsolationMode::SharedCoreBestEffort {
                reason: "1 vCPU".to_string(),
            },
            observer_cpu_overhead_pct: Metric::Measured(0.0412),
            cgroup_cpu_quota: None,
            cgroup_mem_limit_bytes: None,
            cpuset_effective: "0".to_string(),
            scaling_governor: "performance".to_string(),
            numa_nodes: vec![0],
            cpu_mitigations_hash: "sha256:11223344".to_string(),
            external_tools: Vec::new(),
            redacted: true,
        },
        system: SystemFingerprint {
            host: HostIdentity {
                hostname: "[REDACTED_HOST]".to_string(),
                primary_ip: Some("100.75.200.0/24".to_string()),
                secondary_ip: Some("2602:fe54:102::/48".to_string()),
                ipv4_nat: true,
                product_uuid: None,
                bios_serial: None,
            },
            distro: "Debian GNU/Linux 13 (trixie)".to_string(),
            os: None,
            kernel_release: "6.12.38+deb13-amd64".to_string(),
            arch: "x86_64".to_string(),
            clocksource: Metric::Measured("tsc".into()),
            uptime_secs: 86_400,
            load_avg: Some([0.12, 0.18, 0.24]),
            cpu: CpuInfo {
                model_name: "Intel Xeon Processor (Skylake, IBRS)".to_string(),
                logical_cores: 1,
                available_cpus: vec![0],
                physical_cores: None,
                topology: None,
                max_freq_mhz: None,
                initial_freq_mhz: Some(2600),
                scaling_governor: "performance".to_string(),
                aes_supported: true,
                virt_extensions: true,
                avx2_supported: true,
                avx512_supported: true,
                neon_supported: false,
                sve_supported: false,
                crc32_supported: false,
                numa_nodes: vec![0],
                mitigations_summary: "10 mitigated, 0 vuln (6 n/a)".to_string(),
                mitigations_hash: "sha256:11223344".to_string(),
                mitigations: Vec::new(),
            },
            memory: MemoryInfo {
                total_bytes: 446_484_480,
                available_bytes: 277_667_840,
                swap_total_bytes: 0,
                cgroup_limit_bytes: None,
                cgroup_current_bytes: None,
                effective_available_bytes: Some(277_667_840),
            },
            storage: StorageInfo {
                total_local_disk_bytes: 10_522_669_875,
                workdir_total_bytes: Some(10_522_669_875),
                workdir_avail_bytes: 6_442_450_944,
                workdir_fs_type: Some("ext4".into()),
                zfs_detected: false,
                zfs_recommended_min_gb: None,
            },
            virt: VirtInfo {
                hypervisor: "KVM".to_string(),
                is_container: false,
                virtio_balloon_present: true,
                ksm_enabled: false,
                oversell_signals: vec!["virtio_balloon active".to_string()],
                layers: None,
            },
            cgroup_cpu_quota: None,
            cgroup_v2_path: Some("/sys/fs/cgroup".to_string()),
        },
        preflight: PreflightPlan {
            cpu_engine: "native_lite".to_string(),
            cpu_threads: 1,
            disk_test_size_mb: 256,
            disk_iodepth: 16,
            skip_disk: false,
            degraded: true,
            notes: vec!["Low RAM (264 MiB < 1.5 GiB) -> lite mode (1T, 256 MiB disk)".to_string()],
        },
        cpu: CpuBenchResult {
            engine: "native-chacha-mix".to_string(),
            score_label: "Native Index · AVX2".to_string(),
            score_scale: None,
            threads_used: 1,
            single_core_ops_per_sec: 1_334_700.0,
            multi_core_ops_per_sec: 1_306_800.0,
            single_core_score: 1334.7,
            multi_core_score: 1306.8,
            scaling_ratio: None,
            sc_cv_pct: None,
            mc_cv_pct: None,
            sc_iqr_pct: None,
            mc_iqr_pct: None,
            confidence: None,
            burst_score: Metric::default(),
            sustained_p50_score: Metric::Measured(1304.3),
            sustained_p95_floor_score: Metric::Measured(1297.7),
            burst_to_sustained_decay_pct: Metric::default(),
            duration_secs: 10,
            telemetry_samples: 8,
            jitter_probe_window_ms: None,
            result_url: None,
            method: None,
            subscores: None,
            kernels: Vec::new(),
        },
        memory: Some(MemoryBenchResult {
            unavailable_reason: None,
            engine: "native-stream-chase (64B Sattolo)".to_string(),
            threads_used: 1,
            buffer_mb: 16,
            seq_read_gbps: 21.76,
            seq_write_gbps: 19.59,
            seq_copy_gbps: 13.12,
            l1_lat_ns: Some(1.65),
            l2_lat_ns: Some(5.41),
            l3_lat_ns: Some(24.06),
            dram_lat_ns: Some(84.5),
            l3_bypassed: Some(false),
            skipped_reason: None,
            method: None,
        }),
        stability: StabilityTelemetry {
            avg_steal_pct: Metric::Measured(0.0),
            p95_steal_pct: Metric::Measured(0.0),
            max_steal_pct: Metric::Measured(0.0),
            steal_over_5_time_pct: Metric::Measured(0.0),
            cgroup_throttled_pct: Metric::Measured(0.0),
            psi_cpu_some_pct: Metric::Measured(0.2),
            cpu_psi_basis: None,
            psi_mem_some_pct: Metric::Measured(0.0),
            freq_drop_pct: Metric::Measured(0.0),
            ..Default::default()
        },
        telemetry_series: (0..8)
            .map(|i| TelemetryPoint {
                elapsed_ms: (i + 1) * 1000,
                interval_us: 1_000_000,
                steal_pct: Metric::Measured(0.0),
                ops_score: Metric::Measured(1304.0),
                avg_freq_mhz: Metric::Measured(2600),
                cgroup_throttled_ms: Metric::Measured(0.0),
                ..Default::default()
            })
            .collect(),
        verdict: Verdict {
            tier: Tier::MidRange,
            tier_name: "Mid-Range / Balanced".to_string(),
            short_label: "Mid-Range".to_string(),
            archetype: "Balanced".to_string(),
            scorecard: Scorecard {
                cpu: SubScore {
                    grade: Grade::B,
                    health: HealthStatus::Pass,
                    detail: "SC 1334.7".to_string(),
                },
                memory: SubScore {
                    grade: Grade::B,
                    health: HealthStatus::Pass,
                    detail: "13.12 GB/s".to_string(),
                },
                disk: SubScore {
                    grade: Grade::S,
                    health: HealthStatus::Pass,
                    detail: "4K 103.6k".to_string(),
                },
                network: SubScore {
                    grade: Grade::Rtt,
                    health: HealthStatus::Pass,
                    detail: "RTT 50.7 ms".to_string(),
                },
            },
            downgraded: false,
            final_title: "Mid-Range (Balanced) · [PASS] No instability observed".to_string(),
            warnings: Vec::new(),
            watches: Vec::new(),
            notes: Vec::new(),
            recommended_uses:
                "Web apps (WordPress/Node/Go), small-to-medium databases, Docker microservices, staging"
                    .to_string(),
        },
        disk: DiskBenchResult {
            adaptive_profile: None,
            unavailable_reason: None,
            engine_fallback_reason: None,
            latency_4k: vec![yabs_core::bench_model::DiskLatencyProbe {
                iodepth: 1,
                p50_ms: 0.18,
                p99_ms: 0.71,
                operations: 1024,
            }],
            engine: "fio (YABS-compat, incompressible)".to_string(),
            queue_depth: "QD=8x2 (16, io_uring)".to_string(),
            effective_iodepth: 16,
            engine_tier: DiskEngineTier::FioAsync,
            test_file_size_mb: 256,
            direct_io_requested: true,
            direct_io_effective: true,
            idle_io_psi_pct: Some(Metric::Measured(0.2)),
            psi_io_some_pct: Metric::Measured(50.4),
            skipped_reason: None,
            blocks: vec![
                DiskBlockResult {
                    block_size: "4K".to_string(),
                    read_bw_mbps: 212.07,
                    write_bw_mbps: 212.26,
                    read_iops: 51_800.0,
                    write_iops: 51_800.0,
                    latency_p50_ms: 0.14,
                    latency_p99_ms: 0.37,
                    effective_iodepth: Some(8),
                    engine_tier: None,
                    access_pattern: Some(yabs_core::bench_model::DiskAccessPattern::Random),
                },
                DiskBlockResult {
                    block_size: "64K".to_string(),
                    read_bw_mbps: 1536.0,
                    write_bw_mbps: 1536.0,
                    read_iops: 22_900.0,
                    write_iops: 22_900.0,
                    latency_p50_ms: 0.32,
                    latency_p99_ms: 0.97,
                    effective_iodepth: Some(8),
                    engine_tier: None,
                    access_pattern: Some(yabs_core::bench_model::DiskAccessPattern::Random),
                },
                DiskBlockResult {
                    block_size: "512K".to_string(),
                    read_bw_mbps: 2099.2,
                    write_bw_mbps: 2078.72,
                    read_iops: 3_900.0,
                    write_iops: 3_900.0,
                    latency_p50_ms: 1.74,
                    latency_p99_ms: 6.65,
                    effective_iodepth: Some(8),
                    engine_tier: None,
                    access_pattern: Some(yabs_core::bench_model::DiskAccessPattern::Random),
                },
                DiskBlockResult {
                    block_size: "1M".to_string(),
                    read_bw_mbps: 2068.48,
                    write_bw_mbps: 2068.48,
                    read_iops: 1_900.0,
                    write_iops: 1_900.0,
                    latency_p50_ms: 3.57,
                    latency_p99_ms: 10.16,
                    effective_iodepth: Some(4),
                    engine_tier: None,
                    access_pattern: Some(yabs_core::bench_model::DiskAccessPattern::Random),
                },
            ],
        },
        network: NetworkBenchResult {
            manifest_source: None,
            unverified: None,
            local_stack: None,
            offline_skipped: false,
            iperf3_used: false,
            note: Some(
                "iperf3 not installed locally; showing TCP RTT probes only (install iperf3 or pass --fetch-tools for throughput)"
                    .to_string(),
            ),
            nodes: vec![
                NetworkNodeProbe {
                    rtt: None,
                    engine: None,
                    region: "EU-West".to_string(),
                    provider: "Clouvider".to_string(),
                    host: "lon.speedtest.clouvider.net".to_string(),
                    ip_family: Some(NetworkIpFamily::Ipv6),
                    port: 5200,
                    reachable: true,
                    rtt_ms: Some(134.7),
                    send_mbps: None,
                    recv_mbps: None,
                    retransmits: None,
                    send_failure: None,
                    recv_failure: None,
                    send_retransmits: None,
                    recv_retransmits: None,
                    failover_used: false,
                    status: "rtt/v6".to_string(),
                    ..Default::default()
                },
                NetworkNodeProbe {
                    rtt: None,
                    engine: None,
                    region: "US-East".to_string(),
                    provider: "Leaseweb".to_string(),
                    host: "speedtest.nyc1.us.leaseweb.net".to_string(),
                    port: 5201,
                    reachable: true,
                    rtt_ms: Some(50.7),
                    send_mbps: None,
                    recv_mbps: None,
                    retransmits: None,
                    send_failure: None,
                    recv_failure: None,
                    send_retransmits: None,
                    recv_retransmits: None,
                    failover_used: false,
                    status: "rtt/v6".to_string(),
                    ..Default::default()
                },
                NetworkNodeProbe {
                    rtt: None,
                    engine: None,
                    region: "AP-East".to_string(),
                    provider: "Leaseweb".to_string(),
                    host: "speedtest.sin1.sg.leaseweb.net".to_string(),
                    port: 5201,
                    reachable: true,
                    rtt_ms: Some(169.7),
                    send_mbps: None,
                    recv_mbps: None,
                    retransmits: None,
                    send_failure: None,
                    recv_failure: None,
                    send_retransmits: None,
                    recv_retransmits: None,
                    failover_used: false,
                    status: "rtt/v6".to_string(),
                    ..Default::default()
                },
            ],
        },
        timings: StageTimings {
            preflight_ms: 4,
            cpu_ms: 10_700,
            memory_ms: 1_200,
            disk_ms: 10_300,
            network_ms: 181,
            total_ms: 22_400,
            ..Default::default()
        },
    }
}

fn full_warn_fixture() -> ReportV1 {
    let mut r = quick_pass_fixture();
    r.envelope.run_profile = "Full".to_string();
    r.preflight.cpu_engine = "native_full".into();
    r.preflight.degraded = false;
    r.preflight.notes.clear();
    r.envelope.kernel_release = "6.8.0-151-generic".to_string();
    r.envelope.arch = "aarch64".to_string();
    r.envelope.isolation_mode = IsolationMode::StrictPinned {
        harness_cpu: 3,
        workload_cpus: vec![0, 1, 2],
    };
    r.envelope.cgroup_cpu_quota = Some(4.0);
    r.envelope.cgroup_mem_limit_bytes = Some(8 * 1024 * 1024 * 1024);
    r.envelope.cpuset_effective = "0-3".to_string();
    r.envelope.scaling_governor = "schedutil".to_string();
    r.envelope.external_tools = vec![
        ToolProvenance {
            name: "fio".to_string(),
            source: "local-path".to_string(),
            sha256: "aaaa1111bbbb2222cccc3333dddd4444eeee5555ffff66667777888899990000".to_string(),
            verified: true,
        },
        ToolProvenance {
            name: "iperf3".to_string(),
            source: "local-path".to_string(),
            sha256: "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef".to_string(),
            verified: false,
        },
    ];

    r.system.distro = "Ubuntu 24.04.5 LTS".to_string();
    r.system.kernel_release = "6.8.0-151-generic".to_string();
    r.system.arch = "aarch64".to_string();
    r.system.host.primary_ip = Some("80.96.45.0/24".to_string());
    r.system.host.secondary_ip = None;
    r.system.host.ipv4_nat = false;
    r.system.cpu = CpuInfo {
        model_name: "ARM Neoverse N2 (Hetzner CAX / Cobalt)".to_string(),
        logical_cores: 4,
        available_cpus: vec![0, 1, 2, 3],
        physical_cores: None,
        topology: None,
        max_freq_mhz: Some(3000),
        initial_freq_mhz: None,
        scaling_governor: "schedutil".to_string(),
        aes_supported: true,
        virt_extensions: false,
        avx2_supported: false,
        avx512_supported: false,
        neon_supported: true,
        sve_supported: true,
        crc32_supported: true,
        numa_nodes: vec![0],
        mitigations_summary: "6 mitigated, 1 vuln [mmio_stale_data]".to_string(),
        mitigations_hash: "sha256:aabbccdd".to_string(),
        mitigations: Vec::new(),
    };
    r.system.memory.total_bytes = 8_332_236_226;
    r.system.memory.effective_available_bytes = Some(4_670_777_098);
    r.system.storage.total_local_disk_bytes = 168_996_225_024;
    r.system.virt.hypervisor = "Container".to_string();
    r.system.virt.is_container = true;
    r.system.virt.layers = Some(yabs_core::model::VirtualizationLayers {
        containers: Metric::Measured(vec![yabs_core::model::ContainerKind::Docker]),
        hypervisor: Metric::Measured(yabs_core::model::HypervisorKind::Kvm),
        cloud: None,
        additional_cloud: None,
        resource_controls: yabs_core::model::ResourceControls {
            cgroup_cpu_unlimited: None,
            balloon_driver_present: Metric::Measured(true),
            balloon_reclaimed_bytes: Metric::default(),
            ksm_enabled: Metric::Measured(false),
            ksm_sharing_pages: Metric::Measured(0),
            cgroup_throttled_period_pct: Metric::Measured(12.5),
        },
    });
    r.preflight.degraded = false;
    r.preflight.notes.clear();

    r.cpu.threads_used = 3;
    r.cpu.single_core_score = 1850.4;
    r.cpu.multi_core_score = 4920.8;
    r.cpu.burst_score = Metric::Measured(5210.0);
    r.cpu.sustained_p50_score = Metric::Measured(4810.2);
    r.cpu.sustained_p95_floor_score = Metric::Measured(4120.5);
    r.cpu.burst_to_sustained_decay_pct = Metric::Measured(7.7);
    r.cpu.duration_secs = 30;

    r.memory = Some(MemoryBenchResult {
        unavailable_reason: None,
        engine: "native-stream-chase (64B Sattolo)".to_string(),
        threads_used: 4,
        buffer_mb: 64,
        seq_read_gbps: 42.50,
        seq_write_gbps: 31.20,
        seq_copy_gbps: 36.80,
        l1_lat_ns: Some(1.50),
        l2_lat_ns: Some(5.10),
        l3_lat_ns: Some(28.40),
        dram_lat_ns: Some(142.5),
        l3_bypassed: Some(true),
        skipped_reason: None,
        method: Some(yabs_core::bench_model::MemoryMethod {
            pmd_alignment_bytes: None,
            available_memory_bytes: Some(4096 << 20),
            allocation_budget_bytes: 1024 << 20,
            dram_target_bytes: 128 << 20,
            bytes_per_bandwidth_array: 64 << 20,
            bandwidth_cv_pct: None,
            bandwidth_llc_bytes: Some(32 << 20),
            bandwidth_target_array_bytes: Some(64 << 20),
            latency_cpu: Some(0),
            cache: yabs_core::bench_model::CacheGeometry {
                llc_bytes: Some(32 << 20),
                ..Default::default()
            },
            latency: vec![yabs_core::bench_model::MemoryLatencySample {
                working_set_bytes: 128 << 20,
                region: Some(yabs_core::bench_model::MemoryRegion::Dram),
                latency_ns: 142.5,
                min_latency_ns: 139.8,
                max_latency_ns: 146.4,
                transition_ratio: None,
                thp_advice: Metric::Measured(true),
                thp_pmd_bytes_before: Metric::Measured(32 << 20),
                thp_pmd_bytes: Metric::Measured(96 << 20),
            }],
        }),
    });

    r.stability = StabilityTelemetry {
        avg_steal_pct: Metric::Measured(1.2),
        p95_steal_pct: Metric::Measured(4.5),
        max_steal_pct: Metric::Measured(7.2),
        steal_over_5_time_pct: Metric::Measured(10.0),
        cgroup_throttled_pct: Metric::Measured(0.0),
        psi_cpu_some_pct: Metric::Measured(18.4),
        cpu_psi_basis: None,
        psi_mem_some_pct: Metric::Measured(0.3),
        freq_drop_pct: Metric::Measured(16.2),
        burst_to_sustained_decay_pct: Metric::Measured(7.7),
        sustained_p95_floor_drop_pct: Metric::Measured(14.3),
        ..Default::default()
    };
    r.telemetry_series = [0.2, 0.5, 1.0, 2.5, 6.2, 7.2, 1.8, 0.8, 0.4, 0.3]
        .iter()
        .enumerate()
        .map(|(i, &st)| TelemetryPoint {
            elapsed_ms: ((i + 1) * 1000) as u64,
            interval_us: 1_000_000,
            steal_pct: Metric::Measured(st),
            ops_score: Metric::Measured(4800.0),
            avg_freq_mhz: Metric::Measured(2510),
            cgroup_throttled_ms: Metric::Measured(0.0),
            ..Default::default()
        })
        .collect();

    r.disk.queue_depth = "QD=32x2 (64, io_uring)".to_string();
    r.disk.effective_iodepth = 64;
    r.disk.test_file_size_mb = 2048;
    r.disk.psi_io_some_pct = Metric::Measured(15.6);
    r.disk.blocks[3].latency_p99_ms = 354.42;

    r.network = NetworkBenchResult {
        manifest_source: None,
        unverified: None,
        local_stack: None,
        offline_skipped: false,
        iperf3_used: true,
        note: None,
        nodes: vec![
            NetworkNodeProbe {
                rtt: None,
                engine: None,
                region: "EU-West".to_string(),
                provider: "Clouvider".to_string(),
                host: "lon.speedtest.clouvider.net".to_string(),
                port: 5200,
                reachable: true,
                rtt_ms: Some(8.5),
                send_mbps: None,
                recv_mbps: Some(672.0),
                retransmits: Some(2138),
                send_failure: None,
                recv_failure: None,
                send_retransmits: None,
                recv_retransmits: Some(2138),
                failover_used: false,
                status: "partial/v4".to_string(),
                ..Default::default()
            },
            NetworkNodeProbe {
                rtt: None,
                engine: None,
                region: "US-East".to_string(),
                provider: "Leaseweb".to_string(),
                host: "speedtest.nyc1.us.leaseweb.net".to_string(),
                port: 5201,
                reachable: true,
                rtt_ms: Some(78.5),
                send_mbps: Some(717.0),
                recv_mbps: Some(335.0),
                retransmits: Some(57_800),
                send_failure: None,
                recv_failure: None,
                send_retransmits: Some(30_000),
                recv_retransmits: Some(27_800),
                failover_used: false,
                status: "ok/v4".to_string(),
                ..Default::default()
            },
            NetworkNodeProbe {
                rtt: None,
                engine: None,
                region: "AP-East".to_string(),
                provider: "Leaseweb".to_string(),
                host: "speedtest.sin1.sg.leaseweb.net".to_string(),
                port: 5201,
                reachable: true,
                rtt_ms: Some(191.2),
                send_mbps: Some(323.0),
                recv_mbps: Some(20.0),
                retransmits: Some(8978),
                send_failure: None,
                recv_failure: None,
                send_retransmits: Some(4500),
                recv_retransmits: Some(4478),
                failover_used: true,
                status: "ok/v4 (fo)".to_string(),
                ..Default::default()
            },
        ],
    };

    r.verdict = Verdict {
        tier: Tier::HighEnd,
        tier_name: "High-End / Production".to_string(),
        short_label: "High-End".to_string(),
        archetype: "Balanced".to_string(),
        scorecard: Scorecard {
            cpu: SubScore {
                grade: Grade::A,
                health: HealthStatus::Watch,
                detail: "SC 1850.4".to_string(),
            },
            memory: SubScore {
                grade: Grade::B,
                health: HealthStatus::Watch,
                detail: "36.80 GB/s".to_string(),
            },
            disk: SubScore {
                grade: Grade::A,
                health: HealthStatus::Watch,
                detail: "4K 103.6k".to_string(),
            },
            network: SubScore {
                grade: Grade::B,
                health: HealthStatus::Warn,
                detail: "335 Mbps".to_string(),
            },
        },
        downgraded: true,
        final_title: "High-End (Balanced) · [WARN] Net Congestion (Stability Downgraded)"
            .to_string(),
        warnings: vec![
            "Heavy TCP retransmissions observed during iperf3 (peak 57800 retr); route policing or packet loss likely"
                .to_string(),
        ],
        watches: vec![
            "Elevated storage tail latency or I/O pressure (PSI I/O 15.6%, max P99 354.4 ms)"
                .to_string(),
        ],
        notes: vec![
            "All-core turbo frequency ran 16.2% below peak with stable throughput (normal turbo/power behavior)"
                .to_string(),
        ],
        recommended_uses:
            "High-concurrency APIs, CI/CD builds, and production services (note: heavy TCP retransmissions/loss detected; verify WAN peering before latency-sensitive network workloads)"
                .to_string(),
    };

    r.timings = StageTimings {
        preflight_ms: 8,
        cpu_ms: 30_800,
        memory_ms: 1_600,
        disk_ms: 16_400,
        network_ms: 37_200,
        total_ms: 86_008,
            ..Default::default()
    };

    r
}

fn cpu_only_fixture() -> ReportV1 {
    let mut r = quick_pass_fixture();
    r.envelope.run_profile = "Custom".to_string();
    r.preflight.notes.clear();
    r.memory = None;
    r.disk.skipped_reason = Some("skipped by --skip-disk".to_string());
    r.disk.blocks.clear();
    r.network.offline_skipped = true;
    r.network.nodes.clear();
    r.cpu.duration_secs = 4;
    r.cpu.telemetry_samples = 2;
    r.cpu.sustained_p95_floor_score = Metric::default();
    r.stability.freq_drop_pct = Metric::Measured(19.2);
    r.verdict = Verdict {
        tier: Tier::Flagship,
        tier_name: "Flagship / Extreme".to_string(),
        short_label: "Flagship".to_string(),
        archetype: "CPU-Only".to_string(),
        scorecard: Scorecard {
            cpu: SubScore {
                grade: Grade::SPlus,
                health: HealthStatus::Pass,
                detail: "SC 5120.4".to_string(),
            },
            memory: SubScore {
                grade: Grade::B,
                health: HealthStatus::Skip,
                detail: String::new(),
            },
            disk: SubScore {
                grade: Grade::B,
                health: HealthStatus::Skip,
                detail: String::new(),
            },
            network: SubScore {
                grade: Grade::B,
                health: HealthStatus::Skip,
                detail: String::new(),
            },
        },
        downgraded: false,
        final_title: "Flagship (CPU-Only) · [PASS] No instability observed".to_string(),
        warnings: Vec::new(),
        watches: Vec::new(),
        notes: vec![
            "All-core turbo frequency ran 19.2% below peak with stable throughput (normal turbo/power behavior)"
                .to_string(),
        ],
        recommended_uses:
            "Large Rust/C++ builds, low-latency compute, and CPU-bound workloads (memory/disk skipped)"
                .to_string(),
    };
    r.timings = StageTimings {
        preflight_ms: 2,
        cpu_ms: 4_700,
        memory_ms: 0,
        disk_ms: 0,
        network_ms: 0,
        total_ms: 4_702,
            ..Default::default()
    };
    r
}

fn assert_max_width(rendered: &str, max_width: usize) {
    for (idx, line) in rendered.lines().enumerate() {
        let vw = visible_width(line);
        assert!(
            vw <= max_width,
            "line {} exceeded width {max_width} (got {vw}): {line}",
            idx + 1
        );
    }
}

#[test]
fn snapshot_quick_88_pass() {
    let report = quick_pass_fixture();
    let out = render_terminal_with_options(
        &report,
        &[],
        RenderOptions {
            width: 88,
            ..RenderOptions::plain_default()
        },
    );
    assert_max_width(&out, 88);
    assert_snapshot("quick_88_pass.txt", &out);
}

#[test]
fn snapshot_full_88_warn() {
    let report = full_warn_fixture();
    let artifacts = [
        ("JSON Provenance", "/tmp/yabs-report.json".to_string()),
        ("HTML Report", "/tmp/yabs-report.html".to_string()),
    ];
    let out = render_terminal_with_options(
        &report,
        &artifacts,
        RenderOptions {
            width: 88,
            ..RenderOptions::plain_default()
        },
    );
    assert_max_width(&out, 88);
    let row = out.lines().find(|line| line.contains("4K Rand/QD8")).unwrap();
    let cells: Vec<_> = row.split('│').collect();
    assert_eq!(cells.len(), 5);
    assert!(cells.windows(2).all(|pair| pair[0].ends_with(' ') && pair[1].starts_with(' ')));
    assert_snapshot("full_88_warn.txt", &out);
}

#[test]
fn snapshot_compact_50_warn() {
    let report = full_warn_fixture();
    let out = render_terminal_with_options(
        &report,
        &[],
        RenderOptions {
            width: 50,
            ..RenderOptions::plain_default()
        },
    );
    assert!(!out.contains('╭'), "50-col compact layout must not draw closed boxes");
    assert_max_width(&out, 50);
    assert_snapshot("compact_50_warn.txt", &out);
}

#[test]
fn snapshot_cpu_only_88_pass() {
    let report = cpu_only_fixture();
    let out = render_terminal_with_options(
        &report,
        &[],
        RenderOptions {
            width: 88,
            ..RenderOptions::plain_default()
        },
    );
    assert_max_width(&out, 88);
    assert_snapshot("cpu_only_88_pass.txt", &out);
}

#[test]
fn explicit_views_and_ascii_keep_the_same_measurement() {
    let report = full_warn_fixture();
    let artifacts = [("Report JSON", "r.json".to_string()), ("Audit Markdown", "report.md".to_string())];
    let simple = render_terminal_with_options(&report, &artifacts, RenderOptions {
        width: 50, color: true, ascii: true, view: TerminalView::Simple,
    });
    assert!(simple.is_ascii());
    assert!(!simple.contains('\x1b'));
    assert!(simple.contains("PERFORMANCE SUMMARY") && simple.contains("r.json") && !simple.contains("report.md"));
    assert!(!simple.contains("MEASUREMENT ENVELOPE"));
    assert!(simple.contains("1850") && simple.contains("4921"));
    assert_max_width(&simple, 50);
    assert_snapshot("simple_ascii_50_warn.txt", &simple);

    let quick = quick_pass_fixture();
    let audit = render_terminal_with_options(&quick, &[], RenderOptions {
        view: TerminalView::Audit, ..RenderOptions::plain_default()
    });
    assert!(audit.contains("MEASUREMENT ENVELOPE"));
    assert!(audit.contains("1334.7"));
    let md = yabs_report::markdown::render_markdown(&report);
    assert!(md.contains("| CPU |"));
    assert!(md.contains("PMD THP") && md.contains("Measurement details"));
}

#[test]
fn darwin_report_renders_both_views_from_the_golden_json() {
    let report: ReportV1 =
        serde_json::from_str(include_str!("../../../schema/fixtures/macos-arm64.json")).unwrap();
    for (name, width, view, ascii) in [
        ("macos_simple_50.txt", 50, TerminalView::Simple, true),
        ("macos_audit_88.txt", 88, TerminalView::Audit, false),
    ] {
        let out = render_terminal_with_options(&report, &[], RenderOptions {
            width, view, ascii, color: false,
        });
        assert!(out.contains("macOS") && out.contains("NEON"));
        assert_eq!(out.contains("Linux telemetry"), view == TerminalView::Audit);
        assert_max_width(&out, width);
        assert_snapshot(name, &out);
    }
}

#[test]
fn simple_shows_elevated_cpu_psi_without_hiding_it_behind_steal() {
    let mut report = quick_pass_fixture();
    report.stability.avg_steal_pct = Metric::Measured(0.0);
    report.stability.psi_cpu_some_pct = Metric::Measured(9.8);
    let text = render_terminal_with_options(&report, &[], RenderOptions {
        width: 88, view: TerminalView::Simple, ..RenderOptions::plain_default()
    });
    assert!(text.contains("9.8% CPU queue wait (PSI)"), "{text}");
    assert!(!text.contains("Seed"));
    assert_max_width(&text, 88);
}

#[test]
fn simple_fixed_columns_for_short_and_long_cpu_models() {
    for (name, width, model, mut report) in [
        ("simple_intel_88.txt", 88, "Intel(R) Xeon(R) 6975P-C", cpu_only_fixture()),
        ("simple_epyc_full_88.txt", 88, "AMD EPYC 7763 64-Core Processor", full_warn_fixture()),
        ("simple_epyc_full_50.txt", 50, "AMD EPYC 7763 64-Core Processor", full_warn_fixture()),
    ] {
        report.system.cpu.model_name = model.into();
        report.cpu.sc_cv_pct = Some(8.2);
        report.cpu.confidence = Some(yabs_core::bench_model::Confidence::from_cv(8.2));
        let text = render_terminal_with_options(&report, &[], RenderOptions {
            width, view: TerminalView::Simple, ..RenderOptions::plain_default()
        });
        assert!(text.contains(model) || width == 50);
        assert!(text.contains("±8.2%"));
        assert!(text.contains("Moderate measurement variance") && !text.contains("Jitter observed — ±8.2%"));
        assert!(text.contains("                Single "));
        assert_max_width(&text, width);
        for label in ["System", "CPU", "Contention", "Profile", "Best For", "Tip"] {
            let prefix = format!("  {label:12}: ");
            assert!(text.lines().any(|line| line.starts_with(&prefix)), "{label} at width {width}");
        }
        assert_snapshot(name, &text);
    }
}

#[test]
fn container_stack_combines_docker_and_containerd_for_both_views() {
    use yabs_core::model::{CloudProvider, ContainerKind, HypervisorKind};
    let mut report = full_warn_fixture();
    let layers = report.system.virt.layers.as_mut().unwrap();
    layers.containers = Metric::Measured(vec![ContainerKind::Containerd, ContainerKind::Docker]);
    layers.hypervisor = Metric::Measured(HypervisorKind::HyperV);
    layers.cloud = Some(CloudProvider::Azure);
    let plain = |view| render_terminal_with_options(&report, &[], RenderOptions { view, ..RenderOptions::plain_default() });
    let simple = plain(TerminalView::Simple);
    assert!(simple.contains("Docker") && !simple.contains("containerd"));
    assert!(simple.contains("Hyper-V │ Azure"));
    assert!(plain(TerminalView::Audit).contains("Docker (via containerd)"));
}

#[test]
fn audit_reports_sample_noise_and_psi_basis() {
    use yabs_core::bench_model::CpuMethod;
    use yabs_core::rating::CpuPsiBasis;
    let mut report = quick_pass_fixture();
    report.cpu.sc_cv_pct = Some(8.2);
    report.cpu.confidence = Some(yabs_core::bench_model::Confidence::from_cv(8.2));
    report.cpu.method = Some(CpuMethod {
        native_kernel: None,
        optimization_level: None,
        sha256_kernel: None, single_warmup_ms: 300, multi_warmup_ms: 300,
        single_window_ms: 2000, multi_window_ms: 2000, multi_throughput_cv_pct: Metric::default(),
        single_slice_scores: vec![91.8,108.2,91.8,108.2], multi_slice_scores: vec![],
    });
    report.stability.cpu_psi_basis = Some(CpuPsiBasis::Avg10);
    let audit = render_terminal_with_options(&report, &[], RenderOptions {
        view: TerminalView::Audit, ..RenderOptions::plain_default()
    });
    assert!(audit.contains("Single CV 8.2%") && audit.contains("Confidence Moderate"));
    assert!(!audit.contains("CPU Noise"));
    assert!(audit.contains("avg10 fallback"));
}

#[test]
fn darwin_full_audit_collapses_unsupported_fields_and_aligns_keys() {
    use yabs_core::model::HypervisorKind;
    let mut report = full_warn_fixture();
    report.system.os = Some("macos".into());
    report.system.virt.hypervisor = "Bare-Metal".into();
    report.system.virt.layers.as_mut().unwrap().hypervisor = Metric::Measured(HypervisorKind::NoneDetected);
    let text = render_terminal_with_options(&report, &[], RenderOptions {
        view: TerminalView::Audit, ..RenderOptions::plain_default()
    });
    assert_eq!(text.matches("N/A (not applicable on macOS)").count(), 1);
    assert!(!text.contains("PMD THP") && !text.contains("KSM scanning"));
    assert!(text.contains("Bare-Metal"));
    assert!(text.contains("4K Rand / QD") || text.contains("4K Rand"));
    for key in ["Memory", "Disk workdir", "Uptime", "Linux telemetry", "Memory plan", "Cache scope", "THP", "Pointer chase"] {
        let prefix = format!("  {key:18}:");
        assert!(text.lines().any(|line| line.starts_with(&prefix)), "missing aligned {key}");
    }
    assert_max_width(&text, 88);
}

#[test]
fn audit_explains_phased_psi_quota_and_engine_selection() {
    let mut report = full_warn_fixture();
    report.network.offline_skipped = true;
    report.network.nodes.clear();
    let controls = &mut report.system.virt.layers.as_mut().unwrap().resource_controls;
    controls.cgroup_cpu_unlimited = Some(true);
    controls.cgroup_throttled_period_pct = Metric::Unavailable(yabs_core::metric::UnavailReason::NoCpuQuota);
    report.stability.cgroup_throttled_pct = controls.cgroup_throttled_period_pct;
    report.envelope.cgroup_cpu_quota = None;
    report.stability.idle_cpu_psi_pct = Some(Metric::Measured(0.8));
    report.stability.single_core_cpu_psi_pct = Some(Metric::Measured(1.2));
    report.stability.multi_core_cpu_psi_pct = Some(Metric::Measured(38.1));
    report.stability.self_induced_cpu_psi = Some(true);
    report.stability.cpu_psi_capacity = Some(4.0);
    report.system.cpu.mitigations = vec![
        ("meltdown".into(), "Not affected".into()),
        ("spectre".into(), "Mitigation: branch hardening".into()),
        ("other".into(), "Vulnerable".into()),
        ("unknown".into(), "Unknown".into()),
    ];
    report.disk.engine = "native-direct-mt (incompressible-chacha8)".into();
    report.disk.engine_tier = DiskEngineTier::NativeMt;
    for block in &mut report.disk.blocks {
        block.engine_tier = Some(DiskEngineTier::NativeMt);
    }
    let artifact = [("Report JSON", "result.json".into())];
    for (distro, fallback) in [
        ("ubuntu", "io_uring initialization failed: EPERM"),
        ("alpine", "io_uring probe skipped under container seccomp"),
    ] {
        report.disk.engine_fallback_reason = Some(fallback.into());
        report.system.distro = distro.into();
        let text = render_terminal_with_options(&report, &artifact, RenderOptions {
            view: TerminalView::Audit, ..RenderOptions::plain_default()
        });
        assert_eq!(text.matches("Kernel mitigation ").count(), 2);
        assert_eq!(text.matches("Not affected ").count(), 1);
        assert_eq!(text.matches("N/A (no CPU quota)").count(), 2);
        assert!(text.contains("no CPU quota") && text.contains("MC PSI 38.1% (consistent with full load)"));
        let unwrapped = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(unwrapped.contains("Fallback: native-direct-mt") && unwrapped.contains(fallback));
        assert!(text.contains("(during disk test)"));
        for key in ["Kernel mitigation", "Not affected", "Report JSON", "Throttling", "Cgroup periods", "KSM sharing pages", "Engine note"] {
            let prefix = format!("  {key:18}:");
            assert!(text.lines().any(|line| line.starts_with(&prefix)), "missing aligned {key}");
        }
        assert_eq!(serde_json::to_value(&report).unwrap()["disk"]["engine_fallback_reason"], fallback);
        assert_max_width(&text, 88);
        assert_snapshot(&format!("{distro}_audit_88.txt"), &text);
    }
}

#[test]
fn audit_places_local_stack_below_the_network_heading() {
    use yabs_core::bench_model::LocalNetworkStack;
    let mut report = full_warn_fixture();
    report.network.local_stack = Some(LocalNetworkStack {
        congestion_control: Metric::Measured("cubic".into()),
        default_qdisc: Metric::default(),
        active_mtu: Metric::default(),
        ipv4_route: Metric::Measured(true),
        ipv6_route: Metric::default(),
    });
    let nodes = report.network.nodes.clone();
    for (offline, nodes) in [(true, vec![]), (false, vec![]), (false, nodes)] {
        report.network.offline_skipped = offline;
        report.network.nodes = nodes;
        let audit = render_terminal_with_options(&report, &[], RenderOptions {
            view: TerminalView::Audit, ..RenderOptions::plain_default()
        });
        assert!(audit.find("▸ NETWORK").unwrap() < audit.find("Local stack").unwrap());
    }
}

#[test]
fn audit_banner_names_a_cpu_only_run() {
    let mut report = quick_pass_fixture();
    report.envelope.run_profile = "Full·Custom".into();
    report.memory = None;
    report.disk.blocks.clear();
    report.disk.latency_4k.clear();
    report.disk.skipped_reason = Some("skipped by --skip-disk".into());
    report.network.offline_skipped = true;
    let audit = render_terminal_with_options(&report, &[], RenderOptions {
        view: TerminalView::Audit, ..RenderOptions::plain_default()
    });
    assert!(audit.lines().nth(1).unwrap().contains("[Audit · CPU-Only]"), "{audit}");
}

#[test]
fn warning_box_closes_every_row_with_ansi_and_multibyte_findings() {
    let mut report = full_warn_fixture();
    report.verdict.warnings = vec![
        "Sustained throughput dipped — CPU contention was ±12.5% · repeat under isolation.\tCheck host quota.".into(),
        format!("Counter traces: \x1b[35m{}\x1b[0m", "降频—±·".repeat(11)),
    ];
    report.verdict.watches = vec![
        "CPU frequency recovered — short bursts · keep the ±4.9% estimate with its window.\nCompare like for like.".into(),
        "The storage queue was busy — the sample still completed.".into(),
    ];
    let width = 79;
    let rendered = render_terminal_with_options(&report, &[], RenderOptions {
        width, color: true, ..RenderOptions::plain_default()
    });
    let verdict = rendered.split_once("FINAL VERDICT").unwrap().1;
    let mut frame = String::new();
    let border_style = yabs_report::style::Styler::new(true).red("");
    let border_prefix = format!("  {}", border_style.trim_end_matches("\x1b[0m"));
    for line in verdict.lines().skip(1) {
        assert_eq!(visible_width(line), width, "{line:?}");
        assert!(line.starts_with(&border_prefix), "{line:?}");
        let mut plain = String::new();
        let mut chars = line.chars();
        while let Some(ch) = chars.next() {
            if ch == '\x1b' {
                assert_eq!(chars.next(), Some('['));
                assert!(chars.by_ref().any(|c| c == 'm'));
            } else {
                assert!(!ch.is_control() && ch != '\u{fffd}');
                plain.push(ch);
            }
        }
        let bottom = plain.starts_with("  ╰");
        assert!(
            plain.starts_with("  ╭") && plain.ends_with('╮')
                || bottom && plain.ends_with('╯')
                || plain.starts_with("  │") && plain.ends_with('│'),
            "{plain:?}"
        );
        frame.push_str(&plain);
        frame.push('\n');
        if bottom { break; }
    }
    assert!(frame.contains("Alert 2") && frame.contains("Watch 2") && frame.ends_with("╯\n"));
    assert_snapshot("audit_red_verdict_79.txt", &frame);
}

#[test]
fn audit_uses_visible_default_foreground_for_quiet_steal_samples() {
    let mut report = full_warn_fixture();
    for count in [24, 96] {
        report.telemetry_series = vec![TelemetryPoint {
            elapsed_ms: 0,
            interval_us: 250_000,
            steal_pct: Metric::Measured(0.0),
            ops_score: Metric::default(),
            avg_freq_mhz: Metric::default(),
            cgroup_throttled_ms: Metric::default(),
            ..Default::default()
        }; count];
        let rendered = render_terminal_with_options(&report, &[], RenderOptions {
            color: true, ..RenderOptions::plain_default()
        });
        let line = rendered.lines().find(|line| line.contains("Host steal")).unwrap();
        assert!(line.contains(&"▁".repeat(16)), "{line:?}");
    }
}

#[test]
fn audit_marks_noisy_or_early_contended_decay_unavailable() {
    use yabs_core::bench_model::Confidence;
    use yabs_core::metric::UnavailReason;
    let mut report = full_warn_fixture();
    for (confidence, decay) in [
        (None, Metric::Unavailable(UnavailReason::NotApplicable)),
        (Some(Confidence::Noisy), Metric::Measured(0.0)),
    ] {
        report.cpu.confidence = confidence;
        report.cpu.burst_to_sustained_decay_pct = decay;
        let audit = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
        assert!(audit.contains("Sustained decay N/A (early contention / noisy)"), "{audit}");
        assert!(!audit.contains("CPU Noise"));
    }
}

#[test]
fn healthy_simple_output_fits_contention_and_noisy_native_label_on_one_line_each() {
    let mut report = quick_pass_fixture();
    report.cpu.score_label = "Native Index · AVX2".into();
    report.cpu.single_core_score = 4894.0;
    report.cpu.sc_cv_pct = Some(5.8);
    report.cpu.multi_core_score = 11795.0;
    report.cpu.mc_cv_pct = Some(6.1);
    report.cpu.threads_used = 4;
    report.cpu.scaling_ratio = Some(2.41);
    report.stability.cpu_psi_capacity = Some(4.0);
    report.stability.multi_core_cpu_psi_pct = Some(Metric::Measured(1.7));
    report.stability.idle_cpu_psi_pct = Some(Metric::Measured(0.1));
    report.stability.single_core_cpu_psi_pct = Some(Metric::Measured(0.1));
    let render = |report: &ReportV1| render_terminal_with_options(report, &[], RenderOptions {
        view: TerminalView::Simple, ..RenderOptions::plain_default()
    });
    let text = render(&report);
    assert!(text.lines().any(|line| line.contains("None observed (1.7% CPU PSI · 0.0% host steal)")), "{text}");
    assert!(text.lines().any(|line| line.contains("Multi 11795 (4T · 2.41x, ±6.1%) [Native · AVX2]")), "{text}");
    assert!(!text.contains("idle CPU PSI"));
    assert_max_width(&text, 88);

    report.stability.idle_cpu_psi_pct = Some(Metric::Measured(6.0));
    assert!(render(&report).contains("6.0% idle CPU PSI"));
    report.stability.idle_cpu_psi_pct = Some(Metric::Measured(0.1));
    report.stability.multi_core_cpu_psi_pct = Some(Metric::Measured(31.0));
    report.stability.self_induced_cpu_psi = Some(true);
    let text = render(&report);
    assert!(text.split_whitespace().collect::<Vec<_>>().join(" ").contains("31.0% PSI consistent with full load"));
    assert!(text.contains("0.1% idle CPU PSI"));
}

#[test]
fn dedirock_disk_cutoff_preserves_simple_partial_observations() {
    use yabs_core::bench_model::{StageExecution, StageState};
    let mut report = dedirock_quick_fixture();
    report.disk.blocks.clear();
    report.disk.latency_4k[0].p99_ms = 138.2;
    report.disk.psi_io_some_pct = Metric::Measured(19.1);
    report.verdict.scorecard.disk.grade = Grade::C;
    report.verdict.scorecard.disk.health = HealthStatus::Warn;
    report.verdict.final_title = "Entry-Level · [WARN] I/O Stalled (Stability Downgraded)".into();
    report.verdict.warnings = vec!["Severe storage tail latency (low-queue 4K P99 138.2 ms, system I/O PSI 19.1%)".into()];
    report.timings.disk_ms = 25_000;
    report.timings.total_ms = 35_000;
    report.timings.budget_capped = Some(true);
    report.timings.stages.push(StageExecution {
        stage: "disk".into(),
        state: StageState::BudgetCapped,
        elapsed_ms: 25000,
    });
    let simple = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    assert!(simple.lines().any(|line| line.contains("Disk") && line.contains("4 KiB QD1 P99 138.20 ms")), "{simple}");
    assert!(simple.contains("Partial (time budget reached)"), "{simple}");
    assert_snapshot("dedirock_disk_partial_88.txt", &simple);

    report.disk.latency_4k[0].iodepth = 4;
    report.disk.blocks.push(quick_pass_fixture().disk.blocks.remove(1));
    report.disk.skipped_reason = Some("Disk wall-clock budget reached".into());
    let simple = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    assert!(simple.contains("64 KiB read") && simple.contains("4 KiB QD4 P99 138.20 ms"), "{simple}");
}

fn v084_quick_fixture() -> ReportV1 {
    let mut report = quick_pass_fixture();
    report.tool_version = "0.8.4-dev".into();
    report.envelope.tool_version = report.tool_version.clone();
    report
}

fn dedirock_quick_fixture() -> ReportV1 {
    let mut report = v084_quick_fixture();
    report.system.distro = "Ubuntu 26.04 LTS".into();
    report.system.cpu.model_name = "Intel(R) Xeon(R) CPU E5-2643 v4".into();
    report.system.cpu.physical_cores = Some(1);
    report.network.offline_skipped = true;
    report.verdict.scorecard.network.health = HealthStatus::Skip;
    report
}

#[test]
fn dedirock_native_one_thread_jitter_is_reported_as_sustained() {
    let mut report = dedirock_quick_fixture();
    report.cpu.single_core_score = 426.0;
    report.cpu.multi_core_score = 372.0;
    report.cpu.threads_used = 1;
    report.cpu.scaling_ratio = Some(0.87);
    report.cpu.sc_cv_pct = Some(11.6);
    report.cpu.mc_cv_pct = Some(26.3);
    report.stability.psi_cpu_some_pct = Metric::Measured(1.8);
    report.stability.avg_steal_pct = Metric::Measured(0.3);
    report.stability.sustained_p95_floor_drop_pct = Metric::Measured(60.6);
    report.stability.sustained_jitter_bad_samples = 7;
    report.verdict.scorecard.cpu.health = HealthStatus::Warn;
    report.verdict.scorecard.cpu.grade = Grade::D;
    report.verdict.scorecard.disk.health = HealthStatus::Pass;
    report.verdict.scorecard.disk.grade = Grade::B;
    report.verdict.final_title = "Entry-Level · [WARN] High Jitter (Stability Downgraded)".into();
    report.verdict.warnings = vec!["Sustained throughput floor was 60.6% below P50 (7 degraded samples)".into()];
    report.verdict.recommended_uses = "Fault-tolerant / non-critical batch or background tasks only; avoid latency-sensitive databases or low-latency services due to active host contention or CPU jitter".into();
    let simple = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    assert!(simple.contains("Sustained 372 (1T, ±26.3%)") && !simple.contains("0.87x"), "{simple}");
    assert!(simple.contains("Jitter observed — 60.6% floor drop"), "{simple}");
    assert!(!simple.contains("storage") && !simple.contains("None observed"));
    let audit = render_terminal_with_options(&report, &[], RenderOptions {
        view: TerminalView::Audit,
        ..RenderOptions::plain_default()
    });
    assert!(!audit.contains("0.87x") && !audit.contains("scaling"));
    assert_snapshot("dedirock_one_thread_jitter_88.txt", &simple);

    report.stability.sustained_p95_floor_drop_pct = Metric::default();
    report.verdict.scorecard.cpu.health = HealthStatus::Watch;
    let simple = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    assert!(simple.contains("Jitter observed — ±26.3% CV"), "{simple}");
}

#[test]
fn geekbench_one_thread_shows_version_and_complete_results_link() {
    let mut report = v084_quick_fixture();
    report.envelope.run_profile = "Quick·GB6".into();
    report.cpu.engine = "Geekbench 6".into();
    report.cpu.score_label = "Geekbench 6".into();
    report.cpu.single_core_score = 307.0;
    report.cpu.multi_core_score = 340.0;
    report.cpu.scaling_ratio = Some(1.11);
    report.cpu.result_url = Some("https://browser.geekbench.com/v6/cpu/12345678".into());
    let simple = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    assert!(simple.lines().nth(1).unwrap().contains("[Geekbench 6]"), "{simple}");
    assert!(simple.contains("Geekbench   : https://browser.geekbench.com/v6/cpu/12345678"));
    assert!(simple.contains("Multi 340 (1T)") && !simple.contains("1.11x"));
    assert_snapshot("geekbench6_one_thread_88.txt", &simple);
    report.envelope.run_profile = "Full·GB7".into();
    report.cpu.score_label = "Geekbench 7".into();
    let audit = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    assert!(audit.lines().nth(1).unwrap().contains("[Audit · Geekbench 7]"), "{audit}");
    assert!(!audit.contains("1.11x") && !audit.contains("scaling"));
}

#[test]
fn network_reports_one_way_results_and_distinguishes_handshake_from_transfer() {
    use yabs_core::bench_model::NetworkTransferFailure;

    let mut report = v084_quick_fixture();
    report.network.nodes = vec![
        NetworkNodeProbe { region: "AP-East".into(), rtt_ms: Some(194.0), status: "NodeUnreachable".into(), ..Default::default() },
        NetworkNodeProbe { region: "EU-West".into(), rtt_ms: Some(87.0), send_mbps: Some(430.0), reachable: true, recv_failure: Some(NetworkTransferFailure::Timeout), status: "partial".into(), ..Default::default() },
        NetworkNodeProbe { region: "US-East".into(), rtt_ms: Some(55.0), recv_mbps: Some(440.0), reachable: true, send_failure: Some(NetworkTransferFailure::Busy), status: "partial".into(), ..Default::default() },
        NetworkNodeProbe { region: "Global".into(), provider: "Cloudflare (anycast)".into(), rtt_ms: Some(9.0), recv_mbps: Some(780.0), reachable: true, engine: Some("https".into()), status: "ok (download-only)".into(), ..Default::default() },
        NetworkNodeProbe { region: "US-West".into(), status: "NodeUnreachable".into(), ..Default::default() },
    ];
    let simple = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    assert!(simple.contains("TCP 194 ms │ failed"), "{simple}");
    assert!(simple.contains("Up 430 Mbps") && simple.contains("Down N/A (timeout)"), "{simple}");
    assert!(simple.contains("Up N/A (busy)") && simple.contains("Down 440 Mbps"), "{simple}");
    assert!(simple.contains("Global (Anycast)") && !simple.contains("NodeUnreachable"));
    assert!(simple.contains("US-West [--] │ unreachable"));
    assert_snapshot("network_one_way_anycast_88.txt", &simple);
    for (text, compact) in [
        (yabs_report::markdown::render_markdown(&report), false),
        (render_terminal_with_options(&report, &[], RenderOptions {
            width: 50,
            view: TerminalView::Audit,
            ..RenderOptions::plain_default()
        }), true),
    ] {
        assert!(!text.contains("NodeUnreachable"), "{text}");
        assert!(!text.contains("transfer failed"), "{text}");
        if compact {
            assert!(text.contains("[failed]"), "{text}");
            assert!(text.contains("N/A (busy)") && text.contains("N/A (timeout)"), "{text}");
        } else {
            assert!(text.lines().any(|line| line.contains("AP-East") && line.rsplit('│').next().unwrap().trim() == "failed"), "{text}");
            assert_eq!(text.lines().filter(|line| line.ends_with("partial") && line.contains("failed")).count(), 2, "{text}");
        }
    }
}

#[test]
fn full_preparation_cap_keeps_elapsed_disk_time_and_run_badge() {
    use yabs_core::bench_model::{StageExecution, StageState};
    let mut report = v084_full_fixture();
    report.disk.blocks.clear();
    report.disk.latency_4k.clear();
    report.disk.skipped_reason = Some("Disk preparation did not complete".into());
    report.verdict.watches = vec!["Disk benchmark timed out before completing throughput workloads (wall-clock cap reached)".into()];
    report.timings.disk_ms = 26_500;
    report.timings.preflight_ms = 1_100;
    report.timings.cpu_ms = 31_200;
    report.timings.memory_ms = 5_900;
    report.timings.network_ms = 2_300;
    report.timings.total_ms = 67_000;
    report.timings.budget_capped = Some(true);
    report.timings.stages.push(StageExecution {
        stage: "disk_probe".into(),
        state: StageState::BudgetCapped,
        elapsed_ms: 25_000,
    });
    report.timings.stages.push(StageExecution {
        stage: "disk".into(),
        state: StageState::BudgetCapped,
        elapsed_ms: 1_500,
    });
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(json["timings"]["disk_ms"], 26_500);
    assert_eq!(json["timings"]["stages"][0]["state"], "budget_capped");
    let audit = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    assert!(audit.lines().nth(1).unwrap().contains("[Full · Capped]"), "{audit}");
    assert!(audit.contains("Disk 26.5s (capped)") && !audit.contains("Disk skip"), "{audit}");
    assert!(audit.contains("Disk benchmark timed out before completing throughput workloads") && !audit.contains("4K throughput workload"));
    assert_snapshot("full_disk_preparation_cap_88.txt", &audit);
}

fn v084_full_fixture() -> ReportV1 {
    let mut report = full_warn_fixture();
    report.tool_version = "0.8.4-dev".into();
    report.envelope.tool_version = report.tool_version.clone();
    report
}

#[test]
fn seven_second_run_displays_capped_cpu_without_zero_scores() {
    use yabs_core::bench_model::{Confidence, CpuMethod, NativeCpuKernel, StageExecution, StageState};
    use yabs_core::metric::UnavailReason;

    let mut report = v084_full_fixture();
    report.cpu = CpuBenchResult {
        engine: "native_full".into(),
        score_label: "Native Index · NEON".into(),
        threads_used: 12,
        single_core_score: 4780.0,
        single_core_ops_per_sec: 4_780_000.0,
        sc_cv_pct: Some(0.1),
        sc_iqr_pct: Some(0.1),
        confidence: Some(Confidence::High),
        duration_secs: 30,
        method: Some(CpuMethod {
            native_kernel: Some(NativeCpuKernel::Neon),
            optimization_level: Some("3".into()),
            sha256_kernel: None,
            single_warmup_ms: 800,
            multi_warmup_ms: 0,
            single_window_ms: 6000,
            multi_window_ms: 0,
            multi_throughput_cv_pct: Metric::default(),
            single_slice_scores: vec![4780.0; 24],
            multi_slice_scores: Vec::new(),
        }),
        ..Default::default()
    };
    let stale_memory_reason = "Memory wall-clock budget reached; latency samples retained";
    report.memory = Some(MemoryBenchResult {
        unavailable_reason: Some(UnavailReason::BudgetExceeded),
        skipped_reason: Some(stale_memory_reason.into()),
        ..Default::default()
    });
    report.disk.blocks.clear();
    report.disk.latency_4k.clear();
    report.disk.skipped_reason = Some("Disk wall-clock budget reached".into());
    report.network = NetworkBenchResult { offline_skipped: true, ..Default::default() };
    report.envelope.observer_cpu_overhead_pct = Metric::Unavailable(UnavailReason::InsufficientSamples);
    report.stability = StabilityTelemetry::default();
    report.telemetry_series.clear();
    report.verdict.downgraded = false;
    report.verdict.warnings.clear();
    report.verdict.notes.clear();
    report.verdict.scorecard.cpu.grade = Grade::S;
    report.verdict.scorecard.cpu.health = HealthStatus::Watch;
    report.verdict.scorecard.memory = SubScore { grade: Grade::Na, health: HealthStatus::Watch, detail: "ungraded".into() };
    report.verdict.scorecard.disk = report.verdict.scorecard.memory.clone();
    report.verdict.scorecard.network = SubScore { grade: Grade::Na, health: HealthStatus::Skip, detail: "offline".into() };
    report.verdict.final_title = "Flagship · [WATCH] Usable with Caveats".into();
    report.verdict.watches = vec!["Multi-core CPU benchmark did not complete (wall-clock cap reached)".into()];
    report.verdict.recommended_uses = "Review Watch items before deploying latency-critical workloads".into();
    report.timings = StageTimings {
        preflight_ms: 30,
        cpu_ms: 6830,
        memory_ms: 12,
        total_ms: 7000,
        budget_capped: Some(true),
        stages: [("cpu", 6830), ("memory", 12), ("disk", 0)].into_iter()
            .map(|(stage, elapsed_ms)| StageExecution { stage: stage.into(), state: StageState::BudgetCapped, elapsed_ms })
            .collect(),
        ..Default::default()
    };

    let audit = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    assert!(audit.contains("Multi-Core N/A (capped)") && !audit.contains("Multi-Core 0.0"), "{audit}");
    assert!(audit.contains("(Capped · 6.0s SC / 0ms MC)") && !audit.contains("(30.0s"), "{audit}");
    assert!(audit.contains("24 slices") && audit.contains("0 slices"), "{audit}");
    assert!(audit.contains("Overhead: N/A") && audit.contains("CPU [S · WATCH]"), "{audit}");
    assert!(audit.contains("Memory wall-clock budget reached (no samples completed)"), "{audit}");
    assert!(!audit.contains(stale_memory_reason));
    assert_snapshot("full_cpu_capped_88.txt", &audit);

    let simple = render_terminal_with_options(&report, &[], RenderOptions {
        view: TerminalView::Simple,
        ..RenderOptions::plain_default()
    });
    assert!(simple.contains("Multi N/A (capped)") && simple.contains("CPU [S · WATCH]"), "{simple}");

    report.cpu.single_core_score = 0.0;
    let simple = render_terminal_with_options(&report, &[], RenderOptions {
        view: TerminalView::Simple,
        ..RenderOptions::plain_default()
    });
    assert!(simple.contains("Single N/A (capped)") && simple.contains("Multi N/A (capped)"), "{simple}");
}

#[test]
fn wide_native_disk_readings_keep_totals_at_88_columns() {
    let mut report = quick_pass_fixture();
    for block in &mut report.disk.blocks {
        block.effective_iodepth = Some(32);
        block.read_bw_mbps = 512.0;
        block.write_bw_mbps = 512.0;
        block.read_iops = 125_000.0;
        block.write_iops = 125_000.0;
        block.latency_p50_ms = 12.34;
        block.latency_p99_ms = 1234.0;
    }
    let audit = render_terminal_with_options(&report, &[], RenderOptions {
        width: 88, view: TerminalView::Audit, ..RenderOptions::plain_default()
    });
    assert_max_width(&audit, 88);
    assert!(audit.contains("Total (IOPS)") && audit.contains("P50 / P99"), "{audit}");
    assert!(audit.contains("1.0GB/s(250.0k)") && audit.contains("12.34ms/1.23s"), "{audit}");
}

#[test]
fn audit_custom_disk_size_keeps_the_view_badge() {
    let mut report = v084_full_fixture();
    report.envelope.run_profile = "Custom".into();
    report.disk.test_file_size_mb = 32;
    let audit = render_terminal_with_options(&report, &[], RenderOptions {
        view: TerminalView::Audit,
        ..RenderOptions::plain_default()
    });
    assert!(audit.lines().nth(1).unwrap().contains("[Audit · Custom]"), "{audit}");
}

#[test]
fn capped_memory_announces_retained_latency_only_when_present() {
    use yabs_core::metric::UnavailReason;

    let mut report: ReportV1 = serde_json::from_str(include_str!("../../../schema/fixtures/linux-kvm.json")).unwrap();
    report.envelope.run_profile = "Full".into();
    let memory = report.memory.as_mut().unwrap();
    memory.skipped_reason = Some("Memory wall-clock budget reached".into());
    memory.unavailable_reason = Some(UnavailReason::BudgetExceeded);
    assert!(!memory.method.as_ref().unwrap().latency.is_empty());
    let audit = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    assert!(audit.contains("Memory wall-clock budget reached; latency samples retained"), "{audit}");

    report.memory.as_mut().unwrap().method.as_mut().unwrap().latency.clear();
    let audit = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    assert!(audit.contains("Memory wall-clock budget reached (no samples completed)"), "{audit}");
    assert!(!audit.contains("latency samples retained"));
}

#[test]
fn audit_network_keeps_one_line_per_node_at_88_columns() {
    use yabs_core::bench_model::NetworkTransferFailure::{Busy, Failed, Timeout};

    let mut report = v084_full_fixture();
    report.network.iperf3_used = false;
    report.network.nodes = vec![NetworkNodeProbe {
        region: "Global".into(), provider: "Cloudflare (anycast)".into(), engine: Some("https".into()),
        status: "ok/v4".into(), reachable: true, rtt_ms: Some(9.0), send_mbps: Some(221.0),
        recv_mbps: Some(554.0), ip_family: Some(NetworkIpFamily::Ipv4), ..Default::default()
    }];
    let audit = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    assert!(audit.contains("Mode: Net-HTTP(S)"), "{audit}");
    assert_snapshot("full_http_network_88.txt", audit_network_table(&audit, 1));
    report.network.nodes.push(NetworkNodeProbe {
        ip_family: Some(NetworkIpFamily::Ipv6), status: "ok".into(), rtt_ms: Some(18.0),
        send_mbps: Some(700.0), recv_mbps: Some(900.0), ..report.network.nodes[0].clone()
    });
    let audit = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    let table = audit_network_table(&audit, 2);
    assert_snapshot("full_http_dual_stack_88.txt", &format!("{}\n", table.trim_end()));
    report.network.nodes.pop();
    report.network.nodes.extend([
        ("EU-West", "Clouvider", "partial/v4", Some(87.0), None, Some(530.0), Some(Failed), None),
        ("US-East", "Leaseweb", "Busy", Some(32.0), None, None, Some(Busy), Some(Busy)),
        ("AP-East", "Leaseweb", "Timeout", Some(194.0), None, None, Some(Timeout), Some(Timeout)),
        ("US-West", "Clouvider", "NodeUnreachable", Some(55.0), None, None, Some(Failed), Some(Failed)),
        ("US-East", "Clouvider", "NodeUnreachable", None, None, None, Some(Failed), Some(Failed)),
    ].into_iter().map(|(region, provider, status, rtt_ms, send_mbps, recv_mbps, send_failure, recv_failure)| NetworkNodeProbe {
        region: region.into(), provider: provider.into(), engine: Some("iperf3".into()), status: status.into(),
        reachable: rtt_ms.is_some(), rtt_ms, send_mbps, recv_mbps, send_failure, recv_failure,
        ip_family: (region == "EU-West").then_some(NetworkIpFamily::Ipv6),
        ..Default::default()
    }));
    let audit = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    assert!(audit.contains("Mode: Net-Hybrid"), "{audit}");
    let table = audit_network_table(&audit, 6);
    for status in ["busy", "timeout", "unreachable"] {
        let row = table.lines().find(|line| line.ends_with(status)).unwrap();
        let cells: Vec<_> = row.split('│').map(str::trim).collect();
        assert_eq!(&cells[3..5], &["--", "--"], "{row}");
    }
    assert!(table.lines().any(|line| line.ends_with("partial") && line.contains("failed")));
    assert!(table.lines().any(|line| line.contains("US-West") && line.rsplit('│').next().unwrap().trim() == "failed"));
    let header = table.lines().find(|line| line.trim_start().starts_with("Region")).unwrap();
    assert!(header.split('│').map(str::trim).eq(["Region", "Provider", "IP", "Send", "Recv", "Retr", "RTT", "Status"]));
    assert_snapshot("full_hybrid_network_88.txt", table);
    report.network.note = Some(
        "iperf3 failover: 2 regional pool(s) probed backups; 4 busy port retries".into(),
    );
    let settled = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    let note = settled.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(note.contains("iperf3 failover: 2 regional pool(s) probed backups; 4 busy port retries"), "{settled}");
    assert_max_width(&settled, 88);

    let narrow = render_terminal_with_options(&report, &[], RenderOptions {
        width: 50, view: TerminalView::Audit, ..RenderOptions::plain_default()
    });
    assert!(narrow.contains("Send 221 Mbps · Recv 554 Mbps"), "{narrow}");
}

fn audit_network_table(audit: &str, nodes: usize) -> &str {
    let network_start = audit.find("▸ NETWORK").unwrap();
    let network = audit[network_start..].split_once("▸ FINAL VERDICT").unwrap().0;
    assert!(network.contains("Region") && network.contains("Status"), "{network}");
    assert!(network.contains('┼') && !network.contains("Send 221 Mbps · Recv"), "{network}");
    assert!(network.lines().all(|line| visible_width(line) <= 88), "{network}");
    assert_eq!(network.lines().filter(|line| line.matches('│').count() == 7).count(), nodes + 1);
    assert!(!network.contains("Global (Anycast)") && !network.contains("NodeUnreachable"));
    network
}

#[test]
fn low_ram_notes_and_cache_regions_reflect_observed_geometry() {
    use yabs_core::bench_model::MemoryRegion;
    let mut report = v084_full_fixture();
    report.system.memory.effective_available_bytes = Some(260_151_706);
    report.cpu.duration_secs = 8;
    report.disk.test_file_size_mb = 256;
    report.preflight.cpu_engine = "native_lite".into();
    report.preflight.degraded = true;
    report.preflight.notes = vec!["Low available RAM (248.1 MiB): scaled --full workload to 8s CPU and 256 MiB disk".into()];
    report.disk.adaptive_profile = Some(serde_json::from_value(serde_json::json!({
        "requested_mib": 256, "actual_mib": 256, "low_ram_scaled_from_mib": 1024,
        "estimated_write_mbps": {"state":"measured","value":882.1},
        "estimated_read_iops": {"state":"measured","value":1000.0},
        "speed_class": "standard", "adaptive_downscaled": true, "space_limited": false
    })).unwrap());
    let method = report.memory.as_mut().unwrap().method.as_mut().unwrap();
    method.cache.l1d_bytes = Some(32 * 1024);
    method.cache.l2_bytes = Some(256 * 1024);
    method.cache.llc_bytes = Some(16 * 1024 * 1024);
    let template = method.latency[0].clone();
    method.latency = [
        (128 * 1024, MemoryRegion::L2, 5.82, None),
        (2 << 20, MemoryRegion::L2, 183.11, None),
        (10 << 20, MemoryRegion::Llc, 190.0, None),
    ].into_iter().map(|(working_set_bytes, region, latency_ns, transition)| {
            let mut point = template.clone();
            point.working_set_bytes = working_set_bytes;
            point.region = Some(region);
            point.latency_ns = latency_ns;
            point.min_latency_ns = latency_ns - 0.05;
            point.max_latency_ns = latency_ns + 0.05;
            point.transition_ratio = transition;
            point
        }).collect();
    report.verdict.scorecard.memory.grade = Grade::Na;
    report.verdict.scorecard.memory.health = HealthStatus::Watch;
    report.verdict.scorecard.cpu.health = HealthStatus::Pass;
    report.verdict.scorecard.disk.health = HealthStatus::Pass;
    report.verdict.scorecard.network.health = HealthStatus::Pass;
    report.verdict.downgraded = false;
    report.verdict.final_title = "Mid-Range · [WATCH] Partial verification (memory ungraded)".into();
    report.verdict.warnings.clear();
    report.verdict.watches.clear();
    report.verdict.notes = vec![
        "Memory bandwidth is ungraded (memory budget 63.9 MiB < DRAM target 64.0 MiB)".into(),
        "Disk tested with reduced 256 MiB low-RAM footprint (host cache may contribute)".into(),
    ];
    report.verdict.recommended_uses = "Web apps (review Notes above for unverified subsystems)".into();
    let audit = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    assert!(audit.contains("Preflight note") && audit.contains("Low available RAM (248.1 MiB)"), "{audit}");
    assert!(audit.contains("low-ram · 1024 → 256 MiB") && audit.contains("[Full · Low RAM]"), "{audit}");
    assert!(audit.contains("MEM [- · WATCH]") && audit.contains("review Notes above for unverified subsystems"));
    assert!(audit.contains("Latency step 31.46x") && !audit.contains("page backing may differ"));
    assert!(audit.contains("50/50 randrw"));
    assert!(!audit.contains("Watch 1") && !audit.contains("review Watch items above"));
    for label in ["L2 128 KiB", "LLC 2.0 MiB", "LLC 10.0 MiB"] {
        assert!(audit.contains(label), "{audit}");
    }
    assert_snapshot("full_low_ram_cache_88.txt", &audit);
    report.memory.as_mut().unwrap().method.as_mut().unwrap().cache.l2_bytes = None;
    let unknown = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    assert!(unknown.contains("Working set 2.0 MiB"), "{unknown}");
}

#[test]
fn share_snapshot_uses_the_same_sections_and_ansi_as_the_local_terminal() {
    use yabs_report::terminal::{render_terminal_view, LayoutHint};

    for (report, view, layout) in [
        (quick_pass_fixture(), TerminalView::Simple, LayoutHint::Single),
        (cpu_only_fixture(), TerminalView::Audit, LayoutHint::Single),
        (full_warn_fixture(), TerminalView::Audit, LayoutHint::Tabs),
    ] {
        let options = RenderOptions { width: 88, color: true, view, ascii: false };
        let snapshot = render_terminal_view(&report, options);
        assert_eq!(snapshot.layout_hint, layout);
        assert_eq!(snapshot.width, 88);
        assert_eq!(snapshot.version, 1);
        assert!(snapshot.header_ansi.contains("\x1b[1;38;2;"));
        let complete = render_terminal_with_options(&report, &[], options);
        assert_eq!(snapshot.full_ansi, complete);
        let artifact = ("Report JSON", "/private/benchmark/report.json".to_owned());
        let local = render_terminal_with_options(&report, &[artifact], options);
        assert!(local.contains("/private/benchmark/report.json"));
        assert!(!snapshot.full_ansi.contains("/private/benchmark/report.json"));
        assert!(!snapshot.full_ansi.contains("ARTIFACTS GENERATED"));
        assert!(snapshot.sections.iter().any(|part| part.id == "timing"));
        if layout == LayoutHint::Tabs {
            let mut stitched = snapshot.header_ansi;
            for part in &snapshot.sections {
                if part.id == "timing" {
                    stitched.push_str(&snapshot.verdict_ansi);
                }
                stitched.push_str(&part.ansi);
            }
            assert_eq!(stitched, complete);
        }
        assert_max_width(&complete, 88);
    }
}

fn native_v2_report_fixture() -> ReportV1 {
    use yabs_core::bench_model::{CpuKernelCategory, CpuKernelResult, CpuMethod, CpuSubscores, NativeCpuKernel};
    let mut report = quick_pass_fixture();
    report.suite_revision = 10;
    report.cpu.score_label = "Native v2 · 65/35 · NEON".into();
    report.cpu.threads_used = 4;
    report.cpu.single_core_score = 1480.0;
    report.cpu.multi_core_score = 4920.0;
    report.cpu.sc_cv_pct = Some(0.5);
    report.cpu.subscores = Some(CpuSubscores {
        int_single: 1510.0, fp_single: 1425.0,
        ai_single: None, ai_multi: None,
        int_multi: Some(5010.0), fp_multi: Some(4755.0),
    });
    report.cpu.method = Some(CpuMethod {
        native_kernel: Some(NativeCpuKernel::Neon),
        single_window_ms: 3000, multi_window_ms: 6000,
        ..Default::default()
    });
    report.cpu.kernels = ["int_compress", "int_parse", "int_graph", "int_query", "fp_gemm_filter", "fp_raytrace"]
        .into_iter().enumerate().map(|(i, id)| CpuKernelResult {
            id: id.into(),
            category: if i < 4 { CpuKernelCategory::Integer } else { CpuKernelCategory::FloatingPoint },
            single_ops_per_sec: 420.0, single_score: 1500.0,
            multi_ops_per_sec: Some(1400.0), multi_score: Some(5000.0),
            checksum: "0123456789abcdef".into(), single_round_ops_per_sec: vec![420.0],
            multi_round_ops_per_sec: vec![1400.0; 2],
        }).collect();
    report
}

#[test]
fn native_v3_renders_ai_and_all_eight_kernels() {
    use yabs_core::bench_model::CpuKernelCategory;

    let mut report = native_v2_report_fixture();
    let macos: ReportV1 = serde_json::from_str(include_str!(
        "../../yabs-core/tests/compat_fixtures/v090-macos.json"
    )).unwrap();
    report.system = macos.system;
    report.suite_revision = 11;
    report.cpu.engine = "native-v3-separate-task".into();
    report.cpu.score_label = "Native v3 · 50/30/20 · NEON+DotProd".into();
    let scores = report.cpu.subscores.as_mut().unwrap();
    scores.ai_single = Some(1530.0);
    scores.ai_multi = Some(5120.0);
    for id in ["ai_int8_gemm", "vec_img_conv"] {
        let mut kernel = report.cpu.kernels[0].clone();
        kernel.id = id.into();
        kernel.category = CpuKernelCategory::AiSimd;
        report.cpu.kernels.push(kernel);
    }
    let html = yabs_report::html_svg::render_html(&report);
    assert!(html.contains("Int 1510 · FP 1425 · AI 1530"));
    assert!(html.contains("AI 5120") && html.contains("<th>Category</th>"));
    assert_eq!(html.matches("aria-label=\"CPU kernel details\"").count(), 1);
    let (summary, details) = html.split_once("aria-label=\"CPU kernel details\"").unwrap();
    assert!(summary.find("Throughput floor below P50").unwrap() < summary.find("AI 1530").unwrap());
    let table = details.split_once("</table>").unwrap().0;
    assert_eq!(table.matches("<td>AI</td>").count(), 2);
    for heading in ["SC score", "MC score", "Scaling", "SC ops/s", "MC ops/s"] {
        assert!(table.contains(heading), "missing {heading}");
    }
    for kernel in &report.cpu.kernels {
        assert!(html.contains(&format!(">{}</td>", kernel.id)));
    }
    for width in [50, 88] {
        let output = render_terminal_with_options(&report, &[], RenderOptions {
            width, view: TerminalView::Audit, ..RenderOptions::plain_default()
        });
        assert_max_width(&output, width);
        let tail = &output[output.find("▸ CPU BENCHMARK").unwrap()..];
        let (cpu, _) = tail.split_once("▸ MEMORY").unwrap();
        assert!(cpu.contains("16 slices per round") && cpu.contains("AI 1530"));
        assert!(cpu.contains("ai_int8_gemm") && cpu.contains("vec_img_conv"));
        assert_snapshot(&format!("native_v3_audit_cpu_{width}.txt"), cpu.trim_end());
    }
    let simple = render_terminal_with_options(&report, &[], RenderOptions {
        width: 50, view: TerminalView::Simple, ..RenderOptions::plain_default()
    });
    assert_max_width(&simple, 50);
    assert!(simple.contains("AI 1530") && simple.contains("AI 5120"));
}

#[test]
fn native_v2_cpu_sections_fit_88_columns() {
    let report = native_v2_report_fixture();
    for view in [TerminalView::Simple, TerminalView::Audit] {
        let output = render_terminal_with_options(&report, &[], RenderOptions { width: 88, view, ..RenderOptions::plain_default() });
        assert_max_width(&output, 88);
        let cpu_text: String = output.lines().skip_while(|line| {
            if view == TerminalView::Audit { !line.contains("CPU BENCHMARK") } else { !line.contains("CPU ") }
        }).take_while(|line| {
            if view == TerminalView::Audit { !line.contains("MEMORY BANDWIDTH") } else { !line.contains("Contention") }
        }).collect::<Vec<_>>().join("\n");
        assert!(cpu_text.contains("Subscores") && cpu_text.contains("Native v2 · 65/35 · NEON"));
        if view == TerminalView::Audit {
            assert!(cpu_text.contains("CPU Rounds") && cpu_text.contains("fp_gemm_filter"));
            assert_snapshot("native_v2_audit_cpu_88.txt", &cpu_text);
        } else {
            assert!(cpu_text.contains("Single 1480 (±0.5%)"));
            assert_snapshot("native_v2_simple_cpu_88.txt", &cpu_text);
        }
    }
}

#[test]
fn single_thread_kernel_table_reports_sustained_results_without_self_scaling() {
    let mut report = native_v2_report_fixture();
    report.cpu.threads_used = 1;
    for kernel in &mut report.cpu.kernels {
        kernel.multi_score = Some(kernel.single_score * 1.10);
    }
    let rendered = render_terminal_with_options(&report, &[], RenderOptions {
        width: 88, view: TerminalView::Audit, ..RenderOptions::plain_default()
    });
    let table = rendered.lines().skip_while(|line| !line.contains("CPU Rounds"))
        .take_while(|line| !line.is_empty()).collect::<Vec<_>>().join("\n");
    assert_max_width(&rendered, 88);
    assert!(table.contains("1T 2") && table.contains("Scaling"));
    assert!(table.lines().filter(|line| line.ends_with("--")).count() == 6);
    assert!(!table.contains("1.10x"));
    assert_snapshot("native_v2_one_thread_kernels_88.txt", &table);
}

#[test]
fn soak_banner_and_observation_window_fit_88_columns_when_cpu_only() {
    let mut report = native_v2_report_fixture();
    report.envelope.run_profile = "Soak".into();
    report.cpu.duration_secs = 126;
    let method = report.cpu.method.as_mut().unwrap();
    method.single_window_ms = 6000;
    method.multi_window_ms = 120_012;
    for kernel in &mut report.cpu.kernels {
        kernel.single_round_ops_per_sec = vec![420.0; 2];
        kernel.multi_round_ops_per_sec = vec![1400.0; 40];
    }
    report.memory = None;
    report.disk.blocks.clear();
    report.disk.skipped_reason = Some("skipped by --skip-disk".into());
    report.network.offline_skipped = true;
    report.verdict.final_title = "Mid-Range · [PASS] No instability observed (120s sustained window)".into();
    let rendered = render_terminal_with_options(&report, &[], RenderOptions::plain_default());
    assert_max_width(&rendered, 88);
    assert!(rendered.contains("[Soak]"));
    assert!(rendered.contains("CPU Rounds") && rendered.contains("MC 40"));
    assert!(rendered.contains("120s sustained window") && rendered.contains("No instability observed"));
    assert_snapshot("soak_cpu_88.txt", &rendered);
    let simple = render_terminal_with_options(&report, &[], RenderOptions {
        view: TerminalView::Simple, ..RenderOptions::plain_default()
    });
    assert_max_width(&simple, 88);
    assert!(simple.contains("[Soak]") && simple.contains("120s sustained window"));
}

#[test]
fn audit_shows_bandwidth_dispersion_and_guest_busy_at_both_widths() {
    let mut report = full_warn_fixture();
    report.memory.as_mut().unwrap().method.as_mut().unwrap().bandwidth_cv_pct =
        Some([11.1, 22.2, 33.3]);
    report.stability.idle_cpu_busy_pct = Some(20.1);
    for width in [50, 88] {
        let text = render_terminal_with_options(&report, &[], RenderOptions {
            width, view: TerminalView::Audit, ..RenderOptions::plain_default()
        });
        assert_max_width(&text, width);
        for value in ["Bandwidth CV", "Read 11.1%", "Write 22.2%", "Copy 33.3%", "Idle-window CPU busy 20.1%"] {
            assert!(text.contains(value), "{value} missing at {width} columns: {text}");
        }
    }
}
