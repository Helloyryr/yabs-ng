use std::collections::HashSet;
use std::fs;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

static TEMP_DIRS: LazyLock<Mutex<HashSet<PathBuf>>> = LazyLock::new(Default::default);
static CHILD_GROUPS: LazyLock<Mutex<HashSet<i32>>> = LazyLock::new(Default::default);

fn lock<T>(table: &Mutex<T>) -> MutexGuard<'_, T> {
    table.lock().unwrap_or_else(|err| err.into_inner())
}

pub(crate) fn register_dir(path: &Path) {
    lock(&TEMP_DIRS).insert(path.to_owned());
}

pub(crate) fn remove_dir(path: &Path) {
    match fs::remove_dir_all(path) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(_) => return,
    }
    lock(&TEMP_DIRS).remove(path);
}

pub fn cleanup_resources() -> (Vec<PathBuf>, Vec<i32>) {
    let groups = lock(&CHILD_GROUPS).clone();
    terminate_groups(&groups);
    let paths = lock(&TEMP_DIRS).clone();
    for path in &paths {
        remove_dir(path);
    }
    let remaining_paths = lock(&TEMP_DIRS).iter().cloned().collect();
    let remaining_groups = lock(&CHILD_GROUPS).iter().copied().filter(|&group| group_exists(group)).collect();
    (remaining_paths, remaining_groups)
}

pub fn enable_child_reaping() {
    // Adopt orphaned tool descendants so container PID 1 need not reap them.
    #[cfg(target_os = "linux")]
    unsafe {
        libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0);
    }
}

pub fn signal_group(group: i32, signal: i32) {
    if group > 0 {
        // SAFETY: a negative PID targets the separately managed process group.
        unsafe { libc::kill(-group, signal) };
    }
}

fn group_exists(group: i32) -> bool {
    group > 0 && unsafe { libc::kill(-group, 0) == 0 }
}

fn reap_group(group: i32) {
    // The group leader has already been waited for by its Child handle, or
    // belonged to a worker. Reap only adopted descendants of this group.
    while unsafe { libc::waitpid(-group, std::ptr::null_mut(), libc::WNOHANG) } > 0 {}
}

pub fn terminate_groups(groups: &HashSet<i32>) {
    for &group in groups {
        signal_group(group, libc::SIGTERM);
    }
    if !wait_groups(groups, Duration::from_millis(300)) {
        for &group in groups {
            signal_group(group, libc::SIGKILL);
        }
        if !wait_groups(groups, Duration::from_millis(100)) {
            lock(&CHILD_GROUPS).extend(groups.iter().copied().filter(|&group| group_exists(group)));
        }
    }
}

fn wait_groups(groups: &HashSet<i32>, grace: Duration) -> bool {
    let deadline = Instant::now() + grace;
    loop {
        for &group in groups {
            reap_group(group);
        }
        if groups.iter().all(|&group| !group_exists(group)) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

pub struct ChildGroup {
    child: Option<Child>,
    group: i32,
    supervised_tool: bool,
}

impl ChildGroup {
    pub fn spawn(command: &mut Command) -> io::Result<Self> {
        command.process_group(0);
        Self::start(command, false)
    }

    pub(super) fn spawn_supervised_tool(command: &mut Command) -> io::Result<Self> {
        // Preserve the worker's IPC pipe across Command's stdio setup, then
        // close it on exec. Announce the PID before creating the new group so
        // a killed worker cannot leave an unregistered group behind.
        let _ipc = io::stdout().lock();
        let fd = unsafe { libc::fcntl(libc::STDOUT_FILENO, libc::F_DUPFD_CLOEXEC, 3) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: fcntl returned a new descriptor owned by this process.
        let channel = unsafe { OwnedFd::from_raw_fd(fd) };
        // SAFETY: the pre-exec closure uses only stack data and async-signal-safe syscalls.
        unsafe {
            command.pre_exec(move || {
                announce_group(channel.as_raw_fd(), libc::getpid())?;
                if libc::setpgid(0, 0) == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        Self::start(command, true)
    }

    fn start(command: &mut Command, supervised_tool: bool) -> io::Result<Self> {
        enable_child_reaping();
        let child = super::retry_text_busy(|| command.spawn())?;
        let group = child.id() as i32;
        lock(&CHILD_GROUPS).insert(group);
        Ok(Self { child: Some(child), group, supervised_tool })
    }

    pub fn child(&mut self) -> &mut Child {
        self.child.as_mut().expect("active child group")
    }

    pub fn terminate(&mut self) {
        if self.child.is_none() {
            return;
        }
        signal_group(self.group, libc::SIGTERM);
        if !self.wait_until_empty(Duration::from_millis(300)) {
            signal_group(self.group, libc::SIGKILL);
            if !self.wait_until_empty(Duration::from_millis(100)) {
                // Kernel I/O in uninterruptible sleep cannot be waited for
                // synchronously without defeating the wall-clock limit.
                if let Some(mut child) = self.child.take() {
                    let _ = thread::Builder::new().spawn(move || { let _ = child.wait(); });
                }
            }
        }
        self.child.take();
    }

    fn wait_until_empty(&mut self, grace: Duration) -> bool {
        let deadline = Instant::now() + grace;
        loop {
            if self.child().try_wait().is_ok_and(|status| status.is_some()) {
                reap_group(self.group);
                if !group_exists(self.group) {
                    return true;
                }
            }
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for ChildGroup {
    fn drop(&mut self) {
        self.terminate();
        if group_exists(self.group) {
            return;
        }
        lock(&CHILD_GROUPS).remove(&self.group);
        if self.supervised_tool {
            if let Some(observer) = super::TOOL_EXIT_OBSERVER.get() {
                observer(self.group);
            }
        }
    }
}

fn announce_group(fd: libc::c_int, mut pid: libc::pid_t) -> io::Result<()> {
    const PREFIX: &[u8] = b"{\"active_group\":";
    let mut data = [0_u8; 32];
    data[..PREFIX.len()].copy_from_slice(PREFIX);
    let mut end = PREFIX.len();
    while pid > 0 {
        data[end] = b'0' + (pid % 10) as u8;
        end += 1;
        pid /= 10;
    }
    data[PREFIX.len()..end].reverse();
    data[end..end + 2].copy_from_slice(b"}\n");
    // SAFETY: the complete record fits in one atomic pipe write.
    if unsafe { libc::write(fd, data.as_ptr().cast(), end + 2) } != (end + 2) as isize {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
