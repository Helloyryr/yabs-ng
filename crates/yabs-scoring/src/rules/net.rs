use super::{Findings, HttpOnlyCoverage, RatingContext};
use crate::thresholds::{net_iperf3_grade, NET_RETR_GRADE_LIMIT, NET_RETR_WARN, NET_RETR_WATCH, NET_RTT_WATCH_MS, NET_SLOW_REGIONAL_MBPS};
use yabs_core::bench_model::NetworkIpFamily;
use yabs_core::rating::{Grade, HealthStatus, SubScore, UNVERIFIED_NETWORK, UNVERIFIED_NETWORK_TRANSFER};

pub(super) fn evaluate(ctx: &RatingContext<'_>, findings: &mut Findings) -> SubScore {
    let Findings {
        flags,
        warnings,
        watches,
        notes,
    } = findings;
    if ctx.net_busy_pools > 0 {
        notes.push(format!(
            "{} regional iperf3 pool(s) busy on public mirrors; excluded from health penalty",
            ctx.net_busy_pools
        ));
    }
    if ctx.net_unavailable_public_pools > 0 {
        notes.push(format!(
            "{} regional public iperf3 pool(s) unavailable; Cloudflare HTTPS confirmed healthy egress",
            ctx.net_unavailable_public_pools
        ));
    }
    if let Some((family, global_dual)) = ctx.net_dual_stack_regional_coverage {
        let family = match family {
            NetworkIpFamily::Ipv4 => "IPv4",
            NetworkIpFamily::Ipv6 => "IPv6",
        };
        let global = if global_dual { " (Cloudflare verified both v4 and v6)" } else { "" };
        notes.push(format!("Dual-stack host: regional iperf3 verified over {family} only{global}"));
    }
    if !ctx.net_offline && (ctx.net_unverified || (ctx.net_total_nodes > 0 && ctx.net_failed_nodes == ctx.net_total_nodes)) {
        let detail = if ctx.net_handshake_observed { UNVERIFIED_NETWORK_TRANSFER } else { UNVERIFIED_NETWORK };
        watches.push(detail.into());
        return SubScore { grade: Grade::Na, health: HealthStatus::Watch, detail: detail.into() };
    }
    if ctx.net_offline || ctx.net_total_nodes == 0 {
        SubScore {
            grade: Grade::Na,
            health: HealthStatus::Skip,
            detail: if ctx.net_busy_pools > 0 { "public mirrors busy" } else { "offline" }.into(),
        }
    } else if !ctx.net_throughput_used {
        let partial_failed = ctx.net_failed_nodes > 0;
        let high_rtt = ctx
            .net_median_rtt_ms
            .map(|r| r > NET_RTT_WATCH_MS)
            .unwrap_or(false);

        if partial_failed {
            watches.push(format!(
                "{} of {} endpoints failed the TCP health probe",
                ctx.net_failed_nodes, ctx.net_total_nodes
            ));
        } else if high_rtt {
            watches.push(format!(
                "High regional TCP latency observed (median {:.1} ms)",
                ctx.net_median_rtt_ms.unwrap_or(0.0)
            ));
        }

        SubScore {
            grade: Grade::Rtt,
            health: if partial_failed || high_rtt {
                HealthStatus::Watch
            } else {
                HealthStatus::Pass
            },
            detail: match ctx.net_median_rtt_ms {
                Some(r) => format!("RTT median {r:.0} ms"),
                None => "RTT-only".to_string(),
            },
        }
    } else {
        let basis_mbps = ctx.net_best_path_mbps.unwrap_or(0.0);
        let has_incomplete_region = ctx.net_failed_nodes > 0 || ctx.net_partial_nodes > 0;
        let ambiguous_failures = ctx.net_failed_nodes.saturating_sub(ctx.net_endpoint_failures);

        let mut grade = net_iperf3_grade(
            basis_mbps,
            ctx.net_total_nodes.saturating_sub(ctx.net_endpoint_failures),
            ambiguous_failures,
            ctx.net_partial_nodes,
        );
        let severe_retr = ctx.net_retransmission.as_ref().is_some_and(|r| r.severe())
            || ctx.net_max_retransmits.is_some_and(|count| count > NET_RETR_GRADE_LIMIT);
        let impaired_regional_route = ctx.net_failed_regions + ctx.net_slow_regions > 0;
        // A fast direction must not hide a sub-50 Mbps return path.
        let impaired_small_port = basis_mbps <= 100.0 && (!ctx.net_has_bidirectional_50m
            || has_incomplete_region || impaired_regional_route || severe_retr
            || ctx.net_max_retransmits.is_some_and(|count| count >= NET_RETR_WARN));
        let grade_ceiling = match (severe_retr, impaired_regional_route, ctx.net_http_only.is_some()) {
            _ if impaired_small_port => Grade::D,
            (true, true, _) => Grade::D,
            (true, _, _) | (_, true, _) => Grade::C,
            (_, _, true) => Grade::B,
            _ => Grade::S,
        };
        if grade.rank() > grade_ceiling.rank() {
            grade = grade_ceiling;
        }

        let mut net_warn = false;
        let mut net_watch = ctx.net_http_only.is_some() || ctx.net_slow_regions > 0;
        if let Some(coverage) = &ctx.net_http_only {
            let measured = match coverage {
                HttpOnlyCoverage::Cloudflare => "Only the nearby Cloudflare HTTPS path was measured",
                HttpOnlyCoverage::Other => "Only HTTP(S) throughput was measured",
            };
            notes.push(format!("{measured}. Cross-region routes and TCP retransmissions were unverified."));
        }
        if ctx.net_slow_regions > 0 {
            watches.push(format!(
                "{} regional iperf3 endpoint(s) measured below {NET_SLOW_REGIONAL_MBPS:.0} Mbps in at least one direction",
                ctx.net_slow_regions,
            ));
        }
        if let Some(rate) = &ctx.net_retransmission {
            let (peak, pct) = rate.peak;
            if let Some((node, severe_pct)) = rate.congestion {
                flags.push("Net Congestion");
                net_warn = true;
                warnings.push(format!(
                    "Estimated TCP retransmission rate {severe_pct:.1}% on {}. Possible congestion or packet loss.",
                    node.iperf3_path()
                ));
                if !std::ptr::eq(node, peak) {
                    notes.push(format!("Estimated peak TCP retransmission rate {pct:.3}% on {}", peak.iperf3_path()));
                }
            } else if rate.elevated() {
                net_watch = true;
                watches.push(format!(
                    "Estimated TCP retransmission rate {pct:.1}% on {} with healthy throughput. Possible rate shaping (policing).",
                    peak.iperf3_path()
                ));
            } else if pct > 0.0 {
                notes.push(format!("Estimated peak TCP retransmission rate {pct:.3}% on {}", peak.iperf3_path()));
            }
        }
        if let Some(max_retr) = ctx.net_max_retransmits {
            if max_retr >= NET_RETR_WARN {
                flags.push("Net Congestion");
                net_warn = true;
                warnings.push(format!(
                    "Heavy TCP retransmissions observed during iperf3 (peak {max_retr} retr); route policing or packet loss likely"
                ));
            } else if max_retr >= NET_RETR_WATCH {
                net_watch = true;
                watches.push(format!(
                    "Moderate TCP retransmissions observed (peak {max_retr} retr); check peak-hour route stability"
                ));
            }
        }
        if ctx.net_total_nodes >= 2 && ambiguous_failures * 2 >= ctx.net_total_nodes {
            if !net_warn {
                flags.push("Net Degraded");
                net_warn = true;
            }
            warnings.push(format!(
                "{} of {} endpoints failed or were skipped by the circuit breaker",
                ctx.net_failed_nodes, ctx.net_total_nodes
            ));
        } else if has_incomplete_region {
            if !net_warn {
                net_watch = true;
            }
            if ctx.net_failed_nodes > 0 {
                watches.push(format!(
                    "{} of {} endpoints did not complete the network test",
                    ctx.net_failed_nodes, ctx.net_total_nodes
                ));
            }
        }
        for (count, transport) in [
            (ctx.net_partial_http_nodes, "HTTP(S) transfer"),
            (ctx.net_partial_iperf3_nodes, "iperf3"),
            (
                ctx.net_partial_nodes.saturating_sub(ctx.net_partial_http_nodes + ctx.net_partial_iperf3_nodes),
                "transfer",
            ),
        ] {
            if count > 0 {
                watches.push(format!(
                    "{count} of {} endpoints completed single-direction {transport} only",
                    ctx.net_total_nodes
                ));
            }
        }

        SubScore {
            grade,
            health: if net_warn {
                HealthStatus::Warn
            } else if net_watch {
                HealthStatus::Watch
            } else {
                HealthStatus::Pass
            },
            detail: format!("Best tested path {basis_mbps:.0} Mbps"),
        }
    }
}
