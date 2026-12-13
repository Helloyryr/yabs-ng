use super::*;
use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer};
use std::cell::RefCell;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use ureq::tls::{Certificate, RootCerts, TlsConfig};

const TEST_HOST: &str = "dual-stack.yabs.test";
const CA: &[u8] = include_bytes!("fixtures/test-ca.pem");
const CERT: &[u8] = include_bytes!("fixtures/test-server.pem");
const KEY: &[u8] = include_bytes!("fixtures/test-server-key.pem");

thread_local! {
    static ATTEMPTS: RefCell<Vec<SocketAddr>> = const { RefCell::new(Vec::new()) };
    static BLACK_HOLES: RefCell<Vec<UnixStream>> = const { RefCell::new(Vec::new()) };
}

fn simulated_connect(address: SocketAddr) -> io::Result<(Socket, bool)> {
    ATTEMPTS.with_borrow_mut(|attempts| attempts.push(address));
    if address.is_ipv4() {
        return start_socket(address);
    }
    stalled_connect()
}

fn stalled_connect() -> io::Result<(Socket, bool)> {
    // This socket never becomes writable while its peer holds the unread
    // data. Poll therefore sees exactly what a stalled TCP handshake exposes.
    let (mut stalled, peer) = UnixStream::pair()?;
    stalled.set_nonblocking(true)?;
    loop {
        match stalled.write(&[0; 8192]) {
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
            Err(error) => return Err(error),
        }
    }
    BLACK_HOLES.with_borrow_mut(|peers| peers.push(peer));
    Ok((Socket::from(OwnedFd::from(stalled)), false))
}

fn assert_stalled_sockets_closed(expected: usize) {
    BLACK_HOLES.with_borrow_mut(|peers| {
        assert_eq!(peers.len(), expected);
        for mut peer in peers.drain(..) {
            peer.set_nonblocking(true).unwrap();
            assert!(
                io::copy(&mut peer, &mut io::sink()).unwrap() > 0,
                "pending socket did not close"
            );
        }
    });
}

#[test]
fn ipv6_black_hole_falls_back_with_verified_tls_and_remembers_ipv4() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr_v4 = listener.local_addr().unwrap();
    let addr_v6 = SocketAddr::new(std::net::Ipv6Addr::LOCALHOST.into(), addr_v4.port());
    let server_config = Arc::new(
        rustls::ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from_pem_slice(CERT).unwrap()],
                PrivateKeyDer::from_pem_slice(KEY).unwrap(),
            )
            .unwrap(),
    );
    let server = std::thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(5);
        for _ in 0..2 {
            let stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(error)
                        if error.kind() == io::ErrorKind::WouldBlock && Instant::now() < until =>
                    {
                        std::thread::sleep(Duration::from_millis(1))
                    }
                    Err(error) => panic!("TLS listener: {error}"),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let conn = rustls::ServerConnection::new(server_config.clone()).unwrap();
            let mut tls = BufReader::new(rustls::StreamOwned::new(conn, stream));
            let mut line = String::new();
            loop {
                line.clear();
                assert!(tls.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
            }
            assert_eq!(tls.get_ref().conn.server_name(), Some(TEST_HOST));
            tls.get_mut()
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nyabs")
                .unwrap();
            tls.get_mut().flush().unwrap();
        }
    });
    let dialer = Dialer {
        start: simulated_connect,
        ..Dialer::default()
    };
    // More than ureq's address limit, with the working A record at the end.
    let mut addresses = vec![addr_v6; 17];
    addresses.push(addr_v4);
    dialer.endpoints.lock().unwrap().insert(
        dialer.endpoint(TEST_HOST, addr_v4.port()),
        Resolved {
            addresses: addresses.into(),
            prefer_ipv4: false,
        },
    );
    let config = Config::builder()
        .proxy(None)
        .timeout_global(Some(Duration::from_secs(3)))
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::new_with_certs(&[
                    Certificate::from_pem(CA).unwrap()
                ]))
                .build(),
        )
        .build();
    let peer = Arc::new(Mutex::new(None));
    let agent = dialer.recording_peer(peer.clone()).agent(config);
    let url = format!("https://{TEST_HOST}:{}/download", addr_v4.port());

    let begin = Instant::now();
    let mut response = agent.get(&url).call().unwrap();
    assert_eq!(response.body_mut().read_to_string().unwrap(), "yabs");
    assert_eq!(*peer.lock().unwrap(), Some(NetworkIpFamily::Ipv4));
    let elapsed = begin.elapsed();
    assert!(
        (FALLBACK_DELAY..Duration::from_secs(1)).contains(&elapsed),
        "{elapsed:?}"
    );
    ATTEMPTS.with_borrow(|attempts| assert_eq!(*attempts, [addr_v6, addr_v4]));
    assert_stalled_sockets_closed(1);

    let mut response = agent.get(&url).call().unwrap();
    assert_eq!(response.body_mut().read_to_string().unwrap(), "yabs");
    ATTEMPTS.with_borrow(|attempts| assert_eq!(*attempts, [addr_v6, addr_v4, addr_v4]));
    println!("IPv6 black hole → verified IPv4 HTTPS in {} ms (< 1000 ms); next connection started with IPv4", elapsed.as_millis());
    server.join().unwrap();
}

#[test]
fn single_stack_and_forced_families_preserve_tcp_connectivity() {
    let v4 = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let v6 = TcpListener::bind(("::1", 0));
    let dialer = Dialer::default();
    for (listener, selected, excluded) in [
        (Ok(v4), IpFamily::Ipv4Only, IpFamily::Ipv6Only),
        (v6, IpFamily::Ipv6Only, IpFamily::Ipv4Only),
    ] {
        let Ok(listener) = listener else { continue };
        let local = listener.local_addr().unwrap();
        let host = local.ip().to_string();
        let deadline = Instant::now() + Duration::from_secs(1);
        for family in [IpFamily::Auto, selected] {
            let (stream, _) = dialer
                .with_family(family)
                .dial(&host, local.port(), deadline)
                .unwrap();
            assert_eq!(stream.peer_addr().unwrap(), local);
        }
        let error = dialer
            .with_family(excluded)
            .dial(&host, local.port(), deadline)
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AddrNotAvailable);
    }
}

#[test]
fn a_short_deadline_does_not_launch_ipv4_and_closes_the_pending_socket() {
    let ipv4 = "127.0.0.1:443".parse().unwrap();
    let ipv6 = "[::1]:443".parse().unwrap();
    let resolved = Resolved {
        addresses: [ipv4, ipv6].into(),
        prefer_ipv4: false,
    };
    let began = Instant::now();
    let budget = Duration::from_millis(125);
    let error = race(&resolved, began + budget, |address| {
        assert_eq!(address, ipv6);
        stalled_connect()
    }, is_aborted)
    .unwrap_err();
    let elapsed = began.elapsed();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    assert!(
        (budget..Duration::from_millis(500)).contains(&elapsed),
        "{elapsed:?}"
    );
    assert_stalled_sockets_closed(1);
    println!(
        "Short TCP deadline: one attempt, pending socket closed in {} ms",
        elapsed.as_millis()
    );
}

#[test]
fn healthy_ipv6_wins_and_replaces_a_stale_ipv4_preference() {
    let listener = match TcpListener::bind(("::1", 0)) {
        Ok(listener) => listener,
        Err(error)
            if error.kind() == io::ErrorKind::AddrNotAvailable
                || matches!(
                    error.raw_os_error(),
                    Some(libc::EAFNOSUPPORT | libc::EPROTONOSUPPORT)
                ) =>
        {
            return
        }
        Err(error) => panic!("IPv6 loopback: {error}"),
    };
    let ipv6 = listener.local_addr().unwrap();
    let ipv4 = SocketAddr::new(std::net::Ipv4Addr::LOCALHOST.into(), ipv6.port());
    let dialer = Dialer {
        start: |address| {
            ATTEMPTS.with_borrow_mut(|attempts| attempts.push(address));
            if address.is_ipv4() {
                stalled_connect()
            } else {
                start_socket(address)
            }
        },
        ..Dialer::default()
    };
    let endpoint = dialer.endpoint(TEST_HOST, ipv6.port());
    dialer.endpoints.lock().unwrap().insert(
        endpoint.clone(),
        Resolved {
            addresses: [ipv4, ipv6].into(),
            prefer_ipv4: true,
        },
    );
    for _ in 0..2 {
        let (stream, _) = dialer
            .dial(
                TEST_HOST,
                ipv6.port(),
                Instant::now() + Duration::from_secs(1),
            )
            .unwrap();
        assert_eq!(stream.peer_addr().unwrap(), ipv6);
    }
    ATTEMPTS.with_borrow(|attempts| assert_eq!(*attempts, [ipv4, ipv6, ipv6]));
    assert!(!dialer.endpoints.lock().unwrap()[&endpoint].prefer_ipv4);
    assert_stalled_sockets_closed(1);
}
