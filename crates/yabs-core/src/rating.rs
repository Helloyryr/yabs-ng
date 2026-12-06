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
    #[serde(default)]
    pub sustained_jitter_bad_samples: usize,
    pub balloon_or_ksm_detected: bool,
}

pub struct RatingContext<'a> {
    pub scale: ScoreScale,
    pub single_score: f64,
    pub telemetry: &'a StabilityTelemetry,
    pub has_avx2: bool,
    pub is_shared_low_core: bool,
    pub disk_4k_iops: Option<f64>,
    pub disk_4k_p99_ms: Option<f64>,
    pub disk_is_fio_qd64: bool,
    pub disk_psi_io_pct: f64,
    pub disk_max_p99_ms: Option<f64>,
    pub net_max_retransmits: Option<u64>,
    pub net_failed_nodes: usize,
    pub net_total_nodes: usize,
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
    let mut host_or_io_downgraded = false;
    let mut net_congested = false;

    if tel.avg_steal_pct > 5.0 || tel.p95_steal_pct > 10.0 {
        flags.push("Severe Oversell");
        host_or_io_downgraded = true;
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
        host_or_io_downgraded = true;
        warnings.push(format!(
            "Compute throttling or contention detected (cgroup {:.1}%, CPU PSI {:.1}%, freq drop {:.1}%, decay {:.1}%)",
            tel.cgroup_throttled_pct,
            tel.psi_cpu_some_pct,
            tel.freq_drop_pct,
            tel.burst_to_sustained_decay_pct
        ));
    }

    // 1–2 核共享机型避免单秒偶发毛刺误报 High Jitter：要求多拍异常或伴随抢占/PSI 压力
    let jitter_confirmed = if ctx.is_shared_low_core {
        tel.sustained_p95_floor_drop_pct > 35.0
            && (tel.sustained_jitter_bad_samples >= 2
                || tel.avg_steal_pct > 2.0
                || tel.psi_cpu_some_pct > 8.0)
    } else {
        tel.sustained_p95_floor_drop_pct > 30.0
            && (tel.sustained_jitter_bad_samples >= 2 || tel.sustained_p95_floor_drop_pct > 45.0)
    };
    if jitter_confirmed {
        flags.push("High Jitter");
        host_or_io_downgraded = true;
        warnings.push(format!(
            "Sustained throughput P95-Floor dropped {:.1}% below P50 median ({} degraded samples)",
            tel.sustained_p95_floor_drop_pct,
            tel.sustained_jitter_bad_samples.max(1)
        ));
    }

    if ctx.disk_psi_io_pct > 20.0
        || ctx.disk_max_p99_ms.map(|p| p > 500.0).unwrap_or(false)
    {
        flags.push("I/O Stalled");
        host_or_io_downgraded = true;
        warnings.push(format!(
            "Severe storage stall detected during disk I/O (PSI I/O {:.1}%, max P99 {:.1} ms)",
            ctx.disk_psi_io_pct,
            ctx.disk_max_p99_ms.unwrap_or(0.0)
        ));
    }

    if tel.balloon_or_ksm_detected && (tel.psi_mem_some_pct > 5.0 || tel.avg_steal_pct > 3.0) {
        flags.push("Mem Oversell");
        host_or_io_downgraded = true;
        warnings.push(
            "Host memory ballooning/KSM detected alongside active resource contention".to_string(),
        );
    }

    if let Some(max_retr) = ctx.net_max_retransmits {
        if max_retr >= 15_000 {
            flags.push("Net Congestion");
            net_congested = true;
            warnings.push(format!(
                "Heavy TCP retransmissions observed during iperf3 (peak {max_retr} retr); route policing or packet loss likely"
            ));
        }
    }
    if ctx.net_total_nodes >= 2 && ctx.net_failed_nodes * 2 >= ctx.net_total_nodes {
        if !net_congested {
            flags.push("Net Degraded");
            net_congested = true;
        }
        warnings.push(format!(
            "{} of {} regional network endpoints failed or circuit-broke",
            ctx.net_failed_nodes, ctx.net_total_nodes
        ));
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

    let recommended_uses = if host_or_io_downgraded {
        "Fault-tolerant / non-critical batch or proxy tasks only; avoid latency-sensitive databases or real-time gateways due to active host/storage contention".to_string()
    } else if net_congested {
        format!(
            "{base_uses} (note: heavy TCP retransmissions/loss detected; verify peering before latency-sensitive WAN workloads)"
        )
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

    fn base_ctx<'a>(tel: &'a StabilityTelemetry) -> RatingContext<'a> {
        RatingContext {
            scale: ScoreScale::Geekbench6,
            single_score: 1920.0,
            telemetry: tel,
            has_avx2: true,
            is_shared_low_core: false,
            disk_4k_iops: Some(25_000.0),
            disk_4k_p99_ms: Some(1.2),
            disk_is_fio_qd64: true,
            disk_psi_io_pct: 1.0,
            disk_max_p99_ms: Some(15.0),
            net_max_retransmits: None,
            net_failed_nodes: 0,
            net_total_nodes: 0,
        }
    }

    #[test]
    fn high_score_with_oversell_must_downgrade_and_warn_against_dbs() {
        let tel = StabilityTelemetry {
            avg_steal_pct: 9.4,
            p95_steal_pct: 19.2,
            steal_over_5_time_pct: 26.7,
            cgroup_throttled_pct: 6.2,
            ..Default::default()
        };
        let v = evaluate(&base_ctx(&tel));
        assert_eq!(v.tier, Tier::HighEnd);
        assert!(v.downgraded);
        assert!(v.final_title.contains("Severe Oversell"));
        assert!(v.recommended_uses.contains("avoid latency-sensitive databases"));
    }

    #[test]
    fn two_core_single_blip_does_not_false_trigger_high_jitter() {
        let tel = StabilityTelemetry {
            avg_steal_pct: 0.4,
            psi_cpu_some_pct: 3.0,
            sustained_p95_floor_drop_pct: 42.0,
            sustained_jitter_bad_samples: 1,
            ..Default::default()
        };
        let mut ctx = base_ctx(&tel);
        ctx.is_shared_low_core = true;
        let v = evaluate(&ctx);
        assert!(!v.downgraded, "1-sample blip on 2-core shared host should not false-trigger");
    }

    #[test]
    fn heavy_network_retransmits_surface_in_verdict() {
        let tel = StabilityTelemetry::default();
        let mut ctx = base_ctx(&tel);
        ctx.net_max_retransmits = Some(31_131);
        ctx.net_total_nodes = 3;
        let v = evaluate(&ctx);
        assert!(v.downgraded);
        assert!(v.final_title.contains("Net Congestion"));
        assert!(v.recommended_uses.contains("verify peering"));
    }

    #[test]
    fn severe_disk_stall_triggers_downgrade_even_if_cpu_is_clean() {
        let tel = StabilityTelemetry::default();
        let mut ctx = base_ctx(&tel);
        ctx.scale = ScoreScale::NativeIndex;
        ctx.single_score = 645.0;
        ctx.disk_psi_io_pct = 35.7;
        ctx.disk_max_p99_ms = Some(10_804.5);
        let v = evaluate(&ctx);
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
        let mut ctx = base_ctx(&tel);
        ctx.single_score = 2680.0;
        let v = evaluate(&ctx);
        assert_eq!(v.tier, Tier::Flagship);
        assert!(!v.downgraded);
        assert!(v.final_title.contains("Stable Performance"));
    }
}
