use std::net::{TcpStream, ToSocketAddrs};
use std::thread;
use std::time::{Duration, Instant};
use yabs_core::bench_model::{NetworkBenchResult, NetworkNodeProbe};

#[derive(Debug, Clone)]
pub struct RegionalMirror {
    pub region: &'static str,
    pub provider: &'static str,
    pub host: &'static str,
    pub port: u16,
}

/// 全球默认测速区域与主/备镜像表（按区域做毫秒级健康探针与自动熔断切换）
pub fn default_regional_mirrors() -> Vec<Vec<RegionalMirror>> {
    vec![
        vec![
            RegionalMirror {
                region: "EU-West",
                provider: "Clouvider",
                host: "lon.speedtest.clouvider.net",
                port: 5200,
            },
            RegionalMirror {
                region: "EU-West",
                provider: "Eranium",
                host: "iperf-ams-nl.eranium.net",
                port: 5201,
            },
        ],
        vec![
            RegionalMirror {
                region: "US-East",
                provider: "Leaseweb",
                host: "speedtest.nyc1.us.leaseweb.net",
                port: 5201,
            },
            RegionalMirror {
                region: "US-West",
                provider: "Clouvider",
                host: "la.speedtest.clouvider.net",
                port: 5200,
            },
        ],
        vec![
            RegionalMirror {
                region: "AP-SG",
                provider: "Leaseweb",
                host: "speedtest.sin1.sg.leaseweb.net",
                port: 5201,
            },
            RegionalMirror {
                region: "AP-Central",
                provider: "Uztelecom",
                host: "speedtest.uztelecom.uz",
                port: 5200,
            },
        ],
    ]
}

/// 并发区域健康探针与超时熔断（Failover）：
/// --offline 模式严格零外连；启用 --net 时单节点超时 800ms 即跳过并切换同区域镜像
pub fn run_network_probes(offline: bool, timeout_ms: u64) -> NetworkBenchResult {
    if offline {
        return NetworkBenchResult {
            offline_skipped: true,
            nodes: Vec::new(),
        };
    }

    let groups = default_regional_mirrors();
    let timeout = Duration::from_millis(timeout_ms.max(200));

    let nodes = thread::scope(|s| {
        let mut handles = Vec::with_capacity(groups.len());
        for group in groups {
            handles.push(s.spawn(move || probe_region_with_failover(&group, timeout)));
        }
        handles
            .into_iter()
            .map(|h| h.join().expect("net probe thread panicked"))
            .collect()
    });

    NetworkBenchResult {
        offline_skipped: false,
        nodes,
    }
}

fn probe_region_with_failover(candidates: &[RegionalMirror], timeout: Duration) -> NetworkNodeProbe {
    for (idx, m) in candidates.iter().enumerate() {
        if let Some(rtt_ms) = tcp_probe_rtt_ms(m.host, m.port, timeout) {
            return NetworkNodeProbe {
                region: m.region.to_string(),
                provider: m.provider.to_string(),
                host: m.host.to_string(),
                port: m.port,
                reachable: true,
                rtt_ms: Some((rtt_ms * 10.0).round() / 10.0),
                failover_used: idx > 0,
                status: if idx > 0 {
                    "healthy (failover)".to_string()
                } else {
                    "healthy".to_string()
                },
            };
        }
    }

    let primary = &candidates[0];
    NetworkNodeProbe {
        region: primary.region.to_string(),
        provider: primary.provider.to_string(),
        host: primary.host.to_string(),
        port: primary.port,
        reachable: false,
        rtt_ms: None,
        failover_used: candidates.len() > 1,
        status: "circuit-broken (unreachable/timeout)".to_string(),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_mode_never_probes_network() {
        let res = run_network_probes(true, 500);
        assert!(res.offline_skipped);
        assert!(res.nodes.is_empty());
    }
}
