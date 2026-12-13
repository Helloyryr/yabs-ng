use crate::cmd::is_aborted;
use socket2::{Domain, Socket, Type};
use std::collections::{HashMap, VecDeque};
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::os::fd::AsRawFd;
use std::sync::{mpsc, Arc, Mutex, Weak};
use std::time::{Duration, Instant};
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{
    Buffers, ConnectionDetails, Connector, LazyBuffers, NextTimeout, RustlsConnector, Transport,
};
use yabs_core::bench_model::NetworkIpFamily;

use super::{time_left, IpFamily};

const FALLBACK_DELAY: Duration = Duration::from_millis(250);
const CANCEL_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Debug, Default)]
pub(super) struct ProbeCancellation(Mutex<CancellationState>);

#[derive(Debug, Default)]
struct CancellationState {
    cancelled: bool,
    active: Weak<TcpStream>,
}

impl ProbeCancellation {
    pub(super) fn cancel(&self) {
        let mut state = self.0.lock().unwrap();
        state.cancelled = true;
        if let Some(stream) = state.active.upgrade() {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }

    fn track(&self, stream: &Arc<TcpStream>) -> io::Result<()> {
        let mut state = self.0.lock().unwrap();
        if state.cancelled {
            return Err(io::ErrorKind::TimedOut.into());
        }
        state.active = Arc::downgrade(stream);
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct Endpoint {
    host: String,
    port: u16,
    family: IpFamily,
    public_only: bool,
}

#[derive(Clone, Debug)]
struct Resolved {
    addresses: Arc<[SocketAddr]>,
    prefer_ipv4: bool,
}

/// DNS results and address-family winners live only for the current benchmark.
#[derive(Clone, Debug)]
pub(super) struct Dialer {
    family: IpFamily,
    public_only: bool,
    endpoints: Arc<Mutex<HashMap<Endpoint, Resolved>>>,
    start: fn(SocketAddr) -> io::Result<(Socket, bool)>,
    peer_family: Option<Arc<Mutex<Option<NetworkIpFamily>>>>,
    cancellation: Option<Arc<ProbeCancellation>>,
}

impl Default for Dialer {
    fn default() -> Self {
        Self {
            family: IpFamily::Auto,
            public_only: false,
            endpoints: Default::default(),
            start: start_socket,
            peer_family: None,
            cancellation: None,
        }
    }
}

impl Dialer {
    pub(super) fn cancellable(&self, cancellation: Arc<ProbeCancellation>) -> Self {
        Self { cancellation: Some(cancellation), ..self.clone() }
    }

    pub(super) fn has_probe_cancellation(&self) -> bool {
        self.cancellation.is_some()
    }

    pub(super) fn cancelled(&self) -> bool {
        is_aborted() || self.cancellation.as_ref().is_some_and(|state| state.0.lock().unwrap().cancelled)
    }

    pub(super) fn recording_peer(&self, observed: Arc<Mutex<Option<NetworkIpFamily>>>) -> Self {
        Self { peer_family: Some(observed), ..self.clone() }
    }

    pub(super) fn with_family(&self, family: IpFamily) -> Self {
        Self {
            family,
            ..self.clone()
        }
    }

    pub(super) fn public_only(&self) -> Self {
        Self { public_only: true, ..self.clone() }
    }

    pub(super) fn agent(&self, config: Config) -> ureq::Agent {
        // Replace TCP setup only. rustls still sees the original URI for SNI
        // and certificate verification.
        ureq::Agent::with_parts(
            config,
            self.clone().chain(RustlsConnector::default()),
            self.clone(),
        )
    }

    fn endpoint(&self, host: &str, port: u16) -> Endpoint {
        Endpoint {
            host: host.trim_matches(['[', ']']).to_ascii_lowercase(),
            port,
            family: self.family,
            public_only: self.public_only,
        }
    }

    fn resolve(&self, endpoint: &Endpoint, deadline: Instant) -> io::Result<Resolved> {
        if self.cancelled() || time_left(deadline).is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        if let Some(resolved) = self.endpoints.lock().unwrap().get(endpoint).cloned() {
            return Ok(resolved);
        }
        let host = endpoint.host.clone();
        let port = endpoint.port;
        let family = endpoint.family;
        let public_only = endpoint.public_only;
        let host = if public_only && !host.ends_with('.') && host.parse::<std::net::IpAddr>().is_err() {
            format!("{host}.")
        } else {
            host
        };
        let (send, receive) = mpsc::sync_channel(1);
        std::thread::Builder::new().spawn(move || {
            let result = (host.as_str(), port).to_socket_addrs().map(|addresses| {
                addresses
                    .filter(|addr| !public_only || super::remote::is_public_ip(addr.ip()))
                    .filter(|addr| match family {
                        IpFamily::Auto => true,
                        IpFamily::Ipv4Only => addr.is_ipv4(),
                        IpFamily::Ipv6Only => addr.is_ipv6(),
                    })
                    .collect::<Arc<[SocketAddr]>>()
            });
            let _ = send.send(result);
        })?;
        let addresses = loop {
            let remaining = time_left(deadline);
            if self.cancelled() || remaining.is_zero() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            match receive.recv_timeout(remaining.min(CANCEL_INTERVAL)) {
                Ok(result) => break result?,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(io::ErrorKind::Other.into())
                }
            }
        };
        if addresses.is_empty() {
            return Err(io::ErrorKind::AddrNotAvailable.into());
        }
        let resolved = Resolved {
            addresses,
            prefer_ipv4: false,
        };
        self.endpoints
            .lock()
            .unwrap()
            .insert(endpoint.clone(), resolved.clone());
        Ok(resolved)
    }

    #[cfg(test)]
    pub(super) fn mock_dns(&self, host: &str, address: SocketAddr) {
        self.endpoints.lock().unwrap().insert(
            self.endpoint(host, address.port()),
            Resolved { addresses: [address].into(), prefer_ipv4: false },
        );
    }

    pub(super) fn dial(
        &self,
        host: &str,
        port: u16,
        deadline: Instant,
    ) -> io::Result<(TcpStream, Duration)> {
        let endpoint = self.endpoint(host, port);
        let resolved = self.resolve(&endpoint, deadline)?;
        let (stream, address, elapsed) = race(&resolved, deadline, self.start, || self.cancelled())?;
        let prefer_ipv4 = address.is_ipv4();
        if prefer_ipv4 != resolved.prefer_ipv4
            && resolved
                .addresses
                .iter()
                .any(|candidate| candidate.is_ipv4() != prefer_ipv4)
        {
            if let Some(cached) = self.endpoints.lock().unwrap().get_mut(&endpoint) {
                cached.prefer_ipv4 = prefer_ipv4;
            }
        }
        Ok((stream, elapsed))
    }

    fn uri_endpoint(&self, uri: &Uri) -> Result<Endpoint, ureq::Error> {
        let host = uri.host().ok_or(ureq::Error::HostNotFound)?;
        let port = uri
            .port_u16()
            .unwrap_or(if uri.scheme_str() == Some("https") {
                443
            } else {
                80
            });
        Ok(self.endpoint(host, port))
    }
}

impl Resolver for Dialer {
    fn resolve(
        &self,
        uri: &Uri,
        _: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let endpoint = self.uri_endpoint(uri)?;
        let resolved = self.resolve(&endpoint, deadline(timeout))?;
        // ureq needs at least one address to continue. We race the full cached
        // list in the connector instead of truncating to ureq's fixed capacity.
        let mut addresses = self.empty();
        addresses.push(resolved.addresses[0]);
        Ok(addresses)
    }
}

impl Connector for Dialer {
    type Out = HttpTransport;

    fn connect(
        &self,
        details: &ConnectionDetails,
        _: Option<()>,
    ) -> Result<Option<Self::Out>, ureq::Error> {
        let endpoint = self.uri_endpoint(details.uri)?;
        let (stream, _) = self.dial(&endpoint.host, endpoint.port, deadline(details.timeout))?;
        let stream = Arc::new(stream);
        if let Some(probe) = &self.cancellation {
            probe.track(&stream)?;
        }
        stream.set_nodelay(details.config.no_delay())?;
        if let Some(peer) = &self.peer_family {
            *peer.lock().unwrap() = stream.peer_addr().ok().map(|addr| addr.ip().into());
        }
        Ok(Some(HttpTransport {
            stream,
            buffers: LazyBuffers::new(
                details.config.input_buffer_size(),
                details.config.output_buffer_size(),
            ),
            read_timeout: None,
            write_timeout: None,
        }))
    }
}

fn deadline(timeout: NextTimeout) -> Instant {
    Instant::now() + (*timeout.after).min(Duration::from_secs(3))
}

struct Pending {
    socket: Socket,
    address: SocketAddr,
    began: Instant,
}

fn race(
    resolved: &Resolved,
    deadline: Instant,
    start: impl Fn(SocketAddr) -> io::Result<(Socket, bool)>,
    cancelled: impl Fn() -> bool,
) -> io::Result<(TcpStream, SocketAddr, Duration)> {
    let (mut v4, mut v6): (VecDeque<_>, VecDeque<_>) = resolved
        .addresses
        .iter()
        .copied()
        .partition(SocketAddr::is_ipv4);
    let mut prefer_ipv4 = resolved.prefer_ipv4;
    let mut pending: Vec<Pending> = Vec::new();
    let mut next_start = Instant::now();
    let mut last_error = io::ErrorKind::AddrNotAvailable;
    loop {
        let now = Instant::now();
        if cancelled() || now >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        if pending.is_empty() || now >= next_start {
            let address = if prefer_ipv4 {
                v4.pop_front().or_else(|| v6.pop_front())
            } else {
                v6.pop_front().or_else(|| v4.pop_front())
            };
            if let Some(address) = address {
                prefer_ipv4 = address.is_ipv6();
                match start(address) {
                    Ok((socket, true)) => {
                        return connected(Pending {
                            socket,
                            address,
                            began: now,
                        })
                    }
                    Ok((socket, false)) => pending.push(Pending {
                        socket,
                        address,
                        began: now,
                    }),
                    Err(error) => {
                        last_error = error.kind();
                        next_start = now;
                        continue;
                    }
                }
                next_start = now + FALLBACK_DELAY;
            } else if pending.is_empty() {
                return Err(last_error.into());
            }
        }
        let mut descriptors: Vec<_> = pending
            .iter()
            .map(|attempt| libc::pollfd {
                fd: attempt.socket.as_raw_fd(),
                events: libc::POLLOUT,
                revents: 0,
            })
            .collect();
        let mut wait = time_left(deadline).min(CANCEL_INTERVAL);
        if !v4.is_empty() || !v6.is_empty() {
            wait = wait.min(time_left(next_start));
        }
        // SAFETY: poll borrows the live descriptors; the sockets are owned by pending.
        let ready = unsafe {
            libc::poll(
                descriptors.as_mut_ptr(),
                descriptors.len() as libc::nfds_t,
                wait.as_millis().max(1) as i32,
            )
        };
        if ready < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error);
        }
        if cancelled() || time_left(deadline).is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let mut failed = Vec::new();
        for (index, descriptor) in descriptors.iter().enumerate() {
            if descriptor.revents != 0 {
                match pending[index].socket.take_error()? {
                    None => return connected(pending.remove(index)),
                    Some(error) => {
                        last_error = error.kind();
                        failed.push(index);
                    }
                }
            }
        }
        for index in failed.into_iter().rev() {
            pending.remove(index);
        }
    }
}

fn start_socket(address: SocketAddr) -> io::Result<(Socket, bool)> {
    let socket = Socket::new(Domain::for_address(address), Type::STREAM, None)?;
    socket.set_nonblocking(true)?;
    match socket.connect(&address.into()) {
        Ok(()) => Ok((socket, true)),
        Err(error) if matches!(error.raw_os_error(), Some(libc::EINPROGRESS | libc::EINTR)) => {
            Ok((socket, false))
        }
        Err(error) => Err(error),
    }
}

fn connected(attempt: Pending) -> io::Result<(TcpStream, SocketAddr, Duration)> {
    attempt.socket.set_nonblocking(false)?;
    Ok((
        attempt.socket.into(),
        attempt.address,
        attempt.began.elapsed(),
    ))
}

#[derive(Debug)]
pub(super) struct HttpTransport {
    stream: Arc<TcpStream>,
    buffers: LazyBuffers,
    read_timeout: Option<Duration>,
    write_timeout: Option<Duration>,
}

impl Transport for HttpTransport {
    fn buffers(&mut self) -> &mut dyn Buffers {
        &mut self.buffers
    }

    fn transmit_output(&mut self, amount: usize, timeout: NextTimeout) -> Result<(), ureq::Error> {
        let next = socket_timeout(timeout)?;
        if next != self.write_timeout {
            self.stream.set_write_timeout(next)?;
            self.write_timeout = next;
        }
        (&*self.stream)
            .write_all(&self.buffers.output()[..amount])
            .map_err(|error| transfer_error(error, timeout))
    }

    fn await_input(&mut self, timeout: NextTimeout) -> Result<bool, ureq::Error> {
        let next = socket_timeout(timeout)?;
        if next != self.read_timeout {
            self.stream.set_read_timeout(next)?;
            self.read_timeout = next;
        }
        let count = (&*self.stream)
            .read(self.buffers.input_append_buf())
            .map_err(|error| transfer_error(error, timeout))?;
        self.buffers.input_appended(count);
        Ok(count > 0)
    }

    fn is_open(&mut self) -> bool {
        if self.stream.set_nonblocking(true).is_err() {
            return false;
        }
        let result = self.stream.peek(&mut [0]);
        self.stream.set_nonblocking(false).is_ok()
            && matches!(result, Err(error) if error.kind() == io::ErrorKind::WouldBlock)
    }
}

fn socket_timeout(timeout: NextTimeout) -> Result<Option<Duration>, ureq::Error> {
    if is_aborted() || timeout.after.is_zero() {
        return Err(ureq::Error::Timeout(timeout.reason));
    }
    Ok((!timeout.after.is_not_happening()).then_some(*timeout.after))
}

fn transfer_error(error: io::Error, timeout: NextTimeout) -> ureq::Error {
    match error.kind() {
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => ureq::Error::Timeout(timeout.reason),
        _ => error.into(),
    }
}

#[cfg(test)]
#[path = "connect_tests.rs"]
mod tests;
