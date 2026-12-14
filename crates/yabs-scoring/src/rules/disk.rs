use super::{fmt_opt_pct, Findings, RatingContext};
use crate::thresholds::{disk_grade, DISK_LOW_QUEUE_P99_WARN_MS, DISK_LOW_QUEUE_P99_WATCH_MS};
use yabs_core::rating::{Grade, HealthStatus, SubScore};

pub(super) fn evaluate(ctx: &RatingContext<'_>, findings: &mut Findings) -> SubScore {
    let Findings {
        flags,
        warnings,
        watches,
        notes,
    } = findings;
    if !ctx.disk_skipped {
        if let Some((mib, cause)) = &ctx.reduced_disk {
            let impact = if cause == "low-RAM" {
                "host cache may contribute"
            } else {
                "host cache may inflate large-block throughput"
            };
            notes.push(format!("Disk tested with reduced {mib} MiB {cause} footprint ({impact})"));
        }
    }
    if ctx.disk_skipped {
        SubScore {
            grade: Grade::Na,
            health: HealthStatus::Skip,
            detail: "skipped".to_string(),
        }
    } else if ctx.disk_4k_iops.is_none() {
        let detail = if ctx.disk_throughput_capped {
            watches.push("Disk benchmark timed out before completing throughput workloads (wall-clock cap reached)".into());
            "throughput timed out"
        } else {
            watches.push("Disk benchmark did not complete the 4K throughput workload".into());
            "4K throughput unavailable"
        };
        SubScore {
            grade: Grade::Na,
            health: HealthStatus::Watch,
            detail: detail.into(),
        }
    } else if !ctx.disk_direct_io_effective {
        watches.push(
            "Disk benchmark fell back to buffered Page Cache (Direct-IO OFF); throughput reflects RAM cache and is ungraded"
                .to_string(),
        );
        SubScore {
            grade: Grade::Na,
            health: HealthStatus::Watch,
            detail: "Direct-IO OFF (Page Cache)".to_string(),
        }
    } else {
        let iops = ctx.disk_4k_iops.unwrap_or(0.0);
        let bw1m = ctx.disk_1m_bw_mbps.unwrap_or(0.0);
        let severe_loaded_tail = ctx.disk_4k_p99_ms.is_some_and(|ms| ms > 200.0);
        let slow_qd1_tail = ctx.disk_qd1_p99_ms.is_some_and(|ms| ms > 8.0);
        let grade = if iops < 2_000.0 && (severe_loaded_tail || slow_qd1_tail) {
            Grade::D
        } else {
            disk_grade(ctx.disk_effective_iodepth, iops, bw1m)
        };
        if let Some((block, p99)) = ctx.disk_large_block_tail.filter(|(_, p99)| *p99 > 60.0) {
            notes.push(format!("High-queue {block} disk P99 reached {p99:.1} ms under load"));
        }

        let mut disk_warn = false;
        let mut disk_watch = false;
        match ctx.disk_low_queue_p99_ms {
            Some(ms) if ms > DISK_LOW_QUEUE_P99_WARN_MS => {
                flags.push("I/O Stalled");
                disk_warn = true;
                warnings.push(format!(
                    "Severe storage tail latency (low-queue 4K P99 {ms:.1} ms, system I/O PSI {})",
                    fmt_opt_pct(ctx.disk_psi_io_pct),
                ));
            }
            Some(ms) if ms > DISK_LOW_QUEUE_P99_WATCH_MS => {
                disk_watch = true;
                watches.push(format!(
                    "Elevated storage tail latency (low-queue 4K P99 {ms:.1} ms, system I/O PSI {})",
                    fmt_opt_pct(ctx.disk_psi_io_pct),
                ));
            }
            None => {
                disk_watch = true;
                watches.push("Low-queue 4K latency unavailable".to_string());
            }
            _ => {}
        }

        SubScore {
            grade,
            health: if disk_warn {
                HealthStatus::Warn
            } else if disk_watch {
                HealthStatus::Watch
            } else {
                HealthStatus::Pass
            },
            detail: format!("4K {:.1}k IOPS", iops / 1000.0),
        }
    }
}
