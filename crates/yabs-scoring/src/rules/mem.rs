use super::{fmt_opt_pct, pressure_unobservable, Findings, MemoryUngraded, RatingContext};
use crate::thresholds::{
    mem_grade, MEM_DRAM_PRESSURED_LAT_NS, MEM_DRAM_WARN_LAT_NS, MEM_DRAM_WATCH_LAT_NS,
};
use yabs_core::rating::{Grade, HealthStatus, SubScore};

pub(super) fn evaluate(ctx: &RatingContext<'_>, findings: &mut Findings) -> SubScore {
    let Findings {
        flags,
        warnings,
        watches,
        notes,
    } = findings;
    let tel = ctx.telemetry;
    let mem_psi = tel.psi_mem_some_pct.value();
    // Memory pressure is independent of benchmark eligibility and is not
    // evidence about a cloud provider's allocation policy.
    let dram = ctx.mem_dram_lat_ns;
    let pressure_warn = mem_psi.is_some_and(|v| v > 10.0)
        || (tel.balloon_or_ksm_detected && mem_psi.is_some_and(|v| v > 5.0));
    let latency_watch = if mem_psi.is_some_and(|v| v >= 2.0) {
        MEM_DRAM_PRESSURED_LAT_NS
    } else {
        MEM_DRAM_WATCH_LAT_NS
    };
    let latency_warn = dram.is_some_and(|v| v > MEM_DRAM_WARN_LAT_NS);
    let mem_warn = pressure_warn || latency_warn;
    let psi_missing = ctx.mem_copy_gbps.is_some() && pressure_unobservable(tel.psi_mem_some_pct);
    let mem_watch = mem_psi.is_some_and(|v| v > 2.0) || dram.is_some_and(|v| v > latency_watch);
    if pressure_warn {
        flags.push("Memory Pressure");
        warnings.push(format!(
            "High system memory pressure (Mem PSI {})",
            fmt_opt_pct(mem_psi)
        ));
    }
    if let Some(ns) = dram.filter(|_| latency_warn) {
        flags.push("High DRAM Latency");
        warnings.push(format!(
            "Severe DRAM latency ({ns:.1} ns, system Mem PSI {})",
            fmt_opt_pct(mem_psi)
        ));
    }
    if !mem_warn && mem_watch {
        let latency = dram.map_or_else(|| "N/A".to_string(), |ns| format!("{ns:.1} ns"));
        watches.push(format!(
            "Elevated memory latency or pressure (DRAM {latency}, system Mem PSI {})",
            fmt_opt_pct(mem_psi)
        ));
    }
    if let Some(reason) = &ctx.mem_ungraded {
        let detail = match reason {
            MemoryUngraded::IncompleteWorkload => "the bandwidth workload did not complete".into(),
            MemoryUngraded::CacheCoverage => "cache bypass could not be verified".into(),
            MemoryUngraded::BudgetBelowDram { budget_bytes, target_bytes } => {
                let mib = (1 << 20) as f64;
                format!("memory budget {:.1} MiB < DRAM target {:.1} MiB", *budget_bytes as f64 / mib, *target_bytes as f64 / mib)
            }
        };
        notes.push(format!("Memory bandwidth is ungraded ({detail})"));
    }
    if psi_missing {
        watches.push("System memory PSI unavailable; pressure verification is limited".into());
    }
    SubScore {
        grade: ctx
            .mem_copy_gbps
            .map_or(Grade::Na, |copy| mem_grade(ctx.mem_threads, copy, dram)),
        health: if mem_warn {
            HealthStatus::Warn
        } else if mem_watch || psi_missing || ctx.mem_ungraded.is_some() {
            HealthStatus::Watch
        } else if ctx.mem_copy_gbps.is_some() {
            HealthStatus::Pass
        } else {
            HealthStatus::Skip
        },
        detail: match (ctx.mem_copy_gbps, dram) {
            (Some(copy), Some(ns)) => format!("{copy:.1} GB/s · {ns:.0} ns"),
            (Some(copy), None) => format!("{copy:.1} GB/s"),
            (None, _) if ctx.mem_ungraded.is_some() => "ungraded".into(),
            _ => "skipped".into(),
        },
    }
}
