use super::{http::read_manifest, Dialer};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::net::IpAddr;
use std::time::Duration;
use ureq::http::Uri;

pub(super) const MAX_MANIFEST: u64 = 256 * 1024;
const MAX_NODES: usize = 64;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ManifestSource {
    Inline(Manifest),
    Https(String),
    LoopbackHttp(String),
}

impl ManifestSource {
    pub fn may_use_iperf3(&self) -> bool {
        match self {
            Self::Inline(manifest) => manifest.nodes.iter().any(|node| node.protocol == Protocol::Iperf3),
            Self::Https(_) | Self::LoopbackHttp(_) => true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub version: u32,
    pub nodes: Vec<Node>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub region: String,
    pub provider: String,
    pub protocol: Protocol,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    /// Inclusive upper end of an iperf3 port pool, starting at port.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port_max: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upload_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ipv4: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ipv6: Option<bool>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    Https,
    Http,
    Iperf3,
    TcpRtt,
}

pub(super) fn checked_uri(value: &str, allow_http: bool) -> Result<Uri, String> {
    let uri: Uri = value.parse().map_err(|_| "invalid HTTP URL")?;
    if !(uri.scheme_str() == Some("https") || (allow_http && uri.scheme_str() == Some("http")))
        || uri.host().is_none_or(str::is_empty)
        || uri.authority().is_some_and(|s| s.as_str().contains('@'))
    {
        return Err("expected an absolute HTTP(S) URL without credentials".into());
    }
    Ok(uri)
}

impl Node {
    pub fn endpoint(&self) -> Result<(String, u16), String> {
        if matches!(self.protocol, Protocol::Http | Protocol::Https) {
            let uri = checked_uri(
                self.url.as_deref().ok_or("missing endpoint URL")?,
                self.protocol == Protocol::Http,
            )?;
            let port = uri
                .port_u16()
                .unwrap_or(if uri.scheme_str() == Some("https") {
                    443
                } else {
                    80
                });
            return Ok((
                uri.host()
                    .ok_or("missing endpoint host")?
                    .trim_matches(['[', ']'])
                    .to_owned(),
                port,
            ));
        }
        let host = self.host.as_deref().ok_or("missing endpoint host")?;
        if host.is_empty()
            || host.len() > 253
            || !host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':'))
            || host.starts_with('-')
        {
            return Err("invalid TCP host".into());
        }
        let port = self.port.unwrap_or(if self.protocol == Protocol::Iperf3 {
            5201
        } else {
            443
        });
        if port == 0 {
            return Err("endpoint port must be nonzero".into());
        }
        Ok((host.to_owned(), port))
    }
}

pub(super) fn decode(reader: impl Read) -> Result<Manifest, String> {
    decode_limited(reader, MAX_MANIFEST)
}

pub(super) fn decode_limited(reader: impl Read, limit: u64) -> Result<Manifest, String> {
    let mut bytes = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err(format!("manifest is larger than {} KiB", limit / 1024));
    }
    let m: Manifest =
        serde_json::from_slice(&bytes).map_err(|e| format!("schema/JSON error: {e}"))?;
    if m.version != 1 || m.nodes.is_empty() || m.nodes.len() > MAX_NODES {
        return Err("expected version 1 and 1–64 endpoints".into());
    }
    for (index, node) in m.nodes.iter().enumerate() {
        for label in [&node.region, &node.provider] {
            if label.trim().is_empty() || label.len() > 100 || label.chars().any(char::is_control) {
                return Err(format!(
                    "node {} contains an invalid region/provider label",
                    index + 1
                ));
            }
        }
        let (_, port) = node
            .endpoint()
            .map_err(|e| format!("node {}: {e}", index + 1))?;
        if let Some(max) = node.port_max {
            if node.protocol != Protocol::Iperf3 || node.port.is_none() || max < port {
                return Err(format!(
                    "node {}: port_max requires an iperf3 port and must be at least that port",
                    index + 1
                ));
            }
        }
        if node.ipv4 == Some(false) && node.ipv6 == Some(false) {
            return Err(format!("node {} disables both IP families", index + 1));
        }
        if node.protocol == Protocol::Iperf3 {
            if let Some(url) = &node.url {
                checked_uri(url, false)
                    .map_err(|e| format!("node {} HTTPS fallback: {e}", index + 1))?;
            }
        }
        if let Some(url) = &node.upload_url {
            checked_uri(url, node.protocol == Protocol::Http)
                .map_err(|e| format!("node {} upload: {e}", index + 1))?;
            if !matches!(node.protocol, Protocol::Https | Protocol::Http)
                && !(node.protocol == Protocol::Iperf3 && node.url.is_some())
            {
                return Err(format!(
                    "node {}: upload_url requires an HTTP(S) endpoint",
                    index + 1
                ));
            }
        }
    }
    Ok(m)
}

pub fn validate_manifest_source(
    value: Option<&str>,
    online: bool,
) -> Result<Option<ManifestSource>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.contains("://") {
        if !online {
            return Err("remote manifests require --net or --full".into());
        }
        let uri = checked_uri(value, true)?;
        if uri.scheme_str() == Some("https") {
            return Ok(Some(ManifestSource::Https(value.into())));
        }
        if !uri.host().is_some_and(|host| {
            host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
        }) {
            return Err("HTTP manifest URLs require a literal loopback address".into());
        }
        Ok(Some(ManifestSource::LoopbackHttp(value.into())))
    } else {
        let file =
            std::fs::File::open(value).map_err(|e| format!("could not open local file: {e}"))?;
        decode(file).map(|m| Some(ManifestSource::Inline(m)))
    }
}

pub(super) fn load(
    source: &ManifestSource,
    dialer: &Dialer,
    budget: Duration,
) -> Result<Manifest, String> {
    match source {
        ManifestSource::Inline(m) => Ok(m.clone()),
        ManifestSource::Https(url) | ManifestSource::LoopbackHttp(url) => {
            read_manifest(url, budget.min(Duration::from_secs(5)), dialer)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_pool_requires_an_ordered_iperf3_range_and_keeps_single_port_manifests() {
        let node = serde_json::json!({
            "region": "Local", "provider": "Pool", "protocol": "iperf3",
            "host": "127.0.0.1", "port": 5200, "port_max": 5209
        });
        let parse = |node: &serde_json::Value| {
            decode(
                serde_json::to_vec(&serde_json::json!({"version": 1, "nodes": [node]}))
                    .unwrap()
                    .as_slice(),
            )
        };
        assert_eq!(parse(&node).unwrap().nodes[0].port_max, Some(5209));
        let mut invalid = node.clone();
        invalid["port_max"] = 5199.into();
        assert!(parse(&invalid).unwrap_err().contains("port_max"));
        let mut invalid = node.clone();
        invalid["protocol"] = "tcp_rtt".into();
        assert!(parse(&invalid).unwrap_err().contains("port_max"));
        let mut single = node.clone();
        single.as_object_mut().unwrap().remove("port_max");
        assert!(parse(&single).unwrap().nodes[0].port_max.is_none());
    }

    #[test]
    fn rejects_invalid_local_manifest_and_insecure_remote_manifest() {
        assert!(decode(&b"{oops"[..]).unwrap_err().contains("schema/JSON"));
        assert!(decode(&b"{\"version\":1,\"nodes\":[]}"[..]).is_err());
        assert!(validate_manifest_source(Some("https://example.test/net.json"), false).is_err());
        assert!(validate_manifest_source(Some("http://example.test/net.json"), true).is_err());
        assert!(validate_manifest_source(Some("http://localhost/net.json"), true).is_err());
        assert!(validate_manifest_source(Some("http://admin@127.0.0.1/net.json"), true).is_err());
        assert!(validate_manifest_source(Some("http://127.0.0.1/net.json"), false).is_err());
        for url in ["http://127.0.0.1:54321/net.json", "http://[::1]/net.json"] {
            assert!(matches!(validate_manifest_source(Some(url), true), Ok(Some(ManifestSource::LoopbackHttp(_)))));
        }
    }
}
