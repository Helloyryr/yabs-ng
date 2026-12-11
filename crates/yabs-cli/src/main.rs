mod cli;
mod commands;
mod diff;
mod output;
mod runner;
mod share;
mod stage;

use clap::Parser;
use cli::{Cli, Commands};
use std::process::ExitCode;

fn main() -> ExitCode {
    let subcommand = std::env::args_os().nth(1);
    if subcommand.as_deref() == Some(std::ffi::OsStr::new("__benchmark-worker")) {
        return stage::worker_main();
    }
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) if subcommand.as_deref() == Some(std::ffi::OsStr::new("diff")) => {
            let failure = err.use_stderr();
            let _ = err.print();
            return if failure {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            };
        }
        Err(err) => err.exit(),
    };
    match cli.command {
        Commands::Run(args) => runner::execute_run(*args),
        Commands::InspectEnv {
            seed,
            probe_secs,
            no_redact,
        } => commands::run_inspect_env(seed, probe_secs, no_redact),
        Commands::Diff(args) => diff::run(args),
        Commands::NetCatalog => commands::run_net_catalog(),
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
