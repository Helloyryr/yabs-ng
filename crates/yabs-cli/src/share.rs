use flate2::{write::GzEncoder, Compression};
use serde::{Deserialize, Serialize};
use std::io::{self, Write};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use ureq::http::Uri;
use yabs_bench::net::{bounded_http_agent, IpFamily};
use yabs_core::bench_model::ReportV1;
use yabs_core::envelope::IsolationMode;
use yabs_core::metric::Metric;
use yabs_privacy::redact::redact_full_report;
use yabs_report::style::MAX_RENDER_WIDTH;
use yabs_report::terminal::{render_terminal_view, RenderOptions, TerminalSnapshot};

const DEFAULT_ORIGIN: &str = "https://yabs-ng.vps-craft.com";
const UPLOAD_PATH: &str = "/api/v1/reports";
pub(crate) const MAX_WAIT: Duration = Duration::from_secs(6);
const MAX_JSON: usize = 384 * 1024;
const MAX_GZIP: usize = 160 * 1024;
const RESPONSE_LIMIT: u64 = 8192;

pub(crate) enum ShareMode {
    Skip(&'static str),
    Upload(String),
}

impl ShareMode {
    pub fn from_run(
        offline: bool,
        network_enabled: bool,
        no_upload: bool,
        endpoint: Option<String>,
    ) -> Self {
        if offline {
            Self::Skip("skipped (--offline)")
        } else if no_upload {
            Self::Skip("skipped (--no-upload)")
        } else if std::env::var("YABS_NO_UPLOAD").as_deref() == Ok("1") {
            Self::Skip("skipped (YABS_NO_UPLOAD=1)")
        } else if std::env::var("YABS_SHARE").as_deref() == Ok("0") {
            Self::Skip("skipped (YABS_SHARE=0)")
        } else if !network_enabled {
            Self::Skip("skipped (offline mode)")
        } else {
            Self::Upload(
                endpoint
                    .or_else(|| std::env::var("YABS_SHARE_ENDPOINT").ok())
                    .unwrap_or_else(|| DEFAULT_ORIGIN.into()),
            )
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct ShareRequest {
    pub endpoint: String,
    pub report: ReportV1,
    pub cwd: PathBuf,
    pub disk_directory: PathBuf,
    pub options: RenderOptions,
    pub family: IpFamily,
}

#[derive(Serialize, Deserialize)]
pub(crate) enum ShareResult {
    Created {
        url: String,
        delete_token: Option<String>,
    },
    Disabled(Option<String>),
    RateLimited,
    Unavailable(String),
}

impl ShareResult {
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self::Unavailable(reason.into())
    }

    pub fn message(&self) -> String {
        match self {
            Self::Created { url, .. } => url.clone(),
            Self::Disabled(Some(reason)) => format!("disabled by server ({reason})"),
            Self::Disabled(None) => "disabled by server".into(),
            Self::RateLimited => "unavailable (rate limited, HTTP 429)".into(),
            Self::Unavailable(reason) => format!("unavailable ({reason})"),
        }
    }
}

#[derive(Serialize)]
struct Payload<'a> {
    report: &'a ReportV1,
    terminal_view: TerminalSnapshot,
}

#[derive(Deserialize)]
struct Created {
    id: String,
    url: String,
    delete_token: Option<String>,
}

#[derive(Deserialize)]
struct Disabled {
    error: String,
    reason: Option<String>,
}

/// Redact the structured identity and any copies of known local identifiers
/// in free-text fields such as preflight notes or a user-provided node host.
fn redacted_copy(mut report: ReportV1, directories: &[&Path]) -> ReportV1 {
    let host = &report.system.host;
    let hostname = host.hostname.to_ascii_lowercase();
    let mut sensitive: Vec<String> = [
        host.primary_ip.as_deref(),
        host.secondary_ip.as_deref(),
        host.product_uuid.as_deref(),
        host.bios_serial.as_deref(),
    ]
    .into_iter()
    .flatten()
    .filter(|value| !value.is_empty())
    .map(str::to_ascii_lowercase)
    .collect();
    sensitive.extend(directories.iter().filter_map(|path| {
        path.to_str()
            .filter(|value| value.len() > 1)
            .map(str::to_ascii_lowercase)
    }));
    let scrub = |text: &mut String| scrub_text(text, &hostname, &sensitive);
    redact_full_report(&mut report);

    let host = &mut report.system.host;
    host.primary_ip = host.primary_ip.take().map(|_| "[REDACTED_IP]".into());
    host.secondary_ip = host.secondary_ip.take().map(|_| "[REDACTED_IP]".into());

    // Scrub free text that can carry local identifiers. Public labels and
    // benchmark descriptions can legitimately contain the same words.
    let system = &mut report.system;
    let verdict = &mut report.verdict;
    for text in [
        system.cgroup_v2_path.as_mut(),
        system
            .virt
            .layers
            .as_mut()
            .and_then(|layers| layers.additional_cloud.as_mut()),
        report.cpu.result_url.as_mut(),
        report
            .memory
            .as_mut()
            .and_then(|memory| memory.skipped_reason.as_mut()),
        report.disk.skipped_reason.as_mut(),
        report.disk.engine_fallback_reason.as_mut(),
        report.network.note.as_mut(),
    ]
    .into_iter()
    .flatten()
    {
        scrub(text);
    }
    match &mut report.envelope.isolation_mode {
        IsolationMode::SharedLightweight { reason }
        | IsolationMode::SharedCoreBestEffort { reason } => scrub(reason),
        _ => {}
    }
    for text in report
        .preflight
        .notes
        .iter_mut()
        .chain(system.virt.oversell_signals.iter_mut())
        .chain(&mut verdict.warnings)
        .chain(&mut verdict.watches)
        .chain(&mut verdict.notes)
    {
        scrub(text);
    }
    for node in &mut report.network.nodes {
        scrub(&mut node.host);
    }
    if let Some(stack) = &mut report.network.local_stack {
        if let Metric::Measured(interfaces) = &mut stack.active_mtu {
            for iface in interfaces {
                scrub(&mut iface.interface);
            }
        }
    }
    report
}

fn scrub_text(text: &mut String, hostname: &str, sensitive: &[String]) {
    let folded = text.to_ascii_lowercase();
    let identifier_char = |ch: char| ch.is_alphanumeric() || matches!(ch, '.' | ':' | '-' | '_');
    let mut parts = String::new();
    let mut offset = 0;
    while let Some((start, len)) = std::iter::once((hostname, true))
        .chain(
            sensitive
                .iter()
                .map(|value| (value.as_str(), value.len() < 4)),
        )
        .filter(|(needle, _)| !needle.is_empty())
        .filter_map(|(needle, needs_boundary)| {
            folded[offset..]
                .match_indices(needle)
                .find_map(|(relative, _)| {
                    let start = offset + relative;
                    let end = start + needle.len();
                    let matches = !needs_boundary
                        || (!folded[..start].ends_with(identifier_char)
                            && !folded[end..].starts_with(identifier_char));
                    matches.then_some((start, needle.len()))
                })
        })
        .min_by_key(|(start, len)| (*start, std::cmp::Reverse(*len)))
    {
        parts.push_str(&text[offset..start]);
        parts.push_str("[REDACTED]");
        offset = start + len;
    }
    if offset != 0 {
        parts.push_str(&text[offset..]);
        *text = parts;
    }
}

fn safe_uri(input: &str) -> Option<Uri> {
    if input.contains(['#', '?', '@']) {
        return None;
    }
    let uri: Uri = input.parse().ok()?;
    let host = uri.host()?;
    match uri.scheme_str()? {
        "https" => Some(uri),
        "http"
            if host
                .trim_matches(['[', ']'])
                .parse::<IpAddr>()
                .is_ok_and(|ip| ip.is_loopback()) =>
        {
            Some(uri)
        }
        _ => None,
    }
}

fn upload_uri(input: &str) -> Option<Uri> {
    let uri = safe_uri(input)?;
    match uri.path().trim_end_matches('/') {
        "" | UPLOAD_PATH => format!("{}://{}{UPLOAD_PATH}", uri.scheme_str()?, uri.authority()?)
            .parse()
            .ok(),
        _ => None,
    }
}

fn created_result(created: Created, endpoint: &Uri) -> Option<ShareResult> {
    let url = safe_uri(&created.url)?;
    let same_origin = url.scheme() == endpoint.scheme() && url.authority() == endpoint.authority();
    // The production Worker returns its canonical URL even when addressed
    // through a loopback test or preview handler.
    let canonical = created.url.starts_with(&format!("{DEFAULT_ORIGIN}/"));
    if !(same_origin || canonical)
        || created.id.len() != 11
        || !created.id.bytes().all(|byte| byte.is_ascii_alphanumeric())
        || url.path() != format!("/s/{}", created.id)
    {
        return None;
    }
    let delete_token = created.delete_token.filter(|token| {
        token.len() == 43
            && token
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    });
    Some(ShareResult::Created {
        url: created.url,
        delete_token,
    })
}

fn clean_reason(reason: String) -> Option<String> {
    let text: String = reason
        .chars()
        .filter(|ch| {
            !ch.is_control() && !matches!(ch, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(160)
        .collect();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn prepare_payload(report: &ReportV1, options: RenderOptions) -> Result<Vec<u8>, &'static str> {
    if !report.envelope.redacted {
        return Err("report must be redacted");
    }
    let terminal_view = render_terminal_view(
        report,
        RenderOptions {
            width: MAX_RENDER_WIDTH,
            color: true,
            ascii: false,
            view: options.view,
        },
    );
    let json = serde_json::to_vec(&Payload {
        report,
        terminal_view,
    })
    .map_err(|_| "could not encode report")?;
    if json.len() > MAX_JSON {
        return Err("report exceeds 384 KiB");
    }
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    encoder
        .write_all(&json)
        .map_err(|_| "could not compress report")?;
    let gzip = encoder.finish().map_err(|_| "could not compress report")?;
    if gzip.len() > MAX_GZIP {
        return Err("compressed report exceeds 160 KiB");
    }
    Ok(gzip)
}

pub(crate) fn upload(request: ShareRequest, allotted: Duration) -> ShareResult {
    let start = Instant::now();
    let Some(endpoint) = upload_uri(&request.endpoint) else {
        return ShareResult::unavailable("invalid share endpoint; use HTTPS or loopback HTTP");
    };
    let report = redacted_copy(request.report, &[&request.cwd, &request.disk_directory]);
    let gzip = match prepare_payload(&report, request.options) {
        Ok(gzip) => gzip,
        Err(reason) => return ShareResult::unavailable(reason),
    };
    let timeout = allotted.saturating_sub(start.elapsed());
    if timeout.is_zero() {
        return ShareResult::unavailable("upload timed out");
    }
    let mut response = match bounded_http_agent(timeout, request.family)
        .post(&endpoint)
        .header("Content-Type", "application/json")
        .header("Content-Encoding", "gzip")
        .header("Accept", "application/json")
        .header("Accept-Encoding", "identity")
        .send(&gzip[..])
    {
        Ok(response) => response,
        Err(error) => return ShareResult::unavailable(transport_reason(&error)),
    };
    let status = response.status().as_u16();
    if !matches!(status, 201 | 503) {
        return if status == 429 {
            ShareResult::RateLimited
        } else {
            ShareResult::unavailable(format!("HTTP {status}"))
        };
    }
    let bytes = match response
        .body_mut()
        .with_config()
        .limit(RESPONSE_LIMIT)
        .read_to_vec()
    {
        Ok(bytes) => bytes,
        Err(error) => return ShareResult::unavailable(transport_reason(&error)),
    };
    if status == 201 {
        return serde_json::from_slice(&bytes)
            .ok()
            .and_then(|created| created_result(created, &endpoint))
            .unwrap_or_else(|| ShareResult::unavailable("invalid share response"));
    }
    match serde_json::from_slice::<Disabled>(&bytes) {
        Ok(disabled) if disabled.error == "upload_disabled" => {
            ShareResult::Disabled(disabled.reason.and_then(clean_reason))
        }
        _ => ShareResult::unavailable("HTTP 503"),
    }
}

fn transport_reason(error: &ureq::Error) -> &'static str {
    match error {
        ureq::Error::Timeout(_) => "upload timed out",
        ureq::Error::Io(error) => match error.kind() {
            io::ErrorKind::ConnectionRefused => "connection refused",
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => "upload timed out",
            _ => "network request failed",
        },
        ureq::Error::HostNotFound => "host not found",
        _ => "upload request failed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::GzDecoder;
    use yabs_report::terminal::TerminalView;

    #[test]
    fn gzip_and_all_terminal_fields_are_built_from_the_redacted_copy() {
        let mut report: ReportV1 =
            serde_json::from_str(include_str!("../../../schema/fixtures/linux-kvm.json")).unwrap();
        let hostname = "private-host.internal";
        let ip = "203.0.113.234";
        let ipv6 = "2001:db8:fd12:abcd::6789";
        let uuid = "12345678-abcd-abcd-abcd-0123456789ab";
        let serial = "private-machine-serial";
        let path = "/home/private/workloads";
        report.envelope.redacted = false;
        let host = &mut report.system.host;
        host.hostname = hostname.into();
        host.primary_ip = Some(ip.into());
        host.secondary_ip = Some(ipv6.into());
        host.product_uuid = Some(uuid.into());
        host.bios_serial = Some(serial.into());
        report.preflight.notes.push(format!(
            "{hostname} peer_{ip} [{ipv6}] id_{}_backup serial_{serial}_backup {path}/report.json",
            uuid.to_uppercase()
        ));

        let options = RenderOptions {
            view: TerminalView::Audit,
            color: true,
            ..RenderOptions::plain_default()
        };
        assert!(prepare_payload(&report, options).is_err());
        let shared = redacted_copy(report.clone(), &[Path::new(path)]);
        let gzip = prepare_payload(&shared, options).unwrap();
        let body: serde_json::Value =
            serde_json::from_reader(GzDecoder::new(gzip.as_slice())).unwrap();
        assert_eq!(body["report"]["envelope"]["redacted"], true);
        assert_eq!(body["terminal_view"]["version"], 1);
        assert_eq!(body["terminal_view"]["width"], 88);
        assert_eq!(
            body["report"]["system"]["host"]["primary_ip"],
            "[REDACTED_IP]"
        );
        let bytes = body.to_string().to_ascii_lowercase();
        for sensitive in [hostname, ip, ipv6, uuid, serial, path] {
            assert!(
                !bytes.contains(sensitive),
                "shared report contains {sensitive}"
            );
        }
        assert_eq!(report.system.host.hostname, hostname);
        assert_eq!(report.system.host.bios_serial.as_deref(), Some(serial));
        assert!(!report.envelope.redacted);
    }

    #[test]
    fn common_hostnames_preserve_public_labels_and_match_only_whole_identifiers() {
        for hostname in ["ubuntu", "epyc", "tokyo"] {
            let mut report: ReportV1 =
                serde_json::from_str(include_str!("../../../schema/fixtures/linux-kvm.json"))
                    .unwrap();
            report.system.host.hostname = hostname.into();
            report.system.distro = format!("{hostname} LTS");
            report.system.kernel_release = format!("Linux {hostname} release");
            report.envelope.kernel_release = report.system.kernel_release.clone();
            report.system.cpu.model_name = format!("AMD {hostname} server CPU");
            report.system.cpu.mitigations_summary = format!("Mitigations for {hostname}");
            report.system.virt.hypervisor = format!("{hostname} hypervisor");
            report.verdict.final_title = format!("Suitable for {hostname}");
            report.verdict.recommended_uses = format!("Builds on {hostname}");
            for score in [
                &mut report.verdict.scorecard.cpu,
                &mut report.verdict.scorecard.memory,
                &mut report.verdict.scorecard.disk,
                &mut report.verdict.scorecard.network,
            ] {
                score.detail = format!("Measured on {hostname}");
            }
            report.network.nodes = vec![yabs_core::bench_model::NetworkNodeProbe {
                host: hostname.into(),
                region: format!("{hostname} region"),
                provider: format!("{hostname} provider"),
                ..Default::default()
            }];
            let uppercase = hostname.to_ascii_uppercase();
            report.preflight.notes.push(format!(
                "host ({uppercase}), keep {hostname}123, edge-{hostname}, edge_{hostname}, {hostname}.example"
            ));
            let before = serde_json::to_value(&report).unwrap();
            let shared = redacted_copy(report, &[]);
            assert_eq!(shared.system.host.hostname, "[REDACTED_HOST]");
            assert_eq!(shared.network.nodes[0].host, "[REDACTED]");
            assert_eq!(
                shared.preflight.notes.last().unwrap(),
                &format!(
                    "host ([REDACTED]), keep {hostname}123, edge-{hostname}, edge_{hostname}, {hostname}.example"
                ),
            );
            let after = serde_json::to_value(&shared).unwrap();
            for field in [
                "/system/distro",
                "/system/kernel_release",
                "/envelope/kernel_release",
                "/system/cpu/model_name",
                "/system/cpu/mitigations_summary",
                "/system/virt/hypervisor",
                "/verdict/final_title",
                "/verdict/recommended_uses",
                "/verdict/scorecard/cpu/detail",
                "/verdict/scorecard/memory/detail",
                "/verdict/scorecard/disk/detail",
                "/verdict/scorecard/network/detail",
                "/network/nodes/0/region",
                "/network/nodes/0/provider",
            ] {
                assert_eq!(
                    after.pointer(field).unwrap(),
                    before.pointer(field).unwrap(),
                    "{hostname}: {field}"
                );
            }
        }
    }

    #[test]
    fn web_snapshot_is_colored_unicode_with_the_selected_view() {
        let report: ReportV1 =
            serde_json::from_str(include_str!("../../../schema/fixtures/linux-kvm.json")).unwrap();
        let report = redacted_copy(report, &[]);
        let options = RenderOptions {
            width: 50,
            color: false,
            ascii: true,
            view: TerminalView::Audit,
        };
        let gzip = prepare_payload(&report, options).unwrap();
        let body: serde_json::Value =
            serde_json::from_reader(GzDecoder::new(gzip.as_slice())).unwrap();
        let view = &body["terminal_view"];
        assert_eq!(view["width"], 88);
        for field in ["header_ansi", "verdict_ansi", "full_ansi"] {
            let ansi = view[field].as_str().unwrap();
            assert!(ansi.contains("\x1b["), "{field} lost SGR");
            assert!(!ansi.is_ascii(), "{field} lost Unicode layout");
        }
        assert!(view["verdict_ansi"]
            .as_str()
            .unwrap()
            .contains("FINAL VERDICT"));

        let local = yabs_report::terminal::render_terminal_with_options(&report, &[], options);
        assert!(local.is_ascii() && !local.contains('\x1b'));
        assert!(local.lines().all(|line| line.len() <= options.width));
    }

    #[test]
    fn short_identity_does_not_rewrite_schema_or_measurement_text() {
        let mut report: ReportV1 =
            serde_json::from_str(include_str!("../../../schema/fixtures/linux-kvm.json")).unwrap();
        report.system.host.bios_serial = Some("1".into());
        report.preflight.notes.push("42.1 ms; serial=1".into());
        let timestamp = report.envelope.timestamp_utc.clone();
        let version = report.schema_version.clone();
        let shared = redacted_copy(report, &[]);
        assert_eq!(shared.schema_version, version);
        assert_eq!(shared.envelope.timestamp_utc, timestamp);
        assert_eq!(
            shared.preflight.notes.last().unwrap(),
            "42.1 ms; serial=[REDACTED]"
        );
    }

    #[test]
    fn endpoint_allows_https_and_numeric_loopback_only() {
        for endpoint in [
            DEFAULT_ORIGIN,
            "https://example.com/api/v1/reports",
            "http://127.0.0.1:4000/",
            "http://[::1]:4000",
        ] {
            assert_eq!(upload_uri(endpoint).unwrap().path(), UPLOAD_PATH);
        }
        for invalid in [
            "http://example.com",
            "http://localhost:4000",
            "http://0.0.0.0:4000",
            "https://user@example.com",
            "https://example.com/upload",
            "https://example.com/?next=/",
            "https://example.com/#local",
            "file:///tmp/share",
        ] {
            assert!(upload_uri(invalid).is_none(), "{invalid}");
        }
    }
}
