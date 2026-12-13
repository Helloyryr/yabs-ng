use super::manifest::{decode_limited, Manifest, MAX_MANIFEST};
use super::{Dialer, NodeFailure};
use crate::prng::ChaCha8Rng;
use std::io::{self, Read};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use yabs_core::bench_model::NetworkIpFamily;

const TRANSFER_LIMIT: u64 = 32 * 1024 * 1024;

pub(super) fn agent(timeout: Duration, dialer: &Dialer) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .timeout_connect(Some(timeout.min(Duration::from_secs(3))))
        .timeout_resolve(Some(timeout.min(Duration::from_secs(3))))
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .build();
    dialer.agent(config)
}

fn map_error(err: ureq::Error) -> NodeFailure {
    match err {
        ureq::Error::Timeout(_) => NodeFailure::Timeout,
        ureq::Error::Io(err)
            if matches!(
                err.kind(),
                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
            ) =>
        {
            NodeFailure::Timeout
        }
        _ => NodeFailure::NodeUnreachable,
    }
}

fn checked_status(status: u16) -> Result<(), NodeFailure> {
    match status {
        200..=299 => Ok(()),
        429 | 503 => Err(NodeFailure::Busy),
        _ => Err(NodeFailure::NodeUnreachable),
    }
}

pub(super) fn read_manifest(
    url: &str,
    timeout: Duration,
    dialer: &Dialer,
) -> Result<Manifest, String> {
    read_manifest_limited(url, timeout, dialer, MAX_MANIFEST)
}

pub(super) fn read_manifest_limited(
    url: &str,
    timeout: Duration,
    dialer: &Dialer,
    limit: u64,
) -> Result<Manifest, String> {
    if timeout.is_zero() || crate::cmd::is_aborted() {
        return Err("HTTPS manifest request: network budget exhausted".into());
    }
    let mut response = agent(timeout, dialer)
        .get(url)
        .call()
        .map_err(|err| format!("HTTPS manifest request: {err}"))?;
    checked_status(response.status().as_u16())
        .map_err(|failure| format!("HTTPS manifest request: {}", failure.label()))?;
    decode_limited(response.body_mut().as_reader(), limit)
}

pub(super) fn download(url: &str, timeout: Duration, dialer: &Dialer) -> Result<(f64, Option<NetworkIpFamily>), NodeFailure> {
    if timeout.is_zero() || crate::cmd::is_aborted() {
        return Err(NodeFailure::Timeout);
    }
    let start = Instant::now();
    let peer = Arc::new(Mutex::new(None));
    let mut response = agent(timeout, &dialer.recording_peer(peer.clone()))
        .get(url)
        .header("Accept-Encoding", "identity")
        .header("Range", format!("bytes=0-{}", TRANSFER_LIMIT - 1))
        .call()
        .map_err(map_error)?;
    checked_status(response.status().as_u16())?;
    let mut body = response.body_mut().as_reader().take(TRANSFER_LIMIT);
    let mut buffer = [0; 16 * 1024];
    let mut bytes = 0u64;
    loop {
        match body.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => bytes += n as u64,
            Err(err) => {
                let timed_out = matches!(
                    err.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) || start.elapsed() >= timeout;
                if timed_out && bytes > 0 {
                    break;
                }
                return Err(if timed_out {
                    NodeFailure::Timeout
                } else {
                    NodeFailure::NodeUnreachable
                });
            }
        }
    }
    let family = *peer.lock().unwrap();
    Ok((throughput(bytes, start)?, family))
}

pub(super) fn upload(url: &str, timeout: Duration, dialer: &Dialer) -> Result<(f64, Option<NetworkIpFamily>), NodeFailure> {
    if timeout.is_zero() || crate::cmd::is_aborted() {
        return Err(NodeFailure::Timeout);
    }
    const UPLOAD_BYTES: usize = 8 * 1024 * 1024;
    let mut bytes = 0;
    let mut rng = ChaCha8Rng::new(0x5941_4253, 0x4E45_5455);
    let mut buffer = io::repeat(0).take(UPLOAD_BYTES as u64);
    let mut reader = |out: &mut [u8]| -> io::Result<usize> {
        let count = buffer.read(out)?;
        rng.fill_bytes(&mut out[..count]);
        bytes += count as u64;
        Ok(count)
    };
    struct Reader<F>(F);
    impl<F: FnMut(&mut [u8]) -> io::Result<usize>> Read for Reader<F> {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            (self.0)(out)
        }
    }
    let start = Instant::now();
    let peer = Arc::new(Mutex::new(None));
    let response = agent(timeout, &dialer.recording_peer(peer.clone()))
        .post(url)
        .header("Content-Type", "application/octet-stream")
        .header("Content-Length", UPLOAD_BYTES.to_string())
        .send(ureq::SendBody::from_reader(&mut Reader(&mut reader)))
        .map_err(map_error)?;
    checked_status(response.status().as_u16())?;
    if bytes != UPLOAD_BYTES as u64 {
        return Err(NodeFailure::NodeUnreachable);
    }
    let family = *peer.lock().unwrap();
    Ok((throughput(bytes, start)?, family))
}

fn throughput(bytes: u64, start: Instant) -> Result<f64, NodeFailure> {
    if bytes == 0 {
        return Err(NodeFailure::NodeUnreachable);
    }
    Ok(bytes as f64 * 8.0 / start.elapsed().as_secs_f64().max(1e-6) / 1e6)
}
