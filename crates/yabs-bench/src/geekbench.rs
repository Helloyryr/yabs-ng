use crate::cmd::{download_file, extract_tar_gz, run_with_timeout, which_program, TempDirGuard};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::Arc;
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
const MIN_GB_TOTAL_MEM_BYTES: u64 = 1_100 * 1024 * 1024; // ~1.1 GiB (RAM + Swap)

pub struct GeekbenchConfig<'a> {
    pub major_version: u8, // 6 or 7
    pub allow_upload: bool,
    pub license_file: Option<PathBuf>,
    pub expected_sha256: Option<String>,
    pub allow_unverified: bool,
    pub manifest: Option<&'a ComponentManifest>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedGeekbench {
    pub single_core: f64,
    pub multi_core: f64,
    pub result_url: Option<String>,
}

pub fn geekbench_download_spec(major: u8, arch: &str) -> Result<(&'static str, String), String> {
    let (ver, bin_name) = match major {
        6 => (GB6_VERSION, "geekbench6"),
        7 => (GB7_VERSION, "geekbench7"),
        other => return Err(format!("unsupported Geekbench version '{other}' (use 6 or 7)")),
    };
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
    Ok((
        bin_name,
        format!("https://cdn.geekbench.com/Geekbench-{ver}-{suffix}.tar.gz"),
    ))
}

/// 纯函数解析 Geekbench 6/7 标准输出（兼容有无冒号格式及结果 URL 提取）
pub fn parse_geekbench_stdout(stdout: &str) -> Result<ParsedGeekbench, String> {
    let mut single = None;
    let mut multi = None;
    let mut url = None;

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.contains("Single-Core Score") {
            if let Some(val) = trimmed
                .split_whitespace()
                .last()
                .and_then(|s| s.parse::<f64>().ok())
            {
                single = Some(val);
            }
        } else if trimmed.contains("Multi-Core Score") {
            if let Some(val) = trimmed
                .split_whitespace()
                .last()
                .and_then(|s| s.parse::<f64>().ok())
            {
                multi = Some(val);
            }
        } else if url.is_none() && trimmed.contains("https://browser.geekbench.com/") {
            if let Some(tok) = trimmed
                .split_whitespace()
                .find(|t| t.starts_with("https://browser.geekbench.com/"))
            {
                url = Some(tok.to_string());
            }
        }
    }

    match (single, multi) {
        (Some(sc), Some(mc)) => Ok(ParsedGeekbench {
            single_core: sc,
            multi_core: mc,
            result_url: url,
        }),
        _ => Err(
            "failed to parse Single-Core/Multi-Core scores from Geekbench stdout (check license or --upload output)"
                .to_string(),
        ),
    }
}

/// 执行官方 Geekbench 6/7，并全程挂载 yabs-ng 1Hz 物理隔离遥测探针
pub fn run_geekbench_with_telemetry(
    cfg: &GeekbenchConfig<'_>,
    fp: &SystemFingerprint,
    isolation: &IsolationMode,
) -> Result<(CpuBenchResult, TelemetryReport, ToolProvenance), String> {
    // 1) 隐私硬门禁：无 Pro 授权时，Geekbench 免费试用版要求上传至 browser.geekbench.com
    if cfg.license_file.is_none() && !cfg.allow_upload {
        return Err(
            "Privacy-by-Design gate: unlicensed Geekbench Tryout requires uploading results to browser.geekbench.com (--no-upload is a Geekbench Pro feature). Pass `--upload` to explicitly consent, or pass `--gb-license <file>` for offline local scoring."
                .to_string(),
        );
    }

    // 2) 低内存 OOM 护航（避免 1GB 无 Swap 小鸡直接被 OOM Killer 干掉）
    let mem_plus_swap = fp
        .memory
        .effective_available_bytes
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

    // 3) 优先查找本机已安装的 geekbench6/7；否则按零信任策略拉取至临时沙箱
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
        let url = manifest_entry.map(|e| e.url.as_str()).unwrap_or(&default_url);
        let expected_sha = cfg
            .expected_sha256
            .as_deref()
            .or_else(|| manifest_entry.map(|e| e.sha256.as_str()));

        let tarball = guard.path().join("geekbench.tar.gz");
        download_file(url, &tarball, 180)?;

        let (tar_sha, verified) =
            verify_or_enforce_policy(bin_name, &tarball, expected_sha, cfg.allow_unverified)
                .map_err(|e| e.to_string())?;

        let extract_dir = guard.path().join("bin");
        fs::create_dir_all(&extract_dir).map_err(|e| e.to_string())?;
        extract_tar_gz(&tarball, &extract_dir)?;

        let bin = extract_dir.join(bin_name);
        if !bin.is_file() {
            return Err(format!("extracted archive missing binary '{bin_name}'"));
        }
        _guard = Some(guard);
        (
            bin,
            ToolProvenance {
                name: bin_name.to_string(),
                source: "fetched-ephemeral".to_string(),
                sha256: tar_sha,
                verified,
            },
        )
    };

    let bin_str = gb_bin_path.to_string_lossy().into_owned();

    // 4) 若提供了 Pro License 文件则先解锁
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
            return Err(format!("Geekbench license unlock failed: {}", unlock.stderr.trim()));
        }
    }

    // 5) 启动 1Hz 物理隔离遥测，与官方 Geekbench 全程并发采集 %steal / PSI / cgroup / 主频
    let harness_cpu = match isolation {
        IsolationMode::StrictPinned { harness_cpu, .. } => Some(*harness_cpu),
        IsolationMode::LogicalSeparated { harness_cpu } => Some(*harness_cpu),
        IsolationMode::SharedCoreBestEffort { .. } => None,
    };
    let sampler = start_isolated_sampler(
        SamplerConfig {
            harness_cpu,
            cgroup_v2_dir: fp.cgroup_v2_path.as_ref().map(PathBuf::from),
            monitor_cpus: fp.cpu.available_cpus.clone(),
            expected_secs: 240,
            balloon_or_ksm_detected: !fp.virt.oversell_signals.is_empty(),
        },
        Arc::new(AtomicU64::new(0)),
    );

    let mode_flag = if cfg.allow_upload {
        "--upload"
    } else {
        "--no-upload"
    };
    let start = Instant::now();
    let run_out = run_with_timeout(&bin_str, &[mode_flag], Duration::from_secs(900));
    let elapsed_secs = start.elapsed().as_secs().max(1);
    let tel_report = sampler.stop_and_collect();

    let out = run_out.map_err(|e| format!("failed to execute {bin_name}: {e}"))?;
    if out.timed_out {
        return Err(format!("{bin_name} timed out after 900s"));
    }
    if !out.success {
        let hint = if out.stderr.trim().is_empty() {
            out.stdout.lines().last().unwrap_or("unknown error").to_string()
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
        threads_used: fp.cpu.available_cpus.len().max(1),
        single_core_ops_per_sec: 0.0,
        multi_core_ops_per_sec: 0.0,
        single_core_score: parsed.single_core,
        multi_core_score: parsed.multi_core,
        burst_score: 0.0,
        sustained_p50_score: 0.0,
        sustained_p95_floor_score: 0.0,
        burst_to_sustained_decay_pct: 0.0,
        duration_secs: elapsed_secs,
        telemetry_samples: tel_report.samples.len(),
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
    fn builds_arch_specific_geekbench_urls() {
        let (bin, url) = geekbench_download_spec(6, "aarch64").unwrap();
        assert_eq!(bin, "geekbench6");
        assert!(url.contains("LinuxARMPreview.tar.gz"));
    }
}
