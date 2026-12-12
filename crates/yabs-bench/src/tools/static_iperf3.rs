use super::iperf_install::valid_iperf3;
use crate::cmd::{is_aborted, TempDirGuard};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::IpAddr;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::time::{Duration, Instant};
use ureq::http::Uri;
use yabs_core::envelope::ToolProvenance;
use yabs_supplychain::manifest::ComponentManifest;
use yabs_supplychain::verify::{decode_fixed_hex, verify_or_enforce_policy, SupplyChainError};

const MAX_BYTES: u64 = 8 * 1024 * 1024;
const FETCH_TIMEOUT: Duration = Duration::from_secs(12);

pub(super) enum Source {
    Unavailable(&'static str),
    Configured { url: String, sha256: Option<String> },
}

fn machine(arch: &str) -> Option<u16> {
    match arch {
        "x86_64" => Some(62),   // EM_X86_64
        "aarch64" => Some(183), // EM_AARCH64
        _ => None,
    }
}

pub(super) fn source(manifest: Option<&ComponentManifest>) -> Source {
    let arch = std::env::consts::ARCH;
    if !cfg!(target_os = "linux") || machine(arch).is_none() {
        return Source::Unavailable("requires Linux x86_64 or aarch64");
    }

    let sha256 = std::env::var("YABS_IPERF3_SHA256").ok();
    if let Ok(url) = std::env::var("YABS_IPERF3_URL") {
        // A URL override establishes a new source and cannot inherit another artifact's pin.
        return Source::Configured { url, sha256 };
    }
    match manifest.and_then(|manifest| manifest.find("iperf3", arch)) {
        Some(entry) => Source::Configured {
            url: entry.url.clone(),
            sha256: sha256.or_else(|| Some(entry.sha256.clone())),
        },
        None => Source::Unavailable(
            "configure a signed --manifest or YABS_IPERF3_URL and YABS_IPERF3_SHA256",
        ),
    }
}

pub(super) fn fetch(
    url: &str,
    expected_sha256: Option<&str>,
    allow_unverified: bool,
    deadline: Instant,
) -> Result<Option<(String, ToolProvenance, TempDirGuard)>, String> {
    if let Some(expected) = expected_sha256 {
        decode_fixed_hex::<32>(expected, "iperf3 SHA256").map_err(|e| e.to_string())?;
    } else if !allow_unverified {
        return Err(format!(
            "{}; set YABS_IPERF3_SHA256 for a URL override",
            SupplyChainError::UnverifiedBlocked("iperf3".into())
        ));
    }

    let deadline = deadline.min(Instant::now() + FETCH_TIMEOUT);
    if deadline <= Instant::now() || is_aborted() {
        return Err("no remaining download budget".into());
    }
    let guard = TempDirGuard::new("yabs-ng-iperf3").map_err(|e| e.to_string())?;
    let path = guard.path().join("iperf3");
    let downloaded = download(
        url,
        &path,
        deadline.saturating_duration_since(Instant::now()),
    )?;
    if !downloaded {
        return Ok(None);
    }
    let (sha256, verified) =
        verify_or_enforce_policy("iperf3", &path, expected_sha256, allow_unverified)
            .map_err(|e| e.to_string())?;
    let expected_machine = machine(std::env::consts::ARCH).ok_or("unsupported ELF machine")?;
    check_elf(
        &mut File::open(&path).map_err(|e| e.to_string())?,
        expected_machine,
    )?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    let version_timeout = deadline
        .saturating_duration_since(Instant::now())
        .min(Duration::from_secs(1));
    if !valid_iperf3(&path, version_timeout) {
        return Err("iperf3 --version validation failed".into());
    }
    Ok(Some((
        path.to_string_lossy().into_owned(),
        ToolProvenance {
            name: "iperf3".into(),
            source: "fetched-static".into(),
            sha256,
            verified,
        },
        guard,
    )))
}

// Only HTTP responses that say the asset is absent allow the package fallback.
fn download(url: &str, path: &Path, timeout: Duration) -> Result<bool, String> {
    if timeout.is_zero() || is_aborted() {
        return Err("no remaining download budget".into());
    }
    let uri: Uri = url.parse().map_err(|_| "invalid static iperf3 URL")?;
    let host = uri.host().unwrap_or_default();
    let https = uri.scheme_str() == Some("https");
    let loopback_http = uri.scheme_str() == Some("http")
        && host
            .trim_matches(['[', ']'])
            .parse::<IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
    if host.is_empty()
        || url.contains('#')
        || uri
            .authority()
            .is_some_and(|authority| authority.as_str().contains('@'))
        || !(https || loopback_http)
    {
        return Err(
            "static iperf3 URL must use HTTPS (or loopback HTTP) without credentials or fragments"
                .into(),
        );
    }
    let config = ureq::Agent::config_builder()
        .https_only(https)
        .proxy(None)
        .max_redirects(if https { 3 } else { 0 })
        .timeout_global(Some(timeout))
        .timeout_connect(Some(Duration::from_secs(3)))
        .timeout_recv_response(Some(Duration::from_secs(3)))
        .http_status_as_error(false)
        .build();
    let mut response = ureq::Agent::new_with_config(config)
        .get(uri)
        .header("Accept-Encoding", "identity")
        .call()
        .map_err(|_| "static iperf3 HTTP request failed or timed out")?;
    match response.status().as_u16() {
        200 => {}
        404 | 410 => return Ok(false),
        status => return Err(format!("static iperf3 HTTP status {}", status)),
    }
    if response
        .body()
        .content_length()
        .is_some_and(|size| size > MAX_BYTES)
    {
        return Err("static iperf3 exceeds the 8 MiB download limit".into());
    }

    let mut body = response.body_mut().as_reader().take(MAX_BYTES + 1);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| e.to_string())?;
    let mut buffer = [0; 16 * 1024];
    let mut bytes = 0;
    loop {
        if is_aborted() {
            return Err("static iperf3 download interrupted".into());
        }
        let count = body
            .read(&mut buffer)
            .map_err(|_| "static iperf3 download body failed or timed out")?;
        if count == 0 {
            return Ok(true);
        }
        bytes += count as u64;
        if bytes > MAX_BYTES {
            return Err("static iperf3 exceeds the 8 MiB download limit".into());
        }
        file.write_all(&buffer[..count])
            .map_err(|e| e.to_string())?;
    }
}

fn check_elf(file: &mut (impl Read + Seek), expected_machine: u16) -> Result<(), &'static str> {
    let invalid = "expected a static Linux ELF64 executable for the current architecture";
    let length = file.seek(SeekFrom::End(0)).map_err(|_| invalid)?;
    file.rewind().map_err(|_| invalid)?;
    let mut header = [0; 64];
    file.read_exact(&mut header).map_err(|_| invalid)?;
    let word = |offset| u16::from_le_bytes(header[offset..offset + 2].try_into().unwrap());
    let wide = |offset| u64::from_le_bytes(header[offset..offset + 8].try_into().unwrap());
    let offset = wide(32);
    let entries = u64::from(word(56));
    if !header.starts_with(b"\x7fELF\x02\x01\x01")
        || !matches!(word(16), 2 | 3) // ET_EXEC or position-independent executable
        || word(18) != expected_machine
        || wide(24) == 0 // e_entry
        || word(52) != 64
        || word(54) != 56
        || entries == 0
        || offset < 64
        || offset.saturating_add(entries * 56) > length
    {
        return Err(invalid);
    }

    file.seek(SeekFrom::Start(offset)).map_err(|_| invalid)?;
    let mut found_load = false;
    for _ in 0..entries {
        let mut program = [0; 56];
        file.read_exact(&mut program).map_err(|_| invalid)?;
        match u32::from_le_bytes(program[..4].try_into().unwrap()) {
            1 => found_load = true, // PT_LOAD
            2 | 3 => return Err("static iperf3 ELF contains a dynamic segment or interpreter"),
            _ => {}
        }
    }
    found_load.then_some(()).ok_or(invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn checks_elf_machine_and_rejects_dynamic_or_truncated_program_headers() {
        let mut elf = [0; 120];
        elf[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        elf[16] = 2; // ET_EXEC
        elf[18] = 62; // EM_X86_64
        elf[24] = 1; // entry address
        elf[32] = 64; // program header offset
        elf[52] = 64; // ELF header size
        elf[54] = 56; // program header size
        elf[56] = 1; // program header count
        elf[64] = 1; // PT_LOAD
        assert!(check_elf(&mut Cursor::new(elf), 62).is_ok());
        assert!(check_elf(&mut Cursor::new(elf), 183).is_err());
        assert!(check_elf(&mut Cursor::new(&elf[..119]), 62).is_err());
        assert!(check_elf(&mut Cursor::new(b"#!/bin/sh\n"), 62).is_err());
        for kind in [2, 3] {
            // PT_DYNAMIC, PT_INTERP
            elf[64] = kind;
            assert!(check_elf(&mut Cursor::new(elf), 62)
                .unwrap_err()
                .contains("dynamic segment or interpreter"));
        }
    }
}
