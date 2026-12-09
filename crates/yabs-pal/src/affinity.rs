use crate::cpu::parse_id_list;
use thiserror::Error;
use yabs_core::envelope::IsolationMode;
use yabs_core::metric::{Metric, UnavailReason};

#[derive(Debug, Error)]
pub enum SysError {
    #[error("CPU id {0} exceeds kernel CPU_SETSIZE")]
    InvalidCpuId(usize),
    #[error("sched_setaffinity failed: {0}")]
    AffinityFailed(#[source] std::io::Error),
}

pub fn supports_thread_pinning() -> bool {
    cfg!(target_os = "linux")
}

pub(crate) fn current_affinity_cpus() -> Option<Vec<usize>> {
    #[cfg(target_os = "linux")]
    {
        // SAFETY: the kernel receives exactly one correctly sized cpu_set_t.
        let mut set: libc::cpu_set_t = unsafe { std::mem::zeroed() };
        if unsafe { libc::sched_getaffinity(0, std::mem::size_of_val(&set), &mut set) } == 0 {
            // SAFETY: indices are below CPU_SETSIZE and the set is initialized.
            let cpus: Vec<_> = (0..libc::CPU_SETSIZE as usize)
                .filter(|&cpu| unsafe { libc::CPU_ISSET(cpu, &set) })
                .collect();
            return (!cpus.is_empty()).then_some(cpus);
        }
    }
    None
}

pub fn cpu_siblings(cpu: usize) -> Vec<usize> {
    if supports_thread_pinning() {
        cpu_siblings_from_root(std::path::Path::new("/"), cpu)
    } else {
        Vec::new()
    }
}

pub(crate) fn cpu_siblings_from_root(root: &std::path::Path, cpu: usize) -> Vec<usize> {
    std::fs::read_to_string(root.join(format!(
        "sys/devices/system/cpu/cpu{cpu}/topology/thread_siblings_list"
    )))
    .map(|text| parse_id_list(&text))
    .unwrap_or_default()
}

pub fn lower_current_thread_priority() {
    #[cfg(target_os = "linux")]
    // Linux applies this to the calling thread when who is zero.
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 19);
    }
}

/// 将当前线程物理绑定到指定 CPU 核心（Linux 下调用 sched_setaffinity；非 Linux 返回 Ok(false)）
#[cfg(target_os = "linux")]
pub fn pin_current_thread_to_cpu(cpu_id: usize) -> Result<bool, SysError> {
    if cpu_id >= libc::CPU_SETSIZE as usize {
        return Err(SysError::InvalidCpuId(cpu_id));
    }
    // SAFETY: cpu_set_t initialized with CPU_ZERO and mutated via CPU_SET before syscall
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        libc::CPU_ZERO(&mut set);
        libc::CPU_SET(cpu_id, &mut set);
        let rc = libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set);
        if rc != 0 {
            return Err(SysError::AffinityFailed(std::io::Error::last_os_error()));
        }
    }
    Ok(true)
}

#[cfg(not(target_os = "linux"))]
pub fn pin_current_thread_to_cpu(_cpu_id: usize) -> Result<bool, SysError> {
    Ok(false)
}

/// 获取当前线程精确消耗的 CPU 纳秒数（用于量化并诚实披露 Harness 自身观察者开销）
#[cfg(unix)]
pub fn thread_cputime_ns() -> Metric<u64> {
    // SAFETY: timespec is a POD C struct populated by clock_gettime
    unsafe {
        let mut ts: libc::timespec = std::mem::zeroed();
        if libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) == 0 {
            return Metric::Measured(
                (ts.tv_sec as u64)
                    .saturating_mul(1_000_000_000)
                    .saturating_add(ts.tv_nsec as u64),
            );
        }
    }
    Metric::Unavailable(UnavailReason::ReadFailed)
}

#[cfg(not(unix))]
pub fn thread_cputime_ns() -> Metric<u64> {
    Metric::Unavailable(UnavailReason::UnsupportedPlatform)
}

/// 根据真实可用 CPU 列表决定 Harness 与被测负载的隔离等级
/// 优先选择末尾核心作为控制面核，避开通常承担高频硬件中断的 CPU 0
pub fn plan_isolation(available_cpus: &[usize], force: bool) -> IsolationMode {
    if !supports_thread_pinning() {
        return IsolationMode::SharedLightweight {
            reason: "Thread affinity is unavailable on this platform".into(),
        };
    }
    let harness_cpu = available_cpus.last().copied();
    let siblings = harness_cpu.map(cpu_siblings).unwrap_or_default();
    isolation_for_topology(available_cpus, &siblings, force)
}

fn isolation_for_topology(available: &[usize], siblings: &[usize], force: bool) -> IsolationMode {
    if let Some(&harness_cpu) = available.last().filter(|_| force || available.len() >= 8) {
        let workload_cpus: Vec<_> = available
            .iter()
            .copied()
            .filter(|cpu| *cpu != harness_cpu && !siblings.contains(cpu))
            .collect();
        if !workload_cpus.is_empty() {
            return IsolationMode::StrictPinned {
                harness_cpu,
                workload_cpus,
            };
        }
    }
    IsolationMode::SharedLightweight {
        reason: if force {
            "No separate CPU core available for the sampler"
        } else {
            "Sampler shares CPUs with the workload"
        }
        .to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolation_tier_selection() {
        assert_eq!(
            isolation_for_topology(&[0, 1, 2, 3], &[1, 3], true),
            IsolationMode::StrictPinned {
                harness_cpu: 3,
                workload_cpus: vec![0, 2]
            }
        );
        assert_eq!(
            isolation_for_topology(&[0, 1], &[0, 1], true),
            IsolationMode::SharedLightweight {
                reason: "No separate CPU core available for the sampler".into()
            }
        );
        assert!(matches!(
            isolation_for_topology(&[0, 1, 2, 3, 4, 5, 6], &[], false),
            IsolationMode::SharedLightweight { .. }
        ));
        assert!(matches!(
            isolation_for_topology(&[0, 1, 2, 3, 4, 5, 6, 7], &[3, 7], false),
            IsolationMode::StrictPinned { .. }
        ));
    }
}
