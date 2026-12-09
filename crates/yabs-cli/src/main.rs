mod cli;
mod commands;
mod output;
mod runner;
mod stage;

use clap::Parser;
use cli::{Cli, Commands};
use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("__benchmark-worker")) {
        return stage::worker_main();
    }
    match Cli::parse().command {
        Commands::Run(args) => runner::execute_run(*args),
        Commands::InspectEnv {
            seed,
            probe_secs,
            no_redact,
        } => commands::run_inspect_env(seed, probe_secs, no_redact),
        Commands::Diff {
            baseline,
            current,
            fail_on_drift,
            fail_on_regression,
            regression_threshold_pct,
        } => commands::run_diff(
            baseline,
            current,
            fail_on_drift,
            fail_on_regression,
            regression_threshold_pct,
        ),
        Commands::Verify {
            file,
            sha256,
            manifest,
            sig,
            pubkey,
        } => commands::run_verify(file, sha256, manifest, sig, pubkey),
        Commands::DemoVerdict => commands::run_demo_verdict(),
    }
}
