use super::{
    classify_iperf_error, combine_retransmits, probe_deadline, probe_rtt, run_iperf3_single,
    tcp_failure, time_left, Dialer, Iperf3FailureDetail, IperfFailure, NetBenchConfig,
    NetworkNodeProbe, NetworkTransferFailure, Node, NodeFailure,
};
use crate::cmd::is_aborted;
use std::hash::{BuildHasher, RandomState};
use std::time::{Duration, Instant};

const MAX_ATTEMPTS: u32 = 3;
const MIN_TRANSFER_SECS: u64 = 2;
const LOW_RTT_BUFFER: Duration = Duration::from_millis(3500);
const HIGH_RTT_BUFFER: Duration = Duration::from_millis(4500);
// Reserve the TERM/KILL grace periods and polling overhead in the node budget.
const CLEANUP_ALLOWANCE: Duration = Duration::from_millis(450);

#[derive(Clone, Copy)]
pub(super) struct Budget {
    pub(super) send: Instant,
    pub(super) end: Instant,
}

impl From<Instant> for Budget {
    fn from(end: Instant) -> Self {
        Self { send: end, end }
    }
}

impl Budget {
    pub(super) fn capped_at(self, deadline: Instant) -> Self {
        Self {
            send: self.send.min(deadline),
            end: self.end.min(deadline),
        }
    }
}

pub(super) fn has_attempt_budget(deadline: Instant) -> bool {
    time_left(deadline)
        >= Duration::from_secs(MIN_TRANSFER_SECS) + LOW_RTT_BUFFER + CLEANUP_ALLOWANCE
}

#[derive(Debug, PartialEq, Eq)]
struct TransferPlan {
    secs: u64,
    timeout: Duration,
}

fn control_buffer(rtt_ms: f64) -> Duration {
    if rtt_ms >= 100.0 {
        HIGH_RTT_BUFFER
    } else {
        LOW_RTT_BUFFER
    }
}

fn transfer_plan(requested: u64, rtt_ms: f64, available: Duration) -> Option<TransferPlan> {
    let buffer = control_buffer(rtt_ms);
    let cap = if rtt_ms >= 100.0 { 3 } else { 4 };
    let room = available
        .saturating_sub(CLEANUP_ALLOWANCE + buffer)
        .as_secs();
    let secs = requested.clamp(MIN_TRANSFER_SECS, cap).min(room);
    (secs >= MIN_TRANSFER_SECS).then_some(TransferPlan {
        secs,
        timeout: Duration::from_secs(secs) + buffer,
    })
}

pub(super) fn measure(
    node: &Node,
    cfg: &NetBenchConfig,
    program: Option<&str>,
    dialer: &Dialer,
    budget: Budget,
    result: &mut NetworkNodeProbe,
) -> Result<(), NodeFailure> {
    let first = result.port;
    let last = program.and(node.port_max).unwrap_or(first).max(first);
    let count = u32::from(last) - u32::from(first) + 1;
    // Spread independent benchmark processes across a public server's pool.
    let start = if cfg.manifest.is_some() {
        0
    } else {
        RandomState::new().hash_one((&result.host, first)) % u64::from(count)
    };
    let mut failure = NodeFailure::Timeout;
    let mut partial: Option<NetworkNodeProbe> = None;
    let mut busy_retries = 0;
    for index in 0..count.min(MAX_ATTEMPTS) {
        if is_aborted() || (program.is_some() && !has_attempt_budget(budget.send)) {
            failure = NodeFailure::Timeout;
            result.iperf3_diagnostics.get_or_insert_default().connect =
                Some(Iperf3FailureDetail::Budget);
            if let Some(best) = &mut partial {
                best.iperf3_diagnostics.get_or_insert_default().connect =
                    Some(Iperf3FailureDetail::Budget);
            }
            break;
        }
        if index > 0 {
            busy_retries += 1;
        }
        let port = first + ((start as u32 + index) % count) as u16;
        let mut attempt = NetworkNodeProbe {
            port,
            host: result.host.clone(),
            region: result.region.clone(),
            provider: result.provider.clone(),
            engine: result.engine.clone(),
            mirrors_tried: program.map(|_| 1),
            busy_retries: program.map(|_| busy_retries),
            ..Default::default()
        };
        let outcome = measure_port(cfg, program, dialer, budget, &mut attempt);
        if outcome.is_ok() && attempt.send_mbps.is_some() && attempt.recv_mbps.is_some() {
            *result = attempt;
            return Ok(());
        }
        if partial.is_none() && (attempt.send_mbps.is_some() || attempt.recv_mbps.is_some()) {
            partial = Some(attempt.clone());
        }
        *result = attempt;
        match outcome {
            Err(NodeFailure::Busy) => failure = NodeFailure::Busy,
            Err(error) => {
                failure = error;
                break;
            }
            Ok(()) => break,
        }
    }
    let outcome = if let Some(measured) = partial {
        *result = measured;
        Ok(())
    } else {
        Err(failure)
    };
    result.busy_retries = program.map(|_| busy_retries);
    outcome
}

fn measure_port(
    cfg: &NetBenchConfig,
    program: Option<&str>,
    dialer: &Dialer,
    budget: Budget,
    result: &mut NetworkNodeProbe,
) -> Result<(), NodeFailure> {
    let (rtt, peer) = probe_rtt(
        &result.host,
        result.port,
        dialer,
        probe_deadline(cfg, budget.send),
    )
    .map_err(|error| {
        use Iperf3FailureDetail::{Connect, Refused, Timeout};
        let detail = match error.kind() {
            std::io::ErrorKind::TimedOut => Timeout,
            std::io::ErrorKind::ConnectionRefused => Refused,
            _ => classify_iperf_error(&error.to_string()).unwrap_or(Connect),
        };
        result.iperf3_diagnostics.get_or_insert_default().connect = Some(detail);
        tcp_failure(&error)
    })?;
    let rtt_ms = rtt.p50_ms;
    result.rtt_ms = Some(rtt_ms);
    result.rtt = Some(rtt);
    result.ip_family = Some(peer.ip().into());
    let Some(program) = program else {
        result.send_failure = Some(NetworkTransferFailure::Unavailable);
        result.recv_failure = Some(NetworkTransferFailure::Unavailable);
        return Err(NodeFailure::NodeUnreachable);
    };
    let transfer = |reverse| {
        let deadline = if reverse { budget.end } else { budget.send };
        let pair_floor =
            (Duration::from_secs(MIN_TRANSFER_SECS) + control_buffer(rtt_ms) + CLEANUP_ALLOWANCE)
                * 2;
        let requested = if !reverse && time_left(budget.end) < pair_floor + Duration::from_secs(1) {
            MIN_TRANSFER_SECS
        } else {
            cfg.iperf_secs
        };
        let Some(plan) =
            transfer_plan(requested, rtt_ms, time_left(deadline)).filter(|_| !is_aborted())
        else {
            return Err(IperfFailure::new(Iperf3FailureDetail::Budget));
        };
        run_iperf3_single(program, peer, plan.secs, reverse, plan.timeout)
    };
    let sent = transfer(false);
    match sent {
        Ok(t) => {
            result.send_mbps = Some(t.mbps);
            result.send_retransmits = t.retransmits;
            result.retransmit_pct = t.retransmit_pct;
        }
        Err(failure) => {
            result.send_failure = Some(failure.kind.transfer_failure());
            result.iperf3_diagnostics.get_or_insert_default().send = Some(failure.detail);
            if failure.kind != NodeFailure::Failed {
                return Err(failure.kind);
            }
        }
    }
    let received = transfer(true);
    match received {
        Ok(t) => {
            result.recv_mbps = Some(t.mbps);
            result.recv_retransmits = t.retransmits;
            result.retransmit_pct = result.retransmit_pct.into_iter().chain(t.retransmit_pct).reduce(f64::max);
        }
        Err(failure) => {
            result.recv_failure = Some(failure.kind.transfer_failure());
            result.iperf3_diagnostics.get_or_insert_default().recv = Some(failure.detail);
        }
    }
    result.retransmits = combine_retransmits(result.send_retransmits, result.recv_retransmits);
    match (sent, received) {
        // A failed forward attempt must never turn a reverse busy into a port retry.
        (Err(failure), Err(_)) => Err(failure.kind),
        (Ok(_), Err(failure)) if failure.kind == NodeFailure::Busy => Err(failure.kind),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_rtt_transfers_leave_control_and_teardown_headroom() {
        for (rtt, available_ms, requested, expected_secs, expected_timeout_ms) in [
            (35.0, 8000, 5, 4, 7500),
            (99.9, 6950, 4, 3, 6500),
            (100.0, 8000, 5, 3, 7500),
            (200.0, 7200, 3, 2, 6500),
            (230.0, 6950, 1, 2, 6500),
        ] {
            let available = Duration::from_millis(available_ms);
            let plan = transfer_plan(requested, rtt, available).unwrap();
            assert_eq!(
                plan,
                TransferPlan {
                    secs: expected_secs,
                    timeout: Duration::from_millis(expected_timeout_ms)
                }
            );
            assert_eq!(
                plan.timeout - Duration::from_secs(plan.secs),
                control_buffer(rtt)
            );
            assert!(plan.timeout + CLEANUP_ALLOWANCE <= available);
        }
        assert!(transfer_plan(3, 200.0, Duration::from_millis(6949)).is_none());
        assert!(transfer_plan(3, 35.0, Duration::from_millis(5949)).is_none());
    }
}
