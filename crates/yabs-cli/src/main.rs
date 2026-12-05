use clap::{Parser, Subcommand};
use yabs_core::rating::{evaluate, ScoreScale, StabilityTelemetry};

#[derive(Parser)]
#[command(
    name = "yabs-ng",
    version,
    about = "Deterministic Linux Performance Instrument (Offline-First & Privacy-by-Design)"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run benchmark suite (offline-first, redacted by default)
    Run {
        #[arg(long, default_value_t = true)]
        offline: bool,
        #[arg(long, default_value_t = 0x5941_4253)]
        seed: u64,
    },
    /// Demo dynamic downgrade verdict engine locally
    DemoVerdict,
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Run { offline, seed } => {
            println!("yabs-ng scaffold ready (offline={offline}, seed={seed:#x})");
        }
        Commands::DemoVerdict => {
            let sample = StabilityTelemetry {
                avg_steal_pct: 9.4,
                p95_steal_pct: 19.2,
                steal_over_5_time_pct: 26.7,
                cgroup_throttled_pct: 6.2,
                ..Default::default()
            };
            let verdict = evaluate(ScoreScale::Geekbench6Eq, 1920.0, &sample);
            println!("{}", serde_json::to_string_pretty(&verdict).unwrap());
        }
    }
}
