use crate::rules::{evaluate_context, RatingContext};
use yabs_core::bench_model::{MemoryRegion, NetworkManifestSource, NetworkNodeProbe, NetworkTransferFailure, ReportV1};
use yabs_core::model::HypervisorKind;
use yabs_core::rating::Verdict;

/// Score a saved or live report using only its recorded measurement inputs.
pub fn evaluate(report: &ReportV1) -> Verdict {
    let fp = &report.system;
    let disk_res = &report.disk;
    let net_res = &report.network;
    let mem_res = &report.memory;
    let disk_4k = disk_res
        .blocks
        .iter()
        .find(|block| block.block_size == "4K");
    let disk_1m_bw_mbps = disk_res
        .blocks
        .iter()
        .find(|b| b.block_size == "1M")
        .map(|b| (b.read_bw_mbps + b.write_bw_mbps) / 2.0);
    let disk_low_queue_p99_ms = disk_res
        .latency_4k
        .iter()
        .map(|probe| probe.p99_ms)
        .reduce(f64::max);
    let net_max_retransmits = net_res.nodes.iter().filter_map(|n| n.retransmits).max();
    // The built-in HTTP chain precedes the regional probes. A successful backup
    // replaces failed attempts in that chain and covers a missing download,
    // while an observed upload failure still counts as a transfer issue.
    let recovered = match net_res.nodes.split_first() {
        Some((primary, alternatives)) if primary.is_default_http_primary() => alternatives.iter()
            .take_while(|node| node.failover_used)
            .position(NetworkNodeProbe::is_download_only_fallback)
            .map_or(0, |offset| offset + 1),
        _ => 0,
    };
    let net_busy_pools = net_res.nodes.iter().filter(|node| node.is_busy_iperf3_pool()).count();
    let public_egress_healthy = net_res.manifest_source != Some(NetworkManifestSource::Custom)
        && net_max_retransmits.is_none_or(|count| count < crate::thresholds::NET_RETR_WATCH)
        && net_res.nodes.iter().any(|node| {
            node.is_default_http_primary()
                && node.used_http()
                && node.host.eq_ignore_ascii_case("speed.cloudflare.com")
                && node.reachable
                && node.send_mbps.is_some_and(|rate| rate > 0.0)
                && node.recv_mbps.is_some_and(|rate| rate >= 100.0)
        });
    let public_pool_unavailable = |node: &NetworkNodeProbe| public_egress_healthy
        && node.engine.as_deref() == Some("iperf3")
        && node.all_mirrors_unreachable == Some(true)
        && !node.reachable
        && node.status == "unreachable";
    let net_unavailable_public_pools = net_res.nodes.iter().filter(|node| public_pool_unavailable(node)).count();
    let issue_nodes: Vec<_> = net_res.nodes.iter().enumerate()
        .filter(|(index, node)| {
            *index >= recovered || (node.reachable && node.recv_mbps.is_some())
        })
        .map(|(_, node)| node)
        .filter(|node| !node.is_busy_iperf3_pool() && !public_pool_unavailable(node))
        .collect();
    let (net_failed_nodes, net_partial_nodes) =
        count_net_node_issues(issue_nodes.iter().copied(), net_res.has_throughput());
    let saw_http = net_res.used_http();
    let mut net_partial_http_nodes = 0;
    let mut net_partial_iperf3_nodes = 0;
    for node in issue_nodes.iter().copied().filter(|node| partial_throughput(node)) {
        if node.used_http() {
            net_partial_http_nodes += 1;
        } else if node.engine.as_deref() == Some("iperf3")
            || (node.engine.is_none() && net_res.iperf3_used && !saw_http)
        {
            net_partial_iperf3_nodes += 1;
        }
    }
    let net_median_mbps = compute_median_f64(
        net_res
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(index, n)| match (n.send_mbps, n.recv_mbps) {
                (Some(a), Some(b)) => Some((a + b) / 2.0),
                (None, Some(b)) if n.is_download_only() => Some(b),
                (Some(a), None) if index == 0 && recovered > 0 => Some(a),
                (Some(a), None) | (None, Some(a)) => Some(a * 0.5),
                (None, None) => None,
            })
            .collect(),
    );
    let net_median_rtt_ms = compute_median_f64(
        net_res
            .nodes
            .iter()
            .filter_map(|n| if n.reachable { n.rtt_ms } else { None })
            .collect(),
    );
    let net_peak_mbps = net_res
        .nodes
        .iter()
        .filter_map(|n| match (n.send_mbps, n.recv_mbps) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (Some(a), None) | (None, Some(a)) => Some(a),
            (None, None) => None,
        })
        .reduce(f64::max);
    let mem_ok = mem_res.as_ref().filter(|m| m.skipped_reason.is_none());
    let mem_comparable = mem_ok.filter(|mem| mem.l3_bypassed == Some(true));
    let host_observed = fp
        .virt
        .layers
        .as_ref()
        .is_some_and(|layers| layers.hypervisor.value() == Some(HypervisorKind::NoneDetected));
    let comparable_dram = mem_comparable.and_then(|mem| {
        let verifies_backing = mem.method.as_ref().is_some_and(|method| {
            method.latency.iter().any(|sample| {
                sample.region == Some(MemoryRegion::Dram)
                    && sample
                        .stable_pmd_bytes()
                        .is_some_and(|covered| covered >= sample.working_set_bytes)
            })
        });
        if host_observed || verifies_backing {
            mem.dram_lat_ns
        } else {
            None
        }
    });

    evaluate_context(&RatingContext {
        scale: report.cpu.effective_score_scale(),
        native_v2: report.suite_revision >= yabs_core::bench_model::NATIVE_V2_REVISION
            && report.cpu.effective_score_scale() == yabs_core::rating::ScoreScale::NativeIndex,
        single_score: report.cpu.single_core_score,
        unoptimized_cpu: report.cpu.unoptimized_native_workload(),
        multi_core_capped: report.multi_core_capped(),
        cpu_max_cv_pct: report.cpu.max_cv_pct(),
        cpu_observation_window: report.cpu.observation_window(),
        telemetry: &report.stability,
        has_avx2: fp.arch != "x86_64" || fp.cpu.avx2_supported,
        is_shared_low_core: report.is_shared_low_core(),
        cpu_cores: fp.cpu.available_cpus.len().max(1),
        mem_avail_gib: fp.memory.effective_available_bytes.unwrap_or(0) as f64
            / (1024.0 * 1024.0 * 1024.0),
        mem_threads: mem_ok.map(|m| m.threads_used).unwrap_or(1),
        mem_copy_gbps: mem_comparable.map(|m| m.seq_copy_gbps),
        mem_dram_lat_ns: comparable_dram,
        mem_measurement_incomplete: mem_res.is_some() && mem_comparable.is_none(),
        total_disk_gib: fp.storage.total_local_disk_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
        disk_4k_iops: disk_4k.map(|b| b.read_iops + b.write_iops),
        disk_low_queue_p99_ms,
        disk_1m_bw_mbps,
        disk_effective_iodepth: disk_res.effective_iodepth,
        disk_direct_io_effective: disk_res.direct_io_effective,
        disk_psi_io_pct: disk_res.psi_io_some_pct.value(),
        disk_skipped: report.preflight.skip_disk || disk_res.queue_depth == "skipped",
        disk_throughput_capped: report.disk_budget_capped() && disk_res.blocks.is_empty(),
        net_offline: net_res.offline_skipped,
        net_throughput_used: net_res.has_throughput(),
        net_unverified: net_res.unverified == Some(true) && (net_busy_pools == 0 || net_failed_nodes > 0),
        net_handshake_observed: net_res.nodes.iter().any(NetworkNodeProbe::has_tcp_rtt),
        net_peak_mbps,
        net_median_mbps,
        net_median_rtt_ms,
        net_max_retransmits,
        net_failed_nodes,
        net_busy_pools,
        net_unavailable_public_pools,
        net_endpoint_failures: issue_nodes.iter().filter(|node| {
            !node.reachable && matches!(
                node.status.as_str(), "NodeUnreachable" | "ConnectionRefused" | "Busy" | "Timeout" | "unreachable" | "timeout"
            )
        }).count(),
        net_partial_nodes,
        net_partial_http_nodes,
        net_partial_iperf3_nodes,
        net_total_nodes: issue_nodes.len(),
    })
}

fn compute_median_f64(mut vals: Vec<f64>) -> Option<f64> {
    if vals.is_empty() {
        return None;
    }
    vals.sort_by(|a, b| a.total_cmp(b));
    let mid = vals.len() / 2;
    if vals.len() % 2 == 1 {
        Some(vals[mid])
    } else {
        Some((vals[mid - 1] + vals[mid]) / 2.0)
    }
}

fn partial_throughput(node: &NetworkNodeProbe) -> bool {
    node.reachable
        && !node.is_download_only()
        && node.send_failure != Some(NetworkTransferFailure::NotConfigured)
        && node.recv_failure != Some(NetworkTransferFailure::NotConfigured)
        && (node.send_mbps.is_some() ^ node.recv_mbps.is_some())
}

fn count_net_node_issues<'a>(
    nodes: impl Iterator<Item = &'a NetworkNodeProbe>,
    throughput_used: bool,
) -> (usize, usize) {
    nodes.fold((0, 0), |(failed, partial), node| {
        let unavailable = !node.reachable || (throughput_used && node.send_mbps.is_none()
            && node.recv_mbps.is_none() && node.engine.as_deref() != Some("tcp_rtt"));
        (failed + usize::from(unavailable), partial + usize::from(throughput_used && partial_throughput(node)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_net_node_issues_correctly_for_rtt_only_and_iperf3() {
        let mk = |reachable: bool, send: Option<f64>, recv: Option<f64>| NetworkNodeProbe {
            rtt: None,
            engine: None,
            region: "EU-West".to_string(),
            provider: "Test".to_string(),
            host: "example.com".to_string(),
            port: 5201,
            reachable,
            rtt_ms: if reachable { Some(10.0) } else { None },
            send_mbps: send,
            recv_mbps: recv,
            retransmits: None,
            send_failure: None,
            recv_failure: None,
            send_retransmits: None,
            recv_retransmits: None,
            failover_used: false,
            status: "ok".to_string(),
            ..Default::default()
        };

        // RTT-only 模式：可达节点吞吐为 None 不应计为失败
        let rtt_nodes = [
            mk(true, None, None),
            mk(true, None, None),
            mk(false, None, None),
        ];
        assert_eq!(count_net_node_issues(rtt_nodes.iter(), false), (1, 0));

        // iperf3 模式：双空（busy）计为 failed，单向（partial）计为 partial
        let iperf_nodes = [
            mk(true, None, Some(826.0)),
            mk(true, None, None),
            mk(true, Some(303.0), Some(7.0)),
        ];
        assert_eq!(count_net_node_issues(iperf_nodes.iter(), true), (1, 1));
    }
}
