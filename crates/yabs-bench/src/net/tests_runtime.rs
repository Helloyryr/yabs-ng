use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

fn mock_server(status: u16, stall: bool) -> (SocketAddr, std::thread::JoinHandle<()>) {
    let server = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = server.local_addr().unwrap();
    server.set_nonblocking(true).unwrap();
    let handle = std::thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(2);
        while Instant::now() < until {
            let mut stream = match server.accept() {
                Ok((stream, _)) => stream,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(1));
                    continue;
                }
                Err(error) => panic!("mock server: {error}"),
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_millis(100)))
                .unwrap();
            let mut request = [0; 1024];
            if matches!(stream.read(&mut request), Ok(0) | Err(_)) {
                continue;
            }
            if stall {
                std::thread::sleep(Duration::from_millis(400));
            } else {
                let body = b"benchmark mock payload";
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} Mock\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(body);
            }
            return;
        }
    });
    (address, handle)
}

fn http_measurement(address: SocketAddr) -> NetworkBenchResult {
    run_network_benchmark(&NetBenchConfig {
        offline: false,
        reduced: true,
        rtt_only: false,
        ip_family: IpFamily::Ipv4Only,
        probe_timeout_ms: 300,
        iperf_secs: 1,
        iperf3_bin: None,
        manifest: Some(ManifestSource::Inline(manifest::Manifest {
            version: 1,
            nodes: vec![Node {
                region: "Local".into(),
                provider: "Mock".into(),
                protocol: Protocol::Http,
                host: None,
                port: None,
                url: Some(format!("http://{address}/download")),
                upload_url: None,
                ipv4: Some(true),
                ipv6: Some(false),
            }],
        })),
    })
}

#[test]
fn closed_loopback_port_records_connection_refused() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    assert!(matches!(
        probe_rtt("127.0.0.1", address.port(), IpFamily::Ipv4Only, Instant::now() + Duration::from_secs(1)),
        Err(NodeFailure::ConnectionRefused)
    ));
}

#[test]
fn built_in_http_records_five_connects_and_measured_download() {
    let (address, server) = mock_server(200, false);
    let report = http_measurement(address);
    server.join().unwrap();
    let node = &report.nodes[0];
    assert!(node.reachable && !report.iperf3_used);
    assert!(node.recv_mbps.is_some_and(|mbps| mbps > 0.0));
    let rtt = node.rtt.as_ref().unwrap();
    assert_eq!((rtt.attempts, rtt.failures), (5, 0));
    assert!(rtt.min_ms <= rtt.p50_ms && rtt.p50_ms <= rtt.p95_ms);
    assert!(rtt.jitter_ms >= 0.0);
}

#[test]
fn blackhole_times_out_without_preventing_a_following_node() {
    let (address, blackhole) = mock_server(200, true);
    let start = Instant::now();
    let failure = http::download(
        &format!("http://{address}/blackhole"),
        Duration::from_millis(150),
        IpFamily::Ipv4Only,
    );
    assert!(matches!(failure, Err(NodeFailure::Timeout)));
    assert!(start.elapsed() < Duration::from_millis(650));
    let (healthy, server) = mock_server(200, false);
    assert!(http_measurement(healthy).nodes[0].reachable);
    server.join().unwrap();
    blackhole.join().unwrap();
}

#[test]
fn all_busy_endpoints_mark_network_unverified_despite_handshake_success() {
    let (address, server) = mock_server(503, false);
    let report = http_measurement(address);
    server.join().unwrap();
    assert_eq!(report.unverified, Some(true));
    assert_eq!(report.nodes[0].status, "Busy");
    assert!(report.nodes[0].rtt.is_some());
    assert_eq!(report.note.as_deref(), Some(UNVERIFIED_NETWORK_TRANSFER));
}

fn mock_source(provider: &str, down: u16, up: Option<u16>) -> (Node, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    let server = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut served = 0;
        while served < usize::from(up.is_some()) + 1 && Instant::now() < deadline {
            let (stream, _) = match listener.accept() {
                Ok(connection) => connection,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(1));
                    continue;
                }
                Err(error) => panic!("mock source: {error}"),
            };
            stream.set_nonblocking(false).unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or_default() == 0 {
                continue;
            }
            let status = if line.starts_with("POST ") { up.unwrap() } else { down };
            let mut length = 0;
            loop {
                line.clear();
                if reader.read_line(&mut line).unwrap_or_default() == 0 || line == "\r\n" {
                    break;
                }
                if let Some((key, value)) = line.split_once(':') {
                    if key.eq_ignore_ascii_case("Content-Length") {
                        length = value.trim().parse().unwrap();
                    }
                }
            }
            std::io::copy(&mut reader.by_ref().take(length), &mut std::io::sink()).unwrap();
            let _ = write!(reader.get_mut(), "HTTP/1.1 {status} Mock\r\nContent-Length: 4\r\nConnection: close\r\n\r\ndata");
            served += 1;
        }
    });
    (Node {
        region: "Local".into(),
        provider: provider.into(),
        protocol: Protocol::Http,
        host: None,
        port: None,
        url: Some(format!("http://{address}/download")),
        upload_url: up.map(|_| format!("http://{address}/upload")),
        ipv4: Some(true),
        ipv6: Some(false),
    }, server)
}

fn measure_http_sources(sources: &[Node]) -> NetworkBenchResult {
    let cfg = NetBenchConfig {
        offline: false,
        reduced: true,
        rtt_only: false,
        ip_family: IpFamily::Ipv4Only,
        probe_timeout_ms: 300,
        iperf_secs: 1,
        iperf3_bin: None,
        manifest: None,
    };
    let mut report = NetworkBenchResult::default();
    probe_http_sources(sources, &cfg, Instant::now() + Duration::from_secs(5), &mut report, &mut |_| {});
    report
}

#[test]
fn healthy_duplex_primary_ends_http_failover() {
    let (primary, server) = mock_source("Primary", 200, Some(200));
    let mut unused_backup = primary.clone();
    unused_backup.provider = "Unused".into();
    let report = measure_http_sources(&[primary, unused_backup]);
    server.join().unwrap();
    assert_eq!(report.nodes.len(), 1);
    let measured = &report.nodes[0];
    assert!(measured.send_mbps.is_some() && measured.recv_mbps.is_some() && !measured.failover_used);
}

#[test]
fn failed_or_one_way_primary_uses_independent_download_source() {
    for (primary_down, primary_up) in [(200, 503), (503, 200), (503, 503)] {
        let (primary, primary_server) = mock_source("Primary", primary_down, Some(primary_up));
        let (busy, busy_server) = mock_source("First backup", 503, None);
        let (backup, backup_server) = mock_source("Second backup", 200, None);
        let report = measure_http_sources(&[primary, busy, backup]);
        for server in [primary_server, busy_server, backup_server] {
            server.join().unwrap();
        }
        assert_eq!(report.nodes.len(), 3);
        let expected = if primary_down == 200 || primary_up == 200 { "partial" } else { "Busy" };
        assert_eq!(report.nodes[0].status, expected, "{:?}", report.nodes[0]);
        assert_eq!(report.nodes[1].status, "Busy");
        let measured = &report.nodes[2];
        assert_eq!(measured.provider, "Second backup");
        assert!(measured.failover_used && measured.recv_mbps.is_some());
        assert_eq!(measured.send_mbps, None);
        assert_eq!(measured.send_failure, Some(NetworkTransferFailure::NotConfigured));
        assert_eq!(report.unverified, None);
    }
}

#[test]
fn all_http_sources_failing_remains_unverified_in_partial_reports() {
    let (primary, primary_server) = mock_source("Primary", 503, Some(503));
    let (backup, backup_server) = mock_source("Backup", 503, None);
    let report = measure_http_sources(&[primary, backup]);
    primary_server.join().unwrap();
    backup_server.join().unwrap();
    assert_eq!(report.nodes.len(), 2);
    assert_eq!(report.unverified, Some(true));
    assert!(report.nodes.iter().all(|node| !node.reachable && node.has_tcp_rtt()));
}

#[test]
fn iperf_keeps_the_failure_for_the_missing_direction() {
    use std::os::unix::fs::PermissionsExt;
    let directory = crate::cmd::TempDirGuard::new("yabs-test-iperf").unwrap();
    let program = directory.path().join("iperf3");
    std::fs::write(
        &program,
        r#"#!/bin/sh
for arg in "$@"; do
    if [ "$arg" = -R ]; then
        printf '%s\n' '{"error":"server busy"}'
        exit 1
    fi
done
printf '%s\n' '{"end":{"sum_sent":{"bits_per_second":430000000}}}'
"#,
    ).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
    let (address, server) = mock_server(200, false);
    let report = run_network_benchmark(&NetBenchConfig {
        offline: false,
        reduced: true,
        rtt_only: false,
        ip_family: IpFamily::Ipv4Only,
        probe_timeout_ms: 300,
        iperf_secs: 1,
        iperf3_bin: Some(program.to_string_lossy().into()),
        manifest: Some(ManifestSource::Inline(manifest::Manifest {
            version: 1,
            nodes: vec![Node {
                region: "Mock".into(),
                provider: "Local".into(),
                protocol: Protocol::Iperf3,
                host: Some(address.ip().to_string()),
                port: Some(address.port()),
                url: None,
                upload_url: None,
                ipv4: Some(true),
                ipv6: Some(false),
            }],
        })),
    });
    server.join().unwrap();
    let node = &report.nodes[0];
    assert_eq!((node.send_mbps, node.recv_mbps), (Some(430.0), None));
    let json = serde_json::to_value(node).unwrap();
    assert_eq!(json["recv_failure"], "busy");
}
