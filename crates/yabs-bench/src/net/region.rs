use super::{
    iperf, is_aborted, measure_node, time_left, Dialer, NetBenchConfig, NetworkNodeProbe, Node,
    Protocol,
};
use std::time::Instant;

const MAX_MIRRORS: usize = 3;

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
    for (index, node) in group.iter().take(MAX_MIRRORS).enumerate() {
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
            let mut attempt = measure_node(node, cfg, iperf, dialer, deadline);
            if is_iperf {
                mirrors_tried += attempt.mirrors_tried.unwrap_or_default();
                busy_retries += attempt.busy_retries.unwrap_or_default();
                if !attempt.reachable && node.url.is_some() && !time_left(deadline).is_zero() {
                    attempt = fallback(node, cfg, dialer, deadline);
                }
            }
            attempt
        };
        attempt.failover_used |= index > 0;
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
        if capped && quality == Outcome::Busy {
            // Untested candidates cannot justify an all-mirrors-busy result.
            probe.status = String::from("timeout");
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
