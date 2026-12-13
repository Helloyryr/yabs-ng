use crate::cmd::{
    download_file, extract_tar_gz, run_with_timeout, run_with_timeout_streaming, which_program,
    TempDirGuard,
};
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use yabs_core::bench_model::CpuBenchResult;
use yabs_core::envelope::{IsolationMode, ToolProvenance};
use yabs_core::model::SystemFingerprint;
use yabs_supplychain::manifest::ComponentManifest;
use yabs_supplychain::verify::{compute_file_sha256, verify_or_enforce_policy};
use yabs_telemetry::sampler::{start_isolated_sampler, SamplerConfig};
use yabs_telemetry::stats::TelemetryReport;

const GB6_VERSION: &str = "6.7.2";
const GB7_VERSION: &str = "7.1.0";
const MIN_GB_TOTAL_MEM_BYTES: u64 = 1_100 * 1024 * 1024;

pub struct GeekbenchConfig<'a> {
    pub major_version: u8,
    pub allow_upload: bool,
    pub license_file: Option<PathBuf>,
    pub expected_sha256: Option<String>,
    pub allow_unverified: bool,
    pub timeout_secs: u64,
    pub show_progress: bool,
    pub manifest: Option<&'a ComponentManifest>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedGeekbench {
    pub single_core: f64,
    pub multi_core: f64,
    pub result_url: Option<String>,
}

pub fn geekbench_download_spec(major: u8, arch: &str) -> Result<(&'static str, String), String> {
    download_spec_for(major, arch, std::env::consts::OS)
}

fn download_spec_for(major: u8, arch: &str, os: &str) -> Result<(&'static str, String), String> {
    let (ver, bin_name) = match major {
        6 => (GB6_VERSION, "geekbench6"),
        7 => (GB7_VERSION, "geekbench7"),
        other => {
            return Err(format!(
                "unsupported Geekbench version '{other}' (use 6 or 7)"
            ))
        }
    };
    if major == 6 && os == "macos" {
        return Ok((
            bin_name,
            format!("https://geekbench-cdn.b-cdn.net/Geekbench-{ver}-Mac.zip"),
        ));
    }
    let suffix = match arch {
        "x86_64" => "Linux",
        "aarch64" => "LinuxARMPreview",
        "riscv64" => "LinuxRISCVPreview",
        other => {
            return Err(format!(
                "Geekbench {major} has no Linux prebuilt for architecture '{other}'"
            ))
        }
    };
    let cdn = if major == 6 {
        "geekbench-cdn.b-cdn.net"
    } else {
        "cdn.geekbench.com"
    };
    Ok((
        bin_name,
        format!("https://{cdn}/Geekbench-{ver}-{suffix}.tar.gz"),
    ))
}

fn official_sha256(url: &str) -> Option<&'static str> {
    let filename = url.strip_prefix("https://geekbench-cdn.b-cdn.net/")?;
    include_str!("geekbench6.sha256").lines().find_map(|line| {
        let (sha, name) = line.split_once("  ")?;
        (name == filename).then_some(sha)
    })
}

// A custom manifest may still point to a tarball on macOS.
fn is_zip(path: &std::path::Path) -> Result<bool, String> {
    use std::io::Read;
    let mut magic = [0; 4];
    fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut magic))
        .map_err(|e| format!("failed to read Geekbench archive: {e}"))?;
    Ok(&magic == b"PK\x03\x04")
}

fn public_cpu_url(token: &str) -> bool {
    let Some(path) = token.strip_prefix("https://browser.geekbench.com/") else {
        return false;
    };
    let Some(id) = path
        .strip_prefix("v6/cpu/")
        .or_else(|| path.strip_prefix("v7/cpu/"))
    else {
        return false;
    };
    let id = id.strip_suffix('/').unwrap_or(id);
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())
}

pub fn parse_geekbench_stdout(stdout: &str) -> Result<ParsedGeekbench, String> {
    let mut single = None;
    let mut multi = None;
    // Tryout also prints a private claim link. Only retain public CPU results.
    let url = stdout
        .split_whitespace()
        .find(|token| public_cpu_url(token))
        .map(str::to_owned);

    for line in stdout.lines() {
        let trimmed = line.trim();
        let (slot, rest) = if let Some(rest) = trimmed.strip_prefix("Single-Core Score") {
            (&mut single, rest)
        } else if let Some(rest) = trimmed.strip_prefix("Multi-Core Score") {
            (&mut multi, rest)
        } else {
            continue;
        };
        let rest = rest.trim_start().strip_prefix(':').unwrap_or(rest);
        let value = rest.trim();
        if !rest.starts_with(char::is_whitespace)
            || value.is_empty()
            || !value.bytes().all(|b| b.is_ascii_digit())
        {
            continue;
        }
        let points = value
            .parse::<u64>()
            .map_err(|_| "invalid Geekbench score")?;
        if points == 0 || slot.replace(points as f64).is_some() {
            return Err("invalid or duplicate Geekbench score".into());
        }
    }

    match (single, multi) {
        (Some(sc), Some(mc)) => Ok(ParsedGeekbench {
            single_core: sc,
            multi_core: mc,
            result_url: url,
        }),
        _ => Err(format!(
            "missing Single-Core/Multi-Core scores in Geekbench stdout{}",
            url.map(|link| format!(" (result: {link})"))
                .unwrap_or_default()
        )),
    }
}

fn benchmark_flag(major: u8, licensed: bool, upload: bool) -> &'static str {
    if !upload {
        "--no-upload"
    } else if major == 6 && !licensed {
        // 6.7.2 Tryout uploads automatically. Only Pro exposes upload controls.
        "--cpu"
    } else {
        "--upload"
    }
}

fn emit_progress(enabled: bool, msg: &str) {
    if enabled {
        eprint!("\r\x1b[2K[yabs-ng] {msg}");
        let _ = io::stderr().flush();
    }
}

fn truncate_stage(raw: &str, max_chars: usize) -> String {
    let clean = raw.trim();
    if clean.is_empty() {
        return "Running workloads...".to_string();
    }
    let count = clean.chars().count();
    if count <= max_chars {
        clean.to_string()
    } else {
        let head: String = clean.chars().take(max_chars.saturating_sub(3)).collect();
        format!("{head}...")
    }
}

pub fn run_geekbench_with_telemetry(
    cfg: &GeekbenchConfig<'_>,
    fp: &SystemFingerprint,
    isolation: &IsolationMode,
) -> Result<(CpuBenchResult, TelemetryReport, ToolProvenance), String> {
    if cfg.license_file.is_none() && !cfg.allow_upload {
        return Err(
            "Privacy-by-Design gate: unlicensed Geekbench Tryout requires uploading results to browser.geekbench.com (--no-upload is a Geekbench Pro feature). Pass `--upload` to explicitly consent, or pass `--gb-license <file>` for offline local scoring."
                .to_string(),
        );
    }

    let mem_plus_swap = fp
        .memory
        .effective_available_bytes
        .unwrap_or_default()
        .saturating_add(fp.memory.swap_total_bytes);
    if mem_plus_swap > 0 && mem_plus_swap < MIN_GB_TOTAL_MEM_BYTES {
        return Err(format!(
            "Preflight OOM guard: available RAM + swap ({} MiB) is below 1100 MiB required by Geekbench {}. Add swap or run the built-in native benchmark instead.",
            mem_plus_swap / (1024 * 1024),
            cfg.major_version
        ));
    }

    let (bin_name, default_url) = geekbench_download_spec(cfg.major_version, &fp.arch)?;
    let mut _guard: Option<TempDirGuard> = None;

    let (gb_bin_path, provenance) = if let Some(local) = which_program(bin_name) {
        let sha = compute_file_sha256(&local).unwrap_or_else(|_| "unavailable".to_string());
        (
            local,
            ToolProvenance {
                name: bin_name.to_string(),
                source: "local-path".to_string(),
                sha256: sha,
                verified: true,
            },
        )
    } else {
        let guard = TempDirGuard::new("yabs-ng-gb").map_err(|e| e.to_string())?;
        let manifest_entry = cfg.manifest.and_then(|m| m.find(bin_name, &fp.arch));
        let url = manifest_entry
            .map(|e| e.url.as_str())
            .unwrap_or(&default_url);
        let expected_sha = cfg
            .expected_sha256
            .as_deref()
            .or_else(|| manifest_entry.map(|e| e.sha256.as_str()))
            .or_else(|| official_sha256(url));

        emit_progress(
            cfg.show_progress,
            &format!(
                "[2/4] Downloading Geekbench {} archive...",
                cfg.major_version
            ),
        );
        let archive = guard.path().join("geekbench.archive");
        download_file(url, &archive, 240)?;

        emit_progress(
            cfg.show_progress,
            &format!(
                "[2/4] Verifying & extracting Geekbench {}...",
                cfg.major_version
            ),
        );
        let (archive_sha, verified) =
            verify_or_enforce_policy(bin_name, &archive, expected_sha, cfg.allow_unverified)
                .map_err(|e| e.to_string())?;

        let extract_dir = guard.path().join("bin");
        fs::create_dir_all(&extract_dir).map_err(|e| e.to_string())?;
        let bin = if cfg!(target_os = "macos") && cfg.major_version == 6 && is_zip(&archive)? {
            let out = run_with_timeout(
                "/usr/bin/ditto",
                &[
                    "-x",
                    "-k",
                    &archive.to_string_lossy(),
                    &extract_dir.to_string_lossy(),
                ],
                Duration::from_secs(60),
            )
            .map_err(|e| format!("failed to unpack Geekbench zip: {e}"))?;
            if !out.success {
                return Err(format!(
                    "failed to unpack Geekbench zip: {}",
                    out.stderr.trim()
                ));
            }
            extract_dir.join("Geekbench 6.app/Contents/Resources/geekbench6")
        } else {
            extract_tar_gz(&archive, &extract_dir)?;
            extract_dir.join(bin_name)
        };
        if !bin.is_file() {
            return Err(format!("extracted archive missing binary '{bin_name}'"));
        }
        _guard = Some(guard);
        (
            bin,
            ToolProvenance {
                name: bin_name.to_string(),
                source: "fetched-ephemeral".to_string(),
                sha256: archive_sha,
                verified,
            },
        )
    };

    let bin_str = gb_bin_path.to_string_lossy().into_owned();

    if let Some(lic_path) = &cfg.license_file {
        let content = fs::read_to_string(lic_path)
            .map_err(|e| format!("failed to read license {:?}: {e}", lic_path))?;
        let tokens: Vec<&str> = content.split_whitespace().collect();
        if tokens.len() < 2 {
            return Err("invalid geekbench license file (expected '<email> <key>')".to_string());
        }
        let unlock = run_with_timeout(
            &bin_str,
            &["--unlock", tokens[0], tokens[1]],
            Duration::from_secs(15),
        )
        .map_err(|e| format!("failed to invoke geekbench unlock: {e}"))?;
        if !unlock.success {
            return Err(format!(
                "Geekbench license unlock failed: {}",
                unlock.stderr.trim()
            ));
        }
    }

    let harness_cpu = isolation.harness_cpu();
    let timeout_secs = cfg.timeout_secs.max(120);
    let sampler = start_isolated_sampler(
        SamplerConfig {
            harness_cpu,
            cgroup_v2_dir: fp.cgroup_v2_path.as_ref().map(PathBuf::from),
            cpu_quota_unlimited: fp.virt.cpu_quota_unlimited(),
            monitor_cpus: fp.cpu.available_cpus.clone(),
            expected_secs: timeout_secs.min(1800) as usize,
            balloon_or_ksm_detected: !fp.virt.oversell_signals.is_empty(),
        },
        None,
    );

    let mode_flag = if cfg.allow_upload {
        "--upload"
    } else {
        "--no-upload"
    };
    let major = cfg.major_version;
    let show_prog = cfg.show_progress;
    let start = Instant::now();
    let run_out = run_with_timeout_streaming(
        &bin_str,
        &[benchmark_flag(
            major,
            cfg.license_file.is_some(),
            cfg.allow_upload,
        )],
        Duration::from_secs(timeout_secs),
        |line, elapsed_s| {
            let mm = elapsed_s / 60;
            let ss = elapsed_s % 60;
            let stage = truncate_stage(line, 34);
            emit_progress(
                show_prog,
                &format!("[2/4] Geekbench {major} ({mm:02}m {ss:02}s): {stage}"),
            );
        },
    );
    let elapsed_secs = start.elapsed().as_secs().max(1);
    let tel_report = sampler.stop_and_collect();

    let out = run_out.map_err(|e| format!("failed to execute {bin_name}: {e}"))?;
    if out.timed_out {
        let stage = truncate_stage(&out.last_line, 48);
        return Err(format!(
            "{bin_name} timed out after {timeout_secs}s (last stage: \"{stage}\"; Avg %st={}, CPU PSI={}) — increase limit with --gb-timeout <secs>",
            tel_report.summary.avg_steal_pct.value().map(|v| format!("{v:.1}%")).unwrap_or_else(|| "N/A".to_string()),
            tel_report.summary.psi_cpu_some_pct.value().map(|v| format!("{v:.1}%")).unwrap_or_else(|| "N/A".to_string())
        ));
    }
    if !out.success {
        let hint = if out.stderr.trim().is_empty() {
            out.stdout
                .lines()
                .last()
                .unwrap_or("unknown error")
                .to_string()
        } else {
            out.stderr.trim().to_string()
        };
        return Err(format!("{bin_name} exited with error: {hint}"));
    }

    let parsed = parse_geekbench_stdout(&out.stdout)?;
    let label = format!("Geekbench {}", cfg.major_version);
    let cpu_res = CpuBenchResult {
        engine: format!("{bin_name} (official, {mode_flag})"),
        score_label: label,
        score_scale: Some(if cfg.major_version == 7 {
            yabs_core::rating::ScoreScale::Geekbench7
        } else {
            yabs_core::rating::ScoreScale::Geekbench6
        }),
        threads_used: fp.cpu.available_cpus.len().max(1),
        single_core_ops_per_sec: 0.0,
        multi_core_ops_per_sec: 0.0,
        single_core_score: parsed.single_core,
        multi_core_score: parsed.multi_core,
        scaling_ratio: (fp.cpu.available_cpus.len() > 1)
            .then(|| CpuBenchResult::score_ratio(parsed.single_core, parsed.multi_core))
            .flatten(),
        sc_cv_pct: None,
        mc_cv_pct: None,
        sc_iqr_pct: None,
        mc_iqr_pct: None,
        confidence: None,
        burst_score: Default::default(),
        sustained_p50_score: Default::default(),
        sustained_p95_floor_score: Default::default(),
        burst_to_sustained_decay_pct: Default::default(),
        duration_secs: elapsed_secs,
        telemetry_samples: tel_report.samples.len(),
        jitter_probe_window_ms: None,
        method: None,
        subscores: None,
        kernels: Vec::new(),
        result_url: if cfg.allow_upload {
            parsed.result_url
        } else {
            None
        },
    };

    Ok((cpu_res, tel_report, provenance))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_archive_by_content() {
        let guard = TempDirGuard::new("gb-archive").unwrap();
        let path = guard.path().join("download");
        fs::write(&path, b"PK\x03\x04").unwrap();
        assert!(is_zip(&path).unwrap());
        fs::write(&path, b"\x1f\x8b\x08\x00").unwrap();
        assert!(!is_zip(&path).unwrap());
    }

    #[test]
    fn tryout_upload_is_implicit_only_after_consent() {
        assert_eq!(benchmark_flag(6, false, true), "--cpu");
        assert_eq!(benchmark_flag(6, true, true), "--upload");
        assert_eq!(benchmark_flag(6, true, false), "--no-upload");
        assert_eq!(benchmark_flag(7, false, true), "--upload");
    }

    #[test]
    fn parses_geekbench6_stdout_scores_and_url() {
        let sample = "\
Geekbench 6.7.2 Tryout : https://www.geekbench.com/

Benchmark Summary
  Single-Core Score               1924
  Multi-Core Score                6842

Uploading results to the Geekbench Browser. This could take a minute or two
depending on the speed of your internet connection.

Upload succeeded. Visit the following link and view your results online:

  https://browser.geekbench.com/v6/cpu/12345678
";
        let parsed = parse_geekbench_stdout(sample).unwrap();
        assert_eq!(parsed.single_core, 1924.0);
        assert_eq!(parsed.multi_core, 6842.0);
        assert_eq!(
            parsed.result_url.as_deref(),
            Some("https://browser.geekbench.com/v6/cpu/12345678")
        );
    }

    #[test]
    fn parses_shared_tryout_fixture_and_excludes_claim_urls() {
        let sample = include_str!("../../../ops/fixtures/geekbench-6.7.2.txt");
        let parsed = parse_geekbench_stdout(sample).unwrap();
        assert_eq!((parsed.single_core, parsed.multi_core), (2000.0, 6000.0));
        assert_eq!(
            parsed.result_url.as_deref(),
            Some("https://browser.geekbench.com/v6/cpu/12345678")
        );
        let private = "https://browser.geekbench.com/v6/cpu/12345678/claim/secret";
        let pro = format!("{private}\nSingle-Core Score: 2000\r\nMulti-Core Score 6000\r\n");
        assert!(parse_geekbench_stdout(&pro).unwrap().result_url.is_none());
        let link = "https://browser.geekbench.com/v6/cpu/12345678";
        let err = parse_geekbench_stdout(&format!("{private}\n{link}")).unwrap_err();
        assert!(err.contains(link));
        assert!(!err.contains("secret"));
        for bad in ["0", "NaN", "-1", "inf", "23\nSingle-Core Score 42"] {
            assert!(parse_geekbench_stdout(&format!(
                "Single-Core Score {bad}\nMulti-Core Score 5"
            ))
            .is_err());
        }
    }

    #[test]
    fn builds_arch_specific_geekbench_urls() {
        for (os, arch, suffix) in [
            ("linux", "aarch64", "LinuxARMPreview.tar.gz"),
            ("linux", "x86_64", "Linux.tar.gz"),
            ("macos", "aarch64", "Mac.zip"),
        ] {
            let (bin, url) = download_spec_for(6, arch, os).unwrap();
            assert_eq!(bin, "geekbench6");
            assert_eq!(
                url,
                format!("https://geekbench-cdn.b-cdn.net/Geekbench-6.7.2-{suffix}")
            );
            assert_eq!(official_sha256(&url).unwrap().len(), 64);
        }
        assert!(official_sha256("https://example.org/Geekbench-6.7.2-Mac.zip").is_none());
    }
}
