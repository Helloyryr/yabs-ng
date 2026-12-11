use super::{open_direct_rw, read_exact_at, retry_buffered_io, AlignedBuf};
use crate::cmd::is_aborted;
use crate::prng::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};
use yabs_core::bench_model::DiskAdaptiveProfile;
use yabs_core::metric::{Metric, UnavailReason};

const SAFE_RESERVE_MIB: u64 = 128;
const MIN_FILE_MIB: u64 = 4;
const SLOW_MAX_FILE_MIB: u64 = 32;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct DiskEstimate {
    pub write_mbps: Option<f64>,
    pub read_iops: Option<f64>,
}

pub fn can_fit_disk_workload(free_mib: u64) -> bool {
    max_file_size(free_mib) >= MIN_FILE_MIB
}

fn max_file_size(free_mib: u64) -> u64 {
    (free_mib / 2).min(free_mib.saturating_sub(SAFE_RESERVE_MIB))
}

pub(super) fn select_profile(
    estimate: DiskEstimate,
    requested_mib: u64,
    explicit: bool,
    audit: bool,
    free_mib: u64,
) -> DiskAdaptiveProfile {
    let (speed_class, adaptive_size) = match (estimate.write_mbps, estimate.read_iops) {
        (Some(bw), Some(iops)) if bw >= 150.0 && iops >= 500.0 => {
            ("standard", if audit { 1024 } else { 256 })
        }
        (Some(bw), Some(iops)) if bw >= 30.0 && iops >= 500.0 => {
            ("medium", if audit { 512 } else { 128 })
        }
        (Some(_), Some(_)) => ("slow", small_working_set(estimate.write_mbps)),
        _ => ("unverified", small_working_set(estimate.write_mbps)),
    };
    let selected = if explicit {
        requested_mib
    } else {
        requested_mib.min(adaptive_size)
    };
    let limit = max_file_size(free_mib);
    let actual_mib = if limit >= MIN_FILE_MIB {
        selected.min(limit)
    } else {
        0
    };
    DiskAdaptiveProfile {
        requested_mib,
        low_ram_scaled_from_mib: None,
        actual_mib,
        estimated_write_mbps: estimate
            .write_mbps
            .map(Metric::Measured)
            .unwrap_or(Metric::Unavailable(UnavailReason::InsufficientSamples)),
        estimated_read_iops: estimate
            .read_iops
            .map(Metric::Measured)
            .unwrap_or(Metric::Unavailable(UnavailReason::InsufficientSamples)),
        speed_class: speed_class.into(),
        adaptive_downscaled: selected < requested_mib,
        space_limited: actual_mib < selected,
    }
}

fn small_working_set(write_mbps: Option<f64>) -> u64 {
    // Target four seconds of prefill at the observed write rate. Leave time
    // for mixed I/O and writeback even if the probe overestimated throughput.
    write_mbps.map_or(SLOW_MAX_FILE_MIB, |mbps| {
        let mib = (mbps * 4_000_000.0 / (1024.0 * 1024.0)) as u64;
        mib.clamp(MIN_FILE_MIB, SLOW_MAX_FILE_MIB)
    })
}

pub fn probe_storage(workdir: &Path, seed: u64) -> DiskEstimate {
    let probe = workdir.join("probe.bin");
    let result = do_probe(&probe, seed, open_direct_rw, |file, buf, offset, _| {
        read_exact_at(file, buf, offset)
    }).unwrap_or_default();
    let _ = std::fs::remove_file(probe);
    result
}

fn do_probe(
    path: &Path,
    seed: u64,
    open: impl FnOnce(&Path) -> std::io::Result<(File, bool)>,
    mut read_at: impl FnMut(&File, &mut [u8], u64, bool) -> std::io::Result<()>,
) -> std::io::Result<DiskEstimate> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let mut rng = ChaCha8Rng::new(seed, 0x0D15_C500);
    let mut buf = AlignedBuf::new(64 * 1024);
    rng.fill_bytes(&mut buf);
    let started = Instant::now();
    let write_cutoff = started + Duration::from_millis(300);
    let end = started + Duration::from_millis(455);
    let mut bytes = 0_u64;
    for _ in 0..64 {
        if is_aborted() || Instant::now() >= write_cutoff {
            break;
        }
        file.write_all(&buf)?;
        bytes += buf.len() as u64;
    }
    file.sync_data()?;
    let write_mbps =
        (bytes > 0).then(|| bytes as f64 / started.elapsed().as_secs_f64().max(1e-6) / 1e6);
    drop(file);
    let read_started = Instant::now();
    let (_, direct, reads) = retry_buffered_io(path, open(path)?, |reader, direct| {
        let mut reads = 0_u64;
        while bytes >= 4096 && !is_aborted() && Instant::now() < end {
            let offset = (rng.next_u64() % (bytes / 4096)) * 4096;
            read_at(reader, &mut buf[..4096], offset, direct)?;
            reads += 1;
        }
        Ok(reads)
    })?;
    // Cache hits cannot size a physical-disk workload.
    let read_iops = (direct && reads > 0)
        .then(|| reads as f64 / read_started.elapsed().as_secs_f64().max(1e-6));
    Ok(DiskEstimate {
        write_mbps,
        read_iops,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_disk_and_storage_limits_have_separate_causes() {
        let slow = DiskEstimate {
            write_mbps: Some(10.0),
            read_iops: Some(200.0),
        };
        let profile = select_profile(slow, 256, false, false, 4096);
        assert_eq!(profile.actual_mib, 32);
        assert!(profile.adaptive_downscaled && !profile.space_limited);
        let profile = select_profile(slow, 256, true, true, 180);
        assert_eq!(profile.actual_mib, 52);
        assert!(!profile.adaptive_downscaled && profile.space_limited);
        assert!(!can_fit_disk_workload(80));
        assert_eq!(select_profile(slow, 256, false, false, 80).actual_mib, 0);
    }

    #[test]
    fn dedirock_slow_full_prefill_fits_in_four_seconds_at_the_observed_rate() {
        let estimate = DiskEstimate { write_mbps: Some(7.0), read_iops: Some(200.0) };
        let full = select_profile(estimate, 256, false, true, 4096);
        let quick = select_profile(estimate, 256, false, false, 4096);
        assert_eq!(full.speed_class, "slow");
        assert_eq!(full.actual_mib, 26);
        assert_eq!(full.actual_mib, quick.actual_mib);
        assert!(full.adaptive_downscaled && !full.space_limited);
        assert!(full.actual_mib * (1 << 20) <= 28_000_000);
        assert_eq!(select_profile(DiskEstimate::default(), 256, false, true, 4096).actual_mib, 32);
    }

    #[test]
    fn probe_retries_einval_without_using_buffered_iops_as_a_disk_estimate() {
        let work = super::super::DiskWorkdir::new(&std::env::temp_dir()).unwrap();
        let path = work.path().join("probe.bin");
        let mut rejected = 0;
        let mut buffered_reads = 0;
        let estimate = do_probe(&path, 7, |path| Ok((File::open(path)?, true)), |file, buf, offset, direct| {
            if direct {
                rejected += 1;
                Err(std::io::Error::from_raw_os_error(libc::EINVAL))
            } else {
                buffered_reads += 1;
                read_exact_at(file, buf, offset)
            }
        }).unwrap();
        assert_eq!(rejected, 1);
        assert!(buffered_reads > 0);
        assert!(estimate.write_mbps.is_some_and(|value| value > 0.0));
        assert_eq!(estimate.read_iops, None);
        assert_eq!(select_profile(estimate, 256, false, false, 4096).speed_class, "unverified");
    }
}
