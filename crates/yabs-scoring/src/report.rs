use crate::rules::{evaluate_context, RatingContext};
use yabs_core::bench_model::{MemoryRegion, NetworkNodeProbe, ReportV1};
use yabs_core::envelope::IsolationMode;
use yabs_core::model::HypervisorKind;
use yabs_core::rating::{ScoreScale, Verdict};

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
    let (net_failed_nodes, net_partial_nodes) =
        count_net_node_issues(&net_res.nodes, net_res.has_throughput());
    let net_median_mbps = compute_median_f64(
        net_res
            .nodes
            .iter()
            .filter_map(|n| match (n.send_mbps, n.recv_mbps) {
                (Some(a), Some(b)) => Some((a + b) / 2.0),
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
        scale: report
            .cpu
            .score_scale
            .unwrap_or(match report.cpu.score_label.as_str() {
                "Geekbench 5" => ScoreScale::Geekbench5,
                "Geekbench 6" => ScoreScale::Geekbench6,
                "Geekbench 7" => ScoreScale::Geekbench7,
                _ => ScoreScale::NativeIndex,
            }),
        single_score: report.cpu.single_core_score,
        unoptimized_cpu: report.cpu.unoptimized_native_workload(),
        cpu_max_cv_pct: [report.cpu.sc_cv_pct, report.cpu.mc_cv_pct].into_iter().flatten().reduce(f64::max),
        telemetry: &report.stability,
        has_avx2: fp.arch != "x86_64" || fp.cpu.avx2_supported,
        is_shared_low_core: fp.cpu.available_cpus.len() <= 7
            && !matches!(
                report.envelope.isolation_mode,
                IsolationMode::StrictPinned { .. }
            ),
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
        net_offline: net_res.offline_skipped,
        net_throughput_used: net_res.has_throughput(),
        net_unverified: net_res.unverified == Some(true),
        net_peak_mbps,
        net_median_mbps,
        net_median_rtt_ms,
        net_max_retransmits,
        net_failed_nodes,
        net_endpoint_failures: net_res.nodes.iter().filter(|node| {
            !node.reachable && matches!(node.status.as_str(), "NodeUnreachable" | "Busy" | "Timeout")
        }).count(),
        net_partial_nodes,
        net_total_nodes: net_res.nodes.len(),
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

fn count_net_node_issues(nodes: &[NetworkNodeProbe], iperf3_used: bool) -> (usize, usize) {
    let failed = nodes
        .iter()
        .filter(|n| !n.reachable || (iperf3_used && n.send_mbps.is_none() && n.recv_mbps.is_none()
            && n.engine.as_deref() != Some("tcp_rtt")))
        .count();
    let partial = if iperf3_used {
        nodes
            .iter()
            .filter(|n| n.reachable && n.status != "ok (download-only)"
                && (n.send_mbps.is_some() ^ n.recv_mbps.is_some()))
            .count()
    } else {
        0
    };
    (failed, partial)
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
            send_retransmits: None,
            recv_retransmits: None,
            failover_used: false,
            status: "ok".to_string(),
        };

        // RTT-only 模式：可达节点吞吐为 None 不应计为失败
        let rtt_nodes = vec![
            mk(true, None, None),
            mk(true, None, None),
            mk(false, None, None),
        ];
        assert_eq!(count_net_node_issues(&rtt_nodes, false), (1, 0));

        // iperf3 模式：双空（busy）计为 failed，单向（partial）计为 partial
        let iperf_nodes = vec![
            mk(true, None, Some(826.0)),
            mk(true, None, None),
            mk(true, Some(303.0), Some(7.0)),
        ];
        assert_eq!(count_net_node_issues(&iperf_nodes, true), (1, 1));
    }
}
