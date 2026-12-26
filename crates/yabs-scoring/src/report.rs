use crate::rules::{evaluate_context, HttpOnlyCoverage, MemoryUngraded, RatingContext};
use crate::thresholds::NET_SLOW_REGIONAL_MBPS;
use yabs_core::bench_model::{
    MemoryRegion, NetworkIpFamily, NetworkManifestSource, NetworkNodeProbe, NetworkTransferFailure, ReportV1,
};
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
    let disk_large_block_tail = disk_res.blocks.iter()
        .filter(|block| {
            matches!(block.block_size.as_str(), "512K" | "1M")
                && block.effective_iodepth.unwrap_or(disk_res.effective_iodepth) >= 8
        })
        .map(|block| (block.block_size.as_str(), block.latency_p99_ms))
        .filter(|(_, p99)| p99.is_finite())
        .max_by(|a, b| a.1.total_cmp(&b.1));
    let net_max_retransmits = net_res.nodes.iter()
        .filter(|node| node.retransmit_pct.is_none())
        .filter_map(|node| node.retransmits).max();
    let severe_rate = |node: &NetworkNodeProbe, pct: f64| {
        use crate::thresholds::{NET_RETR_HEALTHY_MBPS, NET_RETR_WARN_PCT, NET_RETR_WATCH_PCT};
        let impaired = [node.send_mbps, node.recv_mbps].into_iter()
            .any(|rate| rate.is_none_or(|mbps| mbps < NET_RETR_HEALTHY_MBPS));
        pct >= NET_RETR_WARN_PCT || (pct >= NET_RETR_WATCH_PCT && impaired)
    };
    // A slower or incomplete path can warrant WARN even when another path
    // has the largest percentage. Keep both observations tied to their nodes.
    let net_retransmission = net_res.peak_retransmission().map(|peak| {
        let congestion = net_res.iperf3_rates()
            .filter(|(node, pct)| severe_rate(node, *pct))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        crate::rules::Retransmission { peak, congestion }
    });
    // The built-in HTTP chain precedes the regional probes. A successful backup
    // replaces failed attempts in that chain and covers a missing download,
    // while an observed upload failure still counts as a transfer issue.
    let primaries = net_res.nodes.iter().take_while(|node| node.is_default_http_primary()).count();
    let recovered = if primaries == 0 { 0 } else {
        net_res.nodes[primaries..].iter()
            .take_while(|node| node.failover_used)
            .position(NetworkNodeProbe::is_download_only_fallback)
            .map_or(0, |offset| offset + primaries)
    };
    let net_busy_pools = net_res.nodes.iter().filter(|node| node.is_busy_iperf3_pool()).count();
    let public_egress_healthy = net_res.manifest_source != Some(NetworkManifestSource::Custom)
        && net_retransmission.as_ref().is_none_or(|r| !r.elevated())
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
                || (primaries > 1 && *index < primaries)
        })
        .map(|(_, node)| node)
        .filter(|node| !node.is_busy_iperf3_pool() && !public_pool_unavailable(node))
        .collect();
    let (net_failed_nodes, net_partial_nodes) =
        count_net_node_issues(issue_nodes.iter().copied(), net_res.has_throughput());
    let saw_http = net_res.used_http();
    let is_regional = |node: &NetworkNodeProbe| {
        node.engine.as_deref() == Some("iperf3")
            || (node.engine.is_none() && net_res.iperf3_used && !saw_http)
    };
    let mut net_partial_http_nodes = 0;
    let mut net_partial_iperf3_nodes = 0;
    for node in issue_nodes.iter().copied().filter(|node| partial_throughput(node)) {
        if node.used_http() {
            net_partial_http_nodes += 1;
        } else if is_regional(node) {
            net_partial_iperf3_nodes += 1;
        }
    }
    let usable_rate = |rate: Option<f64>| rate.filter(|rate| rate.is_finite() && *rate > 0.0);
    let tested = || issue_nodes.iter().copied().filter(|node| node.reachable);
    let net_best_path_mbps = tested()
        .filter_map(|node| Some(usable_rate(node.send_mbps)? / 2.0 + usable_rate(node.recv_mbps)? / 2.0))
        .reduce(f64::max)
        .or_else(|| {
            tested()
                .filter_map(|node| {
                    let rate = usable_rate(node.send_mbps).or_else(|| usable_rate(node.recv_mbps))?;
                    Some(if node.is_download_only() { rate } else { rate * 0.5 })
                })
                .reduce(f64::max)
        });
    let regional = || issue_nodes.iter().copied().filter(|node| is_regional(node));
    let net_failed_regions = regional().filter(|node| !node.reachable).count();
    let net_slow_regions = regional()
        .filter(|node| {
            node.reachable && [node.send_mbps, node.recv_mbps].into_iter().flatten()
                .any(|rate| (0.0..NET_SLOW_REGIONAL_MBPS).contains(&rate))
        })
        .count();
    let net_http_only = (saw_http && net_best_path_mbps.is_some() && !net_res.used_iperf3())
        .then(|| {
            let only_cloudflare = tested()
                .filter(|node| usable_rate(node.send_mbps).or_else(|| usable_rate(node.recv_mbps)).is_some())
                .all(|node| node.used_http() && node.host.eq_ignore_ascii_case("speed.cloudflare.com"));
            if only_cloudflare {
                HttpOnlyCoverage::Cloudflare
            } else {
                HttpOnlyCoverage::Other
            }
        });
    let net_median_rtt_ms = compute_median_f64(
        net_res
            .nodes
            .iter()
            .filter_map(|n| if n.reachable { n.rtt_ms } else { None })
            .collect(),
    );
    let mem_ok = mem_res.as_ref().filter(|m| {
        m.skipped_reason.is_none() && m.seq_copy_gbps.is_finite() && m.seq_copy_gbps > 0.0
    });
    let mem_comparable = mem_ok.filter(|mem| mem.l3_bypassed == Some(true));
    let mem_ungraded = mem_res.as_ref().filter(|_| mem_comparable.is_none()).map(|mem| {
        if mem_ok.is_none() {
            MemoryUngraded::IncompleteWorkload
        } else if let Some(method) = mem.method.as_ref()
            .filter(|method| method.allocation_budget_bytes < method.dram_target_bytes)
        {
            MemoryUngraded::BudgetBelowDram {
                budget_bytes: method.allocation_budget_bytes,
                target_bytes: method.dram_target_bytes,
            }
        } else {
            MemoryUngraded::CacheCoverage
        }
    });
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

    let mut verdict = evaluate_context(&RatingContext {
        scale: report.cpu.effective_score_scale(),
        native_v2: report.suite_revision >= yabs_core::bench_model::NATIVE_V2_REVISION
            && report.cpu.effective_score_scale() == yabs_core::rating::ScoreScale::NativeIndex,
        single_score: report.cpu.single_core_score,
        unoptimized_cpu: report.cpu.unoptimized_native_workload(),
        multi_core_capped: report.multi_core_capped(),
        cpu_max_cv_pct: report.cpu.max_cv_pct(),
        cpu_confidence: report.cpu.measurement_confidence(report.stability.sustained_p95_floor_drop_pct.value()),
        cpu_observation_window: report.cpu.observation_window(),
        telemetry: &report.stability,
        load_per_core: fp.load_avg.filter(|_| fp.cpu.logical_cores > 0)
            .map(|load| load[0] / fp.cpu.logical_cores as f64),
        has_avx2: fp.arch != "x86_64" || fp.cpu.avx2_supported,
        is_shared_low_core: report.is_shared_low_core(),
        cpu_cores: fp.cpu.available_cpus.len().max(1),
        mem_avail_gib: fp.memory.effective_available_bytes.unwrap_or(0) as f64
            / (1024.0 * 1024.0 * 1024.0),
        mem_threads: mem_ok.map(|m| m.threads_used).unwrap_or(1),
        mem_copy_gbps: mem_comparable.map(|m| m.seq_copy_gbps),
        mem_dram_lat_ns: comparable_dram,
        mem_ungraded,
        total_disk_gib: fp.storage.total_local_disk_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
        disk_4k_iops: disk_4k.map(|b| b.read_iops + b.write_iops),
        disk_4k_p99_ms: disk_4k.map(|b| b.latency_p99_ms),
        disk_qd1_p99_ms: disk_res.latency_4k.iter().find(|probe| probe.iodepth == 1).map(|probe| probe.p99_ms),
        disk_low_queue_p99_ms,
        disk_large_block_tail,
        reduced_disk: disk_res.adaptive_profile.as_ref().and_then(|profile| {
            let mib = disk_res.test_file_size_mb;
            let mut causes = Vec::new();
            if profile.low_ram_scaled_from_mib.is_some_and(|size| size > mib) {
                causes.push("low-RAM");
            }
            if profile.requested_mib > mib {
                if profile.adaptive_downscaled && profile.speed_class == "slow" {
                    causes.push("slow-storage");
                }
                if profile.space_limited {
                    causes.push("low-disk");
                }
            }
            (!causes.is_empty() && (1..=256).contains(&mib)).then(|| (mib, causes.join(" + ")))
        }),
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
        net_has_bidirectional_50m: tested().any(|node| {
            // Imported HTTP measurements may carry loss evidence. It can
            // disqualify this path without becoming the iperf3 peak.
            !node.retransmit_pct.is_some_and(|pct| severe_rate(node, pct))
                && [node.send_mbps, node.recv_mbps].into_iter()
                    .all(|rate| usable_rate(rate).is_some_and(|r| r >= NET_SLOW_REGIONAL_MBPS))
        }),
        net_best_path_mbps,
        net_http_only,
        net_dual_stack_regional_coverage: dual_stack_regional_coverage(net_res),
        net_median_rtt_ms,
        net_max_retransmits,
        net_retransmission,
        net_failed_nodes,
        net_failed_regions,
        net_slow_regions,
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
    });

    // Dispersion describes a completed measurement, even when cache coverage
    // prevents grading it. Keep this disclosure independent of health and advice.
    let peak_cv = mem_ok
        .and_then(|mem| mem.method.as_ref()?.bandwidth_cv_pct)
        .and_then(|cv| cv.into_iter().filter(|v| v.is_finite()).reduce(f64::max));
    if let Some(cv) = peak_cv.filter(|&v| v >= 20.0) {
        verdict.notes.push(format!(
            "Memory bandwidth varied (±{cv:.1}% CV). Possible host contention during the test."
        ));
    }
    verdict
}

fn dual_stack_regional_coverage(
    network: &yabs_core::bench_model::NetworkBenchResult,
) -> Option<(NetworkIpFamily, bool)> {
    if !network.local_stack.as_ref().is_some_and(|stack| stack.has_dual_stack()) {
        return None;
    }
    let mut regional = network.nodes.iter().filter(|node| {
        node.engine.as_deref() == Some("iperf3") && node.reachable
            && (node.send_mbps.is_some_and(|rate| rate > 0.0) || node.recv_mbps.is_some_and(|rate| rate > 0.0))
    });
    let family = regional.next()?.ip_family?;
    if !regional.all(|node| node.ip_family == Some(family)) {
        return None;
    }
    let global_dual = [NetworkIpFamily::Ipv4, NetworkIpFamily::Ipv6].into_iter().all(|family| {
        network.nodes.iter().any(|node| {
            node.is_default_http_primary() && node.used_http() && node.reachable
                && node.ip_family == Some(family)
                && node.send_mbps.is_some_and(|rate| rate > 0.0) && node.recv_mbps.is_some_and(|rate| rate > 0.0)
        })
    });
    Some((family, global_dual))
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
    use yabs_core::bench_model::LocalNetworkStack;
    use yabs_core::metric::Metric;

    #[test]
    fn verdict_discloses_single_stack_regional_coverage_on_dual_stack_hosts() {
        let mut report: ReportV1 =
            serde_json::from_str(include_str!("../../../schema/fixtures/linux-kvm.json")).unwrap();
        let primary = |family| NetworkNodeProbe {
            region: "Global".into(), provider: "Cloudflare (anycast)".into(),
            host: "speed.cloudflare.com".into(), engine: Some("https".into()), reachable: true,
            status: "ok".into(), send_mbps: Some(300.0), recv_mbps: Some(350.0), ip_family: Some(family),
            ..Default::default()
        };
        report.network.offline_skipped = false;
        report.network.local_stack = Some(LocalNetworkStack {
            congestion_control: Metric::default(), default_qdisc: Metric::default(),
            active_mtu: Metric::default(), ipv4_route: Metric::Measured(true),
            ipv6_route: Metric::Measured(true),
        });
        report.network.nodes = vec![
            primary(NetworkIpFamily::Ipv4),
            primary(NetworkIpFamily::Ipv6),
            NetworkNodeProbe {
                region: "EU-West".into(), host: "mirror.example.test".into(),
                engine: Some("iperf3".into()), ..primary(NetworkIpFamily::Ipv6)
            },
        ];
        let prefix = "Dual-stack host: regional iperf3 verified over IPv6 only";
        assert!(evaluate(&report).notes.contains(&format!("{prefix} (Cloudflare verified both v4 and v6)")));
        let failed = &mut report.network.nodes[0];
        failed.reachable = false;
        failed.status = "Timeout".into();
        failed.send_mbps = None;
        failed.recv_mbps = None;
        assert!(evaluate(&report).notes.contains(&prefix.into()));
        report.network.nodes.last_mut().unwrap().ip_family = None;
        assert!(!evaluate(&report).notes.iter().any(|note| note.starts_with("Dual-stack host")));
    }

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
