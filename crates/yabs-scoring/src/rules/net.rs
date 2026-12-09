use super::{Findings, RatingContext};
use crate::thresholds::{net_iperf3_grade, NET_RETR_WARN, NET_RETR_WATCH, NET_RTT_WATCH_MS};
use yabs_core::rating::{Grade, HealthStatus, SubScore, UNVERIFIED_NETWORK};

pub(super) fn evaluate(ctx: &RatingContext<'_>, findings: &mut Findings) -> SubScore {
    let Findings {
        flags,
        warnings,
        watches,
        ..
    } = findings;
    if !ctx.net_offline && (ctx.net_unverified || (ctx.net_total_nodes > 0 && ctx.net_failed_nodes == ctx.net_total_nodes)) {
        watches.push(UNVERIFIED_NETWORK.into());
        return SubScore { grade: Grade::Na, health: HealthStatus::Watch, detail: UNVERIFIED_NETWORK.into() };
    }
    if ctx.net_offline || ctx.net_total_nodes == 0 {
        SubScore {
            grade: Grade::Na,
            health: HealthStatus::Skip,
            detail: "offline".to_string(),
        }
    } else if !ctx.net_throughput_used {
        let partial_failed = ctx.net_failed_nodes > 0;
        let high_rtt = ctx
            .net_median_rtt_ms
            .map(|r| r > NET_RTT_WATCH_MS)
            .unwrap_or(false);

        if partial_failed {
            watches.push(format!(
                "{} of {} regional endpoints failed TCP health probe",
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
        let peak_mbps = ctx.net_peak_mbps.unwrap_or(0.0);
        let basis_mbps = ctx.net_median_mbps.unwrap_or(peak_mbps);
        let has_incomplete_region = ctx.net_failed_nodes > 0 || ctx.net_partial_nodes > 0;
        let ambiguous_failures = ctx.net_failed_nodes.saturating_sub(ctx.net_endpoint_failures);

        let grade = net_iperf3_grade(
            basis_mbps,
            ctx.net_total_nodes.saturating_sub(ctx.net_endpoint_failures),
            ambiguous_failures,
            ctx.net_partial_nodes,
        );

        let mut net_warn = false;
        let mut net_watch = false;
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
                "{} of {} regional network endpoints failed or circuit-broke",
                ctx.net_failed_nodes, ctx.net_total_nodes
            ));
        } else if has_incomplete_region {
            if !net_warn {
                net_watch = true;
            }
            if ctx.net_failed_nodes > 0 && ctx.net_partial_nodes > 0 {
                watches.push(format!(
                    "{} regional endpoint(s) busy/unreachable and {} partial direction only",
                    ctx.net_failed_nodes, ctx.net_partial_nodes
                ));
            } else if ctx.net_failed_nodes > 0 {
                watches.push(format!(
                    "{} of {} regional network endpoints were unreachable or iperf3 busy",
                    ctx.net_failed_nodes, ctx.net_total_nodes
                ));
            } else {
                watches.push(format!(
                    "{} of {} regional endpoints completed single-direction iperf3 only",
                    ctx.net_partial_nodes, ctx.net_total_nodes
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
            detail: format!("Median {basis_mbps:.0} Mbps"),
        }
    }
}
