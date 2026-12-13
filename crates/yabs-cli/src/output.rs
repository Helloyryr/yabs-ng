use crate::cli::ColorArg;
use crate::share::{ShareMode, ShareRequest, ShareResult};
use std::borrow::Cow;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use yabs_bench::net::IpFamily;
use yabs_core::bench_model::ReportV1;
use yabs_privacy::redact::redact_full_report;
use yabs_report::html_svg::render_html;
use yabs_report::markdown::render_markdown;
use yabs_report::terminal::{
    render_share_status, render_terminal_with_options, RenderOptions, TerminalView,
};

pub struct OutputOptions {
    pub full: bool,
    pub redact_enabled: bool,
    pub pure_json_stdout: bool,
    pub json_out: Option<PathBuf>,
    pub no_json: bool,
    pub html: bool,
    pub html_out: Option<PathBuf>,
    pub no_html: bool,
    pub md_out: Option<PathBuf>,
    pub no_md: bool,
    pub view: TerminalView,
    pub ascii: bool,
    pub width: Option<u16>,
    pub color: ColorArg,
    pub fail_on_downgrade: bool,
    pub show_progress: bool,
    pub share_mode: ShareMode,
    pub share_deadline: Instant,
    pub share_family: IpFamily,
    pub custom_net_manifest: bool,
}

pub enum RunOutcome {
    BeforeCommit(ExitCode),
    Committed(ExitCode),
}

pub fn emit_run_outputs(
    original: &ReportV1,
    cwd: &Path,
    disk_directory: &Path,
    opts: OutputOptions,
) -> RunOutcome {
    let report = if opts.redact_enabled {
        let mut copy = original.clone();
        redact_full_report(&mut copy);
        Cow::Owned(copy)
    } else {
        Cow::Borrowed(original)
    };
    let report = report.as_ref();

    let mut artifacts: Vec<(&str, String)> = Vec::new();
    let json_payload = serde_json::to_string_pretty(report).unwrap();
    let stamp = report.envelope.timestamp_utc.replace([':', '-'], "");

    // Zero-litter default in --quick: only emit JSON if explicitly requested OR in --full (unless --no-json)
    let effective_json_path = if let Some(explicit) = &opts.json_out {
        if explicit.as_os_str() == "-" {
            None
        } else {
            Some(explicit.clone())
        }
    } else if opts.full && !opts.no_json && !opts.pure_json_stdout {
        Some(cwd.join(format!("yabs-ng-{stamp}.json")))
    } else {
        None
    };

    let token_directory = effective_json_path.as_deref().and_then(Path::parent)
        .map_or_else(|| cwd.to_owned(), |path| cwd.join(path));
    if let Some(jpath) = effective_json_path {
        if let Err(e) = fs::write(&jpath, &json_payload) {
            eprintln!("\nfailed to write JSON report to {:?}: {e}", jpath);
            return RunOutcome::BeforeCommit(ExitCode::FAILURE);
        }
        let label = if opts.json_out.is_some() {
            "Report JSON"
        } else {
            "JSON Provenance"
        };
        artifacts.push((label, jpath.display().to_string()));
    }

    // Zero-litter default in --quick: only emit HTML if --html / --html-out OR in --full (unless --no-html)
    let effective_html_path = if let Some(explicit) = opts.html_out {
        Some(explicit)
    } else if (opts.html || opts.full) && !opts.no_html && !opts.pure_json_stdout {
        Some(cwd.join(format!("yabs-ng-{stamp}.html")))
    } else {
        None
    };

    if let Some(hpath) = effective_html_path {
        let html_body = render_html(report);
        if let Err(e) = fs::write(&hpath, &html_body) {
            eprintln!("\nfailed to write HTML report to {:?}: {e}", hpath);
            return RunOutcome::BeforeCommit(ExitCode::FAILURE);
        }
        artifacts.push((
            "Audit HTML/SVG",
            format!(
                "{} ({} KB, self-contained)",
                hpath.display(),
                html_body.len() / 1024
            ),
        ));
    }

    let effective_md_path = opts.md_out.or_else(|| {
        (opts.full && !opts.no_md && !opts.pure_json_stdout)
            .then(|| cwd.join(format!("yabs-ng-{stamp}.md")))
    });
    if let Some(path) = effective_md_path {
        if let Err(err) = fs::write(&path, render_markdown(report)) {
            eprintln!("\nfailed to write Markdown report to {:?}: {err}", path);
            return RunOutcome::BeforeCommit(ExitCode::FAILURE);
        }
        artifacts.push(("Audit Markdown", path.display().to_string()));
    }

    if opts.show_progress {
        eprint!("\r\x1b[2K");
        let _ = io::stderr().flush();
    }

    let detected = RenderOptions::detect(opts.color.into());
    let render_opts = RenderOptions {
        view: opts.view,
        ascii: opts.ascii,
        width: opts.width.map_or(detected.width, usize::from),
        ..detected
    };
    let terminal;
    let local_output = if opts.pure_json_stdout {
        &json_payload
    } else {
        terminal = render_terminal_with_options(report, &artifacts, render_opts);
        &terminal
    };
    let mut stdout = io::stdout().lock();
    if yabs_bench::cmd::abort_signal().is_some() {
        return RunOutcome::BeforeCommit(ExitCode::FAILURE);
    }
    let written = if opts.pure_json_stdout {
        writeln!(stdout, "{local_output}")
    } else {
        write!(stdout, "{local_output}")
    };
    if let Err(error) = written.and_then(|()| stdout.flush()) {
        eprintln!("[yabs-ng] failed to write stdout report: {error}");
        return RunOutcome::BeforeCommit(ExitCode::FAILURE);
    }
    // A signal during the report write still belongs to the benchmark run.
    if yabs_bench::cmd::abort_signal().is_some() {
        return RunOutcome::BeforeCommit(ExitCode::FAILURE);
    }
    drop(stdout);

    let exit_code = if opts.fail_on_downgrade && report.verdict.downgraded {
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    };

    let (status, shared_copy, delete_token) = match opts.share_mode {
        ShareMode::Skip(reason) => (reason.to_owned(), false, None),
        ShareMode::Upload(endpoint) => {
            let result = crate::stage::share_report(
                ShareRequest {
                    endpoint,
                    report: original.clone(),
                    cwd: cwd.to_owned(),
                    disk_directory: disk_directory.to_owned(),
                    options: render_opts,
                    family: opts.share_family,
                    custom_net_manifest: opts.custom_net_manifest,
                },
                opts.share_deadline,
            );
            let status = result.message();
            match result {
                ShareResult::Created { id, delete_token, .. } => {
                    (status, !opts.redact_enabled, delete_token.map(|token| (id, token)))
                }
                _ => (status, false, None),
            }
        }
    };
    let share_render_opts = render_opts.for_report(report);
    let mut status = render_share_status("Share URL", &status, share_render_opts);
    if shared_copy {
        status.push_str("  Shared copy redacted\n");
    }
    if let Some((id, token)) = delete_token {
        // The report path may spell the working directory through a symlink.
        // Normalize both before deriving the short terminal path.
        let token_directory = token_directory.canonicalize().unwrap_or(token_directory);
        match save_delete_token(&token_directory, &id, &token) {
            Ok(path) => {
                let canonical_cwd = cwd.canonicalize().unwrap_or_else(|_| cwd.to_owned());
                let display = path.strip_prefix(&canonical_cwd).unwrap_or(&path);
                status.push_str(&render_share_status(
                    "Delete token file",
                    &format!("{} (chmod 600, keep private)", display.to_string_lossy().escape_default()),
                    share_render_opts,
                ));
            }
            Err(error) => eprintln!("[yabs-ng] Could not save the delete token in {token_directory:?}: {error}"),
        }
    }
    if opts.pure_json_stdout {
        eprint!("{status}");
    } else {
        print!("{status}");
        let _ = io::stdout().flush();
    }
    RunOutcome::Committed(exit_code)
}

fn save_delete_token(directory: &Path, id: &str, token: &str) -> io::Result<PathBuf> {
    for suffix in 0..1000 {
        let name = if suffix == 0 {
            format!("{id}.delete-token")
        } else {
            format!("{id}-{suffix}.delete-token")
        };
        let path = directory.join(name);
        match write_delete_token(&path, token) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "all token filenames are in use"))
}

fn write_delete_token(path: &Path, token: &str) -> io::Result<()> {
    // Exclusive creation protects existing keys and refuses symlinks. The file
    // starts private, even before writing or normalizing a restrictive umask.
    let mut file = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?;
    let written = (|| {
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
        writeln!(file, "{token}")?;
        file.sync_all()
    })();
    if written.is_err() {
        let _ = fs::remove_file(path);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_token_file_refuses_to_overwrite_an_existing_path() {
        use std::os::unix::fs::symlink;

        let dir = yabs_bench::cmd::TempDirGuard::new("yabs-delete-token-test").unwrap();
        let target = dir.path().join("report.json");
        let link = dir.path().join("test.delete-token");
        fs::write(&target, "report").unwrap();
        symlink(&target, &link).unwrap();
        assert_eq!(write_delete_token(&link, "private").unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(target).unwrap(), "report");
    }
}
