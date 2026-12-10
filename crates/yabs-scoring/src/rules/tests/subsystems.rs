use super::*;
use yabs_core::rating::{Grade, HealthStatus};

#[test]
fn racknerd_cpu_and_network_advice_leaves_healthy_disk_out() {
    let telemetry = StabilityTelemetry {
        psi_cpu_some_pct: Metric::Measured(15.3),
        ..Default::default()
    };
    let mut ctx = base_ctx(&telemetry);
    ctx.net_offline = false;
    ctx.net_throughput_used = true;
    ctx.net_total_nodes = 6;
    ctx.net_median_mbps = Some(450.0);
    ctx.net_max_retransmits = Some(45_075);
    let verdict = evaluate_context(&ctx);
    assert_eq!(verdict.scorecard.cpu.health, HealthStatus::Warn);
    assert_eq!(verdict.scorecard.disk.health, HealthStatus::Pass);
    assert_eq!(verdict.scorecard.network.health, HealthStatus::Warn);
    assert!(verdict.recommended_uses.contains("host") && verdict.recommended_uses.contains("network congestion"), "{verdict:?}");
    assert!(!verdict.recommended_uses.contains("storage"));
}

#[test]
fn unavailable_endpoints_do_not_downgrade_the_host() {
    let tel = StabilityTelemetry::default();
    let mut ctx = base_ctx(&tel);
    ctx.net_offline = false;
    ctx.net_unverified = true;
    ctx.net_total_nodes = 2;
    ctx.net_failed_nodes = 2;
    let verdict = evaluate_context(&ctx);
    assert!(!verdict.downgraded);
    assert_eq!(verdict.scorecard.network.grade, Grade::Na);
    assert_eq!(verdict.scorecard.network.status_label(), "UNVERIFIED");

    ctx.net_handshake_observed = true;
    let verdict = evaluate_context(&ctx);
    assert_eq!(verdict.scorecard.network.status_label(), "UNVERIFIED");
    assert!(verdict.watches.iter().any(|finding| finding.contains("accepted TCP connections")));
}

#[test]
fn busy_endpoints_only_limit_coverage_when_another_endpoint_measures_throughput() {
    let tel = StabilityTelemetry::default();
    let mut ctx = base_ctx(&tel);
    ctx.net_offline = false;
    ctx.net_throughput_used = true;
    ctx.net_median_mbps = Some(900.0);
    ctx.net_total_nodes = 3;
    ctx.net_failed_nodes = 2;
    ctx.net_endpoint_failures = 2;
    let verdict = evaluate_context(&ctx);
    assert!(!verdict.downgraded);
    assert_eq!(verdict.scorecard.network.health, HealthStatus::Watch);
    assert!(!verdict.final_title.contains("Net Degraded"));
}

#[test]
fn buffered_page_cache_disk_locks_grade_to_ungraded_watch() {
    let tel = StabilityTelemetry::default();
    let mut ctx = base_ctx(&tel);
    ctx.disk_direct_io_effective = false;
    ctx.disk_4k_iops = Some(250_000.0);
    ctx.disk_1m_bw_mbps = Some(8_000.0);
    let v = evaluate_context(&ctx);
    assert_eq!(v.scorecard.disk.grade, Grade::Na);
    assert_eq!(v.scorecard.disk.health, HealthStatus::Watch);
    assert!(v.watches.iter().any(|w| w.contains("Page Cache")));
}

#[test]
fn qd16_does_not_get_lenient_qd1_grade_and_matches_qd64_fairly() {
    let tel = StabilityTelemetry::default();
    let mut ctx16 = base_ctx(&tel);
    ctx16.disk_effective_iodepth = 16;
    ctx16.disk_4k_iops = Some(19_700.0);
    ctx16.disk_1m_bw_mbps = Some(510.0);
    let v16 = evaluate_context(&ctx16);
    assert_eq!(v16.scorecard.disk.grade, Grade::B);

    let mut ctx64 = base_ctx(&tel);
    ctx64.disk_effective_iodepth = 64;
    ctx64.disk_4k_iops = Some(21_500.0);
    ctx64.disk_1m_bw_mbps = Some(507.0);
    let v64 = evaluate_context(&ctx64);
    assert_eq!(v64.scorecard.disk.grade, Grade::B);
}

#[test]
fn memory_grade_normalizes_by_thread_count() {
    let tel = StabilityTelemetry::default();
    let mut ctx4 = base_ctx(&tel);
    ctx4.mem_threads = 4;
    ctx4.mem_copy_gbps = Some(21.29);
    ctx4.mem_dram_lat_ns = Some(95.0);
    assert_eq!(evaluate_context(&ctx4).scorecard.memory.grade, Grade::C);

    let mut ctx2 = base_ctx(&tel);
    ctx2.mem_threads = 2;
    ctx2.mem_copy_gbps = Some(22.0);
    ctx2.mem_dram_lat_ns = Some(78.0);
    assert_eq!(evaluate_context(&ctx2).scorecard.memory.grade, Grade::B);
}

#[test]
fn rtt_only_uses_rtt_badge_and_flags_high_latency() {
    let tel = StabilityTelemetry::default();
    let mut ctx = base_ctx(&tel);
    ctx.net_offline = false;
    ctx.net_throughput_used = false;
    ctx.net_total_nodes = 3;
    ctx.net_median_rtt_ms = Some(120.0);
    let v_ok = evaluate_context(&ctx);
    assert_eq!(v_ok.scorecard.network.grade, Grade::Rtt);
    assert_eq!(v_ok.scorecard.network.health, HealthStatus::Pass);

    ctx.net_median_rtt_ms = Some(255.0);
    let v_slow = evaluate_context(&ctx);
    assert_eq!(v_slow.scorecard.network.grade, Grade::Rtt);
    assert_eq!(v_slow.scorecard.network.health, HealthStatus::Watch);
}

#[test]
fn fast_nvme_with_high_self_induced_psi_io_and_low_p99_stays_pass() {
    let tel = StabilityTelemetry::default();
    let mut ctx = base_ctx(&tel);
    ctx.scale = ScoreScale::NativeIndex;
    ctx.single_score = 1555.0;
    ctx.is_shared_low_core = true;
    ctx.cpu_cores = 1;
    ctx.mem_threads = 1;
    ctx.mem_copy_gbps = Some(11.22);
    ctx.mem_dram_lat_ns = Some(107.7);
    ctx.disk_effective_iodepth = 16;
    ctx.disk_4k_iops = Some(95_200.0);
    ctx.disk_low_queue_p99_ms = Some(0.39);
    ctx.disk_1m_bw_mbps = Some(2_030.0);
    ctx.disk_psi_io_pct = Some(43.9);
    let v = evaluate_context(&ctx);
    assert!(!v.downgraded);
    assert_eq!(v.scorecard.disk.grade, Grade::S);
    assert_eq!(v.scorecard.disk.health, HealthStatus::Pass);
    assert_eq!(v.scorecard.memory.grade, Grade::B);
    assert_eq!(v.scorecard.memory.health, HealthStatus::Pass);
}

#[test]
fn partial_and_busy_iperf3_nodes_cap_grade_and_surface_watch() {
    let tel = StabilityTelemetry::default();
    let mut ctx = base_ctx(&tel);
    ctx.net_offline = false;
    ctx.net_throughput_used = true;
    ctx.net_peak_mbps = Some(826.0);
    ctx.net_median_mbps = Some(284.0);
    ctx.net_max_retransmits = Some(420);
    ctx.net_failed_nodes = 1;
    ctx.net_partial_nodes = 1;
    ctx.net_total_nodes = 3;
    let v = evaluate_context(&ctx);
    assert_eq!(v.scorecard.network.grade, Grade::C);
    assert_eq!(v.scorecard.network.health, HealthStatus::Watch);
    assert!(!v.watches.is_empty());
}

#[test]
fn heavy_network_retransmits_surface_in_verdict_and_net_scorecard() {
    let tel = StabilityTelemetry::default();
    let mut ctx = base_ctx(&tel);
    ctx.net_offline = false;
    ctx.net_throughput_used = true;
    ctx.net_peak_mbps = Some(667.0);
    ctx.net_median_mbps = Some(420.0);
    ctx.net_max_retransmits = Some(31_131);
    ctx.net_total_nodes = 3;
    let v = evaluate_context(&ctx);
    assert!(v.downgraded);
    assert_eq!(v.scorecard.network.grade, Grade::B);
    assert_eq!(v.scorecard.network.health, HealthStatus::Warn);
    assert!(v.final_title.contains("Net Congestion"));
    assert!(v.recommended_uses.contains("verify WAN peering"));
}

#[test]
fn severe_disk_stall_triggers_downgrade_even_if_cpu_is_clean() {
    let tel = StabilityTelemetry::default();
    let mut ctx = base_ctx(&tel);
    ctx.scale = ScoreScale::NativeIndex;
    ctx.single_score = 645.0;
    ctx.disk_psi_io_pct = Some(35.7);
    ctx.disk_low_queue_p99_ms = Some(10_804.5);
    let v = evaluate_context(&ctx);
    assert!(v.downgraded);
    assert_eq!(v.scorecard.disk.health, HealthStatus::Warn);
    assert!(v.final_title.contains("I/O Stalled"));
}

#[test]
fn high_qd_nvme_with_fast_4k_and_high_system_psi_stays_pass_while_slow_low_queue_4k_warns() {
    let tel = StabilityTelemetry::default();
    let mut nvme = base_ctx(&tel);
    nvme.disk_effective_iodepth = 64;
    nvme.disk_4k_iops = Some(66_900.0);
    nvme.disk_low_queue_p99_ms = Some(2.22);
    nvme.disk_1m_bw_mbps = Some(1_270.0);
    nvme.disk_psi_io_pct = Some(45.5);
    let v_nvme = evaluate_context(&nvme);
    assert_eq!(v_nvme.scorecard.disk.grade, Grade::A);
    assert_eq!(v_nvme.scorecard.disk.health, HealthStatus::Pass);

    let mut slow4k = base_ctx(&tel);
    slow4k.disk_effective_iodepth = 16;
    slow4k.disk_4k_iops = Some(9_800.0);
    slow4k.disk_low_queue_p99_ms = Some(52.17);
    slow4k.disk_1m_bw_mbps = Some(1_050.0);
    slow4k.disk_psi_io_pct = Some(26.5);
    let v_slow = evaluate_context(&slow4k);
    assert_eq!(v_slow.scorecard.disk.grade, Grade::B);
    assert_eq!(v_slow.scorecard.disk.health, HealthStatus::Warn);
}
