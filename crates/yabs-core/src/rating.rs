use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ScoreScale {
    Geekbench5,
    Geekbench6Eq,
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
    pub freq_drop_pct: f64,
    pub burst_to_sustained_decay_pct: f64,
    pub balloon_or_ksm_detected: bool,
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

pub fn evaluate(scale: ScoreScale, single_score: f64, tel: &StabilityTelemetry) -> Verdict {
    let (low_max, mid_max, high_max) = match scale {
        ScoreScale::Geekbench5 => (750.0, 1350.0, 2000.0),
        ScoreScale::Geekbench6Eq => (950.0, 1650.0, 2500.0),
    };

    let (tier, tier_name, short_label, recommended_uses) = if single_score < low_max {
        (
            Tier::LowEnd,
            "Low-End / Legacy",
            "Low-End",
            "Lightweight proxy, uptime probes, static sites, cold backup, low-concurrency scripts",
        )
    } else if single_score < mid_max {
        (
            Tier::MidRange,
            "Mid-Range / Balanced",
            "Mid-Range",
            "Web apps (WordPress/Node/Go), small-to-medium databases, Docker microservices, staging",
        )
    } else if single_score < high_max {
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
        flags.push("Throttled / Contention");
        warnings.push(format!(
            "Compute throttling or contention detected (cgroup {:.1}%, CPU PSI {:.1}%, freq drop {:.1}%, decay {:.1}%)",
            tel.cgroup_throttled_pct,
            tel.psi_cpu_some_pct,
            tel.freq_drop_pct,
            tel.burst_to_sustained_decay_pct
        ));
    }

    if tel.balloon_or_ksm_detected && (tel.psi_mem_some_pct > 5.0 || tel.avg_steal_pct > 3.0) {
        flags.push("Memory Oversell Risk");
        warnings.push(
            "Host memory ballooning/KSM detected alongside active resource contention".to_string(),
        );
    }

    let downgraded = !flags.is_empty();
    let final_title = if downgraded {
        format!("{} · [WARN] {} (Stability Downgraded)", short_label, flags.join(" / "))
    } else {
        format!("{} · [PASS] Stable Performance", short_label)
    };

    Verdict {
        tier,
        tier_name: tier_name.to_string(),
        short_label: short_label.to_string(),
        downgraded,
        final_title,
        warnings,
        recommended_uses: recommended_uses.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_score_with_oversell_must_downgrade() {
        let tel = StabilityTelemetry {
            avg_steal_pct: 9.4,
            p95_steal_pct: 19.2,
            steal_over_5_time_pct: 26.7,
            cgroup_throttled_pct: 6.2,
            ..Default::default()
        };
        let v = evaluate(ScoreScale::Geekbench6Eq, 1920.0, &tel);
        assert_eq!(v.tier, Tier::HighEnd);
        assert!(v.downgraded);
        assert!(v.final_title.contains("Severe Oversell"));
        assert!(v.final_title.contains("Stability Downgraded"));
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
        let v = evaluate(ScoreScale::Geekbench6Eq, 2680.0, &tel);
        assert_eq!(v.tier, Tier::Flagship);
        assert!(!v.downgraded);
        assert!(v.final_title.contains("Stable Performance"));
    }
}
