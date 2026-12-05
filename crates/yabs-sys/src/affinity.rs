use crate::SysError;
use yabs_core::envelope::IsolationMode;

/// 根据真实可用 CPU 列表决定 Harness 与被测负载的隔离等级
/// 优先选择末尾核心作为控制面核，避开通常承担高频硬件中断的 CPU 0
pub fn plan_isolation(available_cpus: &[usize]) -> IsolationMode {
    if available_cpus.len() >= 4 {
        let harness_cpu = *available_cpus.last().unwrap();
        let workload_cpus = available_cpus[..available_cpus.len() - 1].to_vec();
        IsolationMode::StrictPinned {
            harness_cpu,
            workload_cpus,
        }
    } else if available_cpus.len() >= 2 {
        let harness_cpu = *available_cpus.last().unwrap();
        IsolationMode::LogicalSeparated { harness_cpu }
    } else {
        IsolationMode::SharedCoreBestEffort {
            reason: "Single vCPU available; telemetry harness shares core (overhead measured and disclosed)"
                .to_string(),
        }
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
pub fn thread_cputime_ns() -> u64 {
    // SAFETY: timespec is a POD C struct populated by clock_gettime
    unsafe {
        let mut ts: libc::timespec = std::mem::zeroed();
        if libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) == 0 {
            return (ts.tv_sec as u64)
                .saturating_mul(1_000_000_000)
                .saturating_add(ts.tv_nsec as u64);
        }
    }
    0
}

#[cfg(not(unix))]
pub fn thread_cputime_ns() -> u64 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolation_tier_selection() {
        assert_eq!(
            plan_isolation(&[0, 1, 2, 3]),
            IsolationMode::StrictPinned {
                harness_cpu: 3,
                workload_cpus: vec![0, 1, 2]
            }
        );
        assert_eq!(
            plan_isolation(&[0, 1]),
            IsolationMode::LogicalSeparated { harness_cpu: 1 }
        );
        assert!(matches!(
            plan_isolation(&[0]),
            IsolationMode::SharedCoreBestEffort { .. }
        ));
    }
}
