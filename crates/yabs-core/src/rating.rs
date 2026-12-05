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
            "🟢 入门 / 低端级 (Low-End / Legacy)",
            "入门算力",
            "轻量网络代理、探针监控、纯静态博客、冷备存储、低并发脚本",
        )
    } else if single_score < mid_max {
        (
            Tier::MidRange,
            "🔵 中端 / 主流级 (Mid-Range / Balanced)",
            "主流算力",
            "常规建站、中小型数据库、Docker 微服务、常规测试环境",
        )
    } else if single_score < high_max {
        (
            Tier::HighEnd,
            "🟣 高端 / 性能级 (High-End / Performance)",
            "高端算力",
            "高并发 API 网关、重度数据库、大型多人联机游戏服、轻量视频转码、CI/CD",
        )
    } else {
        (
            Tier::Flagship,
            "🟠 旗舰 / 怪兽级 (Flagship / Extreme)",
            "旗舰算力",
            "Rust/C++ 大型项目高频编译、低延迟量化/金融计算、AI 推理预处理",
        )
    };

    let mut flags: Vec<&str> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    if tel.avg_steal_pct > 5.0 || tel.p95_steal_pct > 10.0 {
        flags.push("严重超售");
        warnings.push(format!(
            "测试期间 {:.1}% 时间被宿主机剥夺算力 (Avg %st={:.1}%, P95={:.1}%)",
            tel.steal_over_5_time_pct, tel.avg_steal_pct, tel.p95_steal_pct
        ));
    }

    if tel.cgroup_throttled_pct > 5.0
        || tel.psi_cpu_some_pct > 10.0
        || tel.freq_drop_pct > 15.0
        || tel.burst_to_sustained_decay_pct > 20.0
    {
        flags.push("限频/降频");
        warnings.push(format!(
            "检测到算力节流或突发衰减 (cgroup限流 {:.1}%, CPU PSI {:.1}%, 主频跌落 {:.1}%, 持续衰减 {:.1}%)",
            tel.cgroup_throttled_pct,
            tel.psi_cpu_some_pct,
            tel.freq_drop_pct,
            tel.burst_to_sustained_decay_pct
        ));
    }

    if tel.balloon_or_ksm_detected && (tel.psi_mem_some_pct > 5.0 || tel.avg_steal_pct > 3.0) {
        flags.push("内存超售风险");
        warnings.push("检测到宿主机气球内存回收/KSM 合并且伴随资源争抢压力".to_string());
    }

    let downgraded = !flags.is_empty();
    let final_title = if downgraded {
        format!("{} · ⚠️ {}（稳定性降级）", short_label, flags.join("/"))
    } else {
        format!("{} · ✅ 算力稳定", short_label)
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
        assert!(v.final_title.contains("严重超售/限频/降频") || v.final_title.contains("严重超售"));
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
        assert!(v.final_title.contains("算力稳定"));
    }
}
