use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

pub struct CmdOutput {
    pub success: bool,
    pub timed_out: bool,
    pub stdout: String,
    pub stderr: String,
    pub last_line: String,
}

pub struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    pub fn new(prefix: &str) -> std::io::Result<Self> {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("{prefix}-{}-{seq}", std::process::id()));
        fs::create_dir_all(&dir)?;
        Ok(Self { path: dir })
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
) -> std::io::Result<CmdOutput> {
    run_with_timeout_streaming(program, args, timeout, |_, _| {})
}

/// 带超时与逐行流式回调的子进程执行器：每秒触发一次心跳回调（即使子进程缓冲 stdout 也能实时跳秒）
pub fn run_with_timeout_streaming<F>(
    program: &str,
    args: &[&str],
    timeout: Duration,
    mut on_tick: F,
) -> std::io::Result<CmdOutput>
where
    F: FnMut(&str, u64),
{
    let mut child = Command::new(program)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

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
        let current_line = last_line
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        if elapsed_s != last_tick_sec || current_line != last_reported {
            on_tick(&current_line, elapsed_s);
            last_tick_sec = elapsed_s;
            last_reported = current_line;
        }
        if start.elapsed() >= timeout {
            timed_out = true;
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        thread::sleep(Duration::from_millis(100));
    };

    let stdout = out_reader.join().unwrap_or_default();
    let stderr = err_reader.join().unwrap_or_default();
    let final_line = last_line.lock().map(|g| g.clone()).unwrap_or_default();

    Ok(CmdOutput {
        success: !timed_out && status.map(|s| s.success()).unwrap_or(false),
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

pub fn extract_tar_gz(archive: &Path, dest_dir: &Path) -> Result<(), String> {
    if !command_exists("tar") {
        return Err("tar not found (required to extract Geekbench archive)".to_string());
    }
    let arch_s = archive.to_string_lossy().into_owned();
    let dest_s = dest_dir.to_string_lossy().into_owned();
    let out = run_with_timeout(
        "tar",
        &["-xzf", &arch_s, "--strip-components=1", "-C", &dest_s],
        Duration::from_secs(60),
    )
    .map_err(|e| format!("failed to spawn tar: {e}"))?;
    if out.success {
        Ok(())
    } else {
        Err(format!("tar extraction failed: {}", out.stderr.trim()))
    }
}
