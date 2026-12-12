use crate::cmd::{download_file, which_program, TempDirGuard};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};
use yabs_core::envelope::ToolProvenance;
use yabs_supplychain::manifest::ComponentManifest;
use yabs_supplychain::verify::{compute_file_sha256, verify_or_enforce_policy};

mod iperf_install;

const FIO_RELEASE_TAG: &str = "fio-3.42";
const IPERF3_RELEASE_TAG: &str = "iperf3-3.21";

pub struct ToolResolveConfig<'a> {
    pub fetch_missing: bool,
    pub offline: bool,
    pub allow_unverified: bool,
    pub manifest: Option<&'a ComponentManifest>,
    pub need_fio: bool,
    pub need_iperf3: bool,
    pub iperf3_install_window: Option<Duration>,
}

pub struct ResolvedTools {
    pub fio_bin: Option<String>,
    pub iperf3_bin: Option<String>,
    pub provenance: Vec<ToolProvenance>,
    pub notes: Vec<String>,
    pub iperf3_note: Option<String>,
    _guard: Option<TempDirGuard>,
}

impl ResolvedTools {
    fn local_iperf3(&mut self, path: &Path, source: &str) {
        self.iperf3_bin = Some(path.to_string_lossy().into_owned());
        self.provenance.push(ToolProvenance {
            name: "iperf3".into(),
            source: source.into(),
            sha256: compute_file_sha256(path).unwrap_or_else(|_| "unavailable".into()),
            verified: true,
        });
    }

    pub fn executed(&self, started_programs: &[String]) -> Vec<ToolProvenance> {
        [
            ("fio", self.fio_bin.as_deref()),
            ("iperf3", self.iperf3_bin.as_deref()),
        ]
        .into_iter()
        .filter_map(|(name, resolved_path)| {
            if let Some(path) = resolved_path {
                if started_programs.iter().any(|program| program == path) {
                    return self.provenance.iter().find(|tool| tool.name == name).cloned();
                }
            }
            // A worker can find a PATH fallback after preflight.
            started_programs.iter().any(|program| program == name).then(|| {
                let sha = which_program(name)
                    .and_then(|path| compute_file_sha256(&path).ok())
                    .unwrap_or_else(|| "unavailable".into());
                ToolProvenance {
                    name: name.into(),
                    source: "local-path".into(),
                    sha256: sha,
                    verified: true,
                }
            })
        })
        .collect()
    }
}
pub fn yabs_upstream_arch(rust_arch: &str) -> Option<&'static str> {
    match rust_arch {
        "x86_64" => Some("x64"),
        "aarch64" => Some("aarch64"),
        "riscv64" => Some("riscv64"),
        _ => None,
    }
}

pub fn resolve_external_tools(cfg: &ToolResolveConfig<'_>) -> ResolvedTools {
    let install_deadline = cfg.iperf3_install_window.map(|window| Instant::now() + window);
    let mut out = ResolvedTools {
        fio_bin: None,
        iperf3_bin: None,
        provenance: Vec::new(),
        notes: Vec::new(),
        iperf3_note: None,
        _guard: None,
    };

    // 1) 优先使用本机已安装的 fio / iperf3，并记录其真实 SHA256 供审计
    if cfg.need_fio {
        if let Some(p) = which_program("fio") {
            let sha = compute_file_sha256(&p).unwrap_or_else(|_| "unavailable".to_string());
            out.provenance.push(ToolProvenance {
                name: "fio".to_string(),
                source: "local-path".to_string(),
                sha256: sha,
                verified: true,
            });
            out.fio_bin = Some(p.to_string_lossy().into_owned());
        }
    }
    if cfg.need_iperf3 && !cfg.offline {
        if let Some(path) = iperf_install::usable_iperf3() {
            out.local_iperf3(&path, "local-path");
            out.iperf3_note = Some("iperf3 source: already installed".into());
        } else if let Some(deadline) = install_deadline {
            match iperf_install::install_iperf3(deadline.saturating_duration_since(Instant::now())) {
                Ok((path, manager)) => {
                    out.local_iperf3(&path, "package-manager");
                    out.iperf3_note = Some(format!("iperf3 source: auto-installed ({manager})"));
                }
                Err(reason) => out.iperf3_note = Some(format!("iperf3 auto-install unavailable ({reason})")),
            }
        } else {
            out.iperf3_note = Some("iperf3 auto-install disabled".into());
        }
    }

    let missing_fio = cfg.need_fio && out.fio_bin.is_none();
    let missing_iperf = cfg.need_iperf3 && out.iperf3_bin.is_none();
    if !cfg.fetch_missing || (!missing_fio && !missing_iperf) {
        return out;
    }

    if cfg.offline {
        out.notes.push("Skipped --fetch-tools because offline mode is active".to_string());
        return out;
    }

    let Some(yabs_arch) = yabs_upstream_arch(std::env::consts::ARCH) else {
        out.notes.push(format!(
            "No prebuilt fio/iperf3 binaries available for arch '{}'",
            std::env::consts::ARCH
        ));
        return out;
    };

    let guard = match TempDirGuard::new("yabs-ng-tools") {
        Ok(g) => g,
        Err(e) => {
            out.notes.push(format!("Failed to create ephemeral tool dir: {e}"));
            return out;
        }
    };

    if missing_fio {
        let default_url = format!(
            "https://github.com/masonr/yet-another-bench-script/releases/download/{FIO_RELEASE_TAG}/fio_{yabs_arch}"
        );
        match fetch_one("fio", &default_url, guard.path(), cfg.manifest, cfg.allow_unverified) {
            Ok((bin_path, prov)) => {
                out.fio_bin = Some(bin_path);
                out.provenance.push(prov);
            }
            Err(reason) => out.notes.push(format!("fio fetch skipped: {reason}")),
        }
    }

    if missing_iperf {
        let default_url = format!(
            "https://github.com/masonr/yet-another-bench-script/releases/download/{IPERF3_RELEASE_TAG}/iperf3_{yabs_arch}"
        );
        match fetch_one(
            "iperf3",
            &default_url,
            guard.path(),
            cfg.manifest,
            cfg.allow_unverified,
        ) {
            Ok((bin_path, prov)) => {
                out.iperf3_bin = Some(bin_path);
                let trust = if prov.verified { "verified" } else { "explicitly unpinned" };
                out.iperf3_note = Some(format!("iperf3 source: {trust} download"));
                out.provenance.push(prov);
            }
            Err(reason) => out.notes.push(format!("iperf3 fetch skipped: {reason}")),
        }
    }

    out._guard = Some(guard);
    out
}

fn fetch_one(
    name: &str,
    default_url: &str,
    dir: &std::path::Path,
    manifest: Option<&ComponentManifest>,
    allow_unverified: bool,
) -> Result<(String, ToolProvenance), String> {
    let entry = manifest.and_then(|m| m.find(name, std::env::consts::ARCH));
    let url = entry.map(|e| e.url.as_str()).unwrap_or(default_url);
    let expected_sha = entry.map(|e| e.sha256.as_str());

    let dest = dir.join(name);
    download_file(url, &dest, 60)?;

    let (actual_sha, verified) =
        verify_or_enforce_policy(name, &dest, expected_sha, allow_unverified)
            .map_err(|e| e.to_string())?;

    let mut perms = fs::metadata(&dest)
        .map_err(|e| e.to_string())?
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&dest, perms).map_err(|e| e.to_string())?;

    Ok((
        dest.to_string_lossy().into_owned(),
        ToolProvenance {
            name: name.to_string(),
            source: "fetched-ephemeral".to_string(),
            sha256: actual_sha,
            verified,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_rust_arches_to_yabs_release_names() {
        assert_eq!(yabs_upstream_arch("x86_64"), Some("x64"));
        assert_eq!(yabs_upstream_arch("aarch64"), Some("aarch64"));
        assert_eq!(yabs_upstream_arch("riscv64"), Some("riscv64"));
    }

    #[test]
    fn provenance_requires_a_confirmed_launch() {
        let resolved = ResolvedTools {
            fio_bin: Some("/tools/fio".into()),
            iperf3_bin: Some("/tools/iperf3".into()),
            provenance: ["fio", "iperf3"].map(|name| ToolProvenance {
                name: name.into(),
                source: "fetched-ephemeral".into(),
                sha256: "abc".into(),
                verified: true,
            }).to_vec(),
            notes: Vec::new(),
            iperf3_note: None,
            _guard: None,
        };
        assert!(resolved.executed(&[]).is_empty());
        assert_eq!(resolved.executed(&["/tools/iperf3".into()]), resolved.provenance[1..]);
    }
}
