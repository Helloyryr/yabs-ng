use flate2::read::GzDecoder;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use tar::{Archive, EntryType};

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);
static ABORT_SIGNAL: AtomicI32 = AtomicI32::new(0);
static ACTIVE_CHILD_PGID: AtomicI32 = AtomicI32::new(0);
static WORKER_DEADLINE: OnceLock<Instant> = OnceLock::new();
static RUN_DEADLINE: OnceLock<Instant> = OnceLock::new();
static REQUESTED_TOOL_DIR: OnceLock<PathBuf> = OnceLock::new();
static TOOL_LAUNCH_OBSERVER: OnceLock<fn(&str)> = OnceLock::new();

/// Observe successful launches from supervised benchmark workers.
pub fn set_tool_launch_observer(observer: fn(&str)) {
    let _ = TOOL_LAUNCH_OBSERVER.set(observer);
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
    let prev = ABORT_SIGNAL.swap(sig, Ordering::SeqCst);
    let pgid = ACTIVE_CHILD_PGID.load(Ordering::SeqCst);
    if pgid > 0 {
        // SAFETY: kill(-pgid, SIGKILL) is async-signal-safe per POSIX
        unsafe {
            libc::kill(-pgid, libc::SIGKILL);
        }
    }
    if prev != 0 {
        // 二次 Ctrl+C / SIGTERM 直接强制退出
        unsafe {
            libc::_exit(128 + sig);
        }
    }
}

/// 安装零依赖 SIGINT/SIGTERM 处理器：首次中断触发优雅栈展开（执行所有 RAII Drop 清理临时文件），二次强制退出
pub fn install_signal_handlers() {
    // SAFETY: sigaction with async-signal-safe handler and zeroed sa_mask
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = handle_termination_signal as *const () as usize;
        libc::sigemptyset(&mut sa.sa_mask);
        sa.sa_flags = 0;
        libc::sigaction(libc::SIGINT, &sa, std::ptr::null_mut());
        libc::sigaction(libc::SIGTERM, &sa, std::ptr::null_mut());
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

fn kill_process_group(pgid: i32) {
    if pgid > 0 {
        // SAFETY: negative pid targets the isolated child process group created via process_group(0)
        unsafe {
            libc::kill(-pgid, libc::SIGKILL);
        }
    }
}

struct ActivePgidGuard;
impl Drop for ActivePgidGuard {
    fn drop(&mut self) {
        ACTIVE_CHILD_PGID.store(0, Ordering::SeqCst);
    }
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
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir_name = format!("{prefix}-{}-{seq}", std::process::id());

        for base in candidate_exec_bases() {
            if fs::create_dir_all(&base).is_err() {
                continue;
            }
            if is_mounted_noexec(&base) {
                continue;
            }
            let cand = base.join(&dir_name);
            if fs::DirBuilder::new().mode(0o700).create(&cand).is_err() {
                continue;
            }
            if verify_dir_executable(&cand) {
                return Ok(Self { path: cand });
            }
            let _ = fs::remove_dir_all(&cand);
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
        let _ = fs::remove_dir_all(&self.path);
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

/// 实测目标目录是否允许创建并执行脚本，同时识别 noexec 挂载与 SELinux 拒绝执行策略
fn verify_dir_executable(dir: &Path) -> bool {
    let probe = dir.join(".yabs-exec-probe");
    if fs::write(&probe, b"#!/bin/sh\nexit 0\n").is_err() {
        return false;
    }
    let ok = if fs::set_permissions(&probe, fs::Permissions::from_mode(0o700)).is_err() {
        false
    } else if Path::new("/bin/sh").exists() {
        Command::new(&probe)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    } else {
        true
    };
    let _ = fs::remove_file(&probe);
    ok
}

pub fn command_exists(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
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
    let isolated_stage = WORKER_DEADLINE.get().is_some();
    if !isolated_stage {
        cmd.process_group(0);
    }
    let mut child = cmd.spawn()?;
    if let Some(observer) = TOOL_LAUNCH_OBSERVER.get() {
        observer(program);
    }
    let child_pgid = if isolated_stage { 0 } else { child.id() as i32 };
    ACTIVE_CHILD_PGID.store(child_pgid, Ordering::SeqCst);
    let _pgid_guard = ActivePgidGuard;

    let out_pipe = child.stdout.take();
    let mut err_pipe = child.stderr.take();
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
        if let Some(st) = child.try_wait()? {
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
            kill_process_group(child_pgid);
            let _ = child.kill();
            break None;
        }
        if start.elapsed() >= timeout {
            timed_out = true;
            kill_process_group(child_pgid);
            let _ = child.kill();
            break None;
        }
        thread::sleep(Duration::from_millis(100));
    };

    if status.is_none() && child.try_wait()?.is_none() {
        let _ = thread::Builder::new().spawn(move || { let _ = child.wait(); });
    }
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
