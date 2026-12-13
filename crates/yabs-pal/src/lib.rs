//! Host observations and platform operations used by the instrument.

pub mod affinity;
pub mod cache;
pub mod identity;
mod measurement;
pub mod network;
pub mod pages;
pub mod preflight;
pub mod storage;
pub mod telemetry;
pub mod uring_policy;
pub use measurement::{build_envelope, build_envelope_with_digest};

// Keep Linux parsers available for deterministic fixture tests on other hosts.
mod linux;
pub use linux::{cgroup, cpu, virt};
#[cfg(target_os = "macos")]
mod darwin;
#[cfg(target_os = "macos")]
mod darwin_cache;
#[cfg(any(test, not(any(target_os = "linux", target_os = "macos"))))]
mod fallback;

use std::path::Path;
use yabs_core::model::SystemFingerprint;

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn load_average() -> Option<[f64; 3]> {
    let mut loads = [0.0; 3];
    // SAFETY: getloadavg writes at most three doubles to this array.
    let read = unsafe { libc::getloadavg(loads.as_mut_ptr(), 3) };
    (read == 3 && loads.iter().all(|load| load.is_finite() && *load >= 0.0)).then_some(loads)
}

pub trait Platform {
    fn fingerprint(&self, workdir: &Path) -> SystemFingerprint;
}

pub struct NativePlatform;

impl Platform for NativePlatform {
    fn fingerprint(&self, workdir: &Path) -> SystemFingerprint {
        #[cfg(target_os = "macos")]
        return darwin::fingerprint(workdir);

        #[cfg(target_os = "linux")]
        return linux::fingerprint(workdir);

        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        fallback::fingerprint(workdir)
    }
}

#[cfg(test)]
mod platform_boundary_tests {
    use super::*;
    use yabs_core::metric::{Metric, UnavailReason};

    #[test]
    fn unix_fallback_keeps_linux_only_probes_unavailable() {
        let report = fallback::fingerprint(Path::new("."));
        assert_eq!(report.os.as_deref().unwrap(), std::env::consts::OS);
        assert_eq!(
            report.clocksource,
            Metric::Unavailable(UnavailReason::UnsupportedPlatform)
        );
        assert_eq!(report.memory.effective_available_bytes, None);
        let layers = report.virt.layers.unwrap();
        assert_eq!(
            layers.containers,
            Metric::Unavailable(UnavailReason::UnsupportedPlatform)
        );
        assert_eq!(
            layers.hypervisor,
            Metric::Unavailable(UnavailReason::UnsupportedPlatform)
        );
        assert_eq!(
            layers.resource_controls.cgroup_throttled_period_pct,
            Metric::Unavailable(UnavailReason::UnsupportedPlatform)
        );
    }
}
