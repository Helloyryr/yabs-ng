use crate::cmd::{command_exists, is_aborted, run_with_timeout, worker_time_remaining};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use yabs_core::bench_model::{NetworkBenchResult, NetworkNodeProbe, NetworkTransferFailure, TcpRttStats, DOWNLOAD_ONLY_FALLBACK_NOTE};
use yabs_core::rating::{UNVERIFIED_NETWORK, UNVERIFIED_NETWORK_TRANSFER};

mod catalog;
mod http;
mod manifest;
pub use crate::net_mirrors::{default_regional_mirrors, RegionalMirror};
pub use catalog::builtin_net_manifest;
pub use manifest::{validate_manifest_source, ManifestSource};
use manifest::{Node, Protocol};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IpFamily {
    Auto,
    Ipv4Only,
    Ipv6Only,
}

#[derive(Serialize, Deserialize)]
pub struct NetBenchConfig {
    pub offline: bool,
    pub reduced: bool,
    pub rtt_only: bool,
    pub ip_family: IpFamily,
    pub probe_timeout_ms: u64,
    pub iperf_secs: u64,
    pub iperf3_bin: Option<String>,
    pub manifest: Option<ManifestSource>,
}

#[derive(Debug, Clone, Copy)]
enum NodeFailure {
    Busy,
    NodeUnreachable,
    Timeout,
}

impl NodeFailure {
    fn label(self) -> &'static str {
        match self {
            Self::Busy => "Busy",
            Self::NodeUnreachable => "NodeUnreachable",
            Self::Timeout => "Timeout",
        }
    }

    fn transfer_failure(self) -> NetworkTransferFailure {
        match self {
            Self::Busy => NetworkTransferFailure::Busy,
            Self::Timeout => NetworkTransferFailure::Timeout,
            Self::NodeUnreachable => NetworkTransferFailure::Failed,
        }
    }
}

pub fn run_network_benchmark(cfg: &NetBenchConfig) -> NetworkBenchResult {
    run_network_with_updates(cfg, |_| {})
}

pub fn run_network_with_updates(
    cfg: &NetBenchConfig,
    mut update: impl FnMut(NetworkBenchResult),
) -> NetworkBenchResult {
    if cfg.offline {
        return NetworkBenchResult {
            offline_skipped: true,
            ..Default::default()
        };
    }
    let start = Instant::now();
    let deadline = start
        + worker_time_remaining()
            .unwrap_or(Duration::from_secs(60))
            .min(Duration::from_secs(60));
    let iperf = if cfg.rtt_only {
        None
    } else {
        cfg.iperf3_bin
            .as_deref()
            .or_else(|| command_exists("iperf3").then_some("iperf3"))
    };
    let mut result = NetworkBenchResult::default();
    let regional_nodes = match &cfg.manifest {
        Some(source) => match manifest::load(source) {
            Ok(m) => m.nodes,
            Err(error) => {
                return NetworkBenchResult {
                    unverified: Some(true),
                    note: Some(format!("Network manifest unavailable: {error}")),
                    ..Default::default()
                }
            }
        },
        None => {
            probe_http_sources(&catalog::http_sources(), cfg, deadline, &mut result, &mut update);
            if cfg.rtt_only || iperf.is_some() {
                catalog::regional_sources(cfg.reduced)
            } else {
                Vec::new()
            }
        }
    };

    let mut groups: Vec<Vec<Node>> = Vec::new();
    for node in regional_nodes {
        if let Some(group) = groups
            .iter_mut()
            .find(|group| group[0].region == node.region)
        {
            group.push(node);
        } else {
            groups.push(vec![node]);
        }
    }
    for group in groups {
        let mut outcome = None;
        for (index, node) in group.iter().take(2).enumerate() {
            if is_aborted() || Instant::now() >= deadline {
                break;
            }
            let node_deadline = deadline.min(Instant::now() + Duration::from_secs(10));
            let mut probe = measure_node(node, cfg, iperf, node_deadline);
            if !probe.reachable
                && !cfg.rtt_only
                && node.protocol == Protocol::Iperf3
                && node.url.is_some()
                && !time_left(node_deadline).is_zero()
            {
                let mut fallback = node.clone();
                fallback.protocol = Protocol::Https;
                probe = measure_node(&fallback, cfg, None, node_deadline);
                probe.failover_used = true;
            }
            probe.failover_used |= index > 0;
            let complete = probe.reachable;
            outcome = Some(probe);
            if complete {
                break;
            }
        }
        if let Some(probe) = outcome {
            publish_probe(&mut result, probe, &mut update);
        }
    }
    if !result.nodes.iter().any(|node| node.reachable) {
        result.unverified = Some(true);
        result.note = Some(if result.nodes.iter().any(NetworkNodeProbe::has_tcp_rtt) {
            UNVERIFIED_NETWORK_TRANSFER.into()
        } else {
            UNVERIFIED_NETWORK.into()
        });
    }
    result
}

fn publish_probe(
    result: &mut NetworkBenchResult,
    probe: NetworkNodeProbe,
    update: &mut impl FnMut(NetworkBenchResult),
) {
    result.iperf3_used |= probe.engine.as_deref() == Some("iperf3");
    if probe.is_download_only_fallback() {
        result.note = Some(DOWNLOAD_ONLY_FALLBACK_NOTE.into());
    }
    result.nodes.push(probe);
    result.unverified = result.nodes.iter().all(|node| !node.reachable).then_some(true);
    update(result.clone());
}

fn probe_http_sources(
    sources: &[Node],
    cfg: &NetBenchConfig,
    deadline: Instant,
    result: &mut NetworkBenchResult,
    update: &mut impl FnMut(NetworkBenchResult),
) {
    for (index, node) in sources.iter().enumerate() {
        if is_aborted() || time_left(deadline).is_zero() {
            break;
        }
        let mut probe = measure_node(node, cfg, None, deadline);
        probe.failover_used = index > 0;
        // Only the primary offers upload. A backup keeps its own throughput
        // and provider, even if the primary already measured one direction.
        let sufficient = if cfg.rtt_only {
            probe.reachable
        } else {
            probe.recv_mbps.is_some() && (probe.send_mbps.is_some() || node.upload_url.is_none())
        };
        publish_probe(result, probe, update);
        if sufficient {
            break;
        }
    }
}

fn measure_node(
    node: &Node,
    cfg: &NetBenchConfig,
    iperf: Option<&str>,
    deadline: Instant,
) -> NetworkNodeProbe {
    let mut result = NetworkNodeProbe {
        region: node.region.clone(),
        provider: node.provider.clone(),
        ..Default::default()
    };
    let inner = || -> Result<(String, u16, IpFamily), NodeFailure> {
        let (host, port) = node.endpoint().map_err(|_| NodeFailure::NodeUnreachable)?;
        let family = match (cfg.ip_family, node.ipv4, node.ipv6) {
            (IpFamily::Ipv4Only, Some(false), _) | (IpFamily::Ipv6Only, _, Some(false)) => {
                return Err(NodeFailure::NodeUnreachable)
            }
            (IpFamily::Auto, Some(false), _) => IpFamily::Ipv6Only,
            (IpFamily::Auto, _, Some(false)) => IpFamily::Ipv4Only,
            (selected, _, _) => selected,
        };
        Ok((host, port, family))
    };
    let measured = inner().and_then(|(host, port, family)| {
        result.host = host;
        result.port = port;
        let node_deadline = deadline.min(Instant::now() + Duration::from_secs(10));
        let connect_deadline = node_deadline
            .min(Instant::now() + Duration::from_millis(cfg.probe_timeout_ms.clamp(1, 3000)));
        let (rtt, address) = probe_rtt(&result.host, port, family, connect_deadline)?;
        result.rtt_ms = Some(rtt.p50_ms);
        result.rtt = Some(rtt);
        if cfg.rtt_only || node.protocol == Protocol::TcpRtt {
            result.engine = Some("tcp_rtt".into());
            return Ok(());
        }
        match node.protocol {
            Protocol::Http | Protocol::Https => {
                let cap = || time_left(node_deadline).min(Duration::from_secs(5));
                let download = http::download(
                    node.url.as_deref().ok_or(NodeFailure::NodeUnreachable)?,
                    cap(),
                    family,
                );
                if let Ok(value) = download {
                    result.recv_mbps = Some(value);
                } else if let Err(error) = download {
                    result.recv_failure = Some(error.transfer_failure());
                }
                if let Some(url) = &node.upload_url {
                    match http::upload(url, cap(), family) {
                        Ok(value) => result.send_mbps = Some(value),
                        Err(error) => result.send_failure = Some(error.transfer_failure()),
                    }
                } else {
                    result.send_failure = Some(NetworkTransferFailure::NotConfigured);
                }
                if result.send_mbps.is_none() && result.recv_mbps.is_none() {
                    return Err(download.err().unwrap_or(NodeFailure::NodeUnreachable));
                }
                result.engine = Some(
                    if node.protocol == Protocol::Https {
                        "https"
                    } else {
                        "http"
                    }
                    .into(),
                );
                Ok(())
            }
            Protocol::Iperf3 => {
                let Some(program) = iperf else {
                    result.send_failure = Some(NetworkTransferFailure::Unavailable);
                    result.recv_failure = Some(NetworkTransferFailure::Unavailable);
                    return Err(NodeFailure::NodeUnreachable);
                };
                let mut last_error = NodeFailure::NodeUnreachable;
                for reverse in [false, true] {
                    let timeout = time_left(node_deadline).min(Duration::from_secs(5));
                    let secs = cfg
                        .iperf_secs
                        .clamp(1, timeout.as_secs().saturating_sub(1).max(1));
                    let transfer = if timeout < Duration::from_millis(200) {
                        Err(NodeFailure::Timeout)
                    } else {
                        run_iperf3_single(program, &address.ip().to_string(), port, secs, reverse, address.is_ipv6(), timeout)
                    };
                    match transfer {
                        Ok((mbps, retransmits)) if reverse => {
                            result.recv_mbps = Some(mbps);
                            result.recv_retransmits = retransmits;
                        }
                        Ok((mbps, retransmits)) => {
                            result.send_mbps = Some(mbps);
                            result.send_retransmits = retransmits;
                        }
                        Err(error) => {
                            last_error = error;
                            if reverse {
                                result.recv_failure = Some(error.transfer_failure());
                            } else {
                                result.send_failure = Some(error.transfer_failure());
                            }
                        }
                    }
                }
                if result.send_mbps.is_none() && result.recv_mbps.is_none() {
                    return Err(last_error);
                }
                result.retransmits =
                    combine_retransmits(result.send_retransmits, result.recv_retransmits);
                result.engine = Some("iperf3".into());
                Ok(())
            }
            Protocol::TcpRtt => Ok(()),
        }
    });
    result.reachable = measured.is_ok();
    result.status = match measured {
        Err(failure) => failure.label().into(),
        Ok(()) if result.engine.as_deref() == Some("tcp_rtt") => "rtt".into(),
        Ok(())
            if matches!(node.protocol, Protocol::Http | Protocol::Https)
                && node.upload_url.is_none() =>
        {
            "ok (download-only)".into()
        }
        Ok(()) if result.send_mbps.is_none() || result.recv_mbps.is_none() => "partial".into(),
        Ok(()) => "ok".into(),
    };
    result
}

fn time_left(deadline: Instant) -> Duration {
    deadline.saturating_duration_since(Instant::now())
}

fn probe_rtt(
    host: &str,
    port: u16,
    family: IpFamily,
    deadline: Instant,
) -> Result<(TcpRttStats, SocketAddr), NodeFailure> {
    let host = host.to_owned();
    let (send, receive) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .spawn(move || {
            let result = (host.as_str(), port).to_socket_addrs().map(|addresses| {
                addresses
                    .filter(|a| match family {
                        IpFamily::Auto => true,
                        IpFamily::Ipv4Only => a.is_ipv4(),
                        IpFamily::Ipv6Only => a.is_ipv6(),
                    })
                    .take(8)
                    .collect::<Vec<_>>()
            });
            let _ = send.send(result);
        })
        .map_err(|_| NodeFailure::NodeUnreachable)?;
    let candidates = receive
        .recv_timeout(time_left(deadline))
        .map_err(|_| NodeFailure::Timeout)?
        .map_err(|_| NodeFailure::NodeUnreachable)?;
    let mut samples = Vec::with_capacity(5);
    let mut chosen = None;
    let mut attempts = 0;
    let mut timed_out = false;
    while attempts < 5 && !is_aborted() && !time_left(deadline).is_zero() {
        attempts += 1;
        let sample_ports = chosen.as_slice();
        let addresses = if sample_ports.is_empty() {
            candidates.as_slice()
        } else {
            sample_ports
        };
        for &address in addresses {
            let remaining = time_left(deadline).min(Duration::from_millis(550));
            if remaining.is_zero() {
                break;
            }
            let began = Instant::now();
            match TcpStream::connect_timeout(&address, remaining) {
                Ok(_) => {
                    samples.push(began.elapsed().as_secs_f64() * 1000.0);
                    chosen = Some(address);
                    break;
                }
                Err(error) => timed_out |= error.kind() == std::io::ErrorKind::TimedOut,
            }
        }
    }
    let address = chosen.ok_or(if timed_out {
        NodeFailure::Timeout
    } else {
        NodeFailure::NodeUnreachable
    })?;
    let jitter_ms = samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .sum::<f64>()
        / samples.len().saturating_sub(1).max(1) as f64;
    samples.sort_by(f64::total_cmp);
    Ok((
        TcpRttStats {
            min_ms: samples[0],
            p50_ms: samples[(samples.len() - 1) / 2],
            p95_ms: samples[samples.len() - 1],
            jitter_ms,
            attempts,
            failures: attempts - samples.len() as u8,
        },
        address,
    ))
}

pub fn combine_retransmits(send: Option<u64>, recv: Option<u64>) -> Option<u64> {
    match (send, recv) {
        (Some(a), Some(b)) => Some(a.saturating_add(b)),
        (Some(a), None) | (None, Some(a)) => Some(a),
        (None, None) => None,
    }
}

/// 仅对端口繁忙/拒连等瞬时快速失败换端口重试；遇到超时直接止损，避免在死节点上空耗几十秒
pub fn should_retry_iperf3_port(err: &str) -> bool {
    let low = err.to_ascii_lowercase();
    if low.contains("timeout") || low.contains("timed out") {
        return false;
    }
    low.contains("busy")
        || low.contains("refused")
        || low.contains("reset")
        || low.contains("interrupt")
}

pub fn build_iperf3_args<'a>(
    host: &'a str,
    port_s: &'a str,
    secs_s: &'a str,
    reverse: bool,
    use_ipv6: bool,
) -> Vec<&'a str> {
    let family_flag = if use_ipv6 { "-6" } else { "-4" };
    let mut args = vec![
        family_flag,
        "-c",
        host,
        "-p",
        port_s,
        "-P",
        "8",
        "-t",
        secs_s,
        "--connect-timeout",
        "2500",
        "-J",
    ];
    if reverse {
        args.push("-R");
    }
    args
}

fn run_iperf3_single(
    iperf3_cmd: &str,
    host: &str,
    port: u16,
    secs: u64,
    reverse: bool,
    use_ipv6: bool,
    timeout: Duration,
) -> Result<(f64, Option<u64>), NodeFailure> {
    let port_s = port.to_string();
    let secs_s = secs.to_string();
    let args = build_iperf3_args(host, &port_s, &secs_s, reverse, use_ipv6);

    let out = run_with_timeout(iperf3_cmd, &args, timeout).map_err(|_| NodeFailure::NodeUnreachable)?;
    if out.timed_out {
        return Err(NodeFailure::Timeout);
    }
    parse_iperf3_json(&out.stdout).map_err(|error| {
        let detail = format!("{error} {}", out.stderr).to_ascii_lowercase();
        if detail.contains("busy") {
            NodeFailure::Busy
        } else if detail.contains("timeout") || detail.contains("timed out") {
            NodeFailure::Timeout
        } else {
            NodeFailure::NodeUnreachable
        }
    })
}

/// 纯函数解析 `iperf3 -J` JSON 输出，返回 (Mbps, retransmits)
pub fn parse_iperf3_json(raw_json: &str) -> Result<(f64, Option<u64>), String> {
    let start = raw_json
        .find('{')
        .ok_or_else(|| "no JSON payload".to_string())?;
    let val: Value = serde_json::from_str(&raw_json[start..]).map_err(|e| e.to_string())?;
    if let Some(err) = val.get("error").and_then(|v| v.as_str()) {
        return Err(err.to_string());
    }
    let end = val
        .get("end")
        .ok_or_else(|| "missing end block".to_string())?;
    let bps = end
        .get("sum_received")
        .and_then(|s| s.get("bits_per_second"))
        .and_then(|v| v.as_f64())
        .or_else(|| {
            end.get("sum_sent")
                .and_then(|s| s.get("bits_per_second"))
                .and_then(|v| v.as_f64())
        })
        .ok_or_else(|| "missing bits_per_second".to_string())?;

    if bps <= 0.0 {
        return Err("zero throughput".to_string());
    }

    let retr = end
        .get("sum_sent")
        .and_then(|s| s.get("retransmits"))
        .and_then(|v| v.as_u64());

    Ok((bps / 1_000_000.0, retr))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_catalog_has_independent_http_sources_and_regional_iperf() {
        let built_in = catalog::http_sources();
        assert_eq!(built_in.len(), 4);
        assert_eq!(built_in[0].region, "Global");
        assert_eq!(built_in[0].provider, "Cloudflare (anycast)");
        assert_eq!(built_in[0].protocol, Protocol::Https);
        assert!(built_in[0].upload_url.is_some());
        assert!(built_in[1..].iter().all(|node| node.upload_url.is_none()));
        let hosts: std::collections::BTreeSet<_> =
            built_in.iter().map(|node| node.endpoint().unwrap().0).collect();
        assert_eq!(hosts.len(), built_in.len());
        for (reduced, expected_regions) in [(true, 3), (false, 5)] {
            let routes = catalog::regional_sources(reduced);
            assert_eq!(
                routes.iter().filter(|node| node.protocol == Protocol::Iperf3)
                    .map(|node| &node.region).collect::<std::collections::BTreeSet<_>>().len(),
                expected_regions
            );
        }
    }

    #[test]
    fn offline_mode_never_probes_network() {
        let res = run_network_benchmark(&NetBenchConfig {
            offline: true,
            reduced: true,
            rtt_only: false,
            ip_family: IpFamily::Auto,
            probe_timeout_ms: 500,
            iperf_secs: 3,
            iperf3_bin: None,
            manifest: None,
        });
        assert!(res.offline_skipped);
        assert!(res.nodes.is_empty());
    }

    #[test]
    fn ap_region_mirrors_stay_geographically_local() {
        let groups = default_regional_mirrors(true);
        let ap = groups.iter().find(|g| g[0].region == "AP-East").unwrap();
        assert!(ap.len() >= 2);
        assert!(ap.iter().all(|m| !m.host.contains("uztelecom")));
    }

    #[test]
    fn builds_dual_stack_iperf3_args_and_combines_retransmits() {
        let v6_args = build_iperf3_args("example.com", "5201", "3", true, true);
        assert_eq!(v6_args[0], "-6");
        assert!(v6_args.contains(&"-R"));

        let v4_args = build_iperf3_args("example.com", "5201", "3", false, false);
        assert_eq!(v4_args[0], "-4");
        assert!(!v4_args.contains(&"-R"));

        assert_eq!(combine_retransmits(Some(120), Some(80)), Some(200));
        assert_eq!(combine_retransmits(None, Some(50)), Some(50));
    }

    #[test]
    fn classifies_iperf3_port_retry_errors() {
        assert!(should_retry_iperf3_port(
            "the server is busy running a test"
        ));
        assert!(should_retry_iperf3_port(
            "unable to connect to server: Connection refused"
        ));
        assert!(!should_retry_iperf3_port("timeout"));
        assert!(!should_retry_iperf3_port("Connection timed out"));
    }

    #[test]
    fn parses_iperf3_json_throughput_and_busy_error() {
        let ok_json = r#"{
          "end": {
            "sum_sent": { "bits_per_second": 945000000.0, "retransmits": 12 },
            "sum_received": { "bits_per_second": 932500000.0 }
          }
        }"#;
        let (mbps, retr) = parse_iperf3_json(ok_json).unwrap();
        assert!((mbps - 932.5).abs() < 0.01);
        assert_eq!(retr, Some(12));

        let busy_json = r#"{"error": "the server is busy running a test"}"#;
        assert!(parse_iperf3_json(busy_json).is_err());
    }
}

#[cfg(test)]
mod tests_runtime;
