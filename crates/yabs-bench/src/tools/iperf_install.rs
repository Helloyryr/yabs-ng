use crate::cmd::{is_aborted, run_with_timeout, which_program, ChildGroup};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const SYSTEM_PATH: &str = "/usr/sbin:/usr/bin:/sbin:/bin";
const INSTALL_LIMIT: Duration = Duration::from_secs(60);
const CLEANUP_TIME: Duration = Duration::from_secs(5);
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

pub(super) fn usable_iperf3() -> Option<PathBuf> {
    let deadline = Instant::now() + VERSION_TIME;
    let path_candidate = which_program("iperf3");
    path_candidate
        .iter()
        .cloned()
        .chain(system_program("iperf3").filter(|path| Some(path) != path_candidate.as_ref()))
        .chain(["/opt/homebrew/bin/iperf3", "/usr/local/bin/iperf3"].map(PathBuf::from))
        .filter(|path| path.is_file())
        .find(|path| {
            let remaining = deadline.saturating_duration_since(Instant::now());
            !remaining.is_zero()
                && run_with_timeout(&path.to_string_lossy(), &["--version"], remaining).is_ok_and(
                    |output| {
                        output.success
                            && [output.stdout, output.stderr].iter().any(|text| {
                                text.lines().any(|line| {
                                    line.starts_with("iperf 3.") || line.starts_with("iperf3 ")
                                })
                            })
                    },
                )
        })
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
                "Dpkg::Options::=--force-confdef",
                "-o",
                "Dpkg::Options::=--force-confold",
                package,
            ],
            Self::Dnf | Self::Yum => vec!["install", "-y", "-q", package],
            Self::Apk => vec!["add", "--no-cache", package],
            Self::Pacman => vec!["-Sy", "--noconfirm", "--needed", package],
            Self::Zypper => vec!["--non-interactive", "install", "-y", package],
        }
    }
}

enum Privilege {
    Root,
    Sudo { sudo: PathBuf, timeout: PathBuf },
}

impl Privilege {
    fn detect(root: bool, deadline: Instant) -> Result<Self, &'static str> {
        if root {
            return Ok(Self::Root);
        }
        let denied = "no non-interactive installation permission";
        let sudo = system_program("sudo").ok_or(denied)?;
        let timeout = system_program("timeout").ok_or(denied)?;
        let truth = system_program("true").ok_or(denied)?;
        let mut probe = Command::new(&sudo);
        probe.arg("-n").arg(truth);
        if !run_quiet(
            probe,
            None,
            deadline.min(Instant::now() + Duration::from_secs(2)),
        ) {
            return Err(denied);
        }
        Ok(Self::Sudo { sudo, timeout })
    }

    fn run(&self, program: &Path, args: &[&str], input: Option<&[u8]>, deadline: Instant) -> bool {
        let mut command = match self {
            Self::Root => {
                let mut command = Command::new(program);
                command
                    .env("DEBIAN_FRONTEND", "noninteractive")
                    .env("PATH", SYSTEM_PATH);
                command
            }
            Self::Sudo { sudo, timeout } => {
                let Some(env) = system_program("env") else {
                    return false;
                };
                // Start the watchdog inside sudo so it can signal the root process.
                let time = deadline.saturating_duration_since(Instant::now());
                let secs = time.saturating_sub(Duration::from_secs(1)).as_secs_f64();
                if secs < 0.1 {
                    return false;
                }
                let mut command = Command::new(sudo);
                command
                    .arg("-n")
                    .arg(timeout)
                    .args(["--kill-after=0.5s", &format!("{secs:.3}s")])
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
        run_quiet(command, input, deadline)
    }
}

fn run_quiet(mut command: Command, input: Option<&[u8]>, deadline: Instant) -> bool {
    if Instant::now() >= deadline || is_aborted() {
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
            Ok(None) if !is_aborted() && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            _ => return false,
        }
    }
}

pub(super) fn install_iperf3(window: Duration) -> Result<(PathBuf, &'static str), &'static str> {
    let window = window.min(INSTALL_LIMIT);
    let deadline = Instant::now() + window;
    let root = unsafe { libc::geteuid() == 0 };
    match std::env::consts::OS {
        "linux" if window > CLEANUP_TIME + Duration::from_secs(2) => install_linux(root, deadline),
        "linux" => Err("not enough wall-clock budget"),
        "macos" if !root => install_brew(deadline),
        "macos" => Err("Homebrew must run as a non-root user"),
        _ => Err("package manager auto-install is unsupported on this platform"),
    }
}

fn install_linux(root: bool, deadline: Instant) -> Result<(PathBuf, &'static str), &'static str> {
    let release = std::fs::read_to_string("/etc/os-release")
        .or_else(|_| std::fs::read_to_string("/usr/lib/os-release"))
        .unwrap_or_default();
    let (manager, program) = Manager::for_distribution(&release)
        .iter()
        .copied()
        .find_map(|manager| system_program(manager.program()).map(|path| (manager, path)))
        .ok_or("no supported package manager found")?;
    let install_deadline = deadline - CLEANUP_TIME;
    let privilege = Privilege::detect(root, install_deadline)?;
    let mut package = "iperf3";

    if manager == Manager::Apt {
        if !privilege.run(
            &program,
            &["update", "-qq", "-o", "Acquire::Retries=0"],
            None,
            install_deadline,
        ) {
            return Err("apt-get update failed or timed out");
        }
        // New Debian packages split out the client, which needs no daemon setup.
        if let Some(cache) = system_program("apt-cache") {
            if privilege.run(
                &cache,
                &["show", "--no-all-versions", "iperf3-client"],
                None,
                install_deadline,
            ) {
                package = "iperf3-client";
            }
        }
        if package == "iperf3" {
            let seed = system_program("debconf-set-selections")
                .ok_or("cannot preconfigure iperf3 daemon")?;
            if !privilege.run(&seed, &[], Some(DEBCONF), install_deadline) {
                return Err("cannot preconfigure iperf3 daemon");
            }
        }
    }

    let systemctl = system_program("systemctl");
    if Path::new("/run/systemd/system").is_dir() {
        let ctl = systemctl
            .as_deref()
            .ok_or("cannot guard iperf3 systemd units")?;
        let mut args = vec!["--runtime", "mask"];
        args.extend(SYSTEMD_UNITS);
        if !privilege.run(ctl, &args, None, install_deadline) {
            return Err("cannot guard iperf3 systemd units");
        }
    }

    let installed = privilege.run(&program, &manager.install(package), None, install_deadline);
    disable_services(&privilege, systemctl.as_deref(), deadline);
    if !installed {
        return Err("package installation failed or timed out");
    }
    usable_iperf3()
        .map(|path| (path, manager.program()))
        .ok_or("installed iperf3 is not usable")
}

fn disable_services(privilege: &Privilege, systemctl: Option<&Path>, deadline: Instant) {
    let cleanup = |program: &Path, args: &[&str]| {
        privilege.run(
            program,
            args,
            None,
            deadline.min(Instant::now() + Duration::from_secs(2)),
        )
    };
    if let Some(ctl) = systemctl {
        let _ = cleanup(ctl, &["disable", "--now", "iperf3.service"]);
        // An offline root can still have enablement symlinks to remove.
        let _ = cleanup(ctl, &["--root=/", "disable", "iperf3.service"]);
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
        }
        let _ = cleanup(&update, &["-f", "iperf3", "remove"]);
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
    if !run_quiet(command, None, deadline) {
        return Err("Homebrew installation failed or timed out");
    }
    // Homebrew only registers services via an explicit brew services command.
    usable_iperf3()
        .map(|path| (path, "brew"))
        .ok_or("installed iperf3 is not usable")
}

#[cfg(test)]
mod tests {
    use super::*;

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
            (Manager::Apt, "apt-get", "install -y -qq --no-install-recommends -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold iperf3"),
            (Manager::Dnf, "dnf", "install -y -q iperf3"),
            (Manager::Yum, "yum", "install -y -q iperf3"),
            (Manager::Apk, "apk", "add --no-cache iperf3"),
            (Manager::Pacman, "pacman", "-Sy --noconfirm --needed iperf3"),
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
}
