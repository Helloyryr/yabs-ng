use super::*;
use crate::net::manifest::Manifest;
use crate::net::{region, IpFamily, NetBenchConfig};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};

fn serve(code: &str, body: Vec<u8>, wait: Duration) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://{}/mirrors-v1.json", listener.local_addr().unwrap());
    let status = code.to_owned();
    let worker = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut reader = BufReader::new(&stream);
        let mut request = String::new();
        loop {
            request.clear();
            assert!(reader.read_line(&mut request).unwrap() > 0);
            if request == "\r\n" {
                break;
            }
        }
        let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        thread::sleep(wait);
        let _ = stream.write_all(&body);
    });
    (url, worker)
}

fn fallback(code: &str, bytes: Vec<u8>, wait: Duration) -> Duration {
    let (url, server) = serve(code, bytes, wait);
    let now = Instant::now();
    let (nodes, source) = select(
        Some(&url),
        false,
        &Dialer::default(),
        now + Duration::from_secs(5),
    );
    let elapsed = now.elapsed();
    assert_eq!(source, NetworkManifestSource::Builtin);
    assert_eq!(nodes[0].host, catalog::regional_sources(false)[0].host);
    server.join().unwrap();
    elapsed
}

fn payload() -> Manifest {
    Manifest {
        version: 1,
        nodes: catalog::regional_sources(false),
    }
}

#[test]
fn downloads_the_remote_order_and_probes_its_first_mirror() {
    let mut manifest = payload();
    manifest.nodes.swap(0, 1);
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let first = &mut manifest.nodes[0];
    first.port = Some(address.port());
    first.port_max = None;
    let host = first.host.clone().unwrap();
    let (url, server) = serve(
        "200 OK",
        serde_json::to_vec(&manifest).unwrap(),
        Duration::ZERO,
    );
    let cfg = NetBenchConfig {
        offline: false,
        reduced: true,
        rtt_only: true,
        ip_family: IpFamily::Ipv4Only,
        dual_stack: false,
        probe_timeout_ms: 250,
        iperf_secs: 2,
        iperf3_bin: None,
        manifest: None,
        remote_manifest_url: Some(url),
    };
    let deadline = Instant::now() + Duration::from_secs(2);
    let dialer = Dialer::default().with_family(cfg.ip_family);
    let (nodes, source) = select(
        cfg.remote_manifest_url.as_deref(),
        cfg.reduced,
        &dialer,
        deadline,
    );
    server.join().unwrap();
    assert_eq!(source, NetworkManifestSource::Remote);
    assert!(nodes.iter().all(|node| node.region != "US-West"));
    assert_eq!(nodes[0].host.as_deref(), Some(host.as_str()));
    let dialer = dialer.public_only();
    for node in nodes.iter().take_while(|node| node.region == "EU-West") {
        // Controlled resolver answers for the loopback-only benchmark fixture.
        let (host, port) = node.endpoint().unwrap();
        dialer.mock_dns(&host, std::net::SocketAddr::new(address.ip(), port));
    }
    let (probe, _) = region::measure(&nodes[..3], &cfg, None, &dialer, deadline);
    let probe = probe.unwrap();
    assert!(probe.reachable && !probe.failover_used);
    assert_eq!(probe.host, host);
    assert_eq!(probe.port, address.port());
    listener.set_nonblocking(true).unwrap();
    assert!(listener.accept().is_ok());
}

#[test]
fn a_body_that_stalls_hits_the_total_deadline() {
    let elapsed = fallback(
        "200 OK",
        serde_json::to_vec(&payload()).unwrap(),
        Duration::from_millis(1900),
    );
    assert!(
        elapsed >= Duration::from_millis(1300) && elapsed < Duration::from_millis(1800),
        "{elapsed:?}"
    );
}

#[test]
fn rejects_bad_responses_and_never_follows_redirects() {
    fallback("404 Not Found", vec![], Duration::ZERO);
    fallback(
        "302 Found\r\nLocation: http://127.0.0.1:1/redirect",
        vec![],
        Duration::ZERO,
    );
    fallback("200 OK", b"{invalid".to_vec(), Duration::ZERO);
    let mut too_large = serde_json::to_vec(&payload()).unwrap();
    too_large.resize(MAX_BYTES as usize + 1, b' ');
    fallback("200 OK", too_large, Duration::ZERO);

    for invalid in [
        "empty",
        "private",
        "localhost",
        "bad-domain",
        "bad-port",
        "version",
        "http",
    ] {
        let mut manifest = serde_json::to_value(payload()).unwrap();
        let nodes = manifest["nodes"].as_array_mut().unwrap();
        match invalid {
            "empty" => nodes.retain(|node| node["region"] != "EU-West"),
            "private" => nodes[0]["host"] = "192.168.10.20".into(),
            "localhost" => nodes[0]["host"] = "service.localhost".into(),
            "bad-domain" => nodes[0]["host"] = "bad..example.com".into(),
            "bad-port" => nodes[0]["port_max"] = 65536.into(),
            "http" => {
                nodes[0]["protocol"] = "http".into();
                nodes[0]["url"] = "http://127.0.0.1/other".into();
            }
            "version" => manifest["version"] = 2.into(),
            _ => unreachable!(),
        }
        fallback(
            "200 OK",
            serde_json::to_vec(&manifest).unwrap(),
            Duration::ZERO,
        );
    }
}

#[test]
fn rejects_nonpublic_addresses_and_insecure_manifest_urls() {
    for host in [
        "127.0.0.1",
        "192.168.1.2",
        "169.254.169.254",
        "100.64.0.1",
        "198.18.2.1",
        "::1",
        "::ffff:10.0.0.1",
        "fc00::1",
        "fe80::1",
        "2002:7f00:1::",
    ] {
        assert!(!is_public_ip(host.parse().unwrap()), "{host}");
    }
    for host in ["1.1.1.1", "2606:4700::1111"] {
        assert!(is_public_ip(host.parse().unwrap()), "{host}");
    }
    for url in [
        "http://example.com/mirrors",
        "https://127.0.0.1/mirrors",
        "https://internal.local/mirrors",
        "https://user:pass@example.com/mirrors",
        "https://example.com:65536/mirrors",
        "http://127.0.0.1:0/mirrors",
    ] {
        assert!(manifest_dialer(url, &Dialer::default()).is_none(), "{url}");
    }
    // Even an address selected at DNS time must pass the connection policy.
    let socket = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    socket.set_nonblocking(true).unwrap();
    let dialer = Dialer::default();
    let address = socket.local_addr().unwrap();
    assert!(dialer
        .dial("127.0.0.1", address.port(), Instant::now() + TIMEOUT)
        .is_ok());
    assert!(socket.accept().is_ok());
    assert!(dialer
        .public_only()
        .dial("127.0.0.1", address.port(), Instant::now() + TIMEOUT)
        .is_err());
    assert_eq!(
        socket.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}
