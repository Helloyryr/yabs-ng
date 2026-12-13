use super::{catalog, http, manifest, time_left, Dialer, Node, Protocol};
use std::net::IpAddr;
use std::time::{Duration, Instant};
use yabs_core::bench_model::NetworkManifestSource;

pub const DEFAULT_REMOTE_MANIFEST_URL: &str =
    "https://raw.githubusercontent.com/Helloyryr/yabs-ng/mirrors-data/mirrors-v1.json";
const MAX_BYTES: u64 = 64 * 1024;
pub(super) const TIMEOUT: Duration = Duration::from_millis(1500);

pub(super) fn select(
    url: Option<&str>,
    reduced: bool,
    dialer: &Dialer,
    deadline: Instant,
) -> (Vec<Node>, NetworkManifestSource) {
    if let Some(nodes) = url.and_then(|url| fetch(url, dialer, deadline)) {
        let omitted = reduced.then(|| catalog::core_regions().last()).flatten();
        return (
            nodes
                .into_iter()
                .filter(|node| Some(node.region.as_str()) != omitted)
                .collect(),
            NetworkManifestSource::Remote,
        );
    }
    (
        catalog::regional_sources(reduced),
        NetworkManifestSource::Builtin,
    )
}

fn fetch(url: &str, dialer: &Dialer, deadline: Instant) -> Option<Vec<Node>> {
    let dialer = manifest_dialer(url, dialer)?;
    let timeout = time_left(deadline).min(TIMEOUT);
    let manifest = http::read_manifest_limited(url, timeout, &dialer, MAX_BYTES).ok()?;
    validate(&manifest).then_some(manifest.nodes)
}

fn manifest_dialer(url: &str, dialer: &Dialer) -> Option<Dialer> {
    let uri = manifest::checked_uri(url, true).ok()?;
    let host = uri.host()?.trim_matches(['[', ']']);
    let explicit_port = uri.authority()?.as_str().get(uri.host()?.len()..)?;
    if !explicit_port.is_empty() && uri.port_u16().is_none_or(|port| port == 0) {
        return None;
    }
    let literal = host.parse::<IpAddr>().ok();
    match uri.scheme_str() {
        Some("http") if literal.is_some_and(|ip| ip.is_loopback()) => Some(dialer.clone()),
        Some("https") if literal.map_or_else(|| public_hostname(host), is_public_ip) => {
            Some(dialer.public_only())
        }
        _ => None,
    }
}

fn validate(manifest: &manifest::Manifest) -> bool {
    let mut all = catalog::core_regions()
        .map(|region| (region, 0usize))
        .collect::<Vec<_>>();
    let mut unique = std::collections::HashSet::new();
    for node in &manifest.nodes {
        let Some((_, count)) = all.iter_mut().find(|(region, _)| *region == node.region) else {
            return false;
        };
        let Ok((host, port)) = node.endpoint() else {
            return false;
        };
        *count += 1;
        if node.protocol != Protocol::Iperf3
            || node.url.is_some()
            || node.upload_url.is_some()
            || !public_hostname(&host)
            || *count > super::region::MAX_MIRRORS
            || !unique.insert((
                node.region.as_str(),
                host.trim_end_matches('.').to_ascii_lowercase(),
                port,
            ))
        {
            return false;
        }
    }
    all.iter().all(|(_, count)| *count > 0)
}

fn public_hostname(host: &str) -> bool {
    let host = host.strip_suffix('.').unwrap_or(host);
    let Some((domain, tld)) = host.rsplit_once('.') else {
        return false;
    };
    host.len() <= 253
        && host.parse::<IpAddr>().is_err()
        && !["localhost", "local", "internal", "lan"]
            .iter()
            .any(|suffix| tld.eq_ignore_ascii_case(suffix))
        && !(tld.eq_ignore_ascii_case("arpa")
            && domain
                .rsplit('.')
                .next()
                .is_some_and(|label| label.eq_ignore_ascii_case("home")))
        && tld.bytes().any(|byte| byte.is_ascii_alphabetic())
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

pub(super) fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !ip.is_private()
                && !ip.is_loopback()
                && !ip.is_link_local()
                && !ip.is_documentation()
                && !ip.is_broadcast()
                && !matches!(
                    (a, b, c),
                    (0 | 224..=255, _, _)
                        | (100, 64..=127, _)
                        | (192, 0, 0)
                        | (192, 88, 99)
                        | (198, 18 | 19, _)
                )
        }
        IpAddr::V6(ip) => {
            let [a, b, ..] = ip.segments();
            // Restrict to global unicast. Exclude special-purpose, documentation
            // and 6to4 ranges. IPv4-mapped and translation prefixes are outside it.
            (0x2000..0x4000).contains(&a)
                && !(a == 0x2001 && (b < 0x200 || b == 0x0db8))
                && !matches!(a, 0x2002 | 0x3fff)
        }
    }
}

#[cfg(test)]
#[path = "remote_tests.rs"]
mod tests;
