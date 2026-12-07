use crate::cmd::{command_exists, run_with_timeout};
use serde_json::Value;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::thread;
use std::time::{Duration, Instant};
use yabs_core::bench_model::{NetworkBenchResult, NetworkNodeProbe};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IpFamily {
    Auto,
    Ipv4Only,
    Ipv6Only,
}

#[derive(Debug, Clone)]
pub struct RegionalMirror {
    pub region: &'static str,
    pub provider: &'static str,
    pub host: &'static str,
    pub port_min: u16,
    pub port_max: u16,
}

pub struct NetBenchConfig {
    pub offline: bool,
    pub reduced: bool,
    pub rtt_only: bool,
    pub ip_family: IpFamily,
    pub probe_timeout_ms: u64,
    pub iperf_secs: u64,
    pub iperf3_bin: Option<String>,
}

/// 全球测速区域与同区主/备镜像池（保持地理一致性，避免跨大洲错误 Failover）
pub fn default_regional_mirrors(reduced: bool) -> Vec<Vec<RegionalMirror>> {
    let mut groups = vec![
        vec![
            RegionalMirror {
                region: "EU-West",
                provider: "Clouvider",
                host: "lon.speedtest.clouvider.net",
                port_min: 5200,
                port_max: 5209,
            },
            RegionalMirror {
                region: "EU-West",
                provider: "Eranium",
                host: "iperf-ams-nl.eranium.net",
                port_min: 5201,
                port_max: 5210,
            },
        ],
        vec![
            RegionalMirror {
                region: "US-East",
                provider: "Leaseweb",
                host: "speedtest.nyc1.us.leaseweb.net",
                port_min: 5201,
                port_max: 5210,
            },
            RegionalMirror {
                region: "US-East",
                provider: "Clouvider",
                host: "nyc.speedtest.clouvider.net",
                port_min: 5200,
                port_max: 5209,
            },
        ],
        vec![
            RegionalMirror {
                region: "AP-East",
                provider: "Leaseweb",
                host: "speedtest.sin1.sg.leaseweb.net",
                port_min: 5201,
                port_max: 5210,
            },
            RegionalMirror {
                region: "AP-East",
                provider: "Leaseweb",
                host: "speedtest.hkg12.hk.leaseweb.net",
                port_min: 5201,
                port_max: 5210,
            },
            RegionalMirror {
                region: "AP-East",
                provider: "Leaseweb",
                host: "speedtest.tyo11.jp.leaseweb.net",
                port_min: 5201,
                port_max: 5210,
            },
        ],
    ];

    if !reduced {
        groups.push(vec![
            RegionalMirror {
                region: "US-West",
                provider: "Clouvider",
                host: "la.speedtest.clouvider.net",
                port_min: 5200,
                port_max: 5209,
            },
            RegionalMirror {
                region: "US-West",
                provider: "Leaseweb",
                host: "speedtest.lax11.us.leaseweb.net",
                port_min: 5201,
                port_max: 5210,
            },
        ]);
        groups.push(vec![RegionalMirror {
            region: "SA-BR",
            provider: "Edgoo",
            host: "speedtest.sao1.edgoo.net",
            port_min: 9204,
            port_max: 9240,
        }]);
    }

    groups
}

/// 两段式网络测试：
/// Phase 1: 并发 TCP 健康探针（支持 IPv4/IPv6 自动双栈）并记录实际连通地址族与 RTT；
/// Phase 2: 串行运行 iperf3 双向测速；遇超时立刻止损切换同区备选，优先保留完整双向结果。
pub fn run_network_benchmark(cfg: &NetBenchConfig) -> NetworkBenchResult {
    if cfg.offline {
        return NetworkBenchResult {
            offline_skipped: true,
            iperf3_used: false,
            note: None,
            nodes: Vec::new(),
        };
    }

    let groups = default_regional_mirrors(cfg.reduced);
    let probe_timeout = Duration::from_millis(cfg.probe_timeout_ms.max(200));
    let iperf3_cmd: Option<&str> = if cfg.rtt_only {
        None
    } else if let Some(ref custom) = cfg.iperf3_bin {
        Some(custom.as_str())
    } else if command_exists("iperf3") {
        Some("iperf3")
    } else {
        None
    };
    let has_iperf3 = iperf3_cmd.is_some();
    let ip_family = cfg.ip_family;

    // Phase 1: 并发健康探测，为每个区域筛选出首个可达镜像及其连通的 IP 协议族
    let probed: Vec<(Vec<RegionalMirror>, usize, Option<(f64, bool)>)> = thread::scope(|s| {
        let mut handles = Vec::with_capacity(groups.len());
        for group in groups {
            handles.push(s.spawn(move || {
                for (idx, m) in group.iter().enumerate() {
                    if let Some(hit) = tcp_probe_rtt_ms(m.host, m.port_min, probe_timeout, ip_family)
                    {
                        return (group, idx, Some(hit));
                    }
                }
                (group, 0, None)
            }));
        }
        handles
            .into_iter()
            .map(|h| h.join().expect("net probe panicked"))
            .collect()
    });

    // Phase 2: 串行 iperf3 实测带宽
    let mut nodes = Vec::with_capacity(probed.len());
    for (group, healthy_idx, hit_opt) in probed {
        let Some((primary_rtt_ms, primary_is_v6)) = hit_opt else {
            let primary = &group[0];
            nodes.push(NetworkNodeProbe {
                region: primary.region.to_string(),
                provider: primary.provider.to_string(),
                host: primary.host.to_string(),
                port: primary.port_min,
                reachable: false,
                rtt_ms: None,
                send_mbps: None,
                recv_mbps: None,
                retransmits: None,
                send_retransmits: None,
                recv_retransmits: None,
                failover_used: group.len() > 1,
                status: "circuit-broken".to_string(),
            });
            continue;
        };

        let mirror = &group[healthy_idx];
        if !has_iperf3 {
            let proto = if primary_is_v6 { "v6" } else { "v4" };
            nodes.push(NetworkNodeProbe {
                region: mirror.region.to_string(),
                provider: mirror.provider.to_string(),
                host: mirror.host.to_string(),
                port: mirror.port_min,
                reachable: true,
                rtt_ms: Some(round1(primary_rtt_ms)),
                send_mbps: None,
                recv_mbps: None,
                retransmits: None,
                send_retransmits: None,
                recv_retransmits: None,
                failover_used: healthy_idx > 0,
                status: if healthy_idx > 0 {
                    format!("rtt/{proto} (failover)")
                } else {
                    format!("rtt/{proto}")
                },
            });
            continue;
        }

        let mut tested = None;
        let mut partial_fallback = None;
        let remaining = group.len().saturating_sub(healthy_idx);

        for (offset, cand) in group[healthy_idx..].iter().enumerate() {
            let idx = healthy_idx + offset;
            let has_fallback_mirror = offset + 1 < remaining;

            // 若发生 Failover 切换到备选镜像，必须测量备选镜像自己的真实 RTT 和协议族
            let (cand_rtt_ms, cand_is_v6) = if offset == 0 {
                (primary_rtt_ms, primary_is_v6)
            } else {
                match tcp_probe_rtt_ms(cand.host, cand.port_min, probe_timeout, ip_family) {
                    Some(hit) => hit,
                    None => continue,
                }
            };

            let (send, recv, send_retr, recv_retr, used_port) = run_iperf3_pair(
                iperf3_cmd.unwrap(),
                cand,
                cfg.iperf_secs.max(3),
                cand_is_v6,
                has_fallback_mirror,
            );
            if send.is_some() || recv.is_some() {
                let total_retr = combine_retransmits(send_retr, recv_retr);
                let proto = if cand_is_v6 { "v6" } else { "v4" };
                let full_ok = send.is_some() && recv.is_some();
                let st = if full_ok {
                    if idx > 0 {
                        format!("ok/{proto} (fo)")
                    } else {
                        format!("ok/{proto}")
                    }
                } else {
                    format!("partial/{proto}")
                };
                let probe = NetworkNodeProbe {
                    region: cand.region.to_string(),
                    provider: cand.provider.to_string(),
                    host: cand.host.to_string(),
                    port: used_port,
                    reachable: true,
                    rtt_ms: Some(round1(cand_rtt_ms)),
                    send_mbps: send.map(round1),
                    recv_mbps: recv.map(round1),
                    retransmits: total_retr,
                    send_retransmits: send_retr,
                    recv_retransmits: recv_retr,
                    failover_used: idx > 0,
                    status: st,
                };
                if full_ok {
                    tested = Some(probe);
                    break;
                } else if partial_fallback.is_none() {
                    partial_fallback = Some(probe);
                }
            }
        }

        nodes.push(tested.or(partial_fallback).unwrap_or_else(|| NetworkNodeProbe {
            region: mirror.region.to_string(),
            provider: mirror.provider.to_string(),
            host: mirror.host.to_string(),
            port: mirror.port_min,
            reachable: true,
            rtt_ms: Some(round1(primary_rtt_ms)),
            send_mbps: None,
            recv_mbps: None,
            retransmits: None,
            send_retransmits: None,
            recv_retransmits: None,
            failover_used: healthy_idx > 0,
            status: "iperf3 busy".to_string(),
        }));
    }

    let note = if cfg.rtt_only {
        Some("RTT-only mode enabled (--rtt-only)".to_string())
    } else if !has_iperf3 {
        Some(
            "iperf3 not installed locally; showing TCP RTT probes only (install iperf3 or pass --fetch-tools for throughput)"
                .to_string(),
        )
    } else {
        None
    };

    NetworkBenchResult {
        offline_skipped: false,
        iperf3_used: has_iperf3,
        note,
        nodes,
    }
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

fn run_iperf3_pair(
    iperf3_cmd: &str,
    m: &RegionalMirror,
    secs: u64,
    use_ipv6: bool,
    has_fallback_mirror: bool,
) -> (Option<f64>, Option<f64>, Option<u64>, Option<u64>, u16) {
    let span = m.port_max.saturating_sub(m.port_min).max(1);
    let mut used_port = m.port_min;
    let mut send_mbps = None;
    let mut send_retr = None;
    let mut send_timed_out = false;

    for attempt in 0..3u16 {
        let port = m.port_min + ((attempt * 3) % (span + 1));
        match run_iperf3_single(iperf3_cmd, m.host, port, secs, false, use_ipv6) {
            Ok((mbps, retr)) => {
                send_mbps = Some(mbps);
                send_retr = retr;
                used_port = port;
                break;
            }
            Err(err) => {
                if err.to_ascii_lowercase().contains("timeout") {
                    send_timed_out = true;
                }
                if !should_retry_iperf3_port(&err) {
                    break;
                }
            }
        }
    }

    // 若上行已经超时且同区有备选镜像，直接熔断切备，不再在卡死节点上空跑下行
    if send_mbps.is_none() && send_timed_out && has_fallback_mirror {
        return (None, None, None, None, used_port);
    }

    let mut recv_mbps = None;
    let mut recv_retr = None;
    for attempt in 0..3u16 {
        let port = m.port_min + (((attempt + 1) * 3) % (span + 1));
        match run_iperf3_single(iperf3_cmd, m.host, port, secs, true, use_ipv6) {
            Ok((mbps, retr)) => {
                recv_mbps = Some(mbps);
                recv_retr = retr;
                used_port = port;
                break;
            }
            Err(err) => {
                if !should_retry_iperf3_port(&err) {
                    break;
                }
            }
        }
    }

    (send_mbps, recv_mbps, send_retr, recv_retr, used_port)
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
) -> Result<(f64, Option<u64>), String> {
    let port_s = port.to_string();
    let secs_s = secs.to_string();
    let args = build_iperf3_args(host, &port_s, &secs_s, reverse, use_ipv6);

    let out = run_with_timeout(iperf3_cmd, &args, Duration::from_secs(secs + 5))
        .map_err(|e| e.to_string())?;
    if out.timed_out {
        return Err("timeout".to_string());
    }
    parse_iperf3_json(&out.stdout)
}

/// 纯函数解析 `iperf3 -J` JSON 输出，返回 (Mbps, retransmits)
pub fn parse_iperf3_json(raw_json: &str) -> Result<(f64, Option<u64>), String> {
    let start = raw_json.find('{').ok_or_else(|| "no JSON payload".to_string())?;
    let val: Value = serde_json::from_str(&raw_json[start..]).map_err(|e| e.to_string())?;
    if let Some(err) = val.get("error").and_then(|v| v.as_str()) {
        return Err(err.to_string());
    }
    let end = val.get("end").ok_or_else(|| "missing end block".to_string())?;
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

fn tcp_probe_rtt_ms(
    host: &str,
    port: u16,
    timeout: Duration,
    family: IpFamily,
) -> Option<(f64, bool)> {
    let addrs: Vec<SocketAddr> = (host, port).to_socket_addrs().ok()?.collect();
    let filtered: Vec<SocketAddr> = addrs
        .into_iter()
        .filter(|a| match family {
            IpFamily::Auto => true,
            IpFamily::Ipv4Only => a.is_ipv4(),
            IpFamily::Ipv6Only => a.is_ipv6(),
        })
        .take(4)
        .collect();

    for addr in filtered {
        let t0 = Instant::now();
        if TcpStream::connect_timeout(&addr, timeout).is_ok() {
            return Some((t0.elapsed().as_secs_f64() * 1000.0, addr.is_ipv6()));
        }
    }
    None
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(should_retry_iperf3_port("the server is busy running a test"));
        assert!(should_retry_iperf3_port("unable to connect to server: Connection refused"));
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
