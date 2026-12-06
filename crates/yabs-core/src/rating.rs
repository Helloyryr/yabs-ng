use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ScoreScale {
    Geekbench5,
    Geekbench6,
    Geekbench7,
    /// Honest built-in deterministic score (never disguised as GB6-eq)
    NativeIndex,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Tier {
    LowEnd,
    MidRange,
    HighEnd,
    Flagship,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StabilityTelemetry {
    pub avg_steal_pct: f64,
    pub p95_steal_pct: f64,
    pub steal_over_5_time_pct: f64,
    pub cgroup_throttled_pct: f64,
    pub psi_cpu_some_pct: f64,
    pub psi_mem_some_pct: f64,
    #[serde(default)]
    pub psi_io_some_pct: f64,
    pub freq_drop_pct: f64,
    pub burst_to_sustained_decay_pct: f64,
    #[serde(default)]
    pub sustained_p95_floor_drop_pct: f64,
    pub balloon_or_ksm_detected: bool,
}

pub struct RatingContext<'a> {
    pub scale: ScoreScale,
    pub single_score: f64,
    pub telemetry: &'a StabilityTelemetry,
    pub has_avx2: bool,
    pub disk_4k_iops: Option<f64>,
    pub disk_4k_p99_ms: Option<f64>,
    pub disk_is_fio_qd64: bool,
    pub disk_psi_io_pct: f64,
    pub disk_max_p99_ms: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Verdict {
    pub tier: Tier,
    pub tier_name: String,
    pub short_label: String,
    pub downgraded: bool,
    pub final_title: String,
    pub warnings: Vec<String>,
    pub recommended_uses: String,
}

pub fn evaluate(ctx: &RatingContext<'_>) -> Verdict {
    let (low_max, mid_max, high_max) = match ctx.scale {
        ScoreScale::Geekbench5 => (750.0, 1350.0, 2000.0),
        ScoreScale::Geekbench6 | ScoreScale::Geekbench7 => (950.0, 1650.0, 2500.0),
        ScoreScale::NativeIndex => (900.0, 1650.0, 2600.0),
    };

    let (tier, tier_name, short_label, base_uses) = if ctx.single_score < low_max {
        (
            Tier::LowEnd,
            "Low-End / Legacy",
            "Low-End",
            "Lightweight proxy, uptime probes, static sites, cold backup, low-concurrency scripts",
        )
    } else if ctx.single_score < mid_max {
        (
            Tier::MidRange,
            "Mid-Range / Balanced",
            "Mid-Range",
            "Web apps (WordPress/Node/Go), small-to-medium databases, Docker microservices, staging",
        )
    } else if ctx.single_score < high_max {
        (
            Tier::HighEnd,
            "High-End / Performance",
            "High-End",
            "High-concurrency API gateways, heavy databases, game servers, light transcoding, CI/CD",
        )
    } else {
        (
            Tier::Flagship,
            "Flagship / Extreme",
            "Flagship",
            "Large Rust/C++ builds, low-latency quant/compute, AI inference preprocessing, heavy dev",
        )
    };

    let tel = ctx.telemetry;
    let mut flags: Vec<&str> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    if tel.avg_steal_pct > 5.0 || tel.p95_steal_pct > 10.0 {
        flags.push("Severe Oversell");
        warnings.push(format!(
            "Host CPU steal exceeded 5% for {:.1}% of the run (Avg %st={:.1}%, P95={:.1}%)",
            tel.steal_over_5_time_pct, tel.avg_steal_pct, tel.p95_steal_pct
        ));
    }

    if tel.cgroup_throttled_pct > 5.0
        || tel.psi_cpu_some_pct > 10.0
        || tel.freq_drop_pct > 15.0
        || tel.burst_to_sustained_decay_pct > 20.0
    {
        flags.push("Contention");
        warnings.push(format!(
            "Compute throttling or contention detected (cgroup {:.1}%, CPU PSI {:.1}%, freq drop {:.1}%, decay {:.1}%)",
            tel.cgroup_throttled_pct,
            tel.psi_cpu_some_pct,
            tel.freq_drop_pct,
            tel.burst_to_sustained_decay_pct
        ));
    }

    if tel.sustained_p95_floor_drop_pct > 30.0 {
        flags.push("High Jitter");
        warnings.push(format!(
            "Sustained throughput P95-Floor dropped {:.1}% below P50 median (severe scheduling jitter)",
            tel.sustained_p95_floor_drop_pct
        ));
    }

    if ctx.disk_psi_io_pct > 20.0
        || ctx.disk_max_p99_ms.map(|p| p > 500.0).unwrap_or(false)
    {
        flags.push("I/O Stalled");
        warnings.push(format!(
            "Severe storage stall detected during disk I/O (PSI I/O {:.1}%, max P99 {:.1} ms)",
            ctx.disk_psi_io_pct,
            ctx.disk_max_p99_ms.unwrap_or(0.0)
        ));
    }

    if tel.balloon_or_ksm_detected && (tel.psi_mem_some_pct > 5.0 || tel.avg_steal_pct > 3.0) {
        flags.push("Mem Oversell");
        warnings.push(
            "Host memory ballooning/KSM detected alongside active resource contention".to_string(),
        );
    }

    let disk_weak = match (ctx.disk_4k_iops, ctx.disk_4k_p99_ms, ctx.disk_is_fio_qd64) {
        (Some(iops), _, true) if iops < 5_000.0 => true,
        (Some(iops), Some(p99), false) if iops < 3_500.0 && p99 > 2.0 => true,
        _ => false,
    };

    let downgraded = !flags.is_empty();
    let final_title = if downgraded {
        format!(
            "{} · [WARN] {} (Stability Downgraded)",
            short_label,
            flags.join(" + ")
        )
    } else {
        format!("{} · [PASS] Stable Performance", short_label)
    };

    let recommended_uses = if downgraded {
        "Fault-tolerant / non-critical batch or proxy tasks only; avoid latency-sensitive databases or real-time gateways due to active host/storage contention".to_string()
    } else if disk_weak && matches!(tier, Tier::MidRange | Tier::HighEnd | Tier::Flagship) {
        "Compute-bound web/API/CI tasks; 4K random I/O is modest, so avoid write-heavy databases".to_string()
    } else if !ctx.has_avx2 && matches!(tier, Tier::MidRange | Tier::HighEnd) {
        "General web/container workloads (note: CPU lacks AVX2, limiting modern media/ML/crypto acceleration)".to_string()
    } else {
        base_uses.to_string()
    };

    Verdict {
        tier,
        tier_name: tier_name.to_string(),
        short_label: short_label.to_string(),
        downgraded,
        final_title,
        warnings,
        recommended_uses,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_score_with_oversell_must_downgrade_and_warn_against_dbs() {
        let tel = StabilityTelemetry {
            avg_steal_pct: 9.4,
            p95_steal_pct: 19.2,
            steal_over_5_time_pct: 26.7,
            cgroup_throttled_pct: 6.2,
            ..Default::default()
        };
        let v = evaluate(&RatingContext {
            scale: ScoreScale::Geekbench6,
            single_score: 1920.0,
            telemetry: &tel,
            has_avx2: true,
            disk_4k_iops: Some(25_000.0),
            disk_4k_p99_ms: Some(1.2),
            disk_is_fio_qd64: true,
            disk_psi_io_pct: 1.0,
            disk_max_p99_ms: Some(15.0),
        });
        assert_eq!(v.tier, Tier::HighEnd);
        assert!(v.downgraded);
        assert!(v.final_title.contains("Severe Oversell"));
        assert!(v.recommended_uses.contains("avoid latency-sensitive databases"));
    }

    #[test]
    fn severe_disk_stall_triggers_downgrade_even_if_cpu_is_clean() {
        let tel = StabilityTelemetry::default();
        let v = evaluate(&RatingContext {
            scale: ScoreScale::NativeIndex,
            single_score: 645.0,
            telemetry: &tel,
            has_avx2: false,
            disk_4k_iops: Some(29_000.0),
            disk_4k_p99_ms: Some(36.9),
            disk_is_fio_qd64: true,
            disk_psi_io_pct: 35.7,
            disk_max_p99_ms: Some(10_804.5),
        });
        assert!(v.downgraded);
        assert!(v.final_title.contains("I/O Stalled"));
    }

    #[test]
    fn flagship_stable_stays_clean() {
        let tel = StabilityTelemetry {
            avg_steal_pct: 0.2,
            p95_steal_pct: 0.6,
            freq_drop_pct: 2.0,
            burst_to_sustained_decay_pct: 3.5,
            ..Default::default()
        };
        let v = evaluate(&RatingContext {
            scale: ScoreScale::Geekbench6,
            single_score: 2680.0,
            telemetry: &tel,
            has_avx2: true,
            disk_4k_iops: Some(40_000.0),
            disk_4k_p99_ms: Some(0.5),
            disk_is_fio_qd64: true,
            disk_psi_io_pct: 0.5,
            disk_max_p99_ms: Some(12.0),
        });
        assert_eq!(v.tier, Tier::Flagship);
        assert!(!v.downgraded);
        assert!(v.final_title.contains("Stable Performance"));
    }
}
