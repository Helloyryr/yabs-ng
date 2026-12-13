use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use yabs_report::style::{ColorMode, MAX_RENDER_WIDTH, NARROW_MIN_WIDTH};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ColorArg {
    Auto,
    Always,
    Never,
}

impl From<ColorArg> for ColorMode {
    fn from(v: ColorArg) -> Self {
        match v {
            ColorArg::Auto => ColorMode::Auto,
            ColorArg::Always => ColorMode::Always,
            ColorArg::Never => ColorMode::Never,
        }
    }
}

#[derive(Parser)]
#[command(
    name = "yabs-ng",
    version,
    about = "Deterministic Performance Instrument (Offline-First & Privacy-by-Design)"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
pub enum DiffMode {
    #[default]
    Compare,
    Regression,
}

#[derive(Debug, Args)]
pub struct DiffArgs {
    pub base: PathBuf,
    pub target: PathBuf,
    /// Compare different hosts or track the same host across runs
    #[arg(long, value_enum, default_value = "compare")]
    pub mode: DiffMode,
    /// Render an embeddable Markdown table
    #[arg(long, conflicts_with = "json")]
    pub markdown: bool,
    /// Emit a structured JSON diff
    #[arg(long)]
    pub json: bool,
    /// Use ASCII in the terminal table
    #[arg(long)]
    pub ascii: bool,
    /// Exit with code 1 if a BREAKING envelope difference is found
    #[arg(long)]
    pub fail_on_drift: bool,
    /// Exit with code 2 on significant degradation at or above this percentage
    #[arg(long, num_args = 0..=1, default_missing_value = "10", value_name = "PCT")]
    pub fail_on_regression: Option<f64>,
    /// Threshold for legacy invocations with a bare --fail-on-regression
    #[arg(long, requires = "fail_on_regression", hide = true)]
    pub regression_threshold_pct: Option<f64>,
}

#[derive(Debug, Args)]
pub struct RunArgs {
    /// Quick profile (default): 9s CPU, up to 256 MiB disk, no automatic reports
    #[arg(long, default_value_t = false, conflicts_with = "full")]
    pub quick: bool,
    /// Full profile: 30s CPU, up to 1024 MiB disk, networking, automatic reports
    #[arg(long, default_value_t = false, conflicts_with = "quick")]
    pub full: bool,
    /// Soak profile: 6s single-core, 120s multi-core, extended disk observation
    #[arg(long, conflicts_with_all = ["quick", "full", "gb"])]
    pub soak: bool,
    /// Show the concise terminal report, including with --full
    #[arg(long, conflicts_with = "audit")]
    pub simple: bool,
    /// Show the audit terminal report without changing the benchmark profile
    #[arg(long, conflicts_with = "simple")]
    pub audit: bool,
    /// Use ASCII characters and plain text in the terminal report
    #[arg(long)]
    pub ascii: bool,
    /// Enable network tests (failover probe + iperf3 throughput if available)
    #[arg(long, default_value_t = false, conflicts_with = "offline")]
    pub net: bool,
    /// Set terminal report width in columns (40–88), overriding YABS_WIDTH
    #[arg(long, value_parser = clap::value_parser!(u16).range(NARROW_MIN_WIDTH as i64..=MAX_RENDER_WIDTH as i64))]
    pub width: Option<u16>,
    /// Force strictly offline mode (zero network requests, even with --full or --soak)
    #[arg(long, visible_alias = "skip-net", default_value_t = false, conflicts_with_all = ["net", "upload", "fetch_tools", "gb"])]
    pub offline: bool,
    /// Skip automatic iperf3 package installation (also YABS_NO_AUTO_INSTALL=1)
    #[arg(long)]
    pub no_auto_install: bool,
    /// Disable automatic report sharing with --net, --full or --soak (also YABS_NO_UPLOAD=1 or YABS_SHARE=0)
    #[arg(long)]
    pub no_upload: bool,
    /// Share service HTTPS origin or upload URL (also YABS_SHARE_ENDPOINT; local HTTP requires a loopback address)
    #[arg(long, value_name = "URL")]
    pub share_endpoint: Option<String>,
    /// Limit the total benchmark wall clock in seconds
    #[arg(long, value_parser = clap::value_parser!(u64).range(1..=86400))]
    pub max_duration: Option<u64>,
    /// Versioned network endpoint manifest from a local file, HTTPS URL, or loopback HTTP URL
    #[arg(long)]
    pub net_manifest: Option<String>,
    /// Use the built-in public mirrors instead of fetching the automatic manifest
    #[arg(long)]
    pub no_remote_manifest: bool,
    /// Reduce network locations to 3 primary regions (EU-West, US-East, AP-East)
    #[arg(short = 'r', long, default_value_t = false, conflicts_with = "all_regions")]
    pub reduce_net: bool,
    /// Probe all configured regions (the default)
    #[arg(long, default_value_t = false, conflicts_with = "reduce_net")]
    pub all_regions: bool,
    /// Only run TCP RTT failover probes (skip iperf3 bandwidth transfers)
    #[arg(long, default_value_t = false)]
    pub rtt_only: bool,
    /// Force IPv4 only for network probes and iperf3 (default: auto dual-stack)
    #[arg(short = '4', long, default_value_t = false, conflicts_with = "ipv6")]
    pub ipv4: bool,
    /// Force IPv6 only for network probes and iperf3 (default: auto dual-stack)
    #[arg(short = '6', long, default_value_t = false, conflicts_with = "ipv4")]
    pub ipv6: bool,
    /// Run official Geekbench 6 (download: 6.7.2) or 7 wrapped with 4Hz isolated telemetry
    #[arg(long, alias = "geekbench", value_parser = parse_gb_version)]
    pub gb: Option<u8>,
    /// Allow official Geekbench result upload (required for unlicensed Geekbench Tryout)
    #[arg(long, default_value_t = false)]
    pub upload: bool,
    /// Geekbench Pro license file ('<email> <key>') for scoring without official upload
    #[arg(long)]
    pub gb_license: Option<PathBuf>,
    /// Pin expected SHA256 for downloaded Geekbench archive (zero-trust gate)
    #[arg(long)]
    pub gb_sha256: Option<String>,
    /// Timeout in seconds for official Geekbench execution (default 1800s / 30m)
    #[arg(long, default_value_t = 1800)]
    pub gb_timeout: u64,
    /// Fetch missing tools into a private temporary directory (iperf3 prefers a pinned static Linux binary)
    #[arg(long, default_value_t = false)]
    pub fetch_tools: bool,
    /// Path to Ed25519-signed component manifest JSON for zero-trust tool fetching
    #[arg(long)]
    pub manifest: Option<PathBuf>,
    /// Hex-encoded Ed25519 signature for --manifest
    #[arg(long)]
    pub manifest_sig: Option<String>,
    /// Hex-encoded Ed25519 public key for --manifest
    #[arg(long)]
    pub pubkey: Option<String>,
    /// Explicitly allow downloading unpinned upstream tools (SHA256 still recorded in envelope)
    #[arg(long, default_value_t = false)]
    pub allow_unverified_download: bool,
    /// Disable privacy redaction (redaction is ON by default)
    #[arg(long, default_value_t = false)]
    pub no_redact: bool,
    /// Deterministic PRNG seed (decimal or 0x hex)
    #[arg(long, default_value_t = 0x5941_4253, value_parser = parse_seed)]
    pub seed: u64,
    /// Maximum native CPU and memory workers, limited by CPU affinity, quota and RAM
    #[arg(long, conflicts_with = "gb")]
    pub threads: Option<std::num::NonZeroUsize>,
    /// Override multi-core native CPU duration in seconds (default: 6s quick / 24s full / 120s soak, soak maximum 600s)
    #[arg(long, value_parser = clap::value_parser!(u64).range(1..))]
    pub cpu_secs: Option<u64>,
    /// Reserve a separate CPU core for the sampler when topology permits
    #[arg(long)]
    pub isolate: bool,
    /// Override disk test file size in MiB (default determined by preflight guard)
    #[arg(long, visible_alias = "disk-size")]
    pub disk_mb: Option<u64>,
    /// Directory for temporary disk benchmark file (auto-avoids tmpfs/NFS by default)
    #[arg(long, visible_alias = "work-dir")]
    pub disk_dir: Option<PathBuf>,
    /// Force built-in native io_uring / multi-thread O_DIRECT disk engine even if fio is available
    #[arg(long, default_value_t = false)]
    pub force_native_disk: bool,
    /// Skip memory bandwidth & cache latency benchmark
    #[arg(long, default_value_t = false)]
    pub skip_mem: bool,
    /// Skip disk benchmark
    #[arg(long, default_value_t = false)]
    pub skip_disk: bool,
    /// Write JSON provenance report to path (pass "-" for pure JSON stdout)
    #[arg(long)]
    pub json_out: Option<PathBuf>,
    /// Disable automatic local JSON report generation in --full mode
    #[arg(long, default_value_t = false)]
    pub no_json: bool,
    /// Generate a self-contained HTML/SVG report in current directory (automatic in --full)
    #[arg(long, default_value_t = false, conflicts_with = "no_html")]
    pub html: bool,
    /// Write self-contained HTML/SVG audit report to explicit path
    #[arg(long)]
    pub html_out: Option<PathBuf>,
    /// Disable automatic local HTML/SVG report generation
    #[arg(long, default_value_t = false)]
    pub no_html: bool,
    /// Write the Markdown audit report to an explicit path
    #[arg(long, conflicts_with = "no_md")]
    pub md_out: Option<PathBuf>,
    /// Disable automatic Markdown output in --full mode
    #[arg(long)]
    pub no_md: bool,
    /// Terminal ANSI color policy (auto respects TTY and NO_COLOR)
    #[arg(long, value_enum, default_value_t = ColorArg::Auto)]
    pub color: ColorArg,
    /// Exit with code 2 if dynamic stability downgrade is triggered
    #[arg(long, default_value_t = false)]
    pub fail_on_downgrade: bool,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Run deterministic benchmark suite (default: --quick zero-litter; pass --full for deep audit)
    Run(Box<RunArgs>),
    /// Inspect hardware ABI, cgroup quotas, isolation plan and preflight guard
    InspectEnv {
        #[arg(long, default_value_t = 0x5941_4253, value_parser = parse_seed)]
        seed: u64,
        #[arg(long, default_value_t = 0)]
        probe_secs: u64,
        #[arg(long, default_value_t = false)]
        no_redact: bool,
    },
    /// Compare two benchmark reports or detect performance regressions
    Diff(DiffArgs),
    /// Export the built-in endpoints as a v1 network manifest without probing them
    NetCatalog,
    /// Verify artifact SHA256 or Ed25519-signed component manifest (zero-trust gate)
    Verify {
        #[arg(long)]
        file: Option<PathBuf>,
        #[arg(long)]
        sha256: Option<String>,
        #[arg(long)]
        manifest: Option<PathBuf>,
        #[arg(long)]
        sig: Option<String>,
        #[arg(long)]
        pubkey: Option<String>,
    },
    /// Demo dynamic downgrade verdict engine locally
    DemoVerdict,
}

pub fn parse_gb_version(raw: &str) -> Result<u8, String> {
    match raw.trim() {
        "6" => Ok(6),
        "7" => Ok(7),
        _ => Err(format!(
            "unsupported Geekbench version '{raw}' (supported: 6, 7)"
        )),
    }
}

pub fn parse_seed(raw: &str) -> Result<u64, String> {
    let s = raw.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).map_err(|e| format!("invalid hex seed '{raw}': {e}"))
    } else {
        s.parse::<u64>()
            .map_err(|e| format!("invalid decimal seed '{raw}': {e}"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunProfile {
    Quick,
    Full,
    Soak,
}

impl RunArgs {
    pub(crate) fn profile(&self) -> RunProfile {
        if self.soak {
            RunProfile::Soak
        } else if self.full {
            RunProfile::Full
        } else {
            RunProfile::Quick
        }
    }
}

impl RunProfile {
    pub(crate) fn extended(self) -> bool {
        self != Self::Quick
    }

    pub(crate) fn cpu_windows(self, degraded: bool, seconds: Option<u64>) -> (u64, u64) {
        if self == Self::Soak {
            // Keep the native workload inside the existing low-memory worker cap.
            (6, seconds.unwrap_or(120).clamp(2, 600))
        } else {
            native_cpu_windows(self.extended(), degraded, seconds)
        }
    }

    pub(crate) fn wall_budget(self, args_limit: Option<u64>, gb_timeout: Option<u64>, cpu_secs: Option<u64>) -> u64 {
        args_limit.unwrap_or_else(|| match self {
            Self::Soak => (self.cpu_windows(false, cpu_secs).1 + 180).max(360),
            _ => gb_timeout.map_or(if self.extended() { 240 } else { 60 }, |secs| {
                secs.saturating_add(240).min(86_400)
            }),
        })
    }
}

pub(crate) fn format_run_profile(profile: RunProfile, gb: Option<u8>, custom_overrides: bool) -> String {
    let base = match (profile, custom_overrides) {
        (RunProfile::Soak, _) => "Soak",
        (RunProfile::Full, false) => "Full",
        (RunProfile::Full, true) => "Full·Custom",
        (RunProfile::Quick, false) => "Quick",
        (RunProfile::Quick, true) => "Custom",
    };
    match gb {
        Some(v) => format!("{base}·GB{v}"),
        None => base.to_string(),
    }
}

/// Workload selection is independent of the terminal view.
pub(crate) fn native_cpu_windows(full: bool, degraded: bool, seconds: Option<u64>) -> (u64, u64) {
    let multi = seconds
        .unwrap_or(if full && !degraded { 24 } else { 6 })
        .clamp(2, if full { 56 } else { 6 });
    let single = if !full && !degraded && seconds.is_none() { 3 } else { (multi / 3).clamp(2, 6) };
    (single, multi)
}

pub(crate) fn disk_target_mib(full: bool, degraded: bool, size: Option<u64>) -> u64 {
    size.unwrap_or(if full && !degraded { 1024 } else { 256 }).max(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_manifest_opt_out_is_independent_of_custom_manifests() {
        let parsed = Cli::try_parse_from([
            "yabs-ng", "run", "--net", "--no-remote-manifest", "--net-manifest", "custom.json",
        ]).unwrap();
        let Commands::Run(args) = parsed.command else { panic!("expected run command") };
        assert!(args.no_remote_manifest);
        assert_eq!(args.net_manifest.as_deref(), Some("custom.json"));
    }

    #[test]
    fn parses_decimal_and_hex_seeds_and_gb_version() {
        assert_eq!(parse_seed("0x59414253").unwrap(), 0x5941_4253);
        assert_eq!(parse_seed("0X12345678").unwrap(), 0x1234_5678);
        assert_eq!(parse_seed("42").unwrap(), 42);
        assert!(parse_seed("0xZZZ").is_err());
        for flag in ["--gb", "--geekbench"] {
            let parsed = Cli::try_parse_from(["yabs-ng", "run", flag, "6"]).unwrap();
            let Commands::Run(args) = parsed.command else { panic!("expected run command") };
            assert_eq!(args.gb, Some(6));
        }
        assert_eq!(parse_gb_version("6").unwrap(), 6);
        assert_eq!(parse_gb_version("7").unwrap(), 7);
        assert!(parse_gb_version("4").is_err());
    }

    #[test]
    fn formats_run_profile_labels() {
        assert_eq!(format_run_profile(RunProfile::Quick, None, false), "Quick");
        assert_eq!(format_run_profile(RunProfile::Full, None, false), "Full");
        assert_eq!(format_run_profile(RunProfile::Quick, Some(6), false), "Quick·GB6");
        assert_eq!(format_run_profile(RunProfile::Full, Some(7), false), "Full·GB7");
        assert_eq!(format_run_profile(RunProfile::Quick, None, true), "Custom");
        assert_eq!(format_run_profile(RunProfile::Full, None, true), "Full·Custom");
        assert_eq!(format_run_profile(RunProfile::Full, Some(6), true), "Full·Custom·GB6");
    }

    #[test]
    fn soak_profile_has_exclusive_flags_and_its_own_cpu_and_wall_budgets() {
        let read = |options: &[&str]| {
            let args = Cli::try_parse_from(["yabs-ng", "run", "--soak"].into_iter().chain(options.iter().copied())).unwrap();
            let Commands::Run(args) = args.command else { panic!("expected run command") };
            args
        };
        let args = read(&["--offline", "--no-upload", "--skip-mem", "--skip-disk"]);
        let profile = args.profile();
        assert_eq!(profile, RunProfile::Soak);
        assert_eq!(profile.cpu_windows(false, args.cpu_secs), (6, 120));
        assert_eq!(profile.cpu_windows(true, args.cpu_secs), (6, 120));
        assert_eq!(profile.wall_budget(args.max_duration, None, args.cpu_secs), 360);
        let args = read(&["--cpu-secs", "60", "--max-duration", "95"]);
        assert_eq!(profile.cpu_windows(false, args.cpu_secs), (6, 60));
        assert_eq!(profile.wall_budget(args.max_duration, None, args.cpu_secs), 95);
        assert_eq!(profile.cpu_windows(false, Some(180)), (6, 180));
        assert_eq!(profile.wall_budget(None, None, Some(600)), 780);
        assert_eq!(format_run_profile(profile, None, true), "Soak");
        for peer in ["--quick", "--full", "--gb"] {
            let mut command = vec!["yabs-ng", "run", "--soak", peer];
            if peer == "--gb" {
                command.push("6");
            }
            assert!(Cli::try_parse_from(command).is_err(), "{peer}");
        }
    }

    #[test]
    fn parses_run_subcommand_flags() {
        let parsed = Cli::try_parse_from([
            "yabs-ng",
            "run",
            "--full",
            "--simple",
            "--ascii",
            "--md-out",
            "report.md",
            "--offline",
            "--skip-disk",
            "--cpu-secs",
            "4",
            "--color",
            "never",
        ])
        .expect("parse run flags");
        match parsed.command {
            Commands::Run(args) => {
                assert!(args.full);
                assert!(args.simple);
                assert!(args.ascii);
                assert_eq!(args.md_out, Some(PathBuf::from("report.md")));
                assert!(args.offline);
                assert!(args.skip_disk);
                assert_eq!(args.cpu_secs, Some(4));
            }
            _ => panic!("expected Run command"),
        }
    }

    #[test]
    fn audit_view_is_independent_of_benchmark_profile() {
        let plan = |flag| {
            let parsed = Cli::try_parse_from(["yabs-ng", "run", flag]).unwrap();
            let Commands::Run(args) = parsed.command else {
                panic!("expected Run command")
            };
            (
                native_cpu_windows(args.full, false, args.cpu_secs),
                disk_target_mib(args.full, false, args.disk_mb),
            )
        };
        assert_eq!(plan("--audit"), plan("--quick"));
        assert_eq!(plan("--audit"), ((3, 6), 256));
        assert_eq!(plan("--full"), ((6, 24), 1024));
        assert!(Cli::try_parse_from(["yabs-ng", "run", "--simple", "--audit"]).is_err());
    }
}
