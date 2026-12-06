use crate::cmd::{command_exists, run_with_timeout};
use serde_json::Value;
use std::net::{TcpStream, ToSocketAddrs};
use std::thread;
use std::time::{Duration, Instant};
use yabs_core::bench_model::{NetworkBenchResult, NetworkNodeProbe};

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
    pub probe_timeout_ms: u64,
    pub iperf_secs: u64,
    pub iperf3_bin: Option<String>,
}

/// 全球测速区域与主/备镜像池（沿用 YABS 经过验证的公共 10G/100G 节点并补齐区域 Failover）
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
                region: "AP-SG",
                provider: "Leaseweb",
                host: "speedtest.sin1.sg.leaseweb.net",
                port_min: 5201,
                port_max: 5210,
            },
            RegionalMirror {
                region: "AP-SG",
                provider: "Uztelecom",
                host: "speedtest.uztelecom.uz",
                port_min: 5200,
                port_max: 5209,
            },
        ],
    ];

    if !reduced {
        groups.push(vec![RegionalMirror {
            region: "US-West",
            provider: "Clouvider",
            host: "la.speedtest.clouvider.net",
            port_min: 5200,
            port_max: 5209,
        }]);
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
/// Phase 1: 全区域并发 800ms TCP 健康探针 + 镜像熔断（秒级跳过死节点/阻断节点）
/// Phase 2: 若本机存在 iperf3 且未开启 --rtt-only，对健康节点串行跑真实 Send/Recv 吞吐 (-P 8 -J)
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

    // Phase 1: 并发健康探测，为每个区域筛选出首个可达镜像
    let probed: Vec<(Vec<RegionalMirror>, usize, Option<f64>)> = thread::scope(|s| {
        let mut handles = Vec::with_capacity(groups.len());
        for group in groups {
            handles.push(s.spawn(move || {
                for (idx, m) in group.iter().enumerate() {
                    if let Some(rtt) = tcp_probe_rtt_ms(m.host, m.port_min, probe_timeout) {
                        return (group, idx, Some(rtt));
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

    // Phase 2: 若存在 iperf3，按区域串行实测带宽（避免多区域并发争抢本机网卡带宽）
    let mut nodes = Vec::with_capacity(probed.len());
    for (group, healthy_idx, rtt_opt) in probed {
        let Some(rtt_ms) = rtt_opt else {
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
                failover_used: group.len() > 1,
                status: "circuit-broken".to_string(),
            });
            continue;
        };

        let mirror = &group[healthy_idx];
        if !has_iperf3 {
            nodes.push(NetworkNodeProbe {
                region: mirror.region.to_string(),
                provider: mirror.provider.to_string(),
                host: mirror.host.to_string(),
                port: mirror.port_min,
                reachable: true,
                rtt_ms: Some(round1(rtt_ms)),
                send_mbps: None,
                recv_mbps: None,
                retransmits: None,
                failover_used: healthy_idx > 0,
                status: if healthy_idx > 0 {
                    "rtt-only (failover)".to_string()
                } else {
                    "rtt-only".to_string()
                },
            });
            continue;
        }

        // 尝试在健康镜像及其备选镜像上运行 iperf3 双向测速
        let mut tested = None;
        for (offset, cand) in group[healthy_idx..].iter().enumerate() {
            let idx = healthy_idx + offset;
            let (send, recv, retr, used_port) = run_iperf3_pair(iperf3_cmd.unwrap(), cand, cfg.iperf_secs.max(3));
            if send.is_some() || recv.is_some() {
                let st = if send.is_some() && recv.is_some() {
                    if idx > 0 { "ok (failover)" } else { "ok" }
                } else {
                    "partial/busy"
                };
                tested = Some(NetworkNodeProbe {
                    region: cand.region.to_string(),
                    provider: cand.provider.to_string(),
                    host: cand.host.to_string(),
                    port: used_port,
                    reachable: true,
                    rtt_ms: Some(round1(rtt_ms)),
                    send_mbps: send.map(round1),
                    recv_mbps: recv.map(round1),
                    retransmits: retr,
                    failover_used: idx > 0,
                    status: st.to_string(),
                });
                break;
            }
        }

        nodes.push(tested.unwrap_or_else(|| NetworkNodeProbe {
            region: mirror.region.to_string(),
            provider: mirror.provider.to_string(),
            host: mirror.host.to_string(),
            port: mirror.port_min,
            reachable: true,
            rtt_ms: Some(round1(rtt_ms)),
            send_mbps: None,
            recv_mbps: None,
            retransmits: None,
            failover_used: healthy_idx > 0,
            status: "iperf3 busy".to_string(),
        }));
    }

    let note = if cfg.rtt_only {
        Some("RTT-only mode enabled (--rtt-only)".to_string())
    } else if !has_iperf3 {
        Some("iperf3 not installed locally; showing TCP RTT probes only (install iperf3 for Mbps)".to_string())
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

fn run_iperf3_pair(iperf3_cmd: &str, m: &RegionalMirror, secs: u64) -> (Option<f64>, Option<f64>, Option<u64>, u16) {
    let span = m.port_max.saturating_sub(m.port_min).max(1);
    let mut used_port = m.port_min;
    let mut send_mbps = None;
    let mut retransmits = None;

    for attempt in 0..3u16 {
        let port = m.port_min + ((attempt * 3) % (span + 1));
        if let Ok((mbps, retr)) = run_iperf3_single(iperf3_cmd, m.host, port, secs, false) {
            send_mbps = Some(mbps);
            retransmits = retr;
            used_port = port;
            break;
        }
    }

    let mut recv_mbps = None;
    for attempt in 0..3u16 {
        let port = m.port_min + (((attempt + 1) * 3) % (span + 1));
        if let Ok((mbps, _)) = run_iperf3_single(iperf3_cmd, m.host, port, secs, true) {
            recv_mbps = Some(mbps);
            used_port = port;
            break;
        }
    }

    (send_mbps, recv_mbps, retransmits, used_port)
}

fn run_iperf3_single(iperf3_cmd: &str, host: &str, port: u16, secs: u64, reverse: bool) -> Result<(f64, Option<u64>), String> {
    let port_s = port.to_string();
    let secs_s = secs.to_string();
    let mut args = vec![
        "-4",
        "-c",
        host,
        "-p",
        &port_s,
        "-P",
        "8",
        "-t",
        &secs_s,
        "--connect-timeout",
        "3000",
        "-J",
    ];
    if reverse {
        args.push("-R");
    }

    let out = run_with_timeout(iperf3_cmd, &args, Duration::from_secs(secs + 8))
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

fn tcp_probe_rtt_ms(host: &str, port: u16, timeout: Duration) -> Option<f64> {
    let addrs = (host, port).to_socket_addrs().ok()?;
    for addr in addrs.take(2) {
        let t0 = Instant::now();
        if TcpStream::connect_timeout(&addr, timeout).is_ok() {
            return Some(t0.elapsed().as_secs_f64() * 1000.0);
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
            probe_timeout_ms: 500,
            iperf_secs: 3,
            iperf3_bin: None,
        });
        assert!(res.offline_skipped);
        assert!(res.nodes.is_empty());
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
