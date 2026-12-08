use yabs_core::envelope::IsolationMode;
pub use yabs_pal::affinity::{
    cpu_siblings, lower_current_thread_priority, pin_current_thread_to_cpu, thread_cputime_ns,
};
use yabs_pal::affinity::supports_thread_pinning;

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
