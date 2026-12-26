use yabs_core::bench_model::ReportV1;
use yabs_core::rating::HealthStatus;
use yabs_scoring::evaluate;

const LINUX: &str = include_str!("../../../schema/fixtures/linux-kvm.json");
const MACOS: &str = include_str!("../../../schema/fixtures/macos-arm64.json");
const LEGACY: &str = include_str!("../../../schema/fixtures/legacy-v1-1.json");

#[test]
fn small_ports_require_two_healthy_directions() {
    use yabs_core::bench_model::{NetworkBenchResult, NetworkNodeProbe};
    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    for engine in ["https", "iperf3"] {
        for (send, recv, loss, grade) in [
            (85., Some(54.), None, "C"), (50., Some(50.), None, "C"),
            (100., Some(100.), None, "C"), (85., Some(49.9), None, "D"),
            (85., None, None, "D"), (85., Some(54.), Some(20.), "D"),
        ] {
            report.network = NetworkBenchResult {
                iperf3_used: engine == "iperf3",
                nodes: vec![NetworkNodeProbe {
                    engine: Some(engine.into()), reachable: true,
                    status: if recv.is_some() { "ok" } else { "partial" }.into(),
                    send_mbps: Some(send), recv_mbps: recv, retransmit_pct: loss,
                    ..Default::default()
                }],
                ..Default::default()
            };
            let v = evaluate(&report);
            assert_eq!(v.scorecard.network.grade.as_str(), grade, "{engine} {send}/{recv:?} {loss:?}");
        }
    }
}

#[test]
fn network_grades_distinguish_egress_quality_and_coverage() {
    use yabs_core::bench_model::{NetworkBenchResult, NetworkNodeProbe};

    for (name, rates, retransmits, grade, health) in [
        ("3.4 Gbps clean", &[3400., 640., 530., 360., 300.][..], 0, "S", HealthStatus::Pass),
        ("500 Mbps with heavy retransmits", &[500., 480., 440., 380., 300.], 31_131, "C", HealthStatus::Warn),
        ("76k retransmits with lost and slow routes", &[650., 410., 400., 30., 0.], 76_000, "D", HealthStatus::Warn),
        ("Cloudflare HTTPS only", &[520.], 0, "B", HealthStatus::Watch),
    ] {
        let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
        let nodes = rates.iter().enumerate().map(|(index, &rate)| {
            let regional = index > 0;
            let measured = rate > 0.0;
            NetworkNodeProbe {
                region: if regional { format!("Region {index}") } else { "Global".into() },
                provider: if regional { "Fixture" } else { "Cloudflare (anycast)" }.into(),
                host: if regional { "iperf.example.test" } else { "speed.cloudflare.com" }.into(),
                engine: Some(if regional { "iperf3" } else { "https" }.into()),
                status: if measured { "ok" } else { "timeout" }.into(),
                reachable: measured,
                rtt_ms: measured.then_some(if regional { 180.0 } else { 6.0 }),
                send_mbps: measured.then_some(rate),
                recv_mbps: measured.then_some(rate),
                retransmits: (index == 1).then_some(retransmits),
                ..Default::default()
            }
        }).collect();
        report.network = NetworkBenchResult { iperf3_used: rates.len() > 1, nodes, ..Default::default() };
        let verdict = evaluate(&report);
        assert_eq!(verdict.scorecard.network.grade.as_str(), grade, "{name}");
        assert_eq!(verdict.scorecard.network.health, health, "{name}");
        assert_eq!(verdict.notes.iter().any(|note| note.contains("Cloudflare HTTPS path was measured")
            && note.contains("Cross-region routes and TCP retransmissions")), rates.len() == 1, "{name}");
        if rates.contains(&30.0) {
            assert!(verdict.watches.iter().any(|finding| finding.contains("below 50 Mbps")));
        }
    }
}

#[test]
fn rendered_disk_verdict_rates_low_iops_tail_and_discloses_small_high_grade_footprint() {
    use yabs_core::{bench_model::DiskAdaptiveProfile, metric::Metric};

    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    report.disk.effective_iodepth = 32;
    let block = report.disk.blocks.iter_mut().find(|block| block.block_size == "4K").unwrap();
    block.read_iops = 950.0;
    block.write_iops = 950.0;
    block.latency_p99_ms = 205.0;
    let qd1 = report.disk.latency_4k.iter_mut().find(|sample| sample.iodepth == 1).unwrap();
    qd1.p99_ms = 8.5;
    for (p99, qd1, expected) in [(205.0, 2.0, "D"), (40.0, 8.5, "D"), (40.0, 2.0, "C")] {
        report.disk.blocks.iter_mut().find(|block| block.block_size == "4K").unwrap().latency_p99_ms = p99;
        report.disk.latency_4k.iter_mut().find(|sample| sample.iodepth == 1).unwrap().p99_ms = qd1;
        assert_eq!(evaluate(&report).scorecard.disk.grade.as_str(), expected);
    }

    // Isolate the 512K tail from the historical sample's larger 1M tail.
    let one_mib = report.disk.blocks.iter_mut().find(|block| block.block_size == "1M").unwrap();
    one_mib.latency_p99_ms = 50.0;
    let block = report.disk.blocks.iter_mut().find(|block| block.block_size == "4K").unwrap();
    block.read_iops = 30_000.0;
    block.write_iops = 30_000.0;
    let large = report.disk.blocks.iter_mut().find(|block| block.block_size == "512K").unwrap();
    large.latency_p99_ms = 62.0;
    large.effective_iodepth = Some(32);
    report.disk.test_file_size_mb = 256;
    report.disk.adaptive_profile = Some(DiskAdaptiveProfile {
        requested_mib: 256, low_ram_scaled_from_mib: Some(1024), actual_mib: 256,
        estimated_write_mbps: Metric::default(), estimated_read_iops: Metric::default(),
        speed_class: "fast".into(), adaptive_downscaled: true, space_limited: false,
    });
    let verdict = evaluate(&report);
    assert!(matches!(verdict.scorecard.disk.grade.as_str(), "A" | "S"));
    assert!(verdict.notes.iter().any(|note| note.contains("High-queue 512K disk P99 reached 62.0 ms")));
    assert!(verdict.notes.iter().any(|note| note == "Disk tested with reduced 256 MiB low-RAM footprint (host cache may contribute)"));
}

#[test]
fn peak_bandwidth_cv_adds_only_one_note_without_changing_the_verdict() {
    for bypassed in [true, false] {
        let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
        let memory = report.memory.as_mut().unwrap();
        memory.l3_bypassed = Some(bypassed);
        memory.method.as_mut().unwrap().bandwidth_cv_pct = None;
        let baseline = evaluate(&report);
        for (cv, expected) in [
            ([19.99, 0.0, 1.0], None),
            ([20.0, 8.0, 3.0], Some("±20.0% CV")),
            ([21.0, 42.9, 35.0], Some("±42.9% CV")),
            ([0.0, 0.0, 23.7], Some("±23.7% CV")),
            ([f64::INFINITY, f64::NAN, 2.0], None),
        ] {
            report.memory.as_mut().unwrap().method.as_mut().unwrap().bandwidth_cv_pct = Some(cv);
            let mut verdict = evaluate(&report);
            if let Some(value) = expected {
                let note = verdict.notes.pop().unwrap();
                assert!(note.contains("Memory bandwidth") && note.contains(value), "{note}");
            }
            assert_eq!(verdict, baseline);
        }
        let memory = report.memory.as_mut().unwrap();
        memory.skipped_reason = Some("Memory bandwidth did not complete".into());
        memory.method.as_mut().unwrap().bandwidth_cv_pct = Some([42.9; 3]);
        assert!(!evaluate(&report).notes.iter().any(|note| note.contains("42.9% CV")));
    }
}

#[test]
fn memory_note_distinguishes_below_target_from_incomplete_workload() {
    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    let memory = report.memory.as_mut().unwrap();
    memory.l3_bypassed = Some(false);
    let method = memory.method.as_mut().unwrap();
    method.allocation_budget_bytes = 639 * (1 << 20) / 10;
    method.dram_target_bytes = 64 << 20;
    let notes = evaluate(&report).notes;
    assert!(notes.iter().any(|note| note.contains("63.9 MiB < DRAM target 64.0 MiB")));
    assert!(!notes.iter().any(|note| note.contains("workload did not complete")));
    report.memory.as_mut().unwrap().skipped_reason = Some("Memory bandwidth did not complete".into());
    let notes = evaluate(&report).notes;
    assert!(notes.iter().any(|note| note.contains("bandwidth workload did not complete")));
    assert!(!notes.iter().any(|note| note.contains("DRAM target")));
}

#[test]
fn verified_cloud_dram_keeps_bandwidth_grade_and_reports_pressure() {
    use yabs_core::metric::Metric;

    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    let memory = report.memory.as_mut().unwrap();
    memory.threads_used = 4;
    memory.seq_read_gbps = 57.1;
    memory.seq_write_gbps = 42.1;
    memory.seq_copy_gbps = 44.2;
    assert_eq!(memory.l3_bypassed, Some(true));
    let dram = memory.method.as_mut().unwrap().latency.last_mut().unwrap();
    dram.thp_pmd_bytes_before = Metric::Measured(dram.working_set_bytes);
    dram.thp_pmd_bytes = dram.thp_pmd_bytes_before;

    for (latency, pressure, expected) in [
        (130.1, 0.0, HealthStatus::Pass),
        (175.0, 0.0, HealthStatus::Watch),
        (135.0, 3.5, HealthStatus::Watch),
        (231.0, 3.5, HealthStatus::Warn),
    ] {
        let memory = report.memory.as_mut().unwrap();
        memory.dram_lat_ns = Some(latency);
        memory.method.as_mut().unwrap().latency.last_mut().unwrap().latency_ns = latency;
        report.stability.psi_mem_some_pct = Metric::Measured(pressure);
        let verdict = evaluate(&report);
        assert_eq!(verdict.scorecard.memory.health, expected, "{latency} ns / {pressure}% PSI");
        if expected == HealthStatus::Pass {
            assert_eq!(verdict.scorecard.memory.grade.as_str(), "B");
        }
    }
}

#[test]
fn staged_cpu_psi_distinguishes_saturation_from_contention() {
    use yabs_core::metric::Metric;
    use yabs_core::rating::StabilityTelemetry;

    let mut report: ReportV1 = serde_json::from_str(MACOS).unwrap();
    report.memory = None;
    report.cpu.single_core_score = 3567.0;
    for (threads, capacity, idle, single, mc, cv, floor, throttle, saturated, health) in [
        (4, 4.0, Some(0.8), 1.2, 38.1, 0.2, 0.4, 0.0, Some(true), HealthStatus::Pass),
        (4, 4.0, Some(0.8), 1.2, 28.0, 0.2, 14.5, 0.0, Some(false), HealthStatus::Warn),
        (4, 4.0, Some(0.8), 12.0, 28.0, 0.2, 0.4, 0.0, Some(false), HealthStatus::Warn),
        (1, 1.0, Some(1.0), 25.0, 25.0, 0.5, 0.6, 0.0, Some(true), HealthStatus::Pass),
        (1, 1.0, Some(16.0), 25.0, 25.0, 0.5, 0.6, 0.0, Some(false), HealthStatus::Warn),
        (2, 2.0, Some(0.8), 1.2, 38.1, 0.2, 0.4, 0.0, Some(true), HealthStatus::Pass),
        (2, 2.0, None, 1.2, 38.1, 0.2, 0.4, 0.0, None, HealthStatus::Warn),
        (2, 2.0, Some(0.8), 1.2, 38.1, 0.2, 0.4, 3.0, Some(false), HealthStatus::Warn),
    ] {
        let mut telemetry = StabilityTelemetry {
            avg_steal_pct: Metric::Measured(0.0),
            cgroup_throttled_pct: Metric::Measured(throttle),
            psi_cpu_some_pct: Metric::Measured(mc),
            idle_cpu_psi_pct: idle.map(Metric::Measured),
            single_core_cpu_psi_pct: Some(Metric::Measured(single)),
            multi_core_cpu_psi_pct: Some(Metric::Measured(mc)),
            cpu_psi_capacity: Some(capacity),
            sustained_p95_floor_drop_pct: Metric::Measured(floor),
            ..Default::default()
        };
        telemetry.self_induced_cpu_psi = telemetry.assess_cpu_psi(threads, Some(cv));
        assert_eq!(telemetry.self_induced_cpu_psi, saturated);
        report.stability = telemetry;
        report.cpu.threads_used = threads;
        report.cpu.mc_cv_pct = Some(cv);
        assert_eq!(evaluate(&report).scorecard.cpu.health, health);
    }
}

#[test]
fn replays_golden_verdicts_from_the_measurements() {
    // Replay saved measurements with the current scoring policy without rewriting the fixtures.
    for (file, fixture) in [("linux-kvm", LINUX), ("macos-arm64", MACOS)] {
        let mut report: ReportV1 = serde_json::from_str(fixture).unwrap();
        let expected = std::mem::take(&mut report.verdict);
        let actual = evaluate(&report);
        assert_eq!(
            actual.scorecard.cpu.grade, expected.scorecard.cpu.grade,
            "{file}"
        );
        assert_eq!(actual.scorecard.memory, expected.scorecard.memory, "{file}");
        assert_eq!(actual.scorecard.disk, expected.scorecard.disk, "{file}");
        if file == "linux-kvm" {
            assert_eq!(actual.scorecard.network.grade.as_str(), "D");
            assert_eq!(actual.scorecard.network.health, HealthStatus::Warn);
            assert_eq!(actual.scorecard.network.detail, "Best tested path 526 Mbps");
        } else {
            assert_eq!(actual.scorecard.network, expected.scorecard.network, "{file}");
        }
    }
}

#[test]
fn legacy_score_label_and_measured_zero_can_be_replayed() {
    let mut report: ReportV1 = serde_json::from_str(LEGACY).unwrap();
    assert_eq!(report.stability.avg_steal_pct.value(), Some(0.0));
    let from_label = evaluate(&report);
    report.cpu.score_scale = Some(yabs_core::rating::ScoreScale::NativeIndex);
    assert_eq!(evaluate(&report), from_label);
    assert!(!from_label.downgraded);
}

#[test]
fn failed_disk_work_is_distinct_from_a_planned_skip() {
    let mut report: ReportV1 = serde_json::from_str(MACOS).unwrap();
    assert_eq!(evaluate(&report).scorecard.disk.health, HealthStatus::Skip);
    report.disk.queue_depth = "N/A".into();
    report.disk.skipped_reason = Some("Could not initialize the disk engine".into());
    assert_eq!(evaluate(&report).scorecard.disk.health, HealthStatus::Watch);
}

#[test]
fn dedirock_jitter_and_storage_findings_drive_separate_advice() {
    use yabs_core::metric::Metric;
    use yabs_core::rating::StabilityTelemetry;

    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/dedirock-jitter.json")).unwrap();
    let number = |key: &str| fixture[key].as_f64().unwrap();
    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    report.system.cpu.available_cpus = vec![0];
    report.cpu.threads_used = 1;
    report.cpu.single_core_score = 426.0;
    report.memory = None;
    report.network.offline_skipped = true;
    for (cpu_warn, disk_warn, reason) in [
        (true, false, "due to active host contention or CPU jitter"),
        (false, true, "due to active storage contention / I/O stalls"),
        (true, true, "due to active host and storage contention"),
    ] {
        report.stability = StabilityTelemetry {
            psi_cpu_some_pct: Metric::Measured(number("cpu_psi_pct")),
            avg_steal_pct: Metric::Measured(number("host_steal_pct")),
            sustained_p95_floor_drop_pct: Metric::Measured(if cpu_warn { number("sustained_floor_drop_pct") } else { 0.0 }),
            sustained_jitter_bad_samples: if cpu_warn { fixture["degraded_slices"].as_u64().unwrap() as usize } else { 0 },
            ..Default::default()
        };
        report.cpu.mc_cv_pct = cpu_warn.then(|| number("multi_cv_pct"));
        for probe in &mut report.disk.latency_4k {
            probe.p99_ms = number(if disk_warn { "stalled_disk_p99_ms" } else { "healthy_disk_p99_ms" });
        }
        let verdict = evaluate(&report);
        assert_eq!(verdict.scorecard.cpu.health == HealthStatus::Warn, cpu_warn);
        assert_eq!(verdict.scorecard.disk.health == HealthStatus::Warn, disk_warn);
        assert!(verdict.recommended_uses.ends_with(reason), "{verdict:?}");
        if !disk_warn {
            assert!(!verdict.recommended_uses.contains("storage"));
        }
    }
}

#[test]
fn capped_multi_core_keeps_single_core_grade_with_watch_health() {
    use yabs_core::bench_model::{StageExecution, StageState};

    let mut report: ReportV1 = serde_json::from_str(MACOS).unwrap();
    report.cpu.single_core_score = 4780.0;
    report.cpu.multi_core_score = 0.0;
    report.cpu.method = None;
    report.stability = Default::default();
    report.timings.stages.push(StageExecution {
        stage: "cpu".into(), state: StageState::BudgetCapped, elapsed_ms: 6800,
    });
    let verdict = evaluate(&report);
    assert_eq!(verdict.scorecard.cpu.grade.as_str(), "S");
    assert_eq!(verdict.scorecard.cpu.health, HealthStatus::Watch);
    assert!(verdict.watches.iter().any(|watch|
        watch == "Multi-core CPU benchmark did not complete (wall-clock cap reached)"
    ));
}

#[test]
fn capped_disk_reports_empty_throughput_even_if_latency_was_measured() {
    use yabs_core::bench_model::{StageExecution, StageState};
    use yabs_core::rating::Grade;
    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    report.disk.blocks.clear();
    assert!(!report.disk.latency_4k.is_empty());
    for stage in ["disk", "disk_probe"] {
        report.timings.stages.push(StageExecution {
            stage: stage.into(), state: StageState::BudgetCapped, elapsed_ms: 9300,
        });
        let verdict = evaluate(&report);
        assert_eq!(verdict.scorecard.disk.health, HealthStatus::Watch);
        assert_eq!(verdict.scorecard.disk.grade, Grade::Na);
        assert!(verdict.watches.iter().any(|line| line ==
            "Disk benchmark timed out before completing throughput workloads (wall-clock cap reached)"), "{verdict:?}");
        assert!(verdict.watches.iter().all(|line| !line.contains("4K throughput workload")));
        // A capped probe can also leave no latency samples.
        report.timings.stages.pop();
        report.disk.latency_4k.clear();
    }
}

#[test]
fn successful_download_only_failover_recovers_missing_download_without_faking_upload() {
    use yabs_core::bench_model::{NetworkBenchResult, NetworkNodeProbe, NetworkTransferFailure};

    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    let backup = NetworkNodeProbe {
        region: "US-West".into(), provider: "Vultr (Los Angeles)".into(), engine: Some("https".into()),
        reachable: true, recv_mbps: Some(500.0), send_failure: Some(NetworkTransferFailure::NotConfigured),
        status: "ok (download-only)".into(), failover_used: true, ..Default::default()
    };
    for (send, recv, partial) in [
        (None, None, false),
        (Some(200.0), None, false),
        (None, Some(300.0), true),
    ] {
        let primary = NetworkNodeProbe {
            region: "Global".into(), provider: "Cloudflare (anycast)".into(),
            engine: Some("https".into()), reachable: send.is_some() || recv.is_some(),
            status: if send.is_none() && recv.is_none() { "NodeUnreachable" } else { "partial" }.into(),
            send_mbps: send, recv_mbps: recv,
            send_failure: send.is_none().then_some(NetworkTransferFailure::Timeout),
            recv_failure: recv.is_none().then_some(NetworkTransferFailure::Timeout),
            ..Default::default()
        };
        report.network = NetworkBenchResult { nodes: vec![primary, backup.clone()], ..Default::default() };
        let verdict = evaluate(&report);
        assert_eq!(verdict.scorecard.network.health, HealthStatus::Watch, "{verdict:?}");
        assert_eq!(verdict.scorecard.network.detail, "Best tested path 500 Mbps");
        assert_eq!(verdict.watches.iter().any(|watch| watch.contains("single-direction HTTP(S)")), partial);
    }
}

#[test]
fn buffered_disk_throughput_never_contributes_a_grade() {
    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    assert!(report.disk.blocks.iter().any(|block| block.block_size == "4K" && block.read_iops > 0.0));
    report.disk.direct_io_effective = false;
    let verdict = evaluate(&report);
    assert_eq!(verdict.scorecard.disk.grade.as_str(), "-");
    assert_eq!(verdict.scorecard.disk.health, HealthStatus::Watch);
    assert!(verdict.watches.iter().any(|line| line.contains("Direct-IO OFF") && line.contains("ungraded")));
}

#[test]
fn http_partial_watch_names_http_instead_of_iperf() {
    use yabs_core::bench_model::{NetworkBenchResult, NetworkNodeProbe};
    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    report.network = NetworkBenchResult {
        nodes: vec![NetworkNodeProbe {
            region: "Global".into(), provider: "Cloudflare (anycast)".into(),
            reachable: true, status: "partial".into(), engine: Some("https".into()),
            recv_mbps: Some(412.0), ..Default::default()
        }], ..Default::default()
    };
    let verdict = evaluate(&report);
    assert!(verdict.watches.iter().any(|line| line == "1 of 1 endpoints completed single-direction HTTP(S) transfer only"), "{verdict:?}");
    assert!(!verdict.watches.iter().any(|line| line.contains("iperf3") || line.contains("regional endpoints")));
    let mut mirror = report.network.nodes[0].clone();
    mirror.engine = Some("iperf3".into());
    report.network.nodes.push(mirror);
    report.network.iperf3_used = true;
    let verdict = evaluate(&report);
    assert!(verdict.watches.iter().any(|line| line == "1 of 2 endpoints completed single-direction iperf3 only"));
}

#[test]
fn cpu_contention_and_noise_golden_cases() {
    use yabs_core::metric::Metric;
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("fixtures/cpu-contention.json")).unwrap();
    for case in cases {
        let mut report: ReportV1 = serde_json::from_str(MACOS).unwrap();
        report.cpu.single_core_score = 3567.0;
        report.memory = None;
        report.stability.avg_steal_pct = Metric::Measured(case["steal"].as_f64().unwrap());
        report.stability.psi_cpu_some_pct = Metric::Measured(case["psi"].as_f64().unwrap());
        report.stability.cgroup_throttled_pct =
            Metric::Measured(case["throttle"].as_f64().unwrap());
        report.cpu.sc_cv_pct = case["cv"].as_f64();
        let verdict = evaluate(&report);
        assert_eq!(verdict.scorecard.cpu.grade.as_str(), "S");
        assert_eq!(
            serde_json::to_value(verdict.scorecard.cpu.health).unwrap(),
            case["health"],
            "{}",
            case["name"]
        );
        assert!(verdict
            .final_title
            .contains(case["title"].as_str().unwrap()));
        if case["name"] == "moderate_variance" {
            assert!(verdict.notes.iter()
                .any(|finding| finding == "Moderate measurement variance (±8.2% CV)"));
            assert!(verdict.watches.iter().all(|finding| !finding.contains("measurement variance")));
        } else if case["name"] == "noisy" {
            assert!(verdict.watches.iter()
                .any(|finding| finding.contains("High measurement variance (±15.0% CV)")));
        }
    }
}

#[test]
fn apex_and_flagship_profiles_do_not_share_a_name() {
    let mut report: ReportV1 = serde_json::from_str(MACOS).unwrap();
    report.cpu.single_core_score = 3500.0;
    assert_eq!(evaluate(&report).short_label, "Flagship");
    report.cpu.single_core_score = 4800.0;
    let verdict = serde_json::to_value(evaluate(&report)).unwrap();
    for field in ["tier", "tier_name", "short_label"] {
        assert_eq!(verdict[field], "Apex", "{field}");
    }
}

#[test]
fn high_queue_one_mebibyte_latency_does_not_trigger_tail_alert() {
    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    report
        .disk
        .blocks
        .iter_mut()
        .find(|b| b.block_size == "1M")
        .unwrap()
        .latency_p99_ms = 325.0;
    for probe in &mut report.disk.latency_4k {
        probe.p99_ms = 2.0;
    }
    let verdict = evaluate(&report);
    assert!(!verdict
        .warnings
        .iter()
        .chain(&verdict.watches)
        .any(|finding| finding.contains("storage tail latency")));
    report.disk.latency_4k[0].p99_ms = 51.0;
    assert!(evaluate(&report)
        .warnings
        .iter()
        .any(|finding| finding.contains("storage tail latency")));
}

#[test]
fn ungraded_memory_never_produces_a_pass_profile() {
    let report: ReportV1 = serde_json::from_str(MACOS).unwrap();
    let verdict = evaluate(&report);
    assert_eq!(verdict.scorecard.memory.health, HealthStatus::Watch);
    assert!(verdict.final_title.contains("[WATCH] Partial verification (memory ungraded)"));
    assert!(!verdict.final_title.contains("Entry / Budget"));
}

#[test]
fn near_target_stream_buffers_keep_the_same_memory_rating_as_full_target_buffers() {
    use yabs_core::metric::Metric;

    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    report.stability.psi_mem_some_pct = Metric::Measured(0.0);
    let mib = 1 << 20;
    for (working_set, largest, grade, health) in [
        (64 * mib, 64 * mib, "C", HealthStatus::Pass),
        (639 * mib / 10, 62 * mib, "C", HealthStatus::Pass),
        (60 * mib, 60 * mib, "-", HealthStatus::Watch),
        (639 * mib / 10, 16 * mib, "-", HealthStatus::Watch),
    ] {
        let memory = report.memory.as_mut().unwrap();
        memory.threads_used = 1;
        memory.seq_copy_gbps = 8.0;
        memory.dram_lat_ns = None;
        let method = memory.method.as_mut().unwrap();
        method.cache.llc_bytes = Some(16 * mib);
        method.bandwidth_llc_bytes = Some(16 * mib);
        method.bandwidth_target_array_bytes = Some(32 * mib);
        method.bytes_per_bandwidth_array = working_set / 2;
        for sample in &mut method.latency {
            sample.working_set_bytes = sample.working_set_bytes.min(largest);
        }
        let last = method.latency.last_mut().unwrap();
        last.working_set_bytes = largest;
        last.latency_ns = 100.0;
        last.region = None;
        memory.l3_bypassed = method.bandwidth_cache_bypassed();

        let verdict = evaluate(&report);
        assert_eq!(verdict.scorecard.memory.grade.as_str(), grade);
        assert_eq!(verdict.scorecard.memory.health, health);
        assert_eq!(verdict.notes.iter().any(|note| note.contains("Memory bandwidth is ungraded")), grade == "-");
    }
}

#[test]
fn debug_scores_are_recorded_but_do_not_grade_the_processor() {
    let mut report: ReportV1 = serde_json::from_str(MACOS).unwrap();
    report.cpu.single_core_score = 258.0;
    report.cpu.method.as_mut().unwrap().optimization_level = Some("0".into());
    let verdict = evaluate(&report);
    assert_eq!(verdict.scorecard.cpu.grade.as_str(), "-");
    assert_eq!(verdict.scorecard.cpu.health, HealthStatus::Watch);
    assert!(verdict.final_title.contains("unoptimized CPU build"));
    assert_eq!(report.cpu.single_core_score, 258.0);
}

#[test]
fn real_low_queue_stalls_still_warn_and_a_clean_measured_tail_passes() {
    use yabs_core::bench_model::DiskLatencyProbe;

    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    report.disk.latency_4k = vec![
        DiskLatencyProbe { iodepth: 1, p50_ms: 1.0, p99_ms: 2.0, operations: 120 },
        DiskLatencyProbe { iodepth: 4, p50_ms: 1.0, p99_ms: 3.6, operations: 400 },
    ];
    assert_eq!(evaluate(&report).scorecard.disk.health, HealthStatus::Pass);
    report.disk.latency_4k[0].p99_ms = 25.47;
    let verdict = evaluate(&report);
    assert_eq!(verdict.scorecard.disk.health, HealthStatus::Warn);
    assert!(verdict.warnings.iter().any(|warning| warning.contains("Severe storage tail latency")));

    report.disk.latency_4k.swap_remove(0);
    report.disk.latency_4k[0].p99_ms = 25.47;
    assert_eq!(evaluate(&report).scorecard.disk.health, HealthStatus::Warn);
}

#[test]
fn busy_iperf_pools_do_not_mask_real_failures_or_retransmits() {
    use yabs_core::bench_model::{NetworkBenchResult, NetworkNodeProbe};

    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    let node = |region: &str, status: &str| NetworkNodeProbe {
        region: region.into(), engine: Some("iperf3".into()), status: status.into(),
        ..Default::default()
    };
    let mut ok = node("EU-West", "ok");
    ok.reachable = true;
    ok.send_mbps = Some(850.0);
    ok.recv_mbps = Some(850.0);
    report.network = NetworkBenchResult {
        iperf3_used: true, nodes: vec![ok], ..Default::default()
    };
    let baseline = evaluate(&report);
    report.network.nodes.push(node("US-East", "busy"));
    let busy = evaluate(&report);
    assert_eq!(busy.scorecard.network, baseline.scorecard.network);
    assert_eq!(busy.watches, baseline.watches);
    assert_eq!(busy.warnings, baseline.warnings);
    assert!(busy.notes.iter().any(|note| note.contains("excluded from health penalty")));

    for status in ["timeout", "unreachable", "failed"] {
        report.network.nodes.push(node("US-West", status));
        let verdict = evaluate(&report);
        assert!(matches!(verdict.scorecard.network.health, HealthStatus::Watch | HealthStatus::Warn));
        assert!(verdict.watches.iter().chain(&verdict.warnings).any(|msg| msg.contains("1 of 2 endpoints")));
        report.network.nodes.pop();
    }
    report.network.nodes[0].retransmits = Some(50_000);
    let congested = evaluate(&report);
    assert_eq!(congested.scorecard.network.health, HealthStatus::Warn);
    assert!(congested.warnings.iter().any(|note| note.contains("Heavy TCP retransmissions")));
}

#[test]
fn confirmed_unreachable_public_pool_with_healthy_cloudflare_is_a_note() {
    use yabs_core::bench_model::{Iperf3Diagnostics, Iperf3FailureDetail, NetworkBenchResult, NetworkManifestSource, NetworkNodeProbe};

    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    let primary = NetworkNodeProbe {
        region: "Global".into(), provider: "Cloudflare (anycast)".into(),
        host: "speed.cloudflare.com".into(), engine: Some("https".into()),
        reachable: true, status: "ok".into(), send_mbps: Some(250.0), recv_mbps: Some(400.0),
        ..Default::default()
    };
    let refused = NetworkNodeProbe {
        region: "EU-West".into(), engine: Some("iperf3".into()), status: "unreachable".into(),
        mirrors_tried: Some(3), all_mirrors_unreachable: Some(true),
        iperf3_diagnostics: Some(Iperf3Diagnostics { connect: Some(Iperf3FailureDetail::Refused), ..Default::default() }),
        ..Default::default()
    };
    report.network = NetworkBenchResult {
        iperf3_used: true,
        manifest_source: Some(NetworkManifestSource::Remote),
        nodes: vec![primary.clone()], ..Default::default()
    };
    let control = evaluate(&report);
    report.network.nodes.push(refused.clone());
    let verdict = evaluate(&report);
    assert_eq!(verdict.scorecard.network, control.scorecard.network);
    assert_eq!(verdict.scorecard.network.health, HealthStatus::Pass);
    assert!(verdict.notes.iter().any(|msg| msg.contains("Cloudflare HTTPS confirmed healthy egress")));

    for cause in ["no-receive", "no-send", "slow", "retransmits", "mixed-pool", "custom"] {
        report.network.manifest_source = Some(NetworkManifestSource::Builtin);
        report.network.nodes = vec![primary.clone(), refused.clone()];
        match cause {
            "no-receive" => report.network.nodes[0].recv_mbps = None,
            "no-send" => report.network.nodes[0].send_mbps = None,
            "slow" => report.network.nodes[0].recv_mbps = Some(99.0),
            "retransmits" => report.network.nodes[1].retransmits = Some(20_000),
            "mixed-pool" => report.network.nodes[1].all_mirrors_unreachable = None,
            "custom" => report.network.manifest_source = Some(NetworkManifestSource::Custom),
            _ => unreachable!(),
        }
        let verdict = evaluate(&report);
        assert_ne!(verdict.scorecard.network.health, HealthStatus::Pass, "{cause}");
        assert!(!verdict.notes.iter().any(|msg| msg.contains("confirmed healthy egress")), "{cause}");
        if cause == "retransmits" {
            assert_eq!(verdict.scorecard.network.health, HealthStatus::Warn);
        }
    }
}

#[test]
fn cache_disclosure_tracks_actual_reduction_even_on_low_grades() {
    use yabs_core::{bench_model::DiskAdaptiveProfile, metric::Metric};
    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    let block = report.disk.blocks.iter_mut().find(|b| b.block_size == "4K").unwrap();
    block.read_iops = 900.0;
    block.write_iops = 900.0;
    for (requested, actual, slow, space, ram, reason) in [
        (1024, 32, true, false, None, Some("slow-storage")),
        (1024, 256, false, true, None, Some("low-disk")),
        (256, 256, false, false, Some(1024), Some("low-RAM")),
        (256, 32, true, true, Some(1024), Some("low-RAM + slow-storage + low-disk")),
        (32, 32, true, false, None, None),
        (1024, 257, false, true, None, None),
    ] {
        report.disk.test_file_size_mb = actual;
        report.disk.adaptive_profile = Some(DiskAdaptiveProfile {
            requested_mib: requested, actual_mib: actual, low_ram_scaled_from_mib: ram,
            estimated_write_mbps: Metric::default(), estimated_read_iops: Metric::default(),
            speed_class: if slow { "slow" } else { "standard" }.into(),
            adaptive_downscaled: slow || ram.is_some(), space_limited: space,
        });
        let verdict = evaluate(&report);
        let note = verdict.notes.iter().find(|s| s.contains("host cache"));
        if let Some(reason) = reason {
            assert!(note.unwrap().contains(&format!("{actual} MiB {reason}")));
        } else {
            assert!(note.is_none());
        }
    }
}

#[test]
fn local_load_never_overrides_steal_or_cgroup_evidence() {
    use yabs_core::{metric::Metric, rating::StabilityTelemetry};
    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    report.system.cpu.logical_cores = 4;
    for (idle, load, steal, throttle, local) in [
        (10.0, 0.0, 0.1, 0.0, false),
        (10.0, 2.0, 0.1, 0.0, true),
        (0.0, 2.0, 2.9, 1.9, false),
        (2.0, 2.0, 2.9, 1.9, true),
        (18.0, 3.0, 0.0, 0.0, true),
        (9.9, 1.99, 0.0, 0.0, false),
        (0.0, 0.0, 5.0, 0.0, false),
        (20.0, 4.0, 7.0, 0.0, false),
        (10.0, 4.0, 3.0, 0.0, false),
        (10.0, 4.0, 0.0, 2.0, false),
    ] {
        report.system.load_avg = Some([load, 0.0, 0.0]);
        report.stability = StabilityTelemetry {
            idle_cpu_psi_pct: Some(Metric::Measured(idle)),
            avg_steal_pct: Metric::Measured(steal),
            cgroup_throttled_pct: Metric::Measured(throttle),
            ..Default::default()
        };
        let v = evaluate(&report);
        let warned = v.warnings.iter().any(|s| s.contains("local background load"));
        assert_eq!(warned, local && idle >= 15.0);
        assert_eq!(v.watches.iter().any(|s| s.contains("Local background load")), local && !warned);
        assert_eq!(v.final_title.contains("Local background load"), local);
        assert_eq!(v.recommended_uses.contains("retest when idle"), local);
        if local {
            assert!(!v.recommended_uses.contains("active host"));
        }
        if steal >= 5.0 {
            assert_eq!(v.scorecard.cpu.health, HealthStatus::Warn);
            assert!(v.final_title.contains("Active CPU contention"));
        }
    }
}

#[test]
fn local_load_requires_current_pressure_when_idle_psi_was_measured() {
    use yabs_core::{metric::{Metric, UnavailReason}, rating::StabilityTelemetry};
    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    report.system.cpu.logical_cores = 4;
    let idle = |pct| Some(Metric::Measured(pct));
    let unavailable = Some(Metric::Unavailable(UnavailReason::KernelUnexposed));
    for (load, baseline, sc, mc, expected) in [
        // CI #105: a previous container left the one-minute average elevated.
        (2.71, idle(0.0), 0.1, 2.2, false),
        (3.57, idle(0.0), 0.1, 4.4, false),
        (2.40, idle(0.5), 0.1, 12.0, true),
        (2.00, idle(1.9), 4.9, 4.9, false),
        (2.00, idle(2.0), 0.0, 0.0, true),
        (2.00, idle(0.0), 5.0, 0.0, true),
        (2.00, idle(0.0), 0.0, 5.0, true),
        (1.99, idle(0.0), 5.0, 5.0, false),
        (2.00, unavailable, 0.0, 0.0, true),
        (1.99, unavailable, 0.0, 0.0, false),
        (2.00, None, 0.0, 0.0, true),
    ] {
        report.system.load_avg = Some([load, 0.0, 0.0]);
        report.stability = StabilityTelemetry {
            idle_cpu_psi_pct: baseline,
            single_core_cpu_psi_pct: idle(sc),
            multi_core_cpu_psi_pct: idle(mc),
            avg_steal_pct: Metric::Measured(0.0),
            cgroup_throttled_pct: Metric::Measured(0.0),
            ..Default::default()
        };
        let v = evaluate(&report);
        let case = format!("load={load}, idle={baseline:?}, sc={sc}, mc={mc}");
        assert_eq!(v.watches.iter().any(|s| s.contains("Local background load")), expected, "{case}");
        assert_eq!(v.final_title.contains("Local background load"), expected, "{case}");
        assert_eq!(v.recommended_uses.contains("retest when idle"), expected, "{case}");
    }
}

#[test]
fn peak_rate_follows_reachable_iperf_measurements_not_counts_or_order() {
    use yabs_core::bench_model::{NetworkBenchResult, NetworkNodeProbe};
    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    let node = |region: &str, provider: &str, count, pct| NetworkNodeProbe {
        region: region.into(), provider: provider.into(),
        engine: Some("iperf3".into()), reachable: true, status: "ok".into(),
        send_mbps: Some(500.0), recv_mbps: Some(500.0),
        retransmits: Some(count), retransmit_pct: Some(pct), ..Default::default()
    };
    let mut offline = node("Offline", "Stale", 10, 98.0);
    offline.reachable = false;
    let mut http = node("Global", "Other", 20, 99.0);
    http.engine = Some("https".into());
    report.network = NetworkBenchResult {
        iperf3_used: true,
        nodes: vec![node("US-East", "Large", 31_000, 0.01),
                    node("EU-West", "Leaseweb", 31, 15.5), offline, http],
        ..Default::default()
    };
    for _ in 0..2 {
        let v = evaluate(&report);
        assert!(v.warnings.iter().any(|s| s.contains("15.5% on EU-West (Leaseweb)")));
        assert!(!v.warnings.iter().any(|s| s.contains("98.0%") || s.contains("99.0%")));
        report.network.nodes.reverse();
    }
    report.network.nodes.truncate(2);
    report.network.nodes[1].retransmit_pct = Some(0.0);
    let v = evaluate(&report);
    assert!(v.notes.iter().any(|s| s.contains("0.010% on US-East (Large)")));
    assert_eq!(v.scorecard.network.health, HealthStatus::Pass);

    report.network.nodes[0].retransmit_pct = Some(10.0);
    report.network.nodes[1].retransmit_pct = Some(8.0);
    report.network.nodes[1].recv_mbps = None;
    let v = evaluate(&report);
    assert!(v.notes.iter().any(|s| s.contains("10.000% on US-East (Large)")));
    assert!(v.warnings.iter().any(|s| s.contains("8.0% on EU-West (Leaseweb)")));
    assert_eq!(v.scorecard.network.health, HealthStatus::Warn);

    report.network.nodes = vec![node("", "Hidden", 10, 2.0)];
    assert!(evaluate(&report).watches.iter().any(|s| s.contains("2.0% on an iperf3 path")));
}

#[test]
fn estimates_keep_policing_distinct_from_loss_on_each_route() {
    use yabs_core::bench_model::{NetworkBenchResult, NetworkNodeProbe};
    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    let node = |rate, pct, count| NetworkNodeProbe {
        engine: Some("iperf3".into()), reachable: true, status: "ok".into(),
        send_mbps: Some(rate), recv_mbps: Some(rate), retransmits: Some(count),
        retransmit_pct: Some(pct), ..Default::default()
    };
    report.network = NetworkBenchResult {
        iperf3_used: true,
        nodes: [377., 480., 600., 716.].map(|rate| node(rate, 10.0, 31_000)).to_vec(),
        ..Default::default()
    };
    let v = evaluate(&report);
    assert_eq!(v.scorecard.network.health, HealthStatus::Watch);
    assert_eq!(v.scorecard.network.grade.as_str(), "A");
    assert!(v.watches.iter().any(|s| s.contains("10.0%") && s.contains("policing")));
    assert!(!v.final_title.contains("Net Congestion"));

    for (rate, pct, partial, grade) in [
        (44., 8., false, "D"), (400., 9., true, "C"), (716., 20., false, "C"),
        (420., 18.5, false, "C"), (716., 15., false, "C"),
    ] {
        let mut bad = node(rate, pct, 130_000);
        if partial {
            bad.recv_mbps = None;
            bad.status = "partial".into();
        }
        report.network.nodes[0] = bad;
        let v = evaluate(&report);
        assert_eq!(v.scorecard.network.health, HealthStatus::Warn);
        assert_eq!(v.scorecard.network.grade.as_str(), grade);
        assert!(v.warnings.iter().any(|s| s.contains(&format!("{pct:.1}%"))));
        assert!(v.final_title.contains("Net Congestion"));
    }
    for (rate, pct, health) in [
        (100., 0.99, HealthStatus::Pass),
        (100., 1., HealthStatus::Watch),
        (99.9, 1., HealthStatus::Warn),
        (716., 14.9, HealthStatus::Watch),
    ] {
        report.network.nodes = vec![node(rate, pct, 200)];
        assert_eq!(evaluate(&report).scorecard.network.health, health);
    }
    report.network.nodes = vec![node(3400., 0., 0), node(1600., 0.01, 54)];
    let v = evaluate(&report);
    assert_eq!(v.scorecard.network.health, HealthStatus::Pass);
    assert_eq!(v.scorecard.network.grade.as_str(), "S");
}

#[test]
fn quiet_guest_queueing_needs_independent_evidence_of_local_work() {
    use yabs_core::{metric::Metric, rating::StabilityTelemetry};
    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    report.system.cpu.logical_cores = 1;
    for (load, busy, idle, mc, local) in [
        (0.25, Some(1.0), 34.0, 0.0, false),
        (0.25, Some(0.0), 0.0, 30.0, false),
        (0.25, None, 34.0, 0.0, false),
        (0.25, Some(19.9), 34.0, 0.0, false),
        (0.25, Some(20.0), 34.0, 0.0, true),
        (2.21, Some(75.0), 34.0, 0.0, true),
        (0.50, Some(1.0), 34.0, 0.0, true),
    ] {
        report.system.load_avg = Some([load, 0.14, 0.10]);
        report.stability = StabilityTelemetry {
            idle_cpu_busy_pct: busy,
            idle_cpu_psi_pct: Some(Metric::Measured(idle)),
            multi_core_cpu_psi_pct: Some(Metric::Measured(mc)),
            avg_steal_pct: Metric::Measured(0.0),
            cgroup_throttled_pct: Metric::Measured(0.0),
            ..Default::default()
        };
        let verdict = evaluate(&report);
        assert_eq!(verdict.scorecard.cpu.health, HealthStatus::Warn);
        assert_eq!(verdict.final_title.contains("Local background load"), local);
        assert_eq!(verdict.final_title.contains("Active CPU contention"), !local);
        assert_eq!(verdict.recommended_uses.contains("retest when idle"), local);
        assert_eq!(verdict.warnings.iter().any(|s| s.contains("local background load")), local);
    }
}

#[test]
fn confidence_distinguishes_isolated_sc_noise_from_sustained_variation() {
    use yabs_core::{bench_model::Confidence::*, metric::Metric, rating::StabilityTelemetry};
    let mut report: ReportV1 = serde_json::from_str(LINUX).unwrap();
    for (sc, sc_iqr, mc, mc_iqr, floor, expected) in [
        (10.6, 0.5, 1.0, 1.0, 2.0, High),
        (8.4, 1.5, 1.0, 1.0, 2.0, High),
        (10.6, 2.1, 1.0, 1.0, 2.0, Moderate),
        (10.6, 0.5, 8.0, 1.0, 2.0, Moderate),
        (10.6, 0.5, 15.0, 1.0, 2.0, Noisy),
        (10.6, 0.5, 1.0, 1.0, 30.0, Noisy),
        (7.0, 10.0, 1.0, 1.0, 2.0, Moderate),
        (15.0, 0.5, 1.0, 1.0, 2.0, Noisy),
    ] {
        report.cpu.sc_cv_pct = Some(sc);
        report.cpu.sc_iqr_pct = Some(sc_iqr);
        report.cpu.mc_cv_pct = Some(mc);
        report.cpu.mc_iqr_pct = Some(mc_iqr);
        report.stability = StabilityTelemetry {
            sustained_p95_floor_drop_pct: Metric::Measured(floor),
            ..Default::default()
        };
        assert_eq!(report.cpu.measurement_confidence(Some(floor)), Some(expected));
        let verdict = evaluate(&report);
        assert_eq!(verdict.notes.iter().any(|s| s.contains("Isolated single-core")), expected == High);
        assert_eq!(verdict.notes.iter().any(|s| s.contains("Moderate")), expected == Moderate);
        assert_eq!(verdict.watches.iter().any(|s| s.starts_with("High ")), expected == Noisy);
    }
}
