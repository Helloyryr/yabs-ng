use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use yabs_bench::cpu::{run_cpu_with_updates, CpuBenchConfig};
use yabs_bench::cmd::{signal_group, terminate_groups, ChildGroup};
use yabs_bench::disk::{run_disk_with_updates, DiskBenchConfig};
use yabs_bench::mem::{run_memory_with_updates, MemBenchConfig};
use yabs_bench::net::{run_network_with_updates, NetBenchConfig};
use yabs_core::bench_model::{DiskBenchResult, StageExecution, StageState};
use yabs_core::envelope::{IsolationMode, MeasurementEnvelope};
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::model::{PreflightPlan, SystemFingerprint};
use yabs_pal::storage::{self, DiskSpace};

const DISK_STAGE_LIMIT: Duration = Duration::from_secs(25);
const SOAK_DISK_STAGE_LIMIT: Duration = Duration::from_secs(60);
const DISK_PROBE_LIMIT: Duration = Duration::from_millis(500);
const IDLE_IO_WINDOW: Duration = Duration::from_millis(300);

#[derive(Serialize, Deserialize)]
pub(crate) struct HostProbe {
    pub directory: PathBuf,
    pub disk_capacity_bytes: u64,
    pub disk_unavailable: Option<String>,
    pub system: SystemFingerprint,
    pub envelope: MeasurementEnvelope,
}

pub(crate) fn disk_stage_window(elapsed: Duration, extended: bool) -> Duration {
    let cap = if extended { SOAK_DISK_STAGE_LIMIT } else { DISK_STAGE_LIMIT };
    cap.saturating_sub(elapsed)
}

pub(crate) fn disk_probe_window(elapsed: Duration, extended: bool) -> Duration {
    DISK_PROBE_LIMIT.min(disk_stage_window(elapsed, extended))
}

#[derive(Serialize, Deserialize)]
pub enum Work {
    Host {
        cwd: PathBuf,
        requested_dir: Option<PathBuf>,
        skip_disk: bool,
        redact: bool,
        seed: u64,
    },
    Cpu {
        config: CpuBenchConfig,
        system: Box<SystemFingerprint>,
        preflight: PreflightPlan,
        isolation: IsolationMode,
    },
    Memory {
        seed: u64,
        threads: usize,
        workload_cpus: Vec<usize>,
        available_cpus: Vec<usize>,
        available_memory: Option<u64>,
    },
    Disk {
        config: DiskBenchConfig,
        directory: PathBuf,
    },
    DiskProbe {
        directory: PathBuf,
        seed: u64,
    },
    Network(NetBenchConfig),
    Share(Box<crate::share::ShareRequest>),
}

pub struct Budget {
    deadline: Instant,
    pub stages: Vec<StageExecution>,
    pub started_programs: Vec<String>,
}

impl Budget {
    pub fn new(start: Instant, seconds: u64) -> Self {
        let deadline = start + Duration::from_secs(seconds);
        yabs_bench::cmd::set_run_deadline(deadline);
        Self {
            deadline,
            stages: Vec::new(),
            started_programs: Vec::new(),
        }
    }

    pub fn remaining(&self) -> Duration {
        self.deadline.saturating_duration_since(Instant::now())
    }

    pub fn execute<T: serde::de::DeserializeOwned>(
        &mut self,
        name: &str,
        cap_secs: u64,
        work: Work,
    ) -> Option<T> {
        self.execute_window(name, Duration::from_secs(cap_secs), work)
    }

    pub fn execute_window<T: serde::de::DeserializeOwned>(
        &mut self,
        name: &str,
        cap: Duration,
        work: Work,
    ) -> Option<T> {
        let start = Instant::now();
        let allotted = self.remaining().min(cap);
        let (result, state) = if allotted < Duration::from_millis(100) {
            (None, StageState::BudgetCapped)
        } else if yabs_bench::cmd::is_aborted() {
            (None, StageState::Skipped)
        } else {
            match supervise(work, start + allotted, &mut self.started_programs) {
                Ok(result) => result,
                Err(err) => {
                    eprintln!("[yabs-ng] {name} worker: {err}");
                    (None, StageState::Failed)
                }
            }
        };
        self.record(name, state, start.elapsed());
        result
    }

    pub fn record(&mut self, name: &str, state: StageState, elapsed: Duration) {
        self.stages.push(StageExecution {
            stage: name.into(),
            state,
            elapsed_ms: elapsed.as_millis() as u64,
        });
    }

    pub fn last_state(&self) -> Option<StageState> {
        self.stages.last().map(|stage| stage.state)
    }

    pub fn mark_last_skipped(&mut self) {
        if let Some(stage) = self
            .stages
            .last_mut()
            .filter(|s| s.state == StageState::Completed)
        {
            stage.state = StageState::Skipped;
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Request {
    budget_ms: u64,
    work: Work,
}

#[derive(Serialize, Deserialize)]
struct Reply<T> {
    capped: bool,
    result: T,
    operation_limit_ms: Option<u64>,
}

#[derive(Serialize, Deserialize)]
struct ToolLaunch {
    started_program: String,
}

#[derive(Deserialize, Serialize)]
struct ToolReaped {
    reaped_group: i32,
}

#[derive(Deserialize)]
struct ToolGroup {
    active_group: i32,
}

fn read_reply<T: serde::de::DeserializeOwned>(
    line: &[u8],
    started_programs: &mut Vec<String>,
    tool_groups: &mut HashSet<i32>,
) -> Option<Reply<T>> {
    if let Ok(launch) = serde_json::from_slice::<ToolLaunch>(line) {
        if !started_programs.contains(&launch.started_program) {
            started_programs.push(launch.started_program);
        }
        None
    } else if let Ok(start) = serde_json::from_slice::<ToolGroup>(line) {
        if start.active_group > 0 {
            tool_groups.insert(start.active_group);
        }
        None
    } else if let Ok(exit) = serde_json::from_slice::<ToolReaped>(line) {
        tool_groups.remove(&exit.reaped_group);
        None
    } else {
        serde_json::from_slice(line).ok()
    }
}

pub(crate) fn share_report(
    request: crate::share::ShareRequest,
    deadline: Instant,
) -> crate::share::ShareResult {
    use crate::share::ShareResult;
    if yabs_bench::cmd::abort_signal().is_some() {
        return ShareResult::unavailable("upload interrupted");
    }
    // Reserve time for the existing process-group termination and pipe drain.
    let now = Instant::now();
    let allotted = deadline.saturating_duration_since(now)
        .min(crate::share::MAX_WAIT)
        .saturating_sub(Duration::from_millis(400));
    if allotted.is_zero() {
        return ShareResult::unavailable("wall-clock budget reached");
    }
    let outcome = supervise(Work::Share(Box::new(request)), now + allotted, &mut Vec::new());
    if yabs_bench::cmd::abort_signal().is_some() {
        return ShareResult::unavailable("upload interrupted");
    }
    match outcome {
        Ok((Some(result), _)) => result,
        Ok((None, StageState::BudgetCapped)) => ShareResult::unavailable("upload timed out"),
        _ => ShareResult::unavailable("upload worker did not complete"),
    }
}

// Each stage has a separately killable process group. A blocked kernel I/O call
// cannot keep the report collector waiting for a worker or a pipe to close.
fn supervise<T: serde::de::DeserializeOwned>(
    work: Work,
    deadline: Instant,
    started_programs: &mut Vec<String>,
) -> io::Result<(Option<T>, StageState)> {
    let budget_ms = deadline
        .saturating_duration_since(Instant::now())
        .as_millis() as u64;
    let request = serde_json::to_vec(&Request { budget_ms, work })?;
    let mut command = Command::new(std::env::current_exe()?);
    command.arg("__benchmark-worker");
    supervise_child(command, request, deadline, started_programs)
}

fn supervise_child<T: serde::de::DeserializeOwned>(
    mut command: Command,
    request: Vec<u8>,
    deadline: Instant,
    started_programs: &mut Vec<String>,
) -> io::Result<(Option<T>, StageState)> {
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    let mut child = ChildGroup::spawn(&mut command)?;
    let mut input = child.child().stdin.take().expect("worker input is piped");
    std::thread::spawn(move || {
        let _ = input.write_all(&request);
    });
    let output = child.child().stdout.take().expect("worker output is piped");
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output)
            .split(b'\n')
            .map_while(Result::ok)
        {
            if send.send(line).is_err() {
                break;
            }
        }
    });

    let mut reply = None;
    let mut operation_deadline = None;
    let mut tool_groups = HashSet::new();
    let outcome = loop {
        while let Ok(line) = receive.try_recv() {
            if let Some(message) = read_reply::<T>(&line, started_programs, &mut tool_groups) {
                operation_deadline = message
                    .operation_limit_ms
                    .map(|ms| Instant::now() + Duration::from_millis(ms));
                reply = Some(message);
            }
        }
        if Instant::now()
            >= operation_deadline.map_or(deadline, |operation| operation.min(deadline))
            || yabs_bench::cmd::is_aborted()
        {
            for &group in &tool_groups {
                signal_group(group, libc::SIGTERM);
            }
            break Ok(StageState::BudgetCapped);
        }
        match child.child().try_wait() {
            Ok(Some(status)) => break Ok(if status.success() { StageState::Completed } else { StageState::Failed }),
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(error) => break Err(error),
        }
    };

    // Finish the worker first so it cannot launch more tools. Then collect any
    // registrations or results written while the worker was shutting down.
    drop(child);
    let drain_deadline = Instant::now() + Duration::from_millis(30);
    while let Ok(line) = receive.recv_timeout(drain_deadline.saturating_duration_since(Instant::now())) {
        if let Some(message) = read_reply::<T>(&line, started_programs, &mut tool_groups) {
            reply = Some(message);
        }
    }
    terminate_groups(&tool_groups);

    let mut state = outcome?;
    if state == StageState::Completed {
        state = match &reply {
            Some(r) if r.capped => StageState::BudgetCapped,
            Some(_) => StageState::Completed,
            None => StageState::Failed,
        };
    }
    Ok((reply.map(|message| message.result), state))
}

fn reply(result: impl Serialize) -> io::Result<()> {
    reply_with_limit(result, None)
}

pub(crate) fn with_disk_pressure(remaining: Duration, run: impl FnOnce() -> DiskBenchResult) -> DiskBenchResult {
    let mut reader = yabs_pal::telemetry::HotReaders::open(None, &[]);
    let mut sample = || reader.sample_psi_io_some_us();
    let idle = cfg!(target_os = "linux").then(|| {
        idle_disk_pressure(&mut sample, |window| {
            let start = Instant::now();
            (remaining >= window + DISK_PROBE_LIMIT && yabs_bench::cmd::interruptible_sleep(window))
                .then(|| start.elapsed())
        })
    });
    let mut result = settle_disk_pressure(sample, run);
    result.idle_io_psi_pct = idle;
    result
}

fn idle_disk_pressure(
    mut sample: impl FnMut() -> Metric<u64>,
    wait: impl FnOnce(Duration) -> Option<Duration>,
) -> Metric<f64> {
    let start = sample();
    start.and_then(|_| {
        let Some(elapsed) = wait(IDLE_IO_WINDOW).filter(|&window| window >= IDLE_IO_WINDOW) else {
            return Metric::Unavailable(UnavailReason::InsufficientSamples);
        };
        yabs_bench::disk::compute_psi_io_pct(start, sample(), elapsed).map(|pct| pct.min(100.0))
    })
}

fn settle_disk_pressure(
    mut sample: impl FnMut() -> Metric<u64>,
    run: impl FnOnce() -> DiskBenchResult,
) -> DiskBenchResult {
    // The supervisor outlives a blocked worker and can read the counter at its deadline.
    let start = sample();
    let wall = Instant::now();
    let mut disk = run();
    let pressure = yabs_bench::disk::compute_psi_io_pct(start, sample(), wall.elapsed());
    if pressure.value().is_some() || disk.psi_io_some_pct.value().is_none() {
        disk.psi_io_some_pct = pressure;
    }
    disk
}

fn reply_with_limit(result: impl Serialize, operation_limit_ms: Option<u64>) -> io::Result<()> {
    let message = Reply {
        capped: yabs_bench::cmd::is_aborted(),
        result,
        operation_limit_ms,
    };
    write_message(message)
}

fn write_message(message: impl Serialize) -> io::Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &message)?;
    writeln!(out)?;
    out.flush()
}

fn run_worker() -> io::Result<()> {
    let Request { budget_ms, work } = serde_json::from_reader(io::stdin().take(4 * 1024 * 1024))?;
    let margin_ms = if matches!(work, Work::DiskProbe { .. }) {
        20
    } else {
        200
    };
    yabs_bench::cmd::set_worker_budget(Duration::from_millis(budget_ms.saturating_sub(margin_ms)));
    if matches!(work, Work::Disk { .. } | Work::Network(_)) {
        yabs_bench::cmd::set_tool_observers(
            |program| { let _ = write_message(ToolLaunch { started_program: program.into() }); },
            |group| { let _ = write_message(ToolReaped { reaped_group: group }); },
        );
    }
    match work {
        Work::Share(request) => reply(crate::share::upload(
            *request,
            yabs_bench::cmd::worker_time_remaining().unwrap_or_default(),
        )),
        Work::Host {
            cwd,
            requested_dir,
            skip_disk,
            redact,
            seed,
        } => {
            use yabs_pal::Platform;
            let selection = if skip_disk && requested_dir.is_none() {
                Ok((cwd.clone(), DiskSpace::default()))
            } else {
                storage::select_disk_workdir(requested_dir.as_deref(), &cwd)
            };
            let (directory, disk_space, unavailable) = match selection {
                Ok((directory, capacity)) => (directory, capacity, None),
                Err(error) => {
                    if let Some(directory) = requested_dir {
                        return reply(Err::<HostProbe, _>(format!(
                            "--disk-dir {}: {error}. Choose an existing writable directory.",
                            directory.display()
                        )));
                    }
                    (cwd, DiskSpace::default(), Some(error.to_string()))
                }
            };
            let disk_unavailable = unavailable.or_else(|| {
                storage::detect_non_local_fs(&directory)
                    .filter(|_| !storage::is_tmpfs(&directory))
                    .map(|kind| format!("{} is on {kind}; skipping local disk measurement", directory.display()))
            });
            let system = yabs_pal::NativePlatform.fingerprint(&directory);
            let envelope = yabs_pal::build_envelope_with_digest(
                env!("CARGO_PKG_VERSION"),
                seed,
                redact,
                &system,
                "unavailable".into(),
            );
            // Keep the observed metadata even if hashing a cold binary exceeds the budget.
            let mut probe = HostProbe {
                directory, disk_capacity_bytes: disk_space.total_bytes,
                disk_unavailable, system, envelope,
            };
            reply(Ok::<_, String>(&probe))?;
            probe.envelope.binary_sha256 = yabs_pal::identity::self_binary_sha256();
            reply(Ok::<_, String>(probe))
        }
        Work::Cpu {
            config,
            system,
            preflight,
            isolation,
        } => {
            let (cpu, telemetry, capped) = run_cpu_with_updates(
                &config, &system, &preflight, &isolation,
                |cpu, telemetry| { let _ = reply((cpu, telemetry)); },
            );
            write_message(Reply { capped, result: (cpu, telemetry), operation_limit_ms: None })
        }
        Work::Memory {
            seed,
            threads,
            workload_cpus,
            available_cpus,
            available_memory,
        } => reply(run_memory_with_updates(
            &MemBenchConfig {
                seed,
                threads,
                workload_cpus: &workload_cpus,
                available_cpus: &available_cpus,
                avail_mem_bytes: available_memory,
            },
            |partial| {
                let _ = reply(partial);
            },
        )),
        Work::Disk { config, directory } => reply(run_disk_with_updates(
            &config,
            &directory,
            |partial, limit| {
                let _ = reply_with_limit(partial, limit);
            },
        )),
        Work::DiskProbe { directory, seed } => {
            reply(yabs_bench::disk::probe_storage(&directory, seed))
        }
        Work::Network(config) => reply(run_network_with_updates(&config, |partial| {
            let _ = reply(partial);
        })),
    }
}

pub fn worker_main() -> ExitCode {
    yabs_bench::cmd::install_signal_handlers();
    match run_worker() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("[yabs-ng] benchmark worker: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_disk_pressure_is_measured_in_a_separate_window() {
        let mut totals = [100_000, 106_000, 200_000].into_iter().map(Metric::Measured);
        let idle = idle_disk_pressure(|| totals.next().unwrap(), |window| {
            assert_eq!(window, Duration::from_millis(300));
            Some(window)
        });
        assert_eq!(idle, Metric::Measured(2.0));
        assert_eq!(totals.next(), Some(Metric::Measured(200_000)));
        assert_eq!(idle_disk_pressure(|| Metric::Measured(100_000), |_| None),
            Metric::Unavailable(UnavailReason::InsufficientSamples));
    }

    #[test]
    fn disk_supervisor_settles_pressure_after_a_blocked_worker_is_capped() {
        let mut disk = yabs_bench::disk::disk_unavailable(32, "1M still in progress".into());
        disk.latency_4k.push(yabs_core::bench_model::DiskLatencyProbe {
            iodepth: 1,
            p50_ms: 2.0,
            p99_ms: 138.2,
            operations: 500,
        });
        let checkpoint = serde_json::json!({
            "capped": false, "result": disk, "operation_limit_ms": 80
        }).to_string();
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "printf '%s\\n' \"$1\"; exec sleep 4", "worker", &checkpoint]);
        let mut totals = [Metric::Measured(1_000), Metric::Measured(21_000)].into_iter();
        let mut state = StageState::Failed;
        let result = settle_disk_pressure(
            || totals.next().unwrap(),
            || {
                let (partial, observed) = supervise_child::<DiskBenchResult>(
                    command, Vec::new(), Instant::now() + Duration::from_secs(2), &mut Vec::new()
                ).unwrap();
                state = observed;
                partial.unwrap()
            },
        );
        assert_eq!(state, StageState::BudgetCapped);
        assert_eq!(result.test_file_size_mb, 32);
        assert_eq!(result.latency_4k[0].p99_ms, 138.2);
        assert!(result.psi_io_some_pct.value().is_some_and(|pct| pct > 0.0), "{result:?}");
    }

    #[test]
    fn stalled_operation_keeps_the_checkpoint_and_obeys_its_deadline() {
        let mut command = Command::new("/bin/sh");
        command.args([
            "-c",
            "printf '%s\\n' '{\"capped\":false,\"result\":4,\"operation_limit_ms\":75}' '{\"started_program\":\"/tmp/fio\"}'; sleep 4",
        ]);
        let start = Instant::now();
        let mut programs = Vec::new();
        let (result, state) =
            supervise_child::<u8>(command, Vec::new(), start + Duration::from_secs(2), &mut programs).unwrap();
        assert_eq!((result, state), (Some(4), StageState::BudgetCapped));
        assert_eq!(programs, ["/tmp/fio"]);
        assert!(start.elapsed() < Duration::from_millis(850));
    }
}
