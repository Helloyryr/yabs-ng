use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

// The native CPU runs otherwise compete for the same cores under the test harness.
static NATIVE_CPU_RUN: Mutex<()> = Mutex::new(());

fn benchmark() -> Command {
    Command::new(
        std::env::var_os("YABS_TEST_BIN").unwrap_or_else(|| env!("CARGO_BIN_EXE_yabs-ng").into()),
    )
}

#[test]
fn invalid_disk_directory_is_an_error_before_any_benchmark() {
    let work = yabs_bench::cmd::TempDirGuard::new("yabs-invalid-disk").unwrap();
    let missing = work.path().join("does not exist");
    let file = work.path().join("regular file");
    std::fs::write(&file, b"").unwrap();
    for path in [missing, file] {
        let output = benchmark().args(["run", "--disk-dir"]).arg(path).output().unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("Choose an existing writable directory"));
    }
}

struct RunningBenchmark(Option<Child>);

impl RunningBenchmark {
    fn start(command: &mut Command) -> Self {
        Self(Some(command.stdout(Stdio::null()).stderr(Stdio::piped()).spawn().unwrap()))
    }

    fn wait_for<T>(&mut self, mut observation: impl FnMut() -> Option<T>) -> T {
        let deadline = Instant::now() + Duration::from_secs(18);
        loop {
            if let Some(value) = observation() {
                return value;
            }
            let child = self.0.as_mut().unwrap();
            assert!(child.try_wait().unwrap().is_none(), "benchmark exited before reaching the test workload");
            assert!(Instant::now() < deadline, "test workload did not start before the deadline");
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    fn interrupt(mut self, signal: i32) {
        let child = self.0.as_mut().unwrap();
        let start = Instant::now();
        assert_eq!(unsafe { libc::kill(child.id() as i32, signal) }, 0);
        while child.try_wait().unwrap().is_none() {
            assert!(start.elapsed() < Duration::from_secs(2), "signal {signal}: cleanup exceeded 2 s");
            std::thread::sleep(Duration::from_millis(10));
        }
        let output = self.0.take().unwrap().wait_with_output().unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(128 + signal), "{stderr}");
        assert!(stderr.contains("cleaned up temporary files and child processes"), "{stderr}");
        println!("signal {signal}: status {}, cleanup in {} ms", 128 + signal, start.elapsed().as_millis());
    }
}

impl Drop for RunningBenchmark {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            if child.try_wait().ok().flatten().is_none() {
                unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
                let end = Instant::now() + Duration::from_secs(2);
                while child.try_wait().ok().flatten().is_none() && Instant::now() < end {
                    std::thread::sleep(Duration::from_millis(10));
                }
                let _ = child.kill();
            }
            let _ = child.wait();
        }
    }
}

fn native_disk_file(directory: &Path) -> Option<PathBuf> {
    std::fs::read_dir(directory).ok()?.flatten()
        .map(|entry| entry.path().join("native.bin"))
        .find(|file| file.is_file())
}

#[test]
fn interrupt_removes_an_active_disk_workspace() {
    let _cpu_run = NATIVE_CPU_RUN.lock().unwrap_or_else(|err| err.into_inner());
    let work = yabs_bench::cmd::TempDirGuard::new("yabs-interrupt-disk").unwrap();
    for signal in [libc::SIGINT, libc::SIGTERM] {
        let mut process = RunningBenchmark::start(benchmark().args([
            "run", "--offline", "--skip-mem", "--cpu-secs", "2", "--disk-size", "32",
            "--force-native-disk", "--no-json", "--no-html", "--no-md", "--disk-dir",
        ]).arg(work.path()));
        let path = process.wait_for(|| native_disk_file(work.path()));
        process.interrupt(signal);
        assert!(!path.exists());
        assert_eq!(std::fs::read_dir(work.path()).unwrap().count(), 0);
        println!("signal {signal}: disk workspace is empty");
    }
}

fn consecutive_loopback_ports() -> (u16, u16, [std::net::TcpListener; 3]) {
    use std::net::TcpListener;

    (0..100).find_map(|_| {
        let first = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let min = first.local_addr().unwrap().port();
        let max = min.checked_add(2)?;
        let second = TcpListener::bind(("127.0.0.1", min + 1)).ok()?;
        let third = TcpListener::bind(("127.0.0.1", max)).ok()?;
        Some((min, max, [first, second, third]))
    }).expect("three consecutive local ports")
}

#[test]
fn interrupt_reaps_iperf_on_a_retry_port_and_prevents_further_retries() {
    use std::os::unix::fs::PermissionsExt;

    let _cpu_run = NATIVE_CPU_RUN.lock().unwrap_or_else(|err| err.into_inner());
    let work = yabs_bench::cmd::TempDirGuard::new("yabs-interrupt-tool").unwrap();
    let executable = work.path().join("iperf3");
    let pids = work.path().join("pids");
    let manifest = work.path().join("net.json");
    let (min, max, _listeners) = consecutive_loopback_ports();
    std::fs::write(&manifest, serde_json::json!({
        "version": 1, "nodes": [{
            "region": "Local", "provider": "Signal test", "protocol": "iperf3",
            "host": "127.0.0.1", "port": min, "port_max": max
        }]
    }).to_string()).unwrap();
    std::fs::write(&executable, r#"#!/bin/sh
if [ "$1" = "--version" ]; then
    printf '%s\n' 'iperf 3.21'
    exit 0
fi
while [ "$#" -gt 0 ]; do
    if [ "$1" = "-p" ]; then
        shift
        printf '%s\n' "$1" >> "$0.ports"
    fi
    shift
done
if [ "$(wc -l < "$0.ports")" -eq 1 ]; then
    printf '%s\n' 'iperf3: error - the server is busy running a test. try again later' >&2
    exit 1
fi
trap '' TERM
sleep 120 &
printf '%s %s\n' "$$" "$!" > "$YABS_TEST_PIDS.tmp"
mv "$YABS_TEST_PIDS.tmp" "$YABS_TEST_PIDS"
wait
"#).unwrap();
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
    let path = std::env::join_paths(
        std::iter::once(work.path().to_owned()).chain(
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        ),
    ).unwrap();

    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        let mut process = RunningBenchmark::start(benchmark().args([
            "run", "--net", "--no-auto-install", "--no-upload", "--skip-disk", "--skip-mem", "--cpu-secs", "2",
            "--no-json", "--no-html", "--no-md", "--net-manifest",
        ]).arg(&manifest).env("PATH", &path).env("YABS_TEST_PIDS", &pids));
        let ids = process.wait_for(|| std::fs::read_to_string(&pids).ok());
        process.interrupt(signal);
        let ids: Vec<i32> = ids.split_whitespace().map(|text| text.parse().unwrap()).collect();
        assert_eq!(ids.len(), 2);
        for pid in ids {
            assert_eq!(unsafe { libc::kill(pid, 0) }, -1, "process {pid} leaked");
            assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(libc::ESRCH));
        }
        let ports_file = executable.with_extension("ports");
        let attempts = std::fs::read_to_string(&ports_file).unwrap();
        let attempts: Vec<_> = attempts.lines().collect();
        assert_eq!(attempts.len(), 2, "signal must stop the third port");
        assert_ne!(attempts[0], attempts[1]);
        std::fs::remove_file(ports_file).unwrap();
        std::fs::remove_file(&pids).unwrap();
        println!("signal {signal}: stopped on retry port {}, tool and child no longer exist", attempts[1]);
    }
}

#[test]
fn short_budget_returns_partial_json_and_never_implicitly_enables_network() {
    let _cpu_run = NATIVE_CPU_RUN.lock().unwrap_or_else(|err| err.into_inner());
    let scratch = yabs_bench::cmd::TempDirGuard::new("yabs-short-budget").unwrap();
    let json_path = scratch.path().join("capped.json");
    let start = Instant::now();
    let result = benchmark()
        .env("YABS_WIDTH", "88")
        .args([
            "run",
            "--audit",
            "--max-duration",
            "2",
            "--skip-mem",
            "--skip-disk",
            "--json-out",
        ])
        .arg(&json_path)
        .output()
        .unwrap();
    assert!(start.elapsed() < Duration::from_secs(4));
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let output = String::from_utf8(result.stdout).unwrap();
    assert!(output.contains("Wall-clock cap"), "{output}");
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(json_path).unwrap()).unwrap();
    assert_eq!(report["network"]["offline_skipped"], true);
    assert_eq!(report["timings"]["budget_capped"], true);
    if cfg!(target_os = "macos") {
        for field in ["avg_steal_pct", "cgroup_throttled_pct", "psi_cpu_some_pct"] {
            assert_eq!(report["stability"][field]["value"], "unsupported_platform");
        }
    }
    let timings = &report["timings"];
    let stages = timings["stages"].as_array().unwrap();
    assert!(stages.iter().any(|stage| stage["stage"] == "cpu" && stage["state"] == "budget_capped"));
    let total = timings["total_ms"].as_u64().unwrap();
    let recorded: u64 = stages.iter().map(|stage| stage["elapsed_ms"].as_u64().unwrap()).sum();
    assert!((1..4000).contains(&total));
    assert!(recorded <= total);
    assert!(total - recorded < 500, "{timings}");
}

#[test]
fn local_manifest_is_validated_before_the_runner_starts() {
    let tomb = yabs_bench::cmd::TempDirGuard::new("yabs-invalid-manifest").unwrap();
    let scratch = tomb.path().join("manifest.json");
    for body in ["{invalid", r#"{"version":1,"nodes":[{"protocol":"https"}]}"#] {
        std::fs::write(&scratch, body).unwrap();
        let result = benchmark().args(["run", "--net", "--net-manifest"])
            .arg(&scratch).output().unwrap();
        assert_eq!(result.status.code(), Some(2));
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(stderr.contains("schema/JSON error") && !stderr.contains("panicked"), "{stderr}");
        assert!(result.stdout.is_empty());
    }
}

#[test]
fn zero_threads_is_rejected_by_the_cli() {
    let result = benchmark().args(["run", "--offline", "--threads", "0"]).output().unwrap();
    assert_eq!(result.status.code(), Some(2));
    let stderr = String::from_utf8(result.stderr).unwrap();
    assert!(stderr.contains("--threads") && !stderr.contains("panicked"), "{stderr}");
    assert!(result.stdout.is_empty());
}

#[test]
fn hex_seed_and_capped_threads_survive_plain_c_locale_at_50_columns() {
    let _cpu_run = NATIVE_CPU_RUN.lock().unwrap_or_else(|err| err.into_inner());
    let scratch = yabs_bench::cmd::TempDirGuard::new("yabs-narrow-seed").unwrap();
    let json_path = scratch.path().join("report.json");
    let result = benchmark()
        .env("LC_ALL", "C").env("NO_COLOR", "1").env("YABS_WIDTH", "50")
        .args([
            "run", "--offline", "--audit", "--skip-disk", "--skip-mem", "--cpu-secs", "2",
            "--seed", "0x59414253", "--threads", "999", "--no-redact", "--json-out",
        ])
        .arg(&json_path)
        .output().unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let terminal = String::from_utf8(result.stdout).unwrap();
    assert!(terminal.is_ascii() && !terminal.contains('\x1b'), "{terminal}");
    assert!(terminal.lines().all(|line| line.len() <= 50), "{terminal}");
    assert!(terminal.contains("0x59414253") && terminal.contains("Unredacted"), "{terminal}");
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(json_path).unwrap()).unwrap();
    assert_eq!(report["envelope"]["prng_seed"], 0x5941_4253u64);
    assert_eq!(report["envelope"]["redacted"], false);
    let used = report["cpu"]["threads_used"].as_u64().unwrap();
    let available = report["system"]["cpu"]["available_cpus"].as_array().unwrap().len().max(1);
    assert!((1..=available as u64).contains(&used), "{used} > {available}");
    assert!(used <= report["preflight"]["cpu_threads"].as_u64().unwrap());
}

#[test]
fn native_audit_cpu_only_reports_measured_slices() {
    let _cpu_run = NATIVE_CPU_RUN.lock().unwrap_or_else(|err| err.into_inner());
    let result = Command::new(env!("CARGO_BIN_EXE_yabs-ng"))
        .args([
            "run",
            "--audit",
            "--offline",
            "--skip-disk",
            "--skip-mem",
            "--cpu-secs",
            "2",
            "--json-out",
            "-",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let stages = report["timings"]["stages"].as_array().unwrap();
    assert!(stages
        .iter()
        .any(|stage| stage["stage"] == "cpu" && stage["state"] == "completed"));
    assert_eq!(report["preflight"]["skip_disk"], true);
    assert_eq!(report["disk"]["skipped_reason"], "skipped by --skip-disk");
    assert!(stages
        .iter()
        .any(|stage| stage["stage"] == "disk" && stage["state"] == "skipped"));
    assert!(!stages.iter().any(|stage| stage["stage"] == "disk_probe"));
    assert_eq!(report["envelope"]["run_profile"], "Custom");
    let cpu = &report["cpu"];
    assert_eq!(report["suite_revision"], 11);
    assert_eq!(cpu["sustained_p50_score"]["state"], "measured");
    assert!(cpu["sustained_p50_score"]["value"].as_f64().unwrap() > 0.0);
    let method = &cpu["method"];
    assert!(method["single_warmup_ms"].as_u64().unwrap() > 0);
    assert!(method["multi_warmup_ms"].as_u64().unwrap() > 0);
    let single_scores = method["single_slice_scores"].as_array().unwrap();
    let multi_scores = method["multi_slice_scores"].as_array().unwrap();
    // Each 2s phase evenly shortens one full 16-slice round.
    assert_eq!(single_scores.len(), 16, "{method}");
    assert_eq!(multi_scores.len(), 16, "{method}");
    assert!(single_scores.iter().all(|score| score.as_f64().unwrap() > 0.0));
    let measured_scores: Vec<_> = report["telemetry_series"].as_array().unwrap()
        .iter().filter(|sample| sample["ops_score"]["state"] == "measured")
        .map(|sample| sample["ops_score"]["value"].clone()).collect();
    assert_eq!(*multi_scores, measured_scores, "{method}");
    assert_eq!(cpu["telemetry_samples"], 16);
    let kernels = cpu["kernels"].as_array().unwrap();
    assert_eq!(kernels.len(), 8);
    assert_eq!(cpu["engine"], "native-v3-separate-task");
    assert!(cpu["subscores"]["ai_single"].as_f64().unwrap() > 0.0);
    assert!(cpu["subscores"]["ai_multi"].as_f64().unwrap() > 0.0);
    for kernel in kernels {
        assert_eq!(kernel["single_round_ops_per_sec"].as_array().unwrap().len(), 1);
        assert_eq!(kernel["multi_round_ops_per_sec"].as_array().unwrap().len(), 1);
    }
    let controls = &report["system"]["virt"]["layers"]["resource_controls"];
    if controls["cgroup_cpu_unlimited"] == true {
        let expected = serde_json::json!({"state": "unavailable", "value": "no_cpu_quota"});
        assert_eq!(report["stability"]["cgroup_throttled_pct"], expected);
        assert_eq!(controls["cgroup_throttled_period_pct"], expected);
    }
}

#[test]
fn cli_iperf_port_retry_and_all_busy_rating_are_preserved_in_the_report() {
    use std::os::unix::fs::PermissionsExt;

    let _cpu_run = NATIVE_CPU_RUN.lock().unwrap_or_else(|err| err.into_inner());
    let work = yabs_bench::cmd::TempDirGuard::new("yabs-cli-iperf-pool").unwrap();
    let (min, max, _listeners) = consecutive_loopback_ports();
    let (backup_min, backup_max, _backup_listeners) = consecutive_loopback_ports();
    let path = work.path().join("iperf3");
    std::fs::write(&path, r#"#!/bin/sh
if [ "$1" = "--version" ]; then
    printf '%s\n' 'iperf 3.21'
    exit 0
fi
while [ "$#" -gt 0 ]; do
    if [ "$1" = "-p" ]; then
        shift
        printf '%s\n' "$1" >> "$0.ports"
    fi
    shift
done
if [ "$YABS_TEST_IPERF_ALL_BUSY" = yes ] || [ "$(wc -l < "$0.ports")" -lt 3 ]; then
    printf '%s\n' 'iperf3: error - the server is busy running a test. try again later' >&2
    exit 1
fi
printf '%s\n' '{"end":{"sum_received":{"bits_per_second":420000000}}}'
"#).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
    let manifest = work.path().join("pool.json");
    std::fs::write(&manifest, serde_json::json!({
        "version": 1, "nodes": [{
            "region": "Local", "provider": "Test pool", "protocol": "iperf3",
            "host": "127.0.0.1", "port": min, "port_max": max
        }, {
            "region": "Local", "provider": "Backup", "protocol": "iperf3",
            "host": "127.0.0.1", "port": backup_min, "port_max": backup_max
        }]
    }).to_string()).unwrap();
    let search_path = std::env::join_paths(
        std::iter::once(work.path().to_owned()).chain(
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        ),
    ).unwrap();
    let run = |all_busy| {
        let output = benchmark()
            .args(["run", "--net", "--no-auto-install", "--no-upload", "--skip-mem", "--skip-disk", "--cpu-secs", "2",
                "--max-duration", "20", "--json-out", "-", "--net-manifest"])
            .arg(&manifest)
            .env("PATH", &search_path)
            .env("YABS_TEST_IPERF_ALL_BUSY", all_busy)
            .output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        serde_json::from_slice::<yabs_core::bench_model::ReportV1>(&output.stdout).unwrap()
    };
    let report = run("no");
    assert_eq!(report.schema_version, "1.4.0");
    assert_eq!(report.suite_revision, 11);
    assert!(report.network.iperf3_used);
    let node = &report.network.nodes[0];
    let attempts: Vec<u16> = std::fs::read_to_string(path.with_extension("ports")).unwrap()
        .lines().map(|port| port.parse().unwrap()).collect();
    assert_eq!(attempts.len(), 4);
    assert_eq!(attempts[..3].iter().collect::<std::collections::BTreeSet<_>>().len(), 3);
    assert_eq!((attempts[2], attempts[3]), (node.port, node.port));
    assert_eq!(node.status, "ok");
    assert_eq!((node.send_mbps, node.recv_mbps), (Some(420.0), Some(420.0)));
    assert_eq!(node.mirrors_tried, Some(1));
    assert_eq!(node.busy_retries, Some(2));
    assert_eq!(node.port_used, Some(node.port));

    let busy = run("yes");
    assert!(!busy.network.iperf3_used);
    assert_ne!(busy.network.unverified, Some(true));
    let node = &busy.network.nodes[0];
    assert_eq!(node.status, "busy");
    assert_eq!((node.mirrors_tried, node.busy_retries, node.port_used), (Some(2), Some(4), None));
    assert_eq!(busy.verdict.scorecard.network.health, yabs_core::rating::HealthStatus::Skip);
    assert!(busy.verdict.notes.iter().any(|note| note ==
        "1 regional iperf3 pool(s) busy on public mirrors; excluded from health penalty"));
    assert!(!busy.verdict.watches.iter().any(|watch| watch.contains("endpoints")));
}
