/// 在触发 SYS_IO_URING_SETUP 前先检查 sysctl 与容器 seccomp，避免加固镜像/严格 seccomp 下触发 SIGSYS
pub fn should_skip_uring_probe(
    io_uring_disabled: Option<&str>,
    in_container: bool,
    proc_self_status: Option<&str>,
) -> bool {
    skip_reason(io_uring_disabled, in_container, proc_self_status).is_some()
}

fn skip_reason(
    io_uring_disabled: Option<&str>,
    in_container: bool,
    proc_self_status: Option<&str>,
) -> Option<&'static str> {
    if let Some(raw) = io_uring_disabled {
        if raw.trim().parse::<u32>().map(|v| v > 0).unwrap_or(false) {
            return Some("io_uring probe skipped by kernel io_uring_disabled policy");
        }
    }
    if in_container {
        if let Some(status) = proc_self_status {
            for line in status.lines() {
                if let Some(val) = line.strip_prefix("Seccomp:") {
                    let mode = val.trim();
                    if mode == "1" || mode == "2" {
                        return Some("io_uring probe skipped under container seccomp");
                    }
                }
            }
        }
    }
    None
}

fn in_container_env() -> bool {
    std::path::Path::new("/.dockerenv").exists()
        || std::path::Path::new("/run/.containerenv").exists()
        || std::fs::read_to_string("/proc/1/cgroup")
            .map(|c| {
                c.contains("docker")
                    || c.contains("kubepods")
                    || c.contains("containerd")
                    || c.contains("/lxc/")
            })
            .unwrap_or(false)
}

pub fn probe_skip_reason() -> Option<&'static str> {
    let disabled = std::fs::read_to_string("/proc/sys/kernel/io_uring_disabled").ok();
    let status = std::fs::read_to_string("/proc/self/status").ok();
    skip_reason(disabled.as_deref(), in_container_env(), status.as_deref())
}
