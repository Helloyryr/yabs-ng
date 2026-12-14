use crate::cmd::{is_aborted, run_with_timeout, which_program, ChildGroup};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const PREFLIGHT_TIME: Duration = Duration::from_millis(500);
const SYSTEM_PATH: &str = "/usr/sbin:/usr/bin:/sbin:/bin";
const INSTALL_LIMIT: Duration = Duration::from_secs(60);
const MIN_INSTALL_TIME: Duration = Duration::from_secs(10);
const CLEANUP_TIME: Duration = Duration::from_secs(8);
const MASK_RESTORE_TIME: Duration = Duration::from_secs(4);
const CLEANUP_STEP: Duration = Duration::from_millis(2250);
const VERSION_TIME: Duration = Duration::from_secs(1);
const DEBCONF: &[u8] = b"iperf3 iperf3/start_daemon boolean false\n";
const SYSTEMD_UNITS: &[&str] = &[
    "iperf3.service",
    "iperf3-server@.service",
    "iperf3@.service",
];

fn system_program(name: &str) -> Option<PathBuf> {
    SYSTEM_PATH
        .split(':')
        .map(|dir| Path::new(dir).join(name))
        .find(|path| path.is_file())
}

pub(super) fn usable_iperf3(path_only: bool) -> Option<PathBuf> {
    if path_only {
        which_program("iperf3").filter(|path| valid_iperf3(path, VERSION_TIME))
    } else {
        usable_iperf3_until(Instant::now() + VERSION_TIME)
    }
}

pub(super) fn valid_iperf3(path: &Path, timeout: Duration) -> bool {
    !timeout.is_zero()
        && run_with_timeout(&path.to_string_lossy(), &["--version"], timeout).is_ok_and(|output| {
            output.success && [output.stdout, output.stderr].iter().any(|text| {
                text.lines().any(|line| line.starts_with("iperf 3.") || line.starts_with("iperf3 "))
            })
        })
}

fn usable_iperf3_until(deadline: Instant) -> Option<PathBuf> {
    let deadline = deadline.min(Instant::now() + VERSION_TIME);
    let path_candidate = which_program("iperf3");
    path_candidate
        .iter()
        .cloned()
        .chain(system_program("iperf3").filter(|path| Some(path) != path_candidate.as_ref()))
        .chain(["/opt/homebrew/bin/iperf3", "/usr/local/bin/iperf3"].map(PathBuf::from))
        .filter(|path| path.is_file())
        .find(|path| valid_iperf3(path, deadline.saturating_duration_since(Instant::now())))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Manager {
    Apt,
    Dnf,
    Yum,
    Apk,
    Pacman,
    Zypper,
}

impl Manager {
    const ALL: [Self; 6] = [
        Self::Apt,
        Self::Dnf,
        Self::Yum,
        Self::Apk,
        Self::Pacman,
        Self::Zypper,
    ];

    fn for_distribution(release: &str) -> &'static [Self] {
        for key in ["ID=", "ID_LIKE="] {
            if let Some(names) = release.lines().find_map(|line| line.strip_prefix(key)) {
                for name in names.trim_matches(['"', '\'']).split_whitespace() {
                    match name {
                        "debian" | "ubuntu" => return &[Self::Apt],
                        "alpine" => return &[Self::Apk],
                        "rhel" | "rocky" | "almalinux" | "centos" | "fedora" | "amzn" => {
                            return &[Self::Dnf, Self::Yum];
                        }
                        "arch" | "manjaro" => return &[Self::Pacman],
                        "suse" | "opensuse" | "opensuse-leap" | "opensuse-tumbleweed" | "sles" => {
                            return &[Self::Zypper];
                        }
                        _ => {}
                    }
                }
            }
        }
        &Self::ALL
    }

    fn program(self) -> &'static str {
        match self {
            Self::Apt => "apt-get",
            Self::Dnf => "dnf",
            Self::Yum => "yum",
            Self::Apk => "apk",
            Self::Pacman => "pacman",
            Self::Zypper => "zypper",
        }
    }

    fn install(self, package: &str) -> Vec<&str> {
        match self {
            Self::Apt => vec![
                "install",
                "-y",
                "-qq",
                "--no-install-recommends",
                "-o",
                "Dpkg::Use-Pty=0",
                "-o",
                "Dpkg::Options::=--force-confdef",
                "-o",
                "Dpkg::Options::=--force-confold",
                package,
            ],
            Self::Dnf | Self::Yum => vec!["install", "-y", "-q", package],
            Self::Apk => vec!["add", "--no-cache", package],
            Self::Pacman => vec!["-S", "--noconfirm", "--needed", package],
            Self::Zypper => vec!["--non-interactive", "install", "-y", package],
        }
    }
}

#[derive(Clone, Copy)]
enum WatchdogStyle {
    Gnu,
    BusyBox,
}

impl WatchdogStyle {
    fn detect(timeout: &Path, truth: &Path, deadline: Instant) -> Option<Self> {
        for (style, args) in [
            (Self::Gnu, &["--kill-after=0.5s", "1s"][..]),
            (Self::BusyBox, &["-k", "1", "1"][..]),
        ] {
            let mut probe = Command::new(timeout);
            probe.args(args).arg(truth);
            if run_quiet(
                probe,
                None,
                deadline.min(Instant::now() + VERSION_TIME),
                true,
            ) {
                return Some(style);
            }
        }
        None
    }

    fn add_args(self, command: &mut Command, remaining: Duration) -> bool {
        match self {
            Self::Gnu => {
                let seconds = remaining
                    .saturating_sub(Duration::from_millis(750))
                    .as_secs_f64();
                if seconds < 0.1 {
                    return false;
                }
                command.args(["--kill-after=0.5s", &format!("{seconds:.3}s")]);
            }
            Self::BusyBox => {
                let seconds = remaining
                    .saturating_sub(Duration::from_millis(1100))
                    .as_secs();
                if seconds == 0 {
                    return false;
                }
                command.args(["-k", "1", &seconds.to_string()]);
            }
        }
        true
    }
}

enum Privilege {
    Root,
    Sudo {
        sudo: PathBuf,
        timeout: PathBuf,
        env: PathBuf,
        style: WatchdogStyle,
    },
}

impl Privilege {
    fn detect(root: bool, deadline: Instant) -> Result<Self, &'static str> {
        if root {
            return Ok(Self::Root);
        }
        let denied = "no non-interactive installation permission";
        let sudo = system_program("sudo").ok_or(denied)?;
        let env = system_program("env").ok_or(denied)?;
        let truth = system_program("true").ok_or(denied)?;
        let timeout = system_program("timeout").ok_or("sudo requires a timeout watchdog")?;
        Self::sudo(sudo, timeout, env, &truth, deadline)
    }

    fn sudo(
        sudo: PathBuf,
        timeout: PathBuf,
        env: PathBuf,
        truth: &Path,
        deadline: Instant,
    ) -> Result<Self, &'static str> {
        let mut probe = Command::new(&sudo);
        probe.arg("-n").arg(truth);
        if !run_quiet(
            probe,
            None,
            deadline.min(Instant::now() + PREFLIGHT_TIME),
            true,
        ) {
            return Err("no non-interactive installation permission");
        }
        let style = WatchdogStyle::detect(&timeout, truth, deadline)
            .ok_or("sudo timeout watchdog lacks a supported kill-after option")?;
        Ok(Self::Sudo {
            sudo,
            timeout,
            env,
            style,
        })
    }

    fn run(&self, program: &Path, args: &[&str], input: Option<&[u8]>, deadline: Instant) -> bool {
        self.run_until(program, args, input, deadline, true)
    }

    fn cleanup(&self, program: &Path, args: &[&str], deadline: Instant) -> bool {
        self.run_until(
            program,
            args,
            None,
            deadline.min(Instant::now() + CLEANUP_STEP),
            false,
        )
    }

    fn run_until(
        &self,
        program: &Path,
        args: &[&str],
        input: Option<&[u8]>,
        deadline: Instant,
        interruptible: bool,
    ) -> bool {
        let mut command = match self {
            Self::Root => {
                let mut command = Command::new(program);
                command
                    .env("DEBIAN_FRONTEND", "noninteractive")
                    .env("PATH", SYSTEM_PATH);
                command
            }
            Self::Sudo {
                sudo,
                timeout,
                env,
                style,
            } => {
                // The watchdog runs inside sudo so it can terminate the privileged command.
                let mut command = Command::new(sudo);
                command.arg("-n").arg(timeout);
                if input.is_some() && matches!(style, WatchdogStyle::Gnu) {
                    // debconf is local. Keep a privileged watchdog inside the short probe.
                    command.args(["--kill-after=0.05s", "0.4s"]);
                } else if !style.add_args(
                    &mut command,
                    deadline.saturating_duration_since(Instant::now()),
                ) {
                    return false;
                }
                command
                    .arg(env)
                    .args([
                        "DEBIAN_FRONTEND=noninteractive",
                        "PATH=/usr/sbin:/usr/bin:/sbin:/bin",
                    ])
                    .arg(program);
                command
            }
        };
        command.args(args);
        run_quiet(command, input, deadline, interruptible)
    }
}

fn run_quiet(
    mut command: Command,
    input: Option<&[u8]>,
    deadline: Instant,
    interruptible: bool,
) -> bool {
    let cancelled = || interruptible && is_aborted();
    if Instant::now() >= deadline || cancelled() {
        return false;
    }
    command
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        });
    let Ok(mut child) = ChildGroup::spawn(&mut command) else {
        return false;
    };
    if let Some(input) = input {
        if child
            .child()
            .stdin
            .take()
            .is_none_or(|mut pipe| pipe.write_all(input).is_err())
        {
            return false;
        }
    }
    loop {
        match child.child().try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if !cancelled() && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            _ => return false,
        }
    }
}

pub(super) fn install_iperf3(window: Duration) -> Result<(PathBuf, &'static str), &'static str> {
    let window = window.min(INSTALL_LIMIT);
    if window < MIN_INSTALL_TIME {
        return Err("not enough wall-clock budget after reserving benchmark time");
    }
    let deadline = Instant::now() + window;
    let root = unsafe { libc::geteuid() == 0 };
    match std::env::consts::OS {
        "linux" => install_linux(root, deadline),
        "macos" if !root => install_brew(deadline),
        "macos" => Err("Homebrew must run as a non-root user"),
        _ => Err("package manager auto-install is unsupported on this platform"),
    }
}

fn prepare_apt(
    privilege: &Privilege,
    apt: &Path,
    lookup: impl Fn(&str) -> Option<PathBuf>,
    deadline: Instant,
) -> Result<&'static str, &'static str> {
    // A cached split client has no daemon. Otherwise prove debconf works
    // before spending the installation budget on network access.
    let client_available = || lookup("apt-cache").is_some_and(|cache| {
        let mut command = Command::new(cache);
        command.args(["show", "--no-all-versions", "iperf3-client"]);
        run_quiet(command, None, deadline.min(Instant::now() + PREFLIGHT_TIME), true)
    });
    let client = client_available();
    if !client {
        let seed = lookup("debconf-set-selections")
            .ok_or("cannot preconfigure iperf3 daemon: debconf-set-selections missing")?;
        if !privilege.run(&seed, &[], Some(DEBCONF), deadline.min(Instant::now() + PREFLIGHT_TIME)) {
            return Err("cannot preconfigure iperf3 daemon");
        }
    }
    if !privilege.run(apt, &["update", "-qq", "-o", "Acquire::Retries=0"], None, deadline) {
        return Err("apt-get update failed or timed out");
    }
    Ok(if client || client_available() { "iperf3-client" } else { "iperf3" })
}

fn install_linux(root: bool, deadline: Instant) -> Result<(PathBuf, &'static str), &'static str> {
    let install_deadline = deadline - CLEANUP_TIME;
    let privilege = Privilege::detect(root, install_deadline.min(Instant::now() + PREFLIGHT_TIME))?;
    let release = std::fs::read_to_string("/etc/os-release")
        .or_else(|_| std::fs::read_to_string("/usr/lib/os-release"))
        .unwrap_or_default();
    let (manager, program) = Manager::for_distribution(&release)
        .iter()
        .copied()
        .find_map(|manager| system_program(manager.program()).map(|path| (manager, path)))
        .ok_or("no supported package manager found")?;
    let systemctl = system_program("systemctl");
    let systemd = Path::new("/run/systemd/system");
    let mut masks = if systemd.is_dir() {
        let ctl = systemctl
            .as_deref()
            .ok_or("cannot guard iperf3 systemd units")?;
        Some(RuntimeMasks::new(
            ctl,
            Path::new("/etc/systemd/system"),
            systemd,
        )?)
    } else {
        None
    };
    let package = if manager == Manager::Apt {
        prepare_apt(&privilege, &program, system_program, install_deadline)?
    } else {
        "iperf3"
    };

    let install = || privilege.run(&program, &manager.install(package), None, install_deadline);
    let installed = if package == "iperf3-client" {
        install()
    } else if let Some(masks) = &mut masks {
        masks.around_install(
            &privilege,
            install_deadline,
            deadline,
            install,
            |service_deadline| disable_legacy_services(&privilege, None, service_deadline),
        )?
    } else {
        let installed = install();
        disable_legacy_services(&privilege, systemctl.as_deref(), deadline);
        installed
    };
    if !installed {
        return Err(if manager == Manager::Pacman {
            "pacman install failed or timed out (local package index or active transaction)"
        } else {
            "package installation failed or timed out"
        });
    }
    usable_iperf3_until(deadline)
        .map(|path| (path, manager.program()))
        .ok_or("installed iperf3 is not usable")
}

#[derive(PartialEq)]
enum UnitFile {
    Absent,
    Masked,
    Custom,
}

fn is_mask(path: &Path) -> bool {
    fs::read_link(path).is_ok_and(|target| target == Path::new("/dev/null"))
}

fn unit_file(path: &Path) -> io::Result<UnitFile> {
    match fs::symlink_metadata(path) {
        Ok(meta) if (meta.is_file() && meta.len() == 0) || is_mask(path) => Ok(UnitFile::Masked),
        Ok(_) => Ok(UnitFile::Custom),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(UnitFile::Absent),
        Err(error) => Err(error),
    }
}

struct RuntimeMasks<'a> {
    ctl: &'a Path,
    admin: &'a Path,
    runtime: &'a Path,
    created: Vec<&'static str>,
}

impl<'a> RuntimeMasks<'a> {
    fn new(ctl: &'a Path, admin: &'a Path, runtime: &'a Path) -> Result<Self, &'static str> {
        let masks = Self {
            ctl,
            admin,
            runtime,
            created: Vec::new(),
        };
        for unit in SYSTEMD_UNITS {
            masks.needs_mask(unit)?;
        }
        Ok(masks)
    }

    fn needs_mask(&self, unit: &str) -> Result<bool, &'static str> {
        let read_error = "cannot inspect iperf3 systemd unit overrides";
        let admin = unit_file(&self.admin.join(unit)).map_err(|_| read_error)?;
        let runtime = unit_file(&self.runtime.join(unit)).map_err(|_| read_error)?;
        if admin == UnitFile::Custom {
            return Err("administrator-managed iperf3 unit in /etc/systemd/system");
        }
        if runtime == UnitFile::Custom {
            return Err("custom iperf3 unit in /run/systemd/system");
        }
        Ok(admin == UnitFile::Absent && runtime == UnitFile::Absent)
    }

    fn apply(&mut self, privilege: &Privilege, deadline: Instant) -> Result<(), &'static str> {
        let failed = "cannot guard iperf3 systemd units";
        for unit in SYSTEMD_UNITS {
            if !self.needs_mask(unit)? {
                continue;
            }
            let success = privilege.run(
                self.ctl,
                &["--runtime", "--no-reload", "mask", unit],
                None,
                deadline,
            );
            // The link may already be in place if systemctl was interrupted.
            let created = is_mask(&self.runtime.join(unit));
            if created {
                self.created.push(unit);
            }
            if !success || !created {
                return Err(failed);
            }
        }
        if !self.created.is_empty() && !privilege.run(self.ctl, &["daemon-reload"], None, deadline)
        {
            return Err(failed);
        }
        Ok(())
    }

    fn around_install(
        &mut self,
        privilege: &Privilege,
        install_deadline: Instant,
        deadline: Instant,
        install: impl FnOnce() -> bool,
        cleanup_legacy: impl FnOnce(Instant),
    ) -> Result<bool, &'static str> {
        let prepared = self.apply(privilege, install_deadline);
        let installed = prepared.map(|()| install());
        // Cleanup has its own time window and never consults the run's cancellation flag.
        let cleanup_deadline = deadline.min(Instant::now() + CLEANUP_TIME);
        let service_deadline = cleanup_deadline - MASK_RESTORE_TIME;
        let mut disabled = true;
        if let Ok(installed) = installed {
            disabled = self.disable(privilege, service_deadline) || !installed;
            if self.created.contains(&"iperf3.service") {
                cleanup_legacy(service_deadline);
            }
        }
        let restored = self.restore(privilege, cleanup_deadline);
        if !restored {
            return Err("could not restore temporary iperf3 systemd masks");
        }
        if !disabled {
            return Err("could not stop and disable the iperf3 systemd service");
        }
        installed
    }

    fn disable(&self, privilege: &Privilege, deadline: Instant) -> bool {
        if self.created.is_empty() {
            return true;
        }
        let mut stop = vec!["stop"];
        for &unit in &self.created {
            stop.push(match unit {
                "iperf3-server@.service" => "iperf3-server@*.service",
                "iperf3@.service" => "iperf3@*.service",
                _ => unit,
            });
        }
        let stopped = privilege.cleanup(self.ctl, &stop, deadline - Duration::from_secs(1));
        let mut disable = vec!["--root=/", "--no-reload", "disable"];
        disable.extend(&self.created);
        let disabled = privilege.cleanup(self.ctl, &disable, deadline);
        stopped && disabled
    }

    fn restore(&mut self, privilege: &Privilege, deadline: Instant) -> bool {
        if self.created.is_empty() {
            return true;
        }
        let mut restored = true;
        for unit in self.created.drain(..) {
            let path = self.runtime.join(unit);
            if is_mask(&path) {
                let _ = privilege.cleanup(
                    self.ctl,
                    &["--runtime", "--no-reload", "unmask", unit],
                    deadline,
                );
                restored &= !is_mask(&path);
            }
        }
        privilege.cleanup(self.ctl, &["daemon-reload"], deadline) && restored
    }
}

fn disable_legacy_services(privilege: &Privilege, systemctl: Option<&Path>, deadline: Instant) {
    let cleanup = |program: &Path, args: &[&str]| privilege.cleanup(program, args, deadline);
    if let Some(ctl) = systemctl {
        // An offline root can still have enablement symlinks to remove.
        if unit_file(Path::new("/etc/systemd/system/iperf3.service"))
            .is_ok_and(|state| state == UnitFile::Absent)
            && unit_file(Path::new("/run/systemd/system/iperf3.service"))
                .is_ok_and(|state| state == UnitFile::Absent)
        {
            let _ = cleanup(ctl, &["--root=/", "disable", "iperf3.service"]);
        }
    }
    if let Some(service) = system_program("rc-service") {
        let _ = cleanup(&service, &["iperf3", "stop"]);
    }
    if let Some(update) = system_program("rc-update") {
        let _ = cleanup(&update, &["-a", "del", "iperf3"]);
    }
    if let Some(update) = system_program("update-rc.d") {
        if Path::new("/etc/init.d/iperf3").is_file() {
            if let Some(service) = system_program("service") {
                let _ = cleanup(&service, &["iperf3", "stop"]);
            }
            let _ = cleanup(&update, &["-f", "iperf3", "remove"]);
        }
    }
}

fn install_brew(deadline: Instant) -> Result<(PathBuf, &'static str), &'static str> {
    let brew = which_program("brew")
        .or_else(|| {
            ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]
                .map(PathBuf::from)
                .into_iter()
                .find(|path| path.is_file())
        })
        .ok_or("Homebrew is not installed")?;
    let mut command = Command::new(brew);
    command
        .env("NONINTERACTIVE", "1")
        .env("HOMEBREW_NO_AUTO_UPDATE", "1")
        .args(["install", "iperf3"]);
    if !run_quiet(command, None, deadline, true) {
        return Err("Homebrew installation failed or timed out");
    }
    // Homebrew only registers services via an explicit brew services command.
    usable_iperf3_until(deadline)
        .map(|path| (path, "brew"))
        .ok_or("installed iperf3 is not usable")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmd::TempDirGuard;
    use std::os::unix::fs::{symlink, PermissionsExt};

    fn script(root: &Path, name: &str, body: &str) -> PathBuf {
        let path = root.join(name);
        fs::write(&path, format!("#!/bin/sh\nset -eu\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        path
    }

    fn mock_tool(root: &Path, name: &str, body: &str) -> PathBuf {
        let path = script(
            root,
            name,
            &format!(
                r#"[ "${{1:-}}" != --version ] || exit 0
{body}"#,
            ),
        );
        // First execution of a fresh script can be slow under concurrent load.
        // Probe it during setup, before starting the operation's deadline.
        assert!(
            Privilege::Root.run(
                &path,
                &["--version"],
                None,
                Instant::now() + Duration::from_secs(10),
            ),
            "could not start mock {name}",
        );
        path
    }

    #[test]
    fn short_install_window_is_rejected_before_probing_a_package_manager() {
        assert_eq!(
            install_iperf3(Duration::from_secs(9)).unwrap_err(),
            "not enough wall-clock budget after reserving benchmark time"
        );
    }

    #[test]
    fn selects_the_distribution_manager_before_falling_back_to_tool_detection() {
        assert!(matches!(
            Manager::for_distribution("ID=ubuntu\nID_LIKE=debian"),
            [Manager::Apt]
        ));
        assert!(matches!(
            Manager::for_distribution("ID=some-rhel\nID_LIKE=\"rhel fedora\""),
            [Manager::Dnf, Manager::Yum]
        ));
        assert!(matches!(
            Manager::for_distribution("ID=alpine"),
            [Manager::Apk]
        ));
        assert!(matches!(
            Manager::for_distribution("ID=arch"),
            [Manager::Pacman]
        ));
        assert!(matches!(
            Manager::for_distribution("ID=opensuse-tumbleweed"),
            [Manager::Zypper]
        ));
        assert_eq!(Manager::for_distribution("").len(), Manager::ALL.len());
    }

    #[test]
    fn package_commands_are_noninteractive_and_install_only_the_client_tool() {
        let cases = [
            (Manager::Apt, "apt-get", "install -y -qq --no-install-recommends -o Dpkg::Use-Pty=0 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold iperf3"),
            (Manager::Dnf, "dnf", "install -y -q iperf3"),
            (Manager::Yum, "yum", "install -y -q iperf3"),
            (Manager::Apk, "apk", "add --no-cache iperf3"),
            (Manager::Pacman, "pacman", "-S --noconfirm --needed iperf3"),
            (Manager::Zypper, "zypper", "--non-interactive install -y iperf3"),
        ];
        for (manager, manager_name, arguments) in cases {
            assert_eq!(manager.program(), manager_name);
            assert_eq!(manager.install("iperf3").join(" "), arguments);
        }
        assert_eq!(
            Manager::Apt.install("iperf3-client").last(),
            Some(&"iperf3-client")
        );
    }

    #[test]
    fn apt_never_updates_before_local_prerequisites_pass() {
        let dir = TempDirGuard::new("yabs-apt").unwrap();
        let root = dir.path();
        let marker = root.join("updated");
        let apt = mock_tool(root, "apt", &format!("test \"$1\" = update && touch '{}'", marker.display()));
        let denied = mock_tool(root, "deny", "exit 1");
        let success = mock_tool(root, "ok", "exit 0");
        let deadline = Instant::now() + Duration::from_secs(10);
        assert!(Privilege::sudo(denied.clone(), success.clone(), success.clone(), &success, deadline).is_err());
        for seed in [None, Some(denied.clone())] {
            let lookup = |name: &str| if name == "apt-cache" { Some(denied.clone()) } else { seed.clone() };
            assert!(prepare_apt(&Privilege::Root, &apt, lookup, deadline).unwrap_err().contains("preconfigure"));
            assert!(!marker.exists());
        }
        // Like real debconf, consume stdin before exiting so the parent cannot
        // race a closed pipe while writing the selection.
        let seed = mock_tool(root, "seed", r#"read -r selection
test "$selection" = 'iperf3 iperf3/start_daemon boolean false'"#);
        for (program, tool, package) in [
            ("debconf-set-selections", seed, "iperf3"),
            ("apt-cache", success, "iperf3-client"),
        ] {
            let lookup = |name: &str| (name == program).then(|| tool.clone());
            assert_eq!(prepare_apt(&Privilege::Root, &apt, lookup, deadline), Ok(package));
            fs::remove_file(&marker).unwrap();
        }
    }

    #[test]
    fn debconf_preseed_is_supplied_on_stdin_with_noninteractive_environment() {
        let mock = Path::new("/bin/sh");
        let args = [
            "-c",
            r#"test "$DEBIAN_FRONTEND" = noninteractive && read -r selection &&
            test "$selection" = 'iperf3 iperf3/start_daemon boolean false'"#,
        ];
        let deadline = Instant::now() + Duration::from_secs(2);
        assert!(Privilege::Root.run(mock, &args, Some(DEBCONF), deadline));
    }

    #[test]
    fn slow_or_failing_package_command_returns_within_its_budget() {
        let now = Instant::now();
        let mock = Path::new("/bin/sh");
        assert!(!Privilege::Root.run(mock, &["-c", "exit 9"], None, now + Duration::from_secs(2)));
        assert!(!Privilege::Root.run(
            mock,
            &["-c", "sleep 30"],
            None,
            now + Duration::from_millis(150)
        ));
        assert!(
            now.elapsed() < Duration::from_secs(1),
            "{:?}",
            now.elapsed()
        );
    }

    #[test]
    fn busybox_sudo_watchdog_uses_integer_kill_after_and_runs_apk() {
        let directory = TempDirGuard::new("yabs-test-watchdog").unwrap();
        let root = directory.path();
        let sudo = mock_tool(root, "sudo", r#"test "$1" = -n; shift; exec "$@""#);
        let timeout = mock_tool(
            root,
            "timeout",
            r#"
case "$1" in
    --kill-after=*) case "$3" in */true) exit 1 ;; *) exit 9 ;; esac ;;
    -k) test "$2" = 1; case "$3" in *[!0-9]*|'') exit 1 ;; esac; shift 3 ;;
    *) exit 1 ;;
esac
exec "$@"
"#,
        );
        let apk = mock_tool(
            root,
            "apk",
            r#"
test "$DEBIAN_FRONTEND" = noninteractive
printf '%s\n' "$*" > "${0%/*}/apk.called"
"#,
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        let env = system_program("env").unwrap();
        let truth = system_program("true").unwrap();
        let privilege =
            Privilege::sudo(sudo.clone(), timeout, env.clone(), &truth, deadline).unwrap();
        assert!(privilege.run(&apk, &Manager::Apk.install("iperf3"), None, deadline));
        assert_eq!(
            fs::read_to_string(root.join("apk.called")).unwrap(),
            "add --no-cache iperf3\n"
        );

        let unsupported = mock_tool(root, "no-watchdog", "exit 1");
        let detection = Privilege::sudo(
            sudo,
            unsupported,
            env,
            &truth,
            Instant::now() + Duration::from_secs(3),
        );
        assert_eq!(
            detection.err(),
            Some("sudo timeout watchdog lacks a supported kill-after option")
        );
    }

    struct MockSystemd {
        directory: TempDirGuard,
        admin: PathBuf,
        runtime: PathBuf,
        program: PathBuf,
    }

    impl MockSystemd {
        fn new() -> Self {
            let directory = TempDirGuard::new("yabs-test-systemd").unwrap();
            let root = directory.path();
            let admin = root.join("etc");
            let runtime = root.join("run");
            fs::create_dir(&admin).unwrap();
            fs::create_dir(&runtime).unwrap();
            let program = mock_tool(
                root,
                "systemctl",
                r#"
root=${0%/*}
printf '%s\n' "$*" >> "$root/calls"
case "$*" in
    '--runtime --no-reload mask '*)
        ln -s /dev/null "$root/run/$4"
        test ! -e "$root/fail-mask"
        ;;
    '--runtime --no-reload unmask '*)
        test ! -e "$root/active" && test ! -e "$root/enabled"
        rm "$root/run/$4"
        ;;
    'stop '*) rm -f "$root/active" ;;
    '--root=/ --no-reload disable '*) rm -f "$root/enabled" ;;
    'daemon-reload') ;;
    *) exit 9 ;;
esac
"#,
            );
            Self {
                directory,
                admin,
                runtime,
                program,
            }
        }

        fn masks(&self) -> Result<RuntimeMasks<'_>, &'static str> {
            RuntimeMasks::new(&self.program, &self.admin, &self.runtime)
        }

        fn calls(&self) -> String {
            fs::read_to_string(self.directory.path().join("calls")).unwrap()
        }
    }

    fn exercise_systemd_cleanup(package_command: &str, expected: bool) {
        let mock = MockSystemd::new();
        symlink("/dev/null", mock.runtime.join("iperf3-server@.service")).unwrap();
        let package_started = mock.directory.path().join("package-started");
        let package = format!("set -eu\n: > \"$1\"\n{package_command}");
        let now = Instant::now();
        let mut masks = mock.masks().unwrap();
        let installed = masks
            .around_install(
                &Privilege::Root,
                now + Duration::from_secs(2),
                now + Duration::from_secs(10),
                || {
                    let root = mock.directory.path();
                    fs::write(root.join("active"), "").unwrap();
                    fs::write(root.join("enabled"), "").unwrap();
                    Privilege::Root.run(
                        Path::new("/bin/sh"),
                        &[
                            "-c",
                            &package,
                            "mock-package",
                            package_started.to_str().unwrap(),
                        ],
                        None,
                        now + Duration::from_secs(2),
                    )
                },
                |_| {},
            )
            .unwrap();
        assert!(
            package_started.is_file(),
            "mock package command did not start"
        );
        assert_eq!(installed, expected);
        assert!(is_mask(&mock.runtime.join("iperf3-server@.service")));
        assert_eq!(fs::read_dir(&mock.runtime).unwrap().count(), 1);
        let calls = mock.calls();
        assert!(!calls.contains("iperf3-server@"));
        let unmasked: Vec<_> = calls
            .lines()
            .filter_map(|line| line.strip_prefix("--runtime --no-reload unmask "))
            .collect();
        assert_eq!(unmasked, ["iperf3.service", "iperf3@.service"]);
        assert!(calls.find("stop ").unwrap() < calls.find(" disable ").unwrap());
        assert!(calls.find(" disable ").unwrap() < calls.find(" unmask ").unwrap());
        assert!(calls.ends_with("daemon-reload\n"));
    }

    #[test]
    fn systemd_removes_only_new_masks_after_success_or_failure() {
        exercise_systemd_cleanup("exit 0", true);
        exercise_systemd_cleanup("exit 9", false);
    }

    #[test]
    fn systemd_restores_a_mask_created_before_mask_command_failed() {
        let mock = MockSystemd::new();
        fs::write(mock.directory.path().join("fail-mask"), "").unwrap();
        let now = Instant::now();
        assert_eq!(
            mock.masks().unwrap().around_install(
                &Privilege::Root,
                now + Duration::from_secs(2),
                now + Duration::from_secs(10),
                || panic!("package install ran without a service guard"),
                |_| {},
            ),
            Err("cannot guard iperf3 systemd units")
        );
        assert_eq!(fs::read_dir(&mock.runtime).unwrap().count(), 0);
        assert!(mock.calls().contains("unmask iperf3.service"));
    }

    #[test]
    fn systemd_admin_unit_prevents_automatic_installation() {
        let mock = MockSystemd::new();
        symlink("/site/iperf3.service", mock.admin.join("iperf3.service")).unwrap();
        assert_eq!(
            mock.masks().err(),
            Some("administrator-managed iperf3 unit in /etc/systemd/system")
        );
        assert!(!mock.directory.path().join("calls").exists());
        assert_eq!(fs::read_dir(&mock.runtime).unwrap().count(), 0);
    }

    #[test]
    fn systemd_cleanup_runs_after_sigint() {
        // Isolate the process-wide signal flag from the rest of the test harness.
        const CHILD: &str = "YABS_TEST_IPERF_SIGINT_CHILD";
        if std::env::var_os(CHILD).is_some() {
            crate::cmd::install_signal_handlers();
            exercise_systemd_cleanup(
                r#"
trap 'exit 0' TERM
kill -INT "$PPID"
while :; do sleep 1; done
"#,
                false,
            );
            assert_eq!(crate::cmd::abort_signal(), Some(libc::SIGINT));
            return;
        }
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "tools::iperf_install::tests::systemd_cleanup_runs_after_sigint",
            ])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    }

    #[test]
    fn timed_out_package_group_receives_sigterm_before_sigkill() {
        let directory = TempDirGuard::new("yabs-test-package-timeout").unwrap();
        let package = script(
            directory.path(),
            "package",
            r#"
root=${0%/*}
trap 'echo TERM > "$root/signal"' TERM
echo "$$" > "$root/pid"
while :; do :; done
"#,
        );
        let start = Instant::now();
        assert!(!Privilege::Root.run(
            Path::new("/bin/sh"),
            &[package.to_str().unwrap()],
            None,
            start + Duration::from_millis(750),
        ));
        assert_eq!(
            fs::read_to_string(directory.path().join("signal")).unwrap(),
            "TERM\n"
        );
        let pid: i32 = fs::read_to_string(directory.path().join("pid"))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        assert_eq!(unsafe { libc::kill(-pid, 0) }, -1);
        assert_eq!(io::Error::last_os_error().raw_os_error(), Some(libc::ESRCH));
        assert!((Duration::from_secs(1)..Duration::from_secs(3)).contains(&start.elapsed()));
    }
}
