use super::{
    combine_retransmits, probe_deadline, probe_rtt, run_iperf3_single, time_left, Dialer,
    NetBenchConfig, NetworkNodeProbe, NetworkTransferFailure, Node, NodeFailure,
};
use crate::cmd::is_aborted;
use std::hash::{BuildHasher, RandomState};
use std::time::{Duration, Instant};

const MAX_ATTEMPTS: u32 = 3;
const MIN_ATTEMPT: Duration = Duration::from_millis(200);
// Reserve the TERM/KILL grace periods and polling overhead in the node budget.
const CLEANUP_ALLOWANCE: Duration = Duration::from_millis(450);

pub(super) fn has_attempt_budget(deadline: Instant) -> bool {
    time_left(deadline) >= MIN_ATTEMPT + CLEANUP_ALLOWANCE
}

pub(super) fn measure(
    node: &Node,
    cfg: &NetBenchConfig,
    program: Option<&str>,
    dialer: &Dialer,
    deadline: Instant,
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
    let mut partial = None;
    let mut busy_retries = 0;
    for index in 0..count.min(MAX_ATTEMPTS) {
        if is_aborted()
            || (program.is_some() && !has_attempt_budget(deadline))
        {
            failure = NodeFailure::Timeout;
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
        let outcome = measure_port(cfg, program, dialer, deadline, &mut attempt);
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
    deadline: Instant,
    result: &mut NetworkNodeProbe,
) -> Result<(), NodeFailure> {
    let (rtt, address) = probe_rtt(
        &result.host,
        result.port,
        dialer,
        probe_deadline(cfg, deadline),
    )?;
    result.rtt_ms = Some(rtt.p50_ms);
    result.rtt = Some(rtt);
    let Some(program) = program else {
        result.send_failure = Some(NetworkTransferFailure::Unavailable);
        result.recv_failure = Some(NetworkTransferFailure::Unavailable);
        return Err(NodeFailure::NodeUnreachable);
    };
    let ip = address.ip().to_string();
    let transfer = |reverse| {
        let remaining = time_left(deadline).saturating_sub(CLEANUP_ALLOWANCE);
        let directional_budget = if reverse || remaining < MIN_ATTEMPT * 2 + CLEANUP_ALLOWANCE {
            remaining
        } else {
            // Leave room to finish the reverse direction and reap both commands.
            remaining.saturating_sub(CLEANUP_ALLOWANCE) / 2
        };
        let timeout = directional_budget.min(Duration::from_secs(7));
        if is_aborted() || timeout < MIN_ATTEMPT {
            return Err(NodeFailure::Timeout);
        }
        let secs = cfg
            .iperf_secs
            .clamp(1, timeout.as_secs().saturating_sub(1).max(1));
        run_iperf3_single(
            program,
            &ip,
            result.port,
            secs,
            reverse,
            address.is_ipv6(),
            timeout,
        )
    };
    let sent = transfer(false);
    if let Err(failure) = sent {
        if failure != NodeFailure::Failed {
            result.send_failure = Some(failure.transfer_failure());
            return Err(failure);
        }
    }
    let received = transfer(true);
    match sent {
        Ok((mbps, retransmits)) => {
            result.send_mbps = Some(mbps);
            result.send_retransmits = retransmits;
        }
        Err(error) => result.send_failure = Some(error.transfer_failure()),
    }
    match received {
        Ok((mbps, retransmits)) => {
            result.recv_mbps = Some(mbps);
            result.recv_retransmits = retransmits;
        }
        Err(error) => result.recv_failure = Some(error.transfer_failure()),
    }
    result.retransmits = combine_retransmits(result.send_retransmits, result.recv_retransmits);
    match (sent, received) {
        // A failed forward attempt must never turn a reverse busy into a port retry.
        (Err(failure), Err(_)) => Err(failure),
        (Ok(_), Err(NodeFailure::Busy)) => Err(NodeFailure::Busy),
        _ => Ok(()),
    }
}
