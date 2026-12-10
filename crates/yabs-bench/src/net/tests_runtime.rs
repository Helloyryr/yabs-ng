use super::*;
use std::io::{Read, Write};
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
