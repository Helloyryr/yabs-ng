use super::{
    iperf, is_aborted, measure_node, time_left, Dialer, Iperf3FailureDetail, NetBenchConfig,
    NetworkNodeProbe, Node, Protocol, MIRROR_CAP,
};
use std::time::{Duration, Instant};

pub(super) const MAX_MIRRORS: usize = 3;
const EARLY_SEND_CAP: Duration = Duration::from_millis(8500);
const NEXT_MIRROR_RESERVE: Duration = Duration::from_secs(8);

fn mirror_budget(now: Instant, deadline: Instant, later: usize) -> iperf::Budget {
    if later == 0 {
        return deadline.into();
    }
    let spare = deadline
        .saturating_duration_since(now)
        .saturating_sub(NEXT_MIRROR_RESERVE * later as u32);
    // Limit a stalled forward direction, even if the reverse direction would
    // have room. Other mirrors get an opportunity without sacrificing a
    // healthy primary's reverse direction when it finishes its send quickly.
    iperf::Budget {
        send: deadline.min(now + EARLY_SEND_CAP),
        end: deadline.min(now + spare.max(EARLY_SEND_CAP)),
    }
}

pub(super) fn measure(
    group: &[Node],
    cfg: &NetBenchConfig,
    iperf: Option<&str>,
    dialer: &Dialer,
    deadline: Instant,
) -> (Option<NetworkNodeProbe>, bool) {
    let missing_iperf = !cfg.rtt_only && iperf.is_none();
    let mut best = None;
    let mut mirrors_tried = 0;
    let mut busy_retries = 0;
    let mut capped = false;
    let mut unreachable_mirrors = 0;
    let count = group.len().min(MAX_MIRRORS);
    for (index, node) in group.iter().take(count).enumerate() {
        let is_iperf = node.protocol == Protocol::Iperf3 && !cfg.rtt_only;
        if is_aborted()
            || time_left(deadline).is_zero()
            || (is_iperf && !missing_iperf && !iperf::has_attempt_budget(deadline))
        {
            capped = true;
            break;
        }
        let http_only = is_iperf && missing_iperf;
        let mut attempt = if http_only {
            fallback(node, cfg, dialer, deadline)
        } else {
            let budget = if is_iperf {
                let now = Instant::now();
                mirror_budget(now, deadline, count - index - 1).capped_at(now + MIRROR_CAP)
            } else {
                deadline.into()
            };
            let mut attempt = measure_node(node, cfg, iperf, dialer, budget);
            if is_iperf {
                mirrors_tried += attempt.mirrors_tried.unwrap_or_default();
                busy_retries += attempt.busy_retries.unwrap_or_default();
                capped |= attempt.iperf3_diagnostics.as_ref().is_some_and(|d| {
                    [d.connect, d.send, d.recv].contains(&Some(Iperf3FailureDetail::Budget))
                });
                if !attempt.reachable && node.url.is_some() && !time_left(budget.end).is_zero() {
                    attempt = fallback(node, cfg, dialer, budget.end);
                }
            }
            attempt
        };
        attempt.failover_used |= index > 0;
        if is_iperf && attempt.mirrors_tried == Some(1) && attempt.status == "unreachable" {
            unreachable_mirrors += 1;
        }
        let quality = quality(&attempt, is_iperf);
        // Keep the first useful partial or the first hard failure. A later
        // busy mirror cannot hide a real failure or displace measured data.
        if best
            .as_ref()
            .is_none_or(|(previous, _)| quality > *previous)
        {
            best = Some((quality, attempt));
        }
        if quality == Outcome::Complete {
            break;
        }
    }
    let result = best.map(|(quality, mut probe)| {
        if mirrors_tried > 0 {
            probe.mirrors_tried = Some(mirrors_tried);
            probe.busy_retries = Some(busy_retries);
        }
        if !capped && unreachable_mirrors == group.len() {
            probe.all_mirrors_unreachable = Some(true);
        }
        if capped && quality == Outcome::Busy {
            // Untested candidates cannot justify an all-mirrors-busy result.
            probe.status = String::from("timeout");
            probe.iperf3_diagnostics.get_or_insert_default().connect =
                Some(Iperf3FailureDetail::Budget);
        }
        probe
    });
    (result, capped)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Outcome {
    Busy,
    Failed,
    Partial,
    Complete,
}

fn quality(probe: &NetworkNodeProbe, is_iperf: bool) -> Outcome {
    if probe.reachable {
        if is_iperf && probe.status == "partial" {
            Outcome::Partial
        } else {
            Outcome::Complete
        }
    } else if probe.is_busy_iperf3_pool() {
        Outcome::Busy
    } else {
        Outcome::Failed
    }
}

fn fallback(
    node: &Node,
    cfg: &NetBenchConfig,
    dialer: &Dialer,
    deadline: Instant,
) -> NetworkNodeProbe {
    let mut node = node.clone();
    node.protocol = Protocol::Https;
    let mut probe = measure_node(&node, cfg, None, dialer, deadline);
    probe.failover_used = true;
    probe
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::REGION_CAP;

    #[test]
    fn first_two_high_rtt_forward_attempts_leave_time_for_the_last_peer() {
        let start = Instant::now();
        let end = start + REGION_CAP;
        // 200 ms RTT with five handshakes, a 2 s transfer plus 4.5 s
        // protocol cushion, and 300 ms process cleanup.
        let stalled = Duration::from_millis(7800);
        for (before, later) in [(Duration::ZERO, 2), (stalled, 1)] {
            let at = start + before;
            assert!(mirror_budget(at, end, later).send - at >= stalled);
            assert!(mirror_budget(at, end, later).send - at <= EARLY_SEND_CAP);
        }
        let last = mirror_budget(start + 2 * stalled, end, 0);
        // The final 200 ms peer can complete its normal send, then retain
        // a full reverse timeout plus cleanup and the initial RTT probes.
        assert!(last.end - (start + 2 * stalled) >= Duration::from_secs(12));
    }
}
