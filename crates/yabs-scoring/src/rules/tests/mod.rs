use super::*;
use yabs_core::metric::Metric;
use yabs_core::rating::Tier;

fn base_ctx<'a>(tel: &'a StabilityTelemetry) -> RatingContext<'a> {
    RatingContext {
        scale: ScoreScale::Geekbench6,
        native_v2: false,
        single_score: 1920.0,
        cpu_max_cv_pct: None,
        cpu_confidence: None,
        cpu_observation_window: None,
        unoptimized_cpu: false,
        multi_core_capped: false,
        telemetry: tel,
        has_avx2: true,
        is_shared_low_core: false,
        cpu_cores: 4,
        load_per_core: None,
        mem_avail_gib: 8.0,
        mem_threads: 4,
        mem_copy_gbps: Some(85.0),
        mem_ungraded: None,
        mem_dram_lat_ns: Some(68.0),
        total_disk_gib: 80.0,
        disk_4k_iops: Some(25_000.0),
        disk_4k_p99_ms: None,
        disk_qd1_p99_ms: None,
        disk_low_queue_p99_ms: Some(1.2),
        disk_large_block_tail: None,
        reduced_disk: None,
        disk_1m_bw_mbps: Some(900.0),
        disk_effective_iodepth: 64,
        disk_direct_io_effective: true,
        disk_psi_io_pct: Some(1.0),

        disk_skipped: false,
        disk_throughput_capped: false,
        net_offline: true,
        net_unverified: false,
        net_handshake_observed: false,
        net_throughput_used: false,
        net_has_bidirectional_50m: false,
        net_best_path_mbps: None,
        net_http_only: None,
        net_dual_stack_regional_coverage: None,
        net_median_rtt_ms: None,
        net_max_retransmits: None,
        net_retransmission: None,
        net_failed_nodes: 0,
        net_failed_regions: 0,
        net_slow_regions: 0,
        net_busy_pools: 0,
        net_unavailable_public_pools: 0,
        net_endpoint_failures: 0,
        net_partial_nodes: 0,
        net_partial_http_nodes: 0,
        net_partial_iperf3_nodes: 0,
        net_total_nodes: 0,
    }
}

mod compute;
mod subsystems;
