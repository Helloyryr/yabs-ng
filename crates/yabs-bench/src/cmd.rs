use flate2::read::GzDecoder;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use tar::{Archive, EntryType};

mod resources;
pub use resources::{cleanup_resources, signal_group, terminate_groups, ChildGroup};
pub(crate) use resources::{register_dir, remove_dir};

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);
static ABORT_SIGNAL: AtomicI32 = AtomicI32::new(0);
static WORKER_DEADLINE: OnceLock<Instant> = OnceLock::new();
static RUN_DEADLINE: OnceLock<Instant> = OnceLock::new();
static REQUESTED_TOOL_DIR: OnceLock<PathBuf> = OnceLock::new();
static TOOL_LAUNCH_OBSERVER: OnceLock<fn(&str)> = OnceLock::new();
static TOOL_EXIT_OBSERVER: OnceLock<fn(i32)> = OnceLock::new();

pub fn set_tool_observers(started: fn(&str), reaped: fn(i32)) {
    let _ = TOOL_LAUNCH_OBSERVER.set(started);
    let _ = TOOL_EXIT_OBSERVER.set(reaped);
}

pub fn set_requested_tool_dir(path: PathBuf) {
    let _ = REQUESTED_TOOL_DIR.set(path);
}

pub fn set_run_deadline(deadline: Instant) {
    let _ = RUN_DEADLINE.set(deadline);
}

pub fn set_worker_budget(duration: Duration) {
    let _ = WORKER_DEADLINE.set(Instant::now() + duration);
}

pub fn worker_time_remaining() -> Option<Duration> {
    WORKER_DEADLINE.get().map(|deadline| deadline.saturating_duration_since(Instant::now()))
}

extern "C" fn handle_termination_signal(sig: libc::c_int) {
    let _ = ABORT_SIGNAL.compare_exchange(0, sig, Ordering::Relaxed, Ordering::Relaxed);
}

/// Leave all I/O, process termination and cleanup to normal control flow.
pub fn install_signal_handlers() {
    resources::enable_child_reaping();
    // SAFETY: sigaction with async-signal-safe handler and zeroed sa_mask
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = handle_termination_signal as *const () as usize;
        libc::sigemptyset(&mut sa.sa_mask);
        sa.sa_flags = 0;
        for sig in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
            libc::sigaction(sig, &sa, std::ptr::null_mut());
        }
    }
}

pub fn abort_signal() -> Option<i32> {
    let sig = ABORT_SIGNAL.load(Ordering::SeqCst);
    if sig != 0 { Some(sig) } else { None }
}

pub fn is_aborted() -> bool {
    ABORT_SIGNAL.load(Ordering::Relaxed) != 0
        || worker_time_remaining().is_some_and(|left| left.is_zero())
        || RUN_DEADLINE.get().is_some_and(|deadline| Instant::now() >= *deadline)
}

/// 可中断休眠：每 50ms 轮询中断标志，收到 SIGINT/SIGTERM 立刻返回 false 以便上层执行 Drop 清理
pub fn interruptible_sleep(duration: Duration) -> bool {
    let deadline = Instant::now() + duration;
    while Instant::now() < deadline {
        if is_aborted() {
            return false;
        }
        let rem = deadline.saturating_duration_since(Instant::now());
        thread::sleep(rem.min(Duration::from_millis(50)));
    }
    !is_aborted()
}

pub struct CmdOutput {
    pub success: bool,
    pub timed_out: bool,
    pub stdout: String,
    pub stderr: String,
    pub last_line: String,
}

/// RAII 临时沙箱目录守卫：自动避开 noexec / SELinux 限制目录，退出时自动销毁所有拉取的外部二进制
pub struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    pub fn new(prefix: &str) -> io::Result<Self> {
        Self::new_in(prefix, candidate_exec_bases(), is_mounted_noexec)
    }

    fn new_in(prefix: &str, bases: Vec<PathBuf>, noexec: impl Fn(&Path) -> bool) -> io::Result<Self> {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir_name = format!("{prefix}-{}-{seq}", std::process::id());

        for base in bases {
            if fs::create_dir_all(&base).is_err() {
                continue;
            }
            if noexec(&base) {
                continue;
            }
            let cand = base.join(&dir_name);
            if fs::DirBuilder::new().mode(0o700).create(&cand).is_err() {
                continue;
            }
            register_dir(&cand);
            let temp = Self { path: cand };
            if verify_dir_executable(temp.path()) {
                return Ok(temp);
            }
        }

        // 兜底回退至系统默认临时目录
        Err(io::Error::new(io::ErrorKind::PermissionDenied, "no writable executable temporary directory"))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        remove_dir(&self.path);
    }
}

pub fn candidate_exec_bases() -> Vec<PathBuf> {
    let mut bases = Vec::new();
    let mut push_unique = |p: PathBuf| {
        if !p.as_os_str().is_empty() && !bases.contains(&p) {
            bases.push(p);
        }
    };

    if let Some(requested) = REQUESTED_TOOL_DIR.get() {
        push_unique(requested.clone());
    }
    push_unique(std::env::temp_dir());
    push_unique(PathBuf::from("/tmp"));
    push_unique(PathBuf::from("/var/tmp"));
    if let Ok(cwd) = std::env::current_dir() {
        push_unique(cwd);
    }
    if let Some(custom) = std::env::var_os("YABS_TMPDIR") {
        push_unique(PathBuf::from(custom));
    }
    if let Some(xdg) = std::env::var_os("XDG_RUNTIME_DIR") {
        push_unique(PathBuf::from(xdg));
    }
    #[cfg(target_os = "linux")]
    push_unique(PathBuf::from("/dev/shm"));
    if let Some(home) = std::env::var_os("HOME") {
        push_unique(PathBuf::from(home).join(".cache").join("yabs-ng"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        push_unique(cwd.join(".yabs-ng-tmp"));
    }
    bases
}

#[cfg(target_os = "linux")]
fn is_mounted_noexec(path: &Path) -> bool {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    const ST_NOEXEC_FLAG: u64 = 8; // Linux MS_NOEXEC / ST_NOEXEC

    let Ok(cpath) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: zeroed libc::statvfs passed to POSIX statvfs with NUL-terminated path
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(cpath.as_ptr(), &mut st) };
    rc == 0 && ((st.f_flag as u64) & ST_NOEXEC_FLAG) != 0
}

#[cfg(not(target_os = "linux"))]
fn is_mounted_noexec(_path: &Path) -> bool {
    false
}

// A concurrent fork can temporarily inherit the writer until exec closes it.
// Retry only failed launches, never a child's exit or a permission error.
fn retry_text_busy<T>(mut launch: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for delay in [5, 10, 15, 20, 20] {
        match launch() {
            Err(e) if e.raw_os_error() == Some(libc::ETXTBSY) => {
                thread::sleep(Duration::from_millis(delay));
            }
            result => return result,
        }
    }
    launch()
}

fn command_succeeds(command: &mut Command) -> bool {
    command.stdout(Stdio::null()).stderr(Stdio::null());
    retry_text_busy(|| command.spawn())
        .and_then(|mut child| child.wait())
        .is_ok_and(|status| status.success())
}

/// 实测目标目录是否允许创建并执行脚本，同时识别 noexec 挂载与 SELinux 拒绝执行策略
fn verify_dir_executable(dir: &Path) -> bool {
    use std::io::Write;
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let probe = dir.join(format!(".yabs-exec-probe-{}-{seq}", std::process::id()));
    let Ok(mut file) = File::create_new(&probe) else {
        return false;
    };
    let ready = file.write_all(b"#!/bin/sh\nexit 0\n")
        .and_then(|()| file.set_permissions(fs::Permissions::from_mode(0o700)));
    drop(file);
    let ok = ready.is_ok() && (!Path::new("/bin/sh").exists()
        || command_succeeds(&mut Command::new(&probe)));
    let _ = fs::remove_file(&probe);
    ok
}

pub fn command_exists(program: &str) -> bool {
    command_succeeds(Command::new(program).arg("--version"))
}

pub fn which_program(program: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let cand = dir.join(program);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

pub fn run_with_timeout(
    program: &str,
    args: &[&str],
    timeout: Duration,
) -> io::Result<CmdOutput> {
    run_with_timeout_streaming(program, args, timeout, |_, _| {})
}

/// 带超时与逐行流式回调的子进程执行器：每秒触发一次心跳回调
pub fn run_with_timeout_streaming<F>(
    program: &str,
    args: &[&str],
    timeout: Duration,
    mut on_tick: F,
) -> io::Result<CmdOutput>
where
    F: FnMut(&str, u64),
{
    if is_aborted() {
        return Ok(CmdOutput {
            success: false,
            timed_out: false,
            stdout: String::new(),
            stderr: "interrupted by signal".to_string(),
            last_line: String::new(),
        });
    }

    let mut cmd = Command::new(program);
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut group = if let Some(observer) = TOOL_LAUNCH_OBSERVER.get() {
        let group = ChildGroup::spawn_supervised_tool(&mut cmd)?;
        observer(program);
        group
    } else {
        ChildGroup::spawn(&mut cmd)?
    };
    drop(cmd);

    let out_pipe = group.child().stdout.take();
    let mut err_pipe = group.child().stderr.take();
    let last_line = Arc::new(Mutex::new(String::new()));
    let last_line_c = Arc::clone(&last_line);

    let out_reader = thread::spawn(move || {
        let mut full = String::new();
        if let Some(p) = out_pipe {
            let mut reader = BufReader::new(p);
            let mut line = String::new();
            while let Ok(n) = reader.read_line(&mut line) {
                if n == 0 {
                    break;
                }
                full.push_str(&line);
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    if let Ok(mut guard) = last_line_c.lock() {
                        *guard = trimmed.to_string();
                    }
                }
                line.clear();
            }
        }
        full
    });

    let err_reader = thread::spawn(move || {
        let mut s = String::new();
        if let Some(ref mut p) = err_pipe {
            let _ = p.read_to_string(&mut s);
        }
        s
    });

    let start = Instant::now();
    let mut last_tick_sec = u64::MAX;
    let mut last_reported = String::new();
    let mut timed_out = false;

    let status = loop {
        if let Some(st) = group.child().try_wait()? {
            break Some(st);
        }
        let elapsed_s = start.elapsed().as_secs();
        let current_line = last_line.lock().map(|g| g.clone()).unwrap_or_default();
        if elapsed_s != last_tick_sec || current_line != last_reported {
            on_tick(&current_line, elapsed_s);
            last_tick_sec = elapsed_s;
            last_reported = current_line;
        }
        if is_aborted() {
            break None;
        }
        if start.elapsed() >= timeout {
            timed_out = true;
            break None;
        }
        thread::sleep(Duration::from_millis(20));
    };

    drop(group);
    while (!out_reader.is_finished() || !err_reader.is_finished()) && status.is_some()
        && start.elapsed() < timeout && !is_aborted()
    {
        thread::sleep(Duration::from_millis(5));
    }
    let complete = out_reader.is_finished() && err_reader.is_finished();
    let stdout = if out_reader.is_finished() { out_reader.join().unwrap_or_default() } else { String::new() };
    let stderr = if err_reader.is_finished() { err_reader.join().unwrap_or_default() } else { String::new() };
    let final_line = last_line.lock().map(|g| g.clone()).unwrap_or_default();

    Ok(CmdOutput {
        success: complete && !timed_out && status.map(|s| s.success()).unwrap_or(false),
        timed_out,
        stdout,
        stderr,
        last_line: final_line,
    })
}

pub fn download_file(url: &str, dest: &Path, timeout_secs: u64) -> Result<(), String> {
    let dest_str = dest.to_string_lossy().into_owned();
    let timeout = Duration::from_secs(timeout_secs.max(15));
    if command_exists("curl") {
        let out = run_with_timeout(
            "curl",
            &[
                "-fsSL",
                "--connect-timeout",
                "10",
                "--retry",
                "2",
                url,
                "-o",
                &dest_str,
            ],
            timeout,
        )
        .map_err(|e| format!("failed to spawn curl: {e}"))?;
        if out.success && dest.is_file() {
            return Ok(());
        }
        return Err(format!("curl failed for {url}: {}", out.stderr.trim()));
    }
    if command_exists("wget") {
        let out = run_with_timeout(
            "wget",
            &["-q", "-T", "10", "-t", "2", url, "-O", &dest_str],
            timeout,
        )
        .map_err(|e| format!("failed to spawn wget: {e}"))?;
        if out.success && dest.is_file() {
            return Ok(());
        }
        return Err(format!("wget failed for {url}: {}", out.stderr.trim()));
    }
    Err("neither curl nor wget is available for external download".to_string())
}

fn strip_first_component_safe(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    let mut dropped_first = false;
    for comp in path.components() {
        match comp {
            Component::CurDir => continue,
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
            Component::Normal(part) => {
                if !dropped_first {
                    dropped_first = true;
                } else {
                    out.push(part);
                }
            }
        }
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

/// 纯 Rust 内嵌 tar.gz 解压（等效 `--strip-components=1`），无需依赖宿主机 `tar` 命令，并防御路径穿越
pub fn extract_tar_gz(archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let file = File::open(archive_path)
        .map_err(|e| format!("failed to open archive {:?}: {e}", archive_path))?;
    let gz = GzDecoder::new(file);
    let mut archive = Archive::new(gz);

    let entries = archive
        .entries()
        .map_err(|e| format!("invalid tar.gz archive: {e}"))?;

    for entry_res in entries {
        let mut entry = entry_res.map_err(|e| format!("corrupt tar entry: {e}"))?;
        let raw_path = entry
            .path()
            .map_err(|e| format!("invalid entry path: {e}"))?
            .into_owned();
        let Some(rel_path) = strip_first_component_safe(&raw_path) else {
            continue;
        };
        let out_path = dest_dir.join(&rel_path);
        let entry_type = entry.header().entry_type();
        let mode = entry.header().mode().unwrap_or(0o644) & 0o777;

        match entry_type {
            EntryType::Directory => {
                fs::create_dir_all(&out_path)
                    .map_err(|e| format!("failed to create dir {:?}: {e}", out_path))?;
            }
            EntryType::Regular => {
                if let Some(parent) = out_path.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("failed to create parent dir {:?}: {e}", parent))?;
                }
                let mut out_file = File::create(&out_path)
                    .map_err(|e| format!("failed to create file {:?}: {e}", out_path))?;
                io::copy(&mut entry, &mut out_file)
                    .map_err(|e| format!("failed to extract {:?}: {e}", out_path))?;
                drop(out_file);
                let _ = fs::set_permissions(&out_path, fs::Permissions::from_mode(mode));
            }
            EntryType::Symlink => {
                if let Ok(Some(link_target)) = entry.link_name() {
                    let safe_target = !link_target.is_absolute()
                        && link_target
                            .components()
                            .all(|c| !matches!(c, Component::ParentDir | Component::RootDir));
                    if safe_target {
                        if let Some(parent) = out_path.parent() {
                            let _ = fs::create_dir_all(parent);
                        }
                        let _ = std::os::unix::fs::symlink(link_target.as_ref(), &out_path);
                    }
                }
            }
            _ => {}
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use flate2::Compression;

    #[test]
    fn transient_text_busy_retries_until_launch_succeeds() {
        let mut attempts = 0;
        let result = retry_text_busy(|| {
            attempts += 1;
            if attempts < 3 {
                Err(io::Error::from_raw_os_error(libc::ETXTBSY))
            } else {
                Ok(42)
            }
        });
        assert_eq!(result.unwrap(), 42);
        assert_eq!(attempts, 3);
    }

    #[test]
    fn persistent_text_busy_is_bounded_and_permission_errors_are_final() {
        for (code, limit) in [(libc::ETXTBSY, 6), (libc::EACCES, 1), (libc::EPERM, 1)] {
            let mut attempts = 0;
            let result: io::Result<()> = retry_text_busy(|| {
                attempts += 1;
                Err(io::Error::from_raw_os_error(code))
            });
            assert_eq!(result.unwrap_err().raw_os_error(), Some(code));
            assert_eq!(attempts, limit);
        }
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_exec_recovers_after_the_last_writer_closes() {
        let guard = TempDirGuard::new("yabs-writer").unwrap();
        let path = guard.path().join("sh");
        fs::copy("/bin/sh", &path).unwrap();
        let mut writer = Some(fs::OpenOptions::new().write(true).open(&path).unwrap());
        let mut command = Command::new(&path);
        command.args(["-c", "exit 0"]);
        let mut child = retry_text_busy(|| {
            let result = command.spawn();
            if let Some(file) = writer.take() {
                assert_eq!(result.as_ref().unwrap_err().raw_os_error(), Some(libc::ETXTBSY));
                drop(file);
            }
            result
        }).unwrap();
        assert!(child.wait().unwrap().success());
    }

    #[test]
    fn concurrent_probes_in_one_directory_only_remove_their_own_files() {
        let guard = TempDirGuard::new("yabs-parallel-probes").unwrap();
        let dir = guard.path();
        let sentinel = dir.join(".yabs-exec-probe");
        fs::write(&sentinel, "untouched").unwrap();
        let start = std::sync::Barrier::new(16);
        thread::scope(|scope| {
            for _ in 0..16 {
                scope.spawn(|| {
                    start.wait();
                    assert!(verify_dir_executable(dir));
                });
            }
        });
        assert_eq!(fs::read_to_string(sentinel).unwrap(), "untouched");
        assert_eq!(fs::read_dir(dir).unwrap().count(), 1);
    }

    #[test]
    fn noexec_base_falls_back_or_fails_closed() {
        let guard = TempDirGuard::new("yabs-noexec").unwrap();
        let blocked = guard.path().join("blocked");
        let allowed = guard.path().join("allowed");
        let bases = vec![blocked.clone(), allowed.clone()];
        let temp = TempDirGuard::new_in("tool", bases.clone(), |p| p == blocked).unwrap();
        assert_eq!(temp.path().parent(), Some(allowed.as_path()));
        assert!(verify_dir_executable(temp.path()));
        assert_eq!(fs::read_dir(&blocked).unwrap().count(), 0);
        drop(temp);
        let error = TempDirGuard::new_in("tool", bases, |_| true).err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(fs::read_dir(allowed).unwrap().count(), 0);
    }

    #[test]
    fn temp_dir_guard_finds_executable_dir_and_cleans_up() {
        let path_copy = {
            let guard = TempDirGuard::new("yabs-ng-exec-test").unwrap();
            assert!(guard.path().is_dir());
            assert!(verify_dir_executable(guard.path()));
            guard.path().to_path_buf()
        };
        assert!(!path_copy.exists(), "TempDirGuard must clean up on drop");
    }

    #[test]
    fn embedded_tar_gz_extracts_executable_and_blocks_traversal() {
        let guard = TempDirGuard::new("yabs-ng-tar-test").unwrap();
        let archive_path = guard.path().join("sample.tar.gz");
        let extract_dir = guard.path().join("out");
        fs::create_dir_all(&extract_dir).unwrap();

        {
            let f = File::create(&archive_path).unwrap();
            let gz = GzEncoder::new(f, Compression::fast());
            let mut builder = tar::Builder::new(gz);

            let payload = b"#!/bin/sh\necho ok\n";
            let mut hdr = tar::Header::new_gnu();
            hdr.set_size(payload.len() as u64);
            hdr.set_mode(0o755);
            hdr.set_cksum();
            builder
                .append_data(&mut hdr, "Geekbench-6.7.2-Linux/geekbench6", &payload[..])
                .unwrap();

            let gz_inner = builder.into_inner().unwrap();
            gz_inner.finish().unwrap();
        }

        extract_tar_gz(&archive_path, &extract_dir).unwrap();
        let extracted = extract_dir.join("geekbench6");
        assert!(extracted.is_file());
        let mode = fs::metadata(&extracted).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755);

        // Verify path traversal rejection helper directly
        assert!(strip_first_component_safe(Path::new("top/../escape")).is_none());
        assert!(strip_first_component_safe(Path::new("/etc/passwd")).is_none());
        assert_eq!(
            strip_first_component_safe(Path::new("top/sub/bin")),
            Some(PathBuf::from("sub/bin"))
        );
    }

    #[test]
    fn timeout_kills_entire_child_process_group_without_orphans() {
        let marker = format!(
            "/tmp/yabs-pgid-test-{}.pid",
            std::process::id()
        );
        let _ = fs::remove_file(&marker);
        let script = format!("sleep 30 & echo $! > {marker}; wait");
        let out = run_with_timeout("sh", &["-c", &script], Duration::from_millis(350))
            .expect("spawn sh");
        assert!(out.timed_out, "expected child shell to time out");

        if let Ok(pid_str) = fs::read_to_string(&marker) {
            if let Ok(gpid) = pid_str.trim().parse::<i32>() {
                let reap_deadline = Instant::now() + Duration::from_secs(1);
                // A reparented child can briefly be visible until the kernel reaps it.
                while Instant::now() < reap_deadline && unsafe { libc::kill(gpid, 0) } == 0 {
                    thread::sleep(Duration::from_millis(10));
                }
                let alive = unsafe { libc::kill(gpid, 0) } == 0;
                assert!(!alive, "grandchild process {gpid} leaked after PGID kill");
            }
        }
        let _ = fs::remove_file(&marker);
    }
}
