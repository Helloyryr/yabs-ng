use crate::cli::ColorArg;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use yabs_core::bench_model::ReportV1;
use yabs_privacy::redact::redact_full_report;
use yabs_report::html_svg::render_html;
use yabs_report::markdown::render_markdown;
use yabs_report::terminal::{render_terminal_with_options, RenderOptions, TerminalView};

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
    pub color: ColorArg,
    pub fail_on_downgrade: bool,
    pub show_progress: bool,
}

pub fn emit_run_outputs(
    report: &mut ReportV1,
    cwd: &Path,
    opts: OutputOptions,
) -> ExitCode {
    if opts.redact_enabled {
        redact_full_report(report);
    }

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

    if let Some(jpath) = effective_json_path {
        if let Err(e) = fs::write(&jpath, &json_payload) {
            eprintln!("\nfailed to write JSON report to {:?}: {e}", jpath);
            return ExitCode::FAILURE;
        }
        let label = if opts.json_out.is_some() { "Report JSON" } else { "JSON Provenance" };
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
            return ExitCode::FAILURE;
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
            return ExitCode::FAILURE;
        }
        artifacts.push(("Audit Markdown", path.display().to_string()));
    }

    if opts.show_progress {
        eprint!("\r\x1b[2K");
        let _ = io::stderr().flush();
    }

    if opts.pure_json_stdout {
        println!("{json_payload}");
    } else {
        let render_opts = RenderOptions {
            view: opts.view,
            ascii: opts.ascii,
            ..RenderOptions::detect(opts.color.into())
        };
        print!(
            "{}",
            render_terminal_with_options(report, &artifacts, render_opts)
        );
    }

    if opts.fail_on_downgrade && report.verdict.downgraded {
        return ExitCode::from(2);
    }
    ExitCode::SUCCESS
}
