use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use yabs_core::bench_model::NetworkIpFamily;

fn mock_server(status: u16, stall: bool) -> (SocketAddr, std::thread::JoinHandle<()>) {
    mock_server_on(TcpListener::bind(("127.0.0.1", 0)).unwrap(), status, stall)
}

fn mock_server_on(server: TcpListener, status: u16, stall: bool) -> (SocketAddr, std::thread::JoinHandle<()>) {
    let address = server.local_addr().unwrap();
    server.set_nonblocking(true).unwrap();
    let handle = std::thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(2);
        while Instant::now() < until {
            let stream = match server.accept() {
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
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or_default() == 0 {
                continue;
            }
            // Consume all headers before closing the connection. A close
            // with unread request bytes can reset the socket on Linux.
            while line != "\r\n" {
                line.clear();
                if reader.read_line(&mut line).unwrap_or_default() == 0 {
                    break;
                }
            }
            let stream = reader.get_mut();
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
        ip_family: IpFamily::Auto,
        dual_stack: false,
        probe_timeout_ms: 300,
        iperf_secs: 1,
        iperf3_bin: None,
        remote_manifest_url: None,
        manifest: Some(ManifestSource::Inline(manifest::Manifest {
            version: 1,
            nodes: vec![Node {
                region: "Local".into(),
                provider: "Mock".into(),
                protocol: Protocol::Http,
                host: None,
                port: None,
                port_max: None,
                url: Some(format!("http://{address}/download")),
                upload_url: None,
                ipv4: None,
                ipv6: None,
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
        probe_rtt("127.0.0.1", address.port(), &Dialer::default().with_family(IpFamily::Ipv4Only), Instant::now() + Duration::from_secs(1)),
        Err(error) if error.kind() == std::io::ErrorKind::ConnectionRefused
    ));
}

#[test]
fn built_in_http_records_five_connects_and_measured_download() {
    let (address, server) = mock_server(200, false);
    let report = http_measurement(address);
    server.join().unwrap();
    let node = &report.nodes[0];
    assert!(node.reachable && !report.iperf3_used, "{node:?}");
    assert!(node.recv_mbps.is_some_and(|mbps| mbps > 0.0));
    assert_eq!(node.ip_family, Some(NetworkIpFamily::Ipv4));
    let rtt = node.rtt.as_ref().unwrap();
    assert_eq!((rtt.attempts, rtt.failures), (5, 0));
    assert!(rtt.min_ms <= rtt.p50_ms && rtt.p50_ms <= rtt.p95_ms);
    assert!(rtt.jitter_ms >= 0.0);
}

#[test]
fn http_transfer_records_the_connected_ipv6_family() {
    let listener = match TcpListener::bind(("::1", 0)) {
        Err(error) if error.kind() == std::io::ErrorKind::AddrNotAvailable
            || matches!(error.raw_os_error(), Some(libc::EAFNOSUPPORT | libc::EPROTONOSUPPORT)) => return,
        result => result.unwrap(),
    };
    let (address, server) = mock_server_on(listener, 200, false);
    let report = http_measurement(address);
    server.join().unwrap();
    let node = &report.nodes[0];
    assert!(node.recv_mbps.is_some_and(|mbps| mbps > 0.0));
    assert_eq!(node.ip_family, Some(NetworkIpFamily::Ipv6));
}

#[test]
fn blackhole_times_out_without_preventing_a_following_node() {
    let (address, blackhole) = mock_server(200, true);
    let start = Instant::now();
    let failure = http::download(
        &format!("http://{address}/blackhole"),
        Duration::from_millis(150),
        &Dialer::default().with_family(IpFamily::Ipv4Only),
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
    mock_source_on(listener, provider, down, up)
}

fn mock_source_on(listener: TcpListener, provider: &str, down: u16, up: Option<u16>) -> (Node, std::thread::JoinHandle<()>) {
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
        port_max: None,
        url: Some(format!("http://{address}/download")),
        upload_url: up.map(|_| format!("http://{address}/upload")),
        ipv4: Some(true),
        ipv6: Some(false),
    }, server)
}

// An ephemeral IPv6 port can already be occupied on IPv4. Reserve both
// listeners before starting either server or the measurement clock.
fn dual_stack_listeners() -> Option<(TcpListener, TcpListener)> {
    let mut retries = 15;
    loop {
        let ipv6 = match TcpListener::bind(("::1", 0)) {
            Ok(listener) => listener,
            Err(error) if matches!(error.raw_os_error(), Some(libc::EAFNOSUPPORT | libc::EADDRNOTAVAIL)) => return None,
            Err(error) => panic!("IPv6 mock listener: {error}"),
        };
        match TcpListener::bind(("127.0.0.1", ipv6.local_addr().unwrap().port())) {
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse && retries > 0 => retries -= 1,
            Err(e) => panic!("IPv4 mock listener: {e}"),
            Ok(ipv4) => return Some((ipv6, ipv4)),
        }
    }
}

#[test]
fn dual_stack_http_probes_keep_both_labels_and_cut_off_a_stalled_peer() {
    for stall in [false, true] {
        let Some((ipv6, ipv4)) = dual_stack_listeners() else { return };
        let address_v6 = ipv6.local_addr().unwrap();
        let address_v4 = ipv4.local_addr().unwrap();
        assert_eq!(address_v4.port(), address_v6.port());
        let (mut node, server_v4) = mock_source_on(ipv4, "Cloudflare (anycast)", 200, Some(200));
        let (server_v6, stalled) = if stall {
            // A listener that never reads can accept the TCP handshake but
            // cannot answer HTTP. The dual-stack grace must close that lane.
            (None, Some(ipv6))
        } else {
            (Some(mock_source_on(ipv6, "Cloudflare (anycast)", 200, Some(200)).1), None)
        };
        let host = "dual-stack-fixture.test";
        let base = format!("http://{host}:{}", address_v4.port());
        node.region = "Global".into();
        node.url = Some(format!("{base}/download"));
        node.upload_url = Some(format!("{base}/upload"));
        node.ipv6 = Some(true);
        let cfg = NetBenchConfig {
            offline: false, reduced: false, rtt_only: false, ip_family: IpFamily::Auto, dual_stack: true,
            probe_timeout_ms: 200, iperf_secs: 1, iperf3_bin: None, manifest: None, remote_manifest_url: None,
        };
        let dialer = Dialer::default();
        dialer.with_family(IpFamily::Ipv4Only).mock_dns(host, address_v4);
        dialer.with_family(IpFamily::Ipv6Only).mock_dns(host, address_v6);
        let mut report = NetworkBenchResult::default();
        let start = Instant::now();
        probe_http_sources(&[node], &cfg, &dialer, start + Duration::from_secs(5), &mut report, &mut |_| {});
        let elapsed = start.elapsed();
        server_v4.join().unwrap();
        if let Some(server) = server_v6 {
            server.join().unwrap();
        }
        drop(stalled);
        assert_eq!(report.nodes.len(), 2);
        let v4 = &report.nodes[0];
        let v6 = &report.nodes[1];
        assert_eq!(v4.ip_family, Some(NetworkIpFamily::Ipv4));
        assert_eq!(v6.ip_family, Some(NetworkIpFamily::Ipv6));
        assert!(v4.rtt_ms.is_some() && v6.rtt_ms.is_some());
        let stats = v4.rtt.as_ref().unwrap();
        assert_eq!(stats.attempts, 1);
        assert!(!stats.jitter_ms.is_sign_negative());
        assert_eq!(serde_json::to_string(&stats.jitter_ms).unwrap(), "0.0");
        assert_eq!(v4.status, "ok");
        assert_eq!(v6.status, if stall { "Timeout" } else { "ok" });
        assert_eq!(report.unverified, None);
        if stall {
            assert!(v6.recv_mbps.is_none());
            assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
        } else {
            assert!(v6.send_mbps.is_some() && v6.recv_mbps.is_some());
        }
    }
}

fn measure_http_sources(sources: &[Node]) -> NetworkBenchResult {
    let cfg = NetBenchConfig {
        offline: false,
        reduced: true,
        rtt_only: false,
        ip_family: IpFamily::Ipv4Only,
        dual_stack: false,
        probe_timeout_ms: 300,
        iperf_secs: 1,
        iperf3_bin: None,
        remote_manifest_url: None,
        manifest: None,
    };
    let mut report = NetworkBenchResult::default();
    probe_http_sources(sources, &cfg, &Dialer::default(), Instant::now() + Duration::from_secs(5), &mut report, &mut |_| {});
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
        dual_stack: false,
        probe_timeout_ms: 300,
        iperf_secs: 1,
        iperf3_bin: Some(program.to_string_lossy().into()),
        remote_manifest_url: None,
        manifest: Some(ManifestSource::Inline(manifest::Manifest {
            version: 1,
            nodes: vec![Node {
                region: "Mock".into(),
                provider: "Local".into(),
                protocol: Protocol::Iperf3,
                host: Some(address.ip().to_string()),
                port: Some(address.port()),
                port_max: None,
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

fn remaining_pool_ports(start: u16, size: u16) -> Option<impl Iterator<Item = u16>> {
    let end = start.checked_add(size.checked_sub(1)?)?;
    // The first listener is already bound, possibly at u16::MAX.
    Some((start..=end).skip(1))
}

#[test]
fn port_pool_accepts_a_single_last_port_without_wrapping() {
    assert_eq!(remaining_pool_ports(65535, 1).unwrap().count(), 0);
    assert!(remaining_pool_ports(65535, 2).is_none());
    assert!(remaining_pool_ports(65533, 3).unwrap().eq([65534, 65535]));
}

fn test_port_pool(size: u16) -> Vec<TcpListener> {
    for _ in 0..100 {
        let first = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let start = first.local_addr().unwrap().port();
        if let Some(ports) = remaining_pool_ports(start, size) {
            if let Ok(rest) = ports
                .map(|port| TcpListener::bind(("127.0.0.1", port)))
                .collect::<std::io::Result<Vec<_>>>()
            {
                return std::iter::once(first).chain(rest).collect();
            }
        }
    }
    panic!("could not bind consecutive loopback ports");
}

fn iperf_pool_case(mode: &str, budget: Duration) -> (NetworkNodeProbe, Vec<u16>, Duration) {
    use std::os::unix::fs::PermissionsExt;
    let dir = crate::cmd::TempDirGuard::new("yabs-iperf-pool").unwrap();
    let path = dir.path().join("iperf3");
    let ports = test_port_pool(5);
    let script = r#"#!/bin/sh
if [ "${1-}" = "--version" ]; then exit 0; fi
mode=$(cat "$0.mode")
reverse=0
while [ "$#" -gt 0 ]; do
    if [ "$1" = "-p" ]; then
        shift
        printf '%s\n' "$1" >> "$0.ports"
    elif [ "$1" = "-R" ]; then
        reverse=1
    fi
    shift
done
case "$mode" in
    reverse_ok|reverse_exhausted)
        case "$(wc -l < "$0.ports" | tr -d ' ')" in
            1) printf '%s\n' '{"end":{"sum_sent":{"bits_per_second":90000000,"retransmits":5}}}'; exit 0 ;;
            2) ;;
            *)
                if [ "$mode" = reverse_ok ]; then
                    bps=$((230000000 + reverse * 80000000))
                    printf '{"end":{"sum_sent":{"bits_per_second":%s,"retransmits":2}}}\n' "$bps"
                    exit 0
                fi ;;
        esac ;;
    failed) printf '%s\n' '{"end":{"sum_received":{"bits_per_second":420000000}}}'; exit 1 ;;
    refused) printf '%s\n' 'iperf3: error - Connection refused' >&2; exit 1 ;;
    unreachable) printf '%s\n' 'iperf3: error - Network is unreachable' >&2; exit 1 ;;
    timeout) printf '%s\n' 'iperf3: error - Connection timed out' >&2; exit 1 ;;
    budget) sleep 0.31 ;;
    success)
        if [ "$(wc -l < "$0.ports")" -ge 3 ]; then
            printf '%s\n' '{"end":{"sum_sent":{"bits_per_second":430000000,"retransmits":2},"sum_received":{"bits_per_second":420000000}}}'
            exit 0
        fi ;;
esac
printf '%s\n' 'iperf3: error - the server is busy running a test. try again later' >&2
exit 1
"#;
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::write(path.with_extension("mode"), mode).unwrap();
    let program = (mode != "not-installed").then(|| path.to_str().unwrap());
    if let Some(program) = program {
        // Charge fixture startup to setup, as the CLI does when probing iperf3.
        assert!(std::process::Command::new(program)
            .arg("--version")
            .status()
            .unwrap()
            .success());
    }
    let cfg = NetBenchConfig {
        offline: false,
        reduced: true,
        rtt_only: false,
        ip_family: IpFamily::Ipv4Only,
        dual_stack: false,
        probe_timeout_ms: 300,
        iperf_secs: 1,
        iperf3_bin: None,
        remote_manifest_url: None,
        manifest: None,
    };
    let node = Node {
        region: "Mock".into(),
        provider: "Local port pool".into(),
        protocol: Protocol::Iperf3,
        host: Some("127.0.0.1".into()),
        port: Some(ports[0].local_addr().unwrap().port()),
        port_max: Some(ports.last().unwrap().local_addr().unwrap().port()),
        url: None,
        upload_url: None,
        ipv4: Some(true),
        ipv6: Some(false),
    };
    let start = Instant::now();
    let report = measure_node(&node, &cfg, program, &Dialer::default(), start + budget);
    let elapsed = start.elapsed();
    if program.is_none() {
        assert_eq!(report.port, node.port.unwrap());
        assert!(!path.with_extension("ports").exists());
        return (report, Vec::new(), elapsed);
    }
    let ports: Vec<_> = std::fs::read_to_string(path.with_extension("ports")).unwrap_or_default()
        .lines().map(|line| line.parse().unwrap()).collect();
    assert!(ports.iter().all(|port| (node.port.unwrap()..=node.port_max.unwrap()).contains(port)));
    let unique: std::collections::BTreeSet<_> = ports.iter().collect();
    println!("{mode}: ports {ports:?}, {} distinct, status {}, send {:?}, recv {:?}, elapsed {} ms",
        unique.len(), report.status, report.send_mbps, report.recv_mbps, elapsed.as_millis());
    assert!(elapsed < budget, "{elapsed:?} exceeded {budget:?}");
    (report, ports, elapsed)
}

#[test]
fn iperf_busy_switches_twice_and_records_successful_port() {
    let (report, ports, _) = iperf_pool_case("success", Duration::from_secs(10));
    assert_eq!(ports.len(), 4);
    assert_ne!(ports[0], ports[1]);
    assert_ne!(ports[0], ports[2]);
    assert_ne!(ports[1], ports[2]);
    assert_eq!(ports[2], ports[3], "both directions use the successful port");
    assert_eq!(report.port, ports[2]);
    assert_eq!(report.status, "ok");
    assert_eq!((report.send_mbps, report.recv_mbps), (Some(420.0), Some(420.0)));
    assert_eq!(report.retransmits, Some(4));
    assert!(report.retransmit_pct.is_some_and(|pct| pct > 0.0 && pct < 1.0));
}

#[test]
fn iperf_busy_pool_stops_at_three_ports_or_the_node_deadline() {
    let (report, ports, _) = iperf_pool_case("busy", Duration::from_secs(10));
    assert_eq!(ports.len(), 3);
    assert_eq!(ports.iter().collect::<std::collections::BTreeSet<_>>().len(), 3);
    assert_eq!(report.status, "busy");
    assert_eq!(report.port, ports[2]);
    let (report, ports, _) = iperf_pool_case("budget", Duration::from_millis(900));
    assert!(ports.is_empty(), "the budget cannot fit a two-second transfer");
    assert_eq!(report.status, "timeout");
    assert_eq!(report.iperf3_diagnostics.unwrap().connect, Some(Iperf3FailureDetail::Budget));
}

#[test]
fn iperf_non_busy_errors_do_not_switch_ports() {
    for (mode, status, detail) in [
        ("refused", "unreachable", Iperf3FailureDetail::Refused),
        ("unreachable", "unreachable", Iperf3FailureDetail::NoRoute),
        ("timeout", "timeout", Iperf3FailureDetail::Timeout),
        ("failed", "failed", Iperf3FailureDetail::Client),
    ] {
        let (report, ports, _) = iperf_pool_case(mode, Duration::from_secs(10));
        assert!(!ports.is_empty() && ports.iter().all(|&port| port == report.port));
        assert_eq!(report.status, status);
        assert_eq!(report.iperf3_diagnostics.unwrap().send, Some(detail));
    }
}

#[test]
fn iperf_reverse_busy_retries_without_mixing_measurements_from_different_ports() {
    let (report, ports, _) = iperf_pool_case("reverse_ok", Duration::from_secs(10));
    assert_eq!(ports.len(), 4);
    assert_eq!(ports[0], ports[1]);
    assert_ne!(ports[1], ports[2]);
    assert_eq!(ports[2], ports[3]);
    assert_eq!(report.port, ports[2]);
    assert_eq!(report.status, "ok");
    assert_eq!((report.send_mbps, report.recv_mbps), (Some(230.0), Some(310.0)));
    assert_eq!(report.retransmits, Some(4));
    assert!(report.retransmit_pct.is_some_and(|pct| pct > 0.0 && pct < 1.0));

    let (report, ports, _) = iperf_pool_case("reverse_exhausted", Duration::from_secs(10));
    assert_eq!(ports.len(), 4);
    assert_eq!(ports[0], ports[1]);
    assert_eq!(ports.iter().collect::<std::collections::BTreeSet<_>>().len(), 3);
    assert_eq!(report.port, ports[0]);
    assert_eq!(report.status, "partial");
    assert_eq!((report.send_mbps, report.recv_mbps), (Some(90.0), None));
    assert_eq!(report.recv_failure, Some(NetworkTransferFailure::Busy));
    assert_eq!(report.retransmits, Some(5));
    assert!(report.retransmit_pct.is_some_and(|pct| pct > 0.0));
}

#[test]
fn iperf_pool_without_an_installed_binary_probes_only_the_configured_port() {
    let (report, ports, _) = iperf_pool_case("not-installed", Duration::from_millis(500));
    assert!(ports.is_empty());
    assert!(report.rtt.is_some());
    assert_eq!(report.send_failure, Some(NetworkTransferFailure::Unavailable));
    assert_eq!(report.recv_failure, Some(NetworkTransferFailure::Unavailable));
}

#[test]
fn missing_iperf_note_survives_http_success_and_failure_but_not_rtt_only() {
    let cfg = NetBenchConfig {
        offline: false, reduced: true, rtt_only: false, ip_family: IpFamily::Ipv4Only, dual_stack: false,
        probe_timeout_ms: 300, iperf_secs: 1, iperf3_bin: None, remote_manifest_url: None, manifest: None,
    };
    // An exhausted budget prohibits public requests. The built-in planner still
    // needs to report why it could not schedule regional throughput tests.
    let builtin = run_online(&cfg, None, Instant::now(), &[], &mut |_| {});
    assert!(builtin.nodes.is_empty());
    assert!(builtin.note.unwrap().contains(IPERF3_MISSING_NOTE));

    for status in [200, 503] {
        let (http, server) = mock_source("Primary", status, Some(status));
        let mut region = http.clone();
        region.region = "Regional".into();
        region.protocol = Protocol::Iperf3;
        let (host, port) = http.endpoint().unwrap();
        region.host = Some(host);
        region.port = Some(port);
        region.url = None;
        region.upload_url = None;
        let mut cfg = NetBenchConfig {
            offline: false, reduced: true, rtt_only: false,
            ip_family: IpFamily::Ipv4Only, dual_stack: false, probe_timeout_ms: 500, iperf_secs: 1,
            iperf3_bin: None, remote_manifest_url: None, manifest: Some(ManifestSource::Inline(manifest::Manifest {
                version: 1, nodes: vec![http, region],
            })),
        };
        let report = run_online(&cfg, None, Instant::now() + Duration::from_secs(5), &[], &mut |_| {});
        server.join().unwrap();
        let note = report.note.as_deref().unwrap();
        assert!(note.contains(IPERF3_MISSING_NOTE), "{note}");
        assert_eq!(note.contains(UNVERIFIED_NETWORK_TRANSFER), status == 503, "{note}");
        assert_eq!(report.has_throughput(), status == 200);
        cfg.rtt_only = true;
        let report = run_online(&cfg, None, Instant::now(), &[], &mut |_| {});
        assert!(!report.note.unwrap().contains(IPERF3_MISSING_NOTE));
    }
}

#[test]
fn http_only_does_not_connect_to_the_automatic_manifest() {
    let manifest = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    manifest.set_nonblocking(true).unwrap();
    let (http, server) = mock_source("HTTP-only", 200, Some(200));
    let cfg = NetBenchConfig {
        offline: false, reduced: true, rtt_only: false, ip_family: IpFamily::Ipv4Only, dual_stack: false,
        probe_timeout_ms: 500, iperf_secs: 2, iperf3_bin: None, manifest: None,
        remote_manifest_url: Some(format!("http://{}/mirrors-v1.json", manifest.local_addr().unwrap())),
    };
    let report = run_online(&cfg, None, Instant::now() + Duration::from_secs(5), &[http], &mut |_| {});
    server.join().unwrap();
    assert_eq!(report.nodes.len(), 1);
    assert_eq!(report.nodes[0].status, "ok");
    assert!(report.note.as_deref().unwrap().contains(IPERF3_MISSING_NOTE));
    assert_eq!(manifest.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
    assert!(serde_json::to_value(&report).unwrap().get("manifest_source").is_none());
}

fn regional_iperf_case(
    mirrors: &[&[&str]],
    budget: Duration,
) -> (NetworkBenchResult, Vec<u16>, Vec<u16>, Duration) {
    regional_iperf_cases(&[("Mock region", mirrors)], budget)
}

fn regional_iperf_cases(
    regions: &[(&str, &[&[&str]])],
    budget: Duration,
) -> (NetworkBenchResult, Vec<u16>, Vec<u16>, Duration) {
    use std::os::unix::fs::PermissionsExt;
    let work = crate::cmd::TempDirGuard::new("yabs-iperf-region").unwrap();
    let program = work.path().join("iperf3");
    std::fs::write(&program, r#"#!/bin/sh
if [ "$1" = "--version" ]; then exit 0; fi
reverse=no
while [ "$#" -gt 0 ]; do
    case "$1" in
        -p) shift; port=$1 ;;
        -R) reverse=yes ;;
    esac
    shift
done
printf '%s\n' "$port" >> "$0.calls"
case "$(cat "$0.$port"):$reverse" in
    stale:no) printf '%s\n' '{"end":{"sum_sent":{"bits_per_second":420000000,"bytes":146000,"retransmits":35}}}' ;;
    stale:yes) printf '%s\n' '{"error":"server is busy"}'; exit 1 ;;
    ok:*|partial:no) printf '%s\n' '{"end":{"sum_received":{"bits_per_second":420000000}}}' ;;
    slow-send:no) sleep 3; printf '%s\n' '{"end":{"sum_received":{"bits_per_second":420000000}}}' ;;
    busy:*) printf '%s\n' '{"error":"the server is busy running a test"}'; exit 1 ;;
    refused:*) printf '%s\n' '{"error":"Connection refused"}'; exit 1 ;;
    unreachable:*) printf '%s\n' 'iperf3: error - unable to connect: No route to host' >&2; exit 1 ;;
    timeout:*) printf '%s\n' '{"error":"Connection timed out"}'; exit 1 ;;
    partial:yes) printf '%s\n' '{"error":"unexpected control message"}'; exit 1 ;;
    stall:*) sleep 20 ;;
    reset:*) printf '%s\n' '{"error":"unable to receive control message: Connection reset by peer"}'; exit 1 ;;
    control:*) printf '%s\n' '{"error":"unable to receive control message"}'; exit 1 ;;
    *) exit 2 ;;
esac
"#).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(std::process::Command::new(&program).arg("--version").status().unwrap().success());
    let mut nodes = Vec::new();
    let mut bound = Vec::new();
    let mut configured_ports = Vec::new();
    for &(region, mirrors) in regions {
        for (index, modes) in mirrors.iter().copied().enumerate() {
            let provider = ["Primary", "Backup", "Last backup"][index];
            let listeners = test_port_pool(modes.len() as u16);
            let port = listeners[0].local_addr().unwrap().port();
            let last = listeners.last().unwrap().local_addr().unwrap().port();
            for (listener, mode) in listeners.iter().zip(modes) {
                let address = listener.local_addr().unwrap();
                std::fs::write(program.with_extension(address.port().to_string()), mode).unwrap();
                configured_ports.push(address.port());
            }
            nodes.push(Node {
                region: region.into(), provider: provider.into(), protocol: Protocol::Iperf3,
                host: Some("127.0.0.1".into()), port: Some(port), port_max: Some(last),
                url: None, upload_url: None, ipv4: Some(true), ipv6: Some(false),
            });
            bound.extend(listeners);
        }
    }
    let cfg = NetBenchConfig {
        offline: false, reduced: false, rtt_only: false, ip_family: IpFamily::Ipv4Only, dual_stack: false,
        probe_timeout_ms: 300, iperf_secs: 1, iperf3_bin: None,
        remote_manifest_url: None,
        manifest: Some(ManifestSource::Inline(manifest::Manifest { version: 1, nodes })),
    };
    let started = Instant::now();
    let report = run_online(&cfg, program.to_str(), started + budget, &[], &mut |_| {});
    let elapsed = started.elapsed();
    let calls = std::fs::read_to_string(program.with_extension("calls")).unwrap_or_default()
        .lines().map(|line| line.parse().unwrap()).collect();
    (report, configured_ports, calls, elapsed)
}

#[test]
fn regional_iperf_retries_busy_ports_in_manifest_order_and_stops_on_success() {
    let (report, ports, calls, _) =
        regional_iperf_case(&[&["busy", "ok"], &["ok"]], Duration::from_secs(20));
    assert_eq!(ports[1], ports[0] + 1);
    assert_eq!(calls, [ports[0], ports[1], ports[1]]);
    let node = &report.nodes[0];
    assert_eq!((node.status.as_str(), node.port_used), ("ok", Some(ports[1])));
    assert_eq!((node.mirrors_tried, node.busy_retries), (Some(1), Some(1)));
    assert!(!node.failover_used);
    let note = report.note.unwrap();
    assert!(note.contains("1 busy port retry"));
    assert!(!note.contains("1 busy port retries"));
}

#[test]
fn regional_iperf_tries_backup_after_busy_ports_or_hard_failure() {
    for (mode, attempts) in [("busy", 3), ("unreachable", 1), ("timeout", 1)] {
        let (report, ports, calls, _) =
            regional_iperf_case(&[&[mode; 3], &["ok"], &["ok"]], Duration::from_secs(20));
        assert_eq!(&calls[..attempts], &ports[..attempts], "{mode}");
        assert_eq!(&calls[attempts..], [ports[3], ports[3]], "{mode}");
        let node = &report.nodes[0];
        assert!(node.failover_used);
        assert_eq!((node.status.as_str(), node.port_used), ("ok", Some(ports[3])));
        assert_eq!((node.mirrors_tried, node.busy_retries), (Some(2), Some((attempts - 1) as u16)));
        if mode == "busy" {
            assert!(report.note.unwrap().contains("2 busy port retries"));
        }
    }
}

#[test]
fn successful_port_or_mirror_does_not_inherit_partial_retransmissions() {
    for mirrors in [&[&["stale", "ok"][..]][..], &[&["stale"][..], &["ok"][..]]] {
        let (report, ports, calls, _) = regional_iperf_case(mirrors, Duration::from_secs(20));
        assert_eq!(calls, [ports[0], ports[0], ports[1], ports[1]]);
        let node = &report.nodes[0];
        assert_eq!((node.status.as_str(), node.port_used), ("ok", Some(ports[1])));
        assert_eq!(node.provider, if mirrors.len() == 1 { "Primary" } else { "Backup" });
        assert_eq!(node.busy_retries, Some(u16::from(mirrors.len() == 1)));
        assert_eq!((node.send_retransmits, node.recv_retransmits), (None, None));
        assert_eq!((node.retransmits, node.retransmit_pct), (None, None));
    }
    let (report, _, _, _) = regional_iperf_case(&[&["stale"], &["timeout"]], Duration::from_secs(20));
    let partial = &report.nodes[0];
    assert_eq!(partial.status, "partial");
    assert_eq!(partial.send_retransmits, Some(35));
    assert_eq!(partial.retransmit_pct, Some(35.0));
}

#[test]
fn regional_iperf_keeps_partial_data_when_backup_times_out() {
    let (report, ports, calls, _) =
        regional_iperf_case(&[&["partial"], &["timeout", "ok"]], Duration::from_secs(20));
    assert_eq!(calls, [ports[0], ports[0], ports[1]]);
    let node = &report.nodes[0];
    assert_eq!((node.status.as_str(), node.port_used), ("partial", Some(ports[0])));
    assert_eq!((node.send_mbps, node.recv_mbps), (Some(420.0), None));
    assert_eq!(node.recv_failure, Some(NetworkTransferFailure::Failed));
    assert_eq!(node.mirrors_tried, Some(2));
    assert!(!node.failover_used);
}

#[test]
fn regional_iperf_marks_busy_only_when_all_mirrors_were_busy() {
    for (backup, status, unverified) in [
        ("busy", "busy", None), ("unreachable", "unreachable", Some(true)),
    ] {
        let (report, ports, calls, _) =
            regional_iperf_case(&[&["busy", "busy"], &[backup]], Duration::from_secs(20));
        assert_eq!(calls, ports);
        let node = &report.nodes[0];
        assert_eq!(node.status, status);
        assert_eq!(node.mirrors_tried, Some(2));
        assert!(node.port_used.is_none());
        assert_eq!(report.unverified, unverified);
    }
}

#[test]
fn regional_pool_reports_only_confirmed_all_mirror_failures() {
    for (last, expected) in [("refused", Some(true)), ("timeout", None), ("busy", None)] {
        let (report, ports, calls, _) =
            regional_iperf_case(&[&["unreachable"], &["refused"], &[last]], Duration::from_secs(25));
        assert_eq!(calls, ports, "{last}");
        assert_eq!(report.nodes[0].mirrors_tried, Some(3));
        assert_eq!(report.nodes[0].all_mirrors_unreachable, expected, "{last}");
    }
}

#[test]
fn regional_iperf_deadline_cuts_a_stalled_process_and_skips_remaining_mirrors() {
    let budget = Duration::from_secs(7);
    let (report, ports, calls, elapsed) = regional_iperf_case(&[&["stall"], &["ok"]], budget);
    assert_eq!(calls, [ports[0]]);
    assert_eq!(report.nodes[0].status, "timeout");
    assert_eq!(report.nodes[0].mirrors_tried, Some(1));
    assert!(report.note.unwrap().contains(BUDGET_NOTE));
    assert!(elapsed < budget + Duration::from_millis(250), "{elapsed:?}");
}

#[test]
fn third_iperf_mirror_and_next_region_get_both_directions_after_two_timeouts() {
    let budget = REGION_CAP + LATER_REGION_RESERVE;
    let (report, ports, calls, elapsed) = regional_iperf_cases(
        &[("US-East", &[&["stall"], &["stall"], &["ok"]]), ("US-West", &[&["ok"]])],
        budget,
    );
    assert_eq!(calls, [ports[0], ports[1], ports[2], ports[2], ports[3], ports[3]]);
    assert_eq!(report.nodes.len(), 2);
    for (node, mirrors, port) in [(&report.nodes[0], 3, ports[2]), (&report.nodes[1], 1, ports[3])] {
        assert_eq!((node.status.as_str(), node.mirrors_tried, node.port_used), ("ok", Some(mirrors), Some(port)));
        assert_eq!((node.send_mbps, node.recv_mbps), (Some(420.0), Some(420.0)));
    }
    assert!(elapsed < budget, "{elapsed:?}");
}

#[test]
fn a_complete_regional_backup_clears_the_budget_note_from_a_capped_primary() {
    let (report, ports, calls, _) =
        regional_iperf_case(&[&["slow-send"], &["ok"]], Duration::from_secs(15));
    // The primary uses too much of its 8.5 s window to start a reverse run.
    assert_eq!(calls, [ports[0], ports[1], ports[1]]);
    assert_eq!(report.nodes.len(), 1);
    let node = &report.nodes[0];
    assert_eq!((node.status.as_str(), node.mirrors_tried, node.port_used), ("ok", Some(2), Some(ports[1])));
    assert_eq!((node.send_mbps, node.recv_mbps), (Some(420.0), Some(420.0)));
    assert!(!report.note.as_deref().unwrap().contains(BUDGET_NOTE));
}

#[test]
fn third_iperf_mirror_gets_both_directions_after_two_forward_process_timeouts() {
    let (report, ports, calls, elapsed) =
        regional_iperf_case(&[&["stall"], &["stall"], &["ok"]], REGION_CAP);
    assert_eq!(calls, [ports[0], ports[1], ports[2], ports[2]]);
    let node = &report.nodes[0];
    assert_eq!((node.status.as_str(), node.mirrors_tried, node.port_used), ("ok", Some(3), Some(ports[2])));
    assert_eq!((node.send_mbps, node.recv_mbps), (Some(420.0), Some(420.0)));
    assert!(elapsed < REGION_CAP, "{elapsed:?}");
}

#[test]
fn control_errors_keep_their_typed_details_without_becoming_unreachable() {
    for (mode, detail) in [
        ("reset", Iperf3FailureDetail::Reset), ("control", Iperf3FailureDetail::Control),
    ] {
        let (report, ports, calls, _) =
            regional_iperf_case(&[&[mode], &["busy"]], Duration::from_secs(18));
        assert_eq!(calls, [ports[0], ports[0], ports[1]]);
        let node = &report.nodes[0];
        assert_eq!(node.status, "failed");
        assert!(node.rtt_ms.is_some());
        let diagnostics = node.iperf3_diagnostics.as_ref().unwrap();
        assert_eq!((diagnostics.send, diagnostics.recv), (Some(detail), Some(detail)));
    }
}

#[test]
fn iperf_command_uses_the_rtt_peer_for_both_directions_and_keeps_the_hostname() {
    use std::os::unix::fs::PermissionsExt;

    let work = crate::cmd::TempDirGuard::new("yabs-iperf-peer").unwrap();
    let program = work.path().join("iperf3");
    std::fs::write(&program, r#"#!/bin/sh
printf '%s %s %s %s\n' "$1" "$3" "$5" "$9" >> "$0.args"
printf '%s\n' '{"end":{"sum_received":{"bits_per_second":420000000}}}'
"#).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
    let mut cfg = NetBenchConfig {
        offline: false, reduced: false, rtt_only: false, ip_family: IpFamily::Auto, dual_stack: false,
        probe_timeout_ms: 300, iperf_secs: 3, iperf3_bin: None, remote_manifest_url: None, manifest: None,
    };
    for (address, family, flag) in [
        ("127.0.0.1", IpFamily::Ipv4Only, "-4"),
        ("::1", IpFamily::Ipv6Only, "-6"),
    ] {
        let listener = match TcpListener::bind((address, 0)) {
            Err(_) if family == IpFamily::Ipv6Only => continue,
            result => result.unwrap(),
        };
        let port = listener.local_addr().unwrap().port();
        let node = Node {
            region: "Local".into(), provider: "Test".into(), protocol: Protocol::Iperf3,
            host: Some("localhost".into()), port: Some(port), port_max: None,
            url: None, upload_url: None, ipv4: Some(true), ipv6: Some(true),
        };
        cfg.ip_family = family;
        std::fs::write(program.with_extension("args"), "").unwrap();
        let measured = measure_node(&node, &cfg, program.to_str(), &Dialer::default(), Instant::now() + MIRROR_CAP);
        assert_eq!(measured.status, "ok");
        assert_eq!(measured.host, "localhost");
        assert!(measured.rtt_ms.is_some());
        assert_eq!(measured.ip_family, Some(NetworkIpFamily::from(address.parse::<std::net::IpAddr>().unwrap())));
        let args = std::fs::read_to_string(program.with_extension("args")).unwrap();
        let expected = format!("{flag} {address} {port} 3");
        assert_eq!(args.lines().collect::<Vec<_>>(), [&expected, &expected]);
    }
}
