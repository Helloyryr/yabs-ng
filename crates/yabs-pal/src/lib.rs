//! Host observations and platform operations used by the instrument.

pub mod affinity;
pub mod cache;
pub mod identity;
pub mod network;
mod measurement;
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

use std::path::Path;
use yabs_core::model::SystemFingerprint;

pub trait Platform {
    fn fingerprint(&self, workdir: &Path) -> SystemFingerprint;
}

pub struct NativePlatform;

impl Platform for NativePlatform {
    fn fingerprint(&self, workdir: &Path) -> SystemFingerprint {
        #[cfg(target_os = "macos")]
        return darwin::fingerprint(workdir);

        #[cfg(not(target_os = "macos"))]
        linux::fingerprint(workdir)
    }
}
