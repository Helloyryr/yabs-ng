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

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade {
    #[default]
    Na,
    /// Network RTT-only mode (no bandwidth letter grade assigned)
    Rtt,
    D,
    C,
    B,
    A,
    S,
}

impl Grade {
    pub fn as_str(self) -> &'static str {
        match self {
            Grade::S => "S",
            Grade::A => "A",
            Grade::B => "B",
            Grade::C => "C",
            Grade::D => "D",
            Grade::Rtt => "RTT",
            Grade::Na => "-",
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            Grade::Na | Grade::Rtt => 0,
            Grade::D => 1,
            Grade::C => 2,
            Grade::B => 3,
            Grade::A => 4,
            Grade::S => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum HealthStatus {
    Pass,
    Watch,
    Warn,
    #[default]
    Skip,
}

impl HealthStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            HealthStatus::Pass => "PASS",
            HealthStatus::Watch => "WATCH",
            HealthStatus::Warn => "WARN",
            HealthStatus::Skip => "SKIP",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SubScore {
    pub grade: Grade,
    pub health: HealthStatus,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Scorecard {
    pub cpu: SubScore,
    pub memory: SubScore,
    pub disk: SubScore,
    pub network: SubScore,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StabilityTelemetry {
    pub avg_steal_pct: f64,
    pub p95_steal_pct: f64,
    #[serde(default)]
    pub max_steal_pct: f64,
    pub steal_over_5_time_pct: f64,
    #[serde(default)]
    pub steal_over_5_secs: usize,
    pub cgroup_throttled_pct: f64,
    #[serde(default)]
    pub psi_cpu_some_pct: Option<f64>,
    #[serde(default)]
    pub psi_mem_some_pct: Option<f64>,
    #[serde(default)]
    pub psi_io_some_pct: Option<f64>,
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
    pub cpu_cores: usize,
    pub mem_avail_gib: f64,
    pub mem_threads: usize,
    pub mem_copy_gbps: Option<f64>,
    pub mem_dram_lat_ns: Option<f64>,
    pub total_disk_gib: f64,
    pub disk_4k_iops: Option<f64>,
    pub disk_4k_p99_ms: Option<f64>,
    pub disk_1m_bw_mbps: Option<f64>,
    pub disk_effective_iodepth: usize,
    pub disk_direct_io_effective: bool,
    pub disk_psi_io_pct: Option<f64>,
    pub disk_max_p99_ms: Option<f64>,
    pub disk_skipped: bool,
    pub net_offline: bool,
    pub net_iperf3_used: bool,
    pub net_peak_mbps: Option<f64>,
    pub net_median_mbps: Option<f64>,
    pub net_median_rtt_ms: Option<f64>,
    pub net_max_retransmits: Option<u64>,
    pub net_failed_nodes: usize,
    pub net_partial_nodes: usize,
    pub net_total_nodes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Verdict {
    pub tier: Tier,
    pub tier_name: String,
    pub short_label: String,
    #[serde(default)]
    pub archetype: String,
    #[serde(default)]
    pub scorecard: Scorecard,
    pub downgraded: bool,
    pub final_title: String,
    pub warnings: Vec<String>,
    #[serde(default)]
    pub watches: Vec<String>,
    pub recommended_uses: String,
}

fn fmt_opt_pct(v: Option<f64>) -> String {
    match v {
        Some(x) => format!("{x:.1}%"),
        None => "N/A".to_string(),
    }
}

pub fn evaluate(ctx: &RatingContext<'_>) -> Verdict {
    let tel = ctx.telemetry;
    let cpu_psi = tel.psi_cpu_some_pct.unwrap_or(0.0);
    let mem_psi = tel.psi_mem_some_pct.unwrap_or(0.0);
    let disk_psi = ctx.disk_psi_io_pct.unwrap_or(0.0);

    let mut flags: Vec<&str> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut watches: Vec<String> = Vec::new();

    // 1. CPU Tier & Grade
    let (low_max, mid_max, high_max) = match ctx.scale {
        ScoreScale::Geekbench5 => (750.0, 1350.0, 2000.0),
        ScoreScale::Geekbench6 | ScoreScale::Geekbench7 => (950.0, 1650.0, 2500.0),
        ScoreScale::NativeIndex => (700.0, 1650.0, 2500.0),
    };
    let (tier, tier_name, short_label) = if ctx.single_score < low_max {
        (Tier::LowEnd, "Low-End / Legacy", "Low-End")
    } else if ctx.single_score < mid_max {
        (Tier::MidRange, "Mid-Range / Balanced", "Mid-Range")
    } else if ctx.single_score < high_max {
        (Tier::HighEnd, "High-End / Performance", "High-End")
    } else {
        (Tier::Flagship, "Flagship / Extreme", "Flagship")
    };

    let cpu_grade = match ctx.scale {
        ScoreScale::Geekbench5 => score_to_grade(ctx.single_score, 500.0, 850.0, 1350.0, 1950.0),
        ScoreScale::Geekbench6 | ScoreScale::Geekbench7 => {
            score_to_grade(ctx.single_score, 600.0, 1050.0, 1650.0, 2400.0)
        }
        ScoreScale::NativeIndex => score_to_grade(ctx.single_score, 700.0, 1100.0, 1750.0, 2500.0),
    };

    let mut cpu_warn = false;
    let mut cpu_watch = false;

    if tel.avg_steal_pct > 5.0 || tel.p95_steal_pct > 10.0 {
        flags.push("Severe Oversell");
        cpu_warn = true;
        warnings.push(format!(
            "Host CPU steal exceeded 5% for {:.1}% of the run (Avg %st={:.1}%, P95={:.1}%, Peak={:.1}%)",
            tel.steal_over_5_time_pct,
            tel.avg_steal_pct,
            tel.p95_steal_pct,
            tel.max_steal_pct.max(tel.p95_steal_pct)
        ));
    } else if tel.max_steal_pct > 10.0 || tel.steal_over_5_secs >= 2 || tel.avg_steal_pct > 2.0 {
        cpu_watch = true;
        watches.push(format!(
            "Transient host CPU steal spikes detected (Avg {:.1}%, Peak {:.1}%, {}s > 5%)",
            tel.avg_steal_pct,
            tel.max_steal_pct.max(tel.p95_steal_pct),
            tel.steal_over_5_secs
        ));
    }

    // CPU PSI some 必须与其他争抢/限流信号联合确认，避免 KVM 共享核满载时仅凭 PSI some 误发红牌
    let cpu_psi_severe = if ctx.is_shared_low_core {
        cpu_psi > 15.0
            && (tel.avg_steal_pct > 2.0
                || tel.cgroup_throttled_pct > 2.0
                || (tel.sustained_p95_floor_drop_pct > 30.0
                    && tel.sustained_jitter_bad_samples >= 2))
    } else {
        cpu_psi > 15.0
            && (tel.avg_steal_pct > 2.0
                || tel.cgroup_throttled_pct > 2.0
                || tel.freq_drop_pct > 10.0
                || tel.sustained_p95_floor_drop_pct > 20.0)
    };

    // 现代多核满载睿频低于标称单核峰值较常见：仅在极端降频（>=30%）或伴随吞吐/争抢佐证时判红
    let freq_drop_severe = tel.freq_drop_pct >= 30.0
        || (tel.freq_drop_pct >= 15.0
            && (tel.burst_to_sustained_decay_pct > 8.0
                || tel.sustained_p95_floor_drop_pct > 15.0
                || tel.avg_steal_pct > 2.0
                || tel.cgroup_throttled_pct > 2.0));

    if tel.cgroup_throttled_pct > 5.0
        || cpu_psi_severe
        || freq_drop_severe
        || tel.burst_to_sustained_decay_pct > 20.0
    {
        flags.push("Contention");
        cpu_warn = true;
        warnings.push(format!(
            "Compute throttling or contention detected (cgroup {:.1}%, CPU PSI {}, freq drop {:.1}%, decay {:.1}%)",
            tel.cgroup_throttled_pct,
            fmt_opt_pct(tel.psi_cpu_some_pct),
            tel.freq_drop_pct,
            tel.burst_to_sustained_decay_pct
        ));
    } else if (!ctx.is_shared_low_core && cpu_psi > 10.0)
        || (ctx.is_shared_low_core && cpu_psi > 45.0)
        || tel.cgroup_throttled_pct > 2.0
        || tel.burst_to_sustained_decay_pct > 12.0
    {
        cpu_watch = true;
        watches.push(format!(
            "Elevated CPU scheduling wait (CPU PSI {}, cgroup {:.1}%, decay {:.1}%) without confirmed steal/throttling",
            fmt_opt_pct(tel.psi_cpu_some_pct),
            tel.cgroup_throttled_pct,
            tel.burst_to_sustained_decay_pct
        ));
    }

    if !cpu_warn && tel.freq_drop_pct >= 10.0 {
        cpu_watch = true;
        if tel.freq_drop_pct >= 15.0 {
            watches.push(format!(
                "CPU frequency ran {:.1}% below peak without throughput decay (all-core turbo or power cap)",
                tel.freq_drop_pct
            ));
        } else {
            watches.push(format!(
                "Moderate CPU frequency drop observed (Freq drop {:.1}%)",
                tel.freq_drop_pct
            ));
        }
    }

    let jitter_confirmed = if ctx.is_shared_low_core {
        tel.sustained_p95_floor_drop_pct > 35.0
            && (tel.sustained_jitter_bad_samples >= 2
                || tel.avg_steal_pct > 2.0
                || tel.cgroup_throttled_pct > 2.0)
    } else {
        tel.sustained_p95_floor_drop_pct > 30.0
            && (tel.sustained_jitter_bad_samples >= 2 || tel.sustained_p95_floor_drop_pct > 45.0)
    };
    if jitter_confirmed {
        flags.push("High Jitter");
        cpu_warn = true;
        let bad = tel.sustained_jitter_bad_samples.max(1);
        let unit = if bad == 1 { "sample" } else { "samples" };
        warnings.push(format!(
            "Sustained throughput P95-Floor dropped {:.1}% below P50 median ({bad} degraded {unit})",
            tel.sustained_p95_floor_drop_pct
        ));
    } else if tel.sustained_p95_floor_drop_pct > 25.0 && tel.sustained_jitter_bad_samples >= 1 {
        cpu_watch = true;
        watches.push(format!(
            "Occasional CPU throughput dips observed (P95-Floor -{:.1}% below P50)",
            tel.sustained_p95_floor_drop_pct
        ));
    }

    let cpu_sub = SubScore {
        grade: cpu_grade,
        health: if cpu_warn {
            HealthStatus::Warn
        } else if cpu_watch {
            HealthStatus::Watch
        } else {
            HealthStatus::Pass
        },
        detail: format!("SC {:.0}", ctx.single_score),
    };

    // 2. Memory Sub-Score（按测试线程数分段归一化，避免 2T/4T 被多路服务器标尺压到 D 档）
    let mut mem_warn = false;
    let mem_sub = if let (Some(copy_gbps), Some(dram_ns)) = (ctx.mem_copy_gbps, ctx.mem_dram_lat_ns)
    {
        let (d_max, c_max, b_max, a_max, boost_min_bw) = match ctx.mem_threads {
            0..=1 => (6.0, 10.5, 18.0, 32.0, 14.0),
            2 => (9.0, 16.0, 28.0, 50.0, 22.0),
            3..=4 => (14.0, 24.0, 45.0, 85.0, 35.0),
            5..=8 => (20.0, 40.0, 75.0, 140.0, 55.0),
            _ => (30.0, 60.0, 110.0, 200.0, 85.0),
        };
        let mut pts: i32 = if copy_gbps < d_max {
            1
        } else if copy_gbps < c_max {
            2
        } else if copy_gbps < b_max {
            3
        } else if copy_gbps < a_max {
            4
        } else {
            5
        };

        if dram_ns > 130.0 {
            pts = (pts - 1).max(1);
        } else if dram_ns <= 55.0 && copy_gbps >= boost_min_bw {
            pts = (pts + 1).min(5);
        }
        let grade = rank_to_grade(pts as u8);

        // 内存超售必须由内存侧指标触发（不再因 KVM 默认 virtio_balloon + CPU Steal 误报）
        let mut mem_watch = false;
        if (tel.balloon_or_ksm_detected && mem_psi > 5.0) || mem_psi > 10.0 {
            flags.push("Mem Oversell");
            mem_warn = true;
            warnings.push(format!(
                "Memory oversell or active pressure detected (Mem PSI {}, balloon/KSM={})",
                fmt_opt_pct(tel.psi_mem_some_pct),
                tel.balloon_or_ksm_detected
            ));
        } else if mem_psi > 2.0 || dram_ns > 130.0 {
            mem_watch = true;
            watches.push(format!(
                "Elevated memory latency or pressure (DRAM {:.1} ns, Mem PSI {})",
                dram_ns,
                fmt_opt_pct(tel.psi_mem_some_pct)
            ));
        }

        SubScore {
            grade,
            health: if mem_warn {
                HealthStatus::Warn
            } else if mem_watch {
                HealthStatus::Watch
            } else {
                HealthStatus::Pass
            },
            detail: format!("{copy_gbps:.1} GB/s · {dram_ns:.0}ns"),
        }
    } else {
        if (tel.balloon_or_ksm_detected && mem_psi > 5.0) || mem_psi > 10.0 {
            flags.push("Mem Oversell");
            mem_warn = true;
            warnings.push(format!(
                "Active memory pressure detected while memory benchmark was skipped (Mem PSI {})",
                fmt_opt_pct(tel.psi_mem_some_pct)
            ));
        }
        SubScore {
            grade: Grade::Na,
            health: if mem_warn {
                HealthStatus::Warn
            } else {
                HealthStatus::Skip
            },
            detail: "skipped".to_string(),
        }
    };

    // 3. Disk Sub-Score（Direct-IO 失效锁死为 [- · WATCH]；有效时按结构化 effective_iodepth 分三档）
    let mut disk_warn = false;
    let disk_sub = if ctx.disk_skipped || ctx.disk_4k_iops.is_none() {
        SubScore {
            grade: Grade::Na,
            health: HealthStatus::Skip,
            detail: "skipped".to_string(),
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
        let grade = if ctx.disk_effective_iodepth >= 32 {
            // High-QD tier (QD=32..64 async fio / io_uring)
            if iops >= 80_000.0 || (iops >= 45_000.0 && bw1m >= 1_500.0) {
                Grade::S
            } else if iops >= 35_000.0 || (iops >= 20_000.0 && bw1m >= 800.0) {
                Grade::A
            } else if iops >= 12_000.0 || (iops >= 6_000.0 && bw1m >= 300.0) {
                Grade::B
            } else if iops >= 3_000.0 || bw1m >= 100.0 {
                Grade::C
            } else {
                Grade::D
            }
        } else if ctx.disk_effective_iodepth >= 8 {
            // Mid-QD tier (QD=8..16 lite fio / native io_uring / sync-mt)
            if iops >= 55_000.0 || (iops >= 35_000.0 && bw1m >= 1_500.0) {
                Grade::S
            } else if iops >= 22_000.0 || (iops >= 14_000.0 && bw1m >= 750.0) {
                Grade::A
            } else if iops >= 8_000.0 || (iops >= 4_000.0 && bw1m >= 250.0) {
                Grade::B
            } else if iops >= 2_000.0 || bw1m >= 80.0 {
                Grade::C
            } else {
                Grade::D
            }
        } else {
            // Low-QD tier (QD=1..2 psync fallback)
            if iops >= 12_000.0 {
                Grade::A
            } else if iops >= 5_000.0 {
                Grade::B
            } else if iops >= 1_500.0 {
                Grade::C
            } else {
                Grade::D
            }
        };

        let max_p99 = ctx.disk_max_p99_ms.unwrap_or(0.0);
        let mut disk_watch = false;
        if max_p99 > 500.0 || (disk_psi > 20.0 && max_p99 > 100.0) {
            flags.push("I/O Stalled");
            disk_warn = true;
            warnings.push(format!(
                "Severe storage stall detected during disk I/O (PSI I/O {}, max P99 {:.1} ms)",
                fmt_opt_pct(ctx.disk_psi_io_pct),
                max_p99
            ));
        } else if max_p99 > 150.0
            || ctx.disk_4k_p99_ms.unwrap_or(0.0) > 25.0
            || (disk_psi > 15.0 && max_p99 > 80.0)
        {
            disk_watch = true;
            watches.push(format!(
                "Elevated storage tail latency or I/O pressure (PSI I/O {}, max P99 {:.1} ms)",
                fmt_opt_pct(ctx.disk_psi_io_pct),
                max_p99
            ));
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
    };

    // 4. Network Sub-Score（RTT-only 明确标 [RTT] 不给字母分；iperf3 使用中位数定级并按完整性封顶）
    let mut net_warn = false;
    let net_sub = if ctx.net_offline || ctx.net_total_nodes == 0 {
        SubScore {
            grade: Grade::Na,
            health: HealthStatus::Skip,
            detail: "offline".to_string(),
        }
    } else if !ctx.net_iperf3_used {
        let all_failed = ctx.net_failed_nodes == ctx.net_total_nodes;
        let partial_failed = ctx.net_failed_nodes > 0;
        let high_rtt = ctx.net_median_rtt_ms.map(|r| r > 220.0).unwrap_or(false);

        if all_failed {
            flags.push("Net Degraded");
            net_warn = true;
            warnings.push(format!(
                "All {} regional network endpoints failed or circuit-broke",
                ctx.net_total_nodes
            ));
        } else if partial_failed {
            watches.push(format!(
                "{} of {} regional endpoints failed TCP health probe",
                ctx.net_failed_nodes, ctx.net_total_nodes
            ));
        } else if high_rtt {
            watches.push(format!(
                "High regional TCP latency observed (median {:.1} ms); install iperf3 for bandwidth grading",
                ctx.net_median_rtt_ms.unwrap_or(0.0)
            ));
        }

        SubScore {
            grade: Grade::Rtt,
            health: if all_failed {
                HealthStatus::Warn
            } else if partial_failed || high_rtt {
                HealthStatus::Watch
            } else {
                HealthStatus::Pass
            },
            detail: match ctx.net_median_rtt_ms {
                Some(r) => format!("RTT median {r:.0} ms"),
                None => "RTT-only".to_string(),
            },
        }
    } else {
        let peak_mbps = ctx.net_peak_mbps.unwrap_or(0.0);
        let basis_mbps = ctx.net_median_mbps.unwrap_or(peak_mbps);
        let full_ok_nodes = ctx
            .net_total_nodes
            .saturating_sub(ctx.net_failed_nodes + ctx.net_partial_nodes);
        let has_incomplete_region = ctx.net_failed_nodes > 0 || ctx.net_partial_nodes > 0;

        let mut grade = if basis_mbps >= 1_500.0 {
            Grade::S
        } else if basis_mbps >= 700.0 {
            Grade::A
        } else if basis_mbps >= 250.0 {
            Grade::B
        } else if basis_mbps >= 80.0 {
            Grade::C
        } else {
            Grade::D
        };

        if ctx.net_total_nodes >= 2 && full_ok_nodes * 2 < ctx.net_total_nodes {
            if grade.rank() > Grade::C.rank() {
                grade = Grade::C;
            }
        } else if has_incomplete_region && grade.rank() > Grade::B.rank() {
            grade = Grade::B;
        }

        let mut net_watch = false;
        if let Some(max_retr) = ctx.net_max_retransmits {
            if max_retr >= 15_000 {
                flags.push("Net Congestion");
                net_warn = true;
                warnings.push(format!(
                    "Heavy TCP retransmissions observed during iperf3 (peak {max_retr} retr); route policing or packet loss likely"
                ));
            } else if max_retr >= 2_000 {
                net_watch = true;
                watches.push(format!(
                    "Moderate TCP retransmissions observed (peak {max_retr} retr); check peak-hour route stability"
                ));
            }
        }
        if ctx.net_total_nodes >= 2 && ctx.net_failed_nodes * 2 >= ctx.net_total_nodes {
            if !net_warn {
                flags.push("Net Degraded");
                net_warn = true;
            }
            warnings.push(format!(
                "{} of {} regional network endpoints failed or circuit-broke",
                ctx.net_failed_nodes, ctx.net_total_nodes
            ));
        } else if has_incomplete_region {
            if !net_warn {
                net_watch = true;
            }
            if ctx.net_failed_nodes > 0 && ctx.net_partial_nodes > 0 {
                watches.push(format!(
                    "{} regional endpoint(s) busy/unreachable and {} partial direction only",
                    ctx.net_failed_nodes, ctx.net_partial_nodes
                ));
            } else if ctx.net_failed_nodes > 0 {
                watches.push(format!(
                    "{} of {} regional network endpoints were unreachable or iperf3 busy",
                    ctx.net_failed_nodes, ctx.net_total_nodes
                ));
            } else {
                watches.push(format!(
                    "{} of {} regional endpoints completed single-direction iperf3 only",
                    ctx.net_partial_nodes, ctx.net_total_nodes
                ));
            }
        }

        SubScore {
            grade,
            health: if net_warn {
                HealthStatus::Warn
            } else if net_watch {
                HealthStatus::Watch
            } else {
                HealthStatus::Pass
            },
            detail: format!("Median {basis_mbps:.0} Mbps"),
        }
    };

    let scorecard = Scorecard {
        cpu: cpu_sub,
        memory: mem_sub,
        disk: disk_sub,
        network: net_sub,
    };

    // 5. Machine Archetype Classification
    let downgraded = !flags.is_empty();
    let archetype = classify_archetype(ctx, tier, &scorecard, downgraded);

    // 6. Final Title & Tailored Advice
    let final_title = if downgraded {
        format!(
            "{} ({}) · [WARN] {} (Stability Downgraded)",
            short_label,
            archetype,
            flags.join(" + ")
        )
    } else if !watches.is_empty() {
        format!(
            "{} ({}) · [WATCH] Usable with Caveats",
            short_label, archetype
        )
    } else {
        format!("{} ({}) · [PASS] Stable Performance", short_label, archetype)
    };

    let host_or_io_warn = cpu_warn || mem_warn || disk_warn;
    let disk_weak = if !ctx.disk_direct_io_effective {
        false
    } else {
        match (
            ctx.disk_4k_iops,
            ctx.disk_4k_p99_ms,
            ctx.disk_effective_iodepth,
        ) {
            (Some(iops), _, qd) if qd >= 8 && iops < 5_000.0 => true,
            (Some(iops), Some(p99), qd) if qd < 8 && iops < 3_500.0 && p99 > 2.0 => true,
            _ => false,
        }
    };

    let recommended_uses = build_advice(
        &archetype,
        tier,
        host_or_io_warn,
        net_warn,
        disk_weak,
        ctx.has_avx2,
        !watches.is_empty(),
    );

    Verdict {
        tier,
        tier_name: tier_name.to_string(),
        short_label: short_label.to_string(),
        archetype,
        scorecard,
        downgraded,
        final_title,
        warnings,
        watches,
        recommended_uses,
    }
}

fn score_to_grade(score: f64, d_max: f64, c_max: f64, b_max: f64, a_max: f64) -> Grade {
    if score < d_max {
        Grade::D
    } else if score < c_max {
        Grade::C
    } else if score < b_max {
        Grade::B
    } else if score < a_max {
        Grade::A
    } else {
        Grade::S
    }
}

fn rank_to_grade(r: u8) -> Grade {
    match r {
        0 => Grade::Na,
        1 => Grade::D,
        2 => Grade::C,
        3 => Grade::B,
        4 => Grade::A,
        _ => Grade::S,
    }
}

fn classify_archetype(ctx: &RatingContext<'_>, tier: Tier, sc: &Scorecard, downgraded: bool) -> String {
    let cpu_r = sc.cpu.grade.rank();
    let mem_r = sc.memory.grade.rank();
    let disk_r = sc.disk.grade.rank();
    let net_r = sc.network.grade.rank();

    if sc.disk.health == HealthStatus::Skip && sc.memory.health == HealthStatus::Skip {
        return if tier == Tier::LowEnd && downgraded {
            "Budget / Contended".to_string()
        } else {
            "CPU-Only".to_string()
        };
    }

    if ctx.total_disk_gib >= 500.0
        && cpu_r <= 2
        && ctx.disk_4k_iops.map(|i| i < 12_000.0).unwrap_or(true)
    {
        return "Storage / Archival".to_string();
    }
    if cpu_r >= 4 && ((disk_r > 0 && disk_r <= 2) || (net_r > 0 && net_r <= 2)) {
        return "Compute-Heavy".to_string();
    }
    if ctx.mem_avail_gib >= 16.0
        && (ctx.mem_avail_gib / ctx.cpu_cores.max(1) as f64) >= 4.0
        && mem_r >= 4
        && cpu_r <= 3
    {
        return "Memory-Optimized".to_string();
    }
    if net_r >= 4 && sc.network.health == HealthStatus::Pass && cpu_r <= 2 {
        return "Network / Transit".to_string();
    }
    if cpu_r >= 4
        && (sc.disk.health == HealthStatus::Skip || disk_r >= 4)
        && (sc.memory.health == HealthStatus::Skip || mem_r >= 4)
    {
        return "All-Round".to_string();
    }
    if tier == Tier::LowEnd {
        return if downgraded {
            "Budget / Contended".to_string()
        } else {
            "Entry / Budget".to_string()
        };
    }
    "Balanced".to_string()
}

fn build_advice(
    archetype: &str,
    tier: Tier,
    host_or_io_warn: bool,
    net_warn: bool,
    disk_weak: bool,
    has_avx2: bool,
    has_watches: bool,
) -> String {
    if host_or_io_warn {
        if archetype == "Storage / Archival" {
            return "Best kept for cold backups, object archiving, or non-urgent bulk storage; avoid latency-sensitive apps or databases due to active host/I/O contention".to_string();
        }
        return "Fault-tolerant / non-critical batch or background tasks only; avoid latency-sensitive databases or low-latency services due to active host/storage contention".to_string();
    }

    let base = match archetype {
        "CPU-Only" => match tier {
            Tier::LowEnd => "Static sites, cron jobs, and light compute (memory/disk skipped)",
            Tier::MidRange => "Web apps, API workers, and moderate builds (memory/disk skipped)",
            Tier::HighEnd => "High-concurrency APIs, CI/CD builds, and compute workers (memory/disk skipped)",
            Tier::Flagship => "Large Rust/C++ builds, low-latency compute, and CPU-bound workloads (memory/disk skipped)",
        },
        "Storage / Archival" => "Cold backups, media/object storage, archival sync, and sequential bulk workloads (avoid random-I/O databases)",
        "Compute-Heavy" => "CPU-bound builds, encoding, batch compute, and API workers (watch storage/network bottlenecks)",
        "Memory-Optimized" => "In-memory caches (Redis/Valkey), JVM services, search indexes, and memory-heavy analytics",
        "Network / Transit" => "Edge load balancers, CDN origin/cache nodes, API ingress, and high-throughput content delivery",
        "All-Round" => "Large Rust/C++ builds, heavy databases, low-latency quant/compute, and demanding production workloads",
        _ => match tier {
            Tier::LowEnd => "Static sites, uptime probes, cron jobs, cold backup, and low-concurrency scripts",
            Tier::MidRange => "Web apps (WordPress/Node/Go), small-to-medium databases, Docker microservices, staging",
            Tier::HighEnd => "High-concurrency API gateways, heavy databases, game servers, light transcoding, CI/CD",
            Tier::Flagship => "Large Rust/C++ builds, low-latency quant/compute, AI inference preprocessing, heavy dev",
        },
    };

    if net_warn {
        append_advice_note(
            base,
            "note: heavy TCP retransmissions/loss detected; verify WAN peering before latency-sensitive network workloads",
        )
    } else if disk_weak && matches!(tier, Tier::MidRange | Tier::HighEnd | Tier::Flagship) {
        append_advice_note(base, "note: 4K random I/O is modest; avoid write-heavy databases")
    } else if !has_avx2 && matches!(tier, Tier::MidRange | Tier::HighEnd) {
        append_advice_note(
            base,
            "note: CPU lacks AVX2, limiting modern media/ML/crypto acceleration",
        )
    } else if has_watches {
        append_advice_note(
            base,
            "review Watch items above before deploying latency-critical production workloads",
        )
    } else {
        base.to_string()
    }
}

fn append_advice_note(base: &str, note: &str) -> String {
    if let Some(stem) = base.strip_suffix(')') {
        format!("{stem}; {note})")
    } else {
        format!("{base} ({note})")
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
            cpu_cores: 4,
            mem_avail_gib: 8.0,
            mem_threads: 4,
            mem_copy_gbps: Some(85.0),
            mem_dram_lat_ns: Some(68.0),
            total_disk_gib: 80.0,
            disk_4k_iops: Some(25_000.0),
            disk_4k_p99_ms: Some(1.2),
            disk_1m_bw_mbps: Some(900.0),
            disk_effective_iodepth: 64,
            disk_direct_io_effective: true,
            disk_psi_io_pct: Some(1.0),
            disk_max_p99_ms: Some(15.0),
            disk_skipped: false,
            net_offline: true,
            net_iperf3_used: false,
            net_peak_mbps: None,
            net_median_mbps: None,
            net_median_rtt_ms: None,
            net_max_retransmits: None,
            net_failed_nodes: 0,
            net_partial_nodes: 0,
            net_total_nodes: 0,
        }
    }

    #[test]
    fn high_score_with_oversell_must_downgrade_and_warn_against_dbs() {
        let tel = StabilityTelemetry {
            avg_steal_pct: 9.4,
            p95_steal_pct: 19.2,
            max_steal_pct: 22.0,
            steal_over_5_time_pct: 26.7,
            steal_over_5_secs: 4,
            cgroup_throttled_pct: 6.2,
            psi_cpu_some_pct: Some(12.0),
            ..Default::default()
        };
        let v = evaluate(&base_ctx(&tel));
        assert_eq!(v.tier, Tier::HighEnd);
        assert_eq!(v.scorecard.cpu.grade, Grade::A);
        assert_eq!(v.scorecard.cpu.health, HealthStatus::Warn);
        assert!(v.downgraded);
        assert!(v.final_title.contains("Severe Oversell"));
        assert!(v.recommended_uses.contains("avoid latency-sensitive databases"));
    }

    #[test]
    fn four_core_clean_cpu_psi_only_triggers_watch_not_red_contention() {
        let tel = StabilityTelemetry {
            avg_steal_pct: 0.3,
            p95_steal_pct: 1.2,
            max_steal_pct: 1.2,
            cgroup_throttled_pct: 0.0,
            psi_cpu_some_pct: Some(61.4),
            psi_mem_some_pct: Some(0.1),
            freq_drop_pct: 0.0,
            sustained_p95_floor_drop_pct: 7.0,
            sustained_jitter_bad_samples: 0,
            ..Default::default()
        };
        let v = evaluate(&base_ctx(&tel));
        assert!(!v.downgraded, "CPU PSI alone without steal/throttle/jitter should only WATCH");
        assert_eq!(v.scorecard.cpu.health, HealthStatus::Watch);
    }

    #[test]
    fn virtio_balloon_plus_cpu_steal_without_mem_psi_does_not_flag_mem_oversell() {
        let tel = StabilityTelemetry {
            avg_steal_pct: 8.0,
            p95_steal_pct: 14.0,
            psi_mem_some_pct: Some(0.0),
            balloon_or_ksm_detected: true,
            ..Default::default()
        };
        let v = evaluate(&base_ctx(&tel));
        assert_eq!(v.scorecard.memory.health, HealthStatus::Pass);
        assert!(!v.final_title.contains("Mem Oversell"));
    }

    #[test]
    fn buffered_page_cache_disk_locks_grade_to_ungraded_watch() {
        let tel = StabilityTelemetry::default();
        let mut ctx = base_ctx(&tel);
        ctx.disk_direct_io_effective = false;
        ctx.disk_4k_iops = Some(250_000.0);
        ctx.disk_1m_bw_mbps = Some(8_000.0);
        let v = evaluate(&ctx);
        assert_eq!(v.scorecard.disk.grade, Grade::Na);
        assert_eq!(v.scorecard.disk.health, HealthStatus::Watch);
        assert!(v.watches.iter().any(|w| w.contains("Page Cache")));
    }

    #[test]
    fn qd16_does_not_get_lenient_qd1_grade_and_matches_qd64_fairly() {
        let tel = StabilityTelemetry::default();
        let mut ctx16 = base_ctx(&tel);
        ctx16.disk_effective_iodepth = 16;
        ctx16.disk_4k_iops = Some(19_700.0);
        ctx16.disk_1m_bw_mbps = Some(510.0);
        let v16 = evaluate(&ctx16);
        assert_eq!(v16.scorecard.disk.grade, Grade::B);

        let mut ctx64 = base_ctx(&tel);
        ctx64.disk_effective_iodepth = 64;
        ctx64.disk_4k_iops = Some(21_500.0);
        ctx64.disk_1m_bw_mbps = Some(507.0);
        let v64 = evaluate(&ctx64);
        assert_eq!(v64.scorecard.disk.grade, Grade::B);
    }

    #[test]
    fn memory_grade_normalizes_by_thread_count() {
        let tel = StabilityTelemetry::default();
        let mut ctx4 = base_ctx(&tel);
        ctx4.mem_threads = 4;
        ctx4.mem_copy_gbps = Some(21.29);
        ctx4.mem_dram_lat_ns = Some(95.0);
        assert_eq!(evaluate(&ctx4).scorecard.memory.grade, Grade::C);

        let mut ctx2 = base_ctx(&tel);
        ctx2.mem_threads = 2;
        ctx2.mem_copy_gbps = Some(22.0);
        ctx2.mem_dram_lat_ns = Some(78.0);
        assert_eq!(evaluate(&ctx2).scorecard.memory.grade, Grade::B);
    }

    #[test]
    fn rtt_only_uses_rtt_badge_and_flags_high_latency() {
        let tel = StabilityTelemetry::default();
        let mut ctx = base_ctx(&tel);
        ctx.net_offline = false;
        ctx.net_iperf3_used = false;
        ctx.net_total_nodes = 3;
        ctx.net_median_rtt_ms = Some(120.0);
        let v_ok = evaluate(&ctx);
        assert_eq!(v_ok.scorecard.network.grade, Grade::Rtt);
        assert_eq!(v_ok.scorecard.network.health, HealthStatus::Pass);

        ctx.net_median_rtt_ms = Some(255.0);
        let v_slow = evaluate(&ctx);
        assert_eq!(v_slow.scorecard.network.grade, Grade::Rtt);
        assert_eq!(v_slow.scorecard.network.health, HealthStatus::Watch);
    }

    #[test]
    fn fast_nvme_with_high_self_induced_psi_io_and_low_p99_stays_pass() {
        let tel = StabilityTelemetry::default();
        let mut ctx = base_ctx(&tel);
        ctx.scale = ScoreScale::NativeIndex;
        ctx.single_score = 1555.0;
        ctx.is_shared_low_core = true;
        ctx.cpu_cores = 1;
        ctx.mem_threads = 1;
        ctx.mem_copy_gbps = Some(11.22);
        ctx.mem_dram_lat_ns = Some(107.7);
        ctx.disk_effective_iodepth = 16;
        ctx.disk_4k_iops = Some(95_200.0);
        ctx.disk_4k_p99_ms = Some(0.39);
        ctx.disk_1m_bw_mbps = Some(2_030.0);
        ctx.disk_psi_io_pct = Some(43.9);
        ctx.disk_max_p99_ms = Some(9.76);
        let v = evaluate(&ctx);
        assert!(!v.downgraded);
        assert_eq!(v.scorecard.disk.grade, Grade::S);
        assert_eq!(v.scorecard.disk.health, HealthStatus::Pass);
        assert_eq!(v.scorecard.memory.grade, Grade::B);
        assert_eq!(v.scorecard.memory.health, HealthStatus::Pass);
    }

    #[test]
    fn partial_and_busy_iperf3_nodes_cap_grade_and_surface_watch() {
        let tel = StabilityTelemetry::default();
        let mut ctx = base_ctx(&tel);
        ctx.net_offline = false;
        ctx.net_iperf3_used = true;
        ctx.net_peak_mbps = Some(826.0);
        ctx.net_median_mbps = Some(284.0);
        ctx.net_max_retransmits = Some(420);
        ctx.net_failed_nodes = 1;
        ctx.net_partial_nodes = 1;
        ctx.net_total_nodes = 3;
        let v = evaluate(&ctx);
        assert_eq!(v.scorecard.network.grade, Grade::C);
        assert_eq!(v.scorecard.network.health, HealthStatus::Watch);
        assert!(!v.watches.is_empty());
    }

    #[test]
    fn heavy_network_retransmits_surface_in_verdict_and_net_scorecard() {
        let tel = StabilityTelemetry::default();
        let mut ctx = base_ctx(&tel);
        ctx.net_offline = false;
        ctx.net_iperf3_used = true;
        ctx.net_peak_mbps = Some(667.0);
        ctx.net_median_mbps = Some(420.0);
        ctx.net_max_retransmits = Some(31_131);
        ctx.net_total_nodes = 3;
        let v = evaluate(&ctx);
        assert!(v.downgraded);
        assert_eq!(v.scorecard.network.grade, Grade::B);
        assert_eq!(v.scorecard.network.health, HealthStatus::Warn);
        assert!(v.final_title.contains("Net Congestion"));
        assert!(v.recommended_uses.contains("verify WAN peering"));
    }

    #[test]
    fn severe_disk_stall_triggers_downgrade_even_if_cpu_is_clean() {
        let tel = StabilityTelemetry::default();
        let mut ctx = base_ctx(&tel);
        ctx.scale = ScoreScale::NativeIndex;
        ctx.single_score = 645.0;
        ctx.disk_psi_io_pct = Some(35.7);
        ctx.disk_max_p99_ms = Some(10_804.5);
        let v = evaluate(&ctx);
        assert!(v.downgraded);
        assert_eq!(v.scorecard.disk.health, HealthStatus::Warn);
        assert!(v.final_title.contains("I/O Stalled"));
    }

    #[test]
    fn flagship_stable_stays_clean() {
        let tel = StabilityTelemetry {
            avg_steal_pct: 0.2,
            p95_steal_pct: 0.6,
            max_steal_pct: 0.9,
            freq_drop_pct: 2.0,
            burst_to_sustained_decay_pct: 3.5,
            ..Default::default()
        };
        let mut ctx = base_ctx(&tel);
        ctx.single_score = 2680.0;
        ctx.mem_copy_gbps = Some(320.0);
        ctx.disk_4k_iops = Some(60_000.0);
        ctx.disk_1m_bw_mbps = Some(2_200.0);
        let v = evaluate(&ctx);
        assert_eq!(v.tier, Tier::Flagship);
        assert_eq!(v.archetype, "All-Round");
        assert_eq!(v.scorecard.cpu.grade, Grade::S);
        assert_eq!(v.scorecard.memory.grade, Grade::S);
        assert_eq!(v.scorecard.disk.grade, Grade::S);
        assert!(!v.downgraded);
        assert!(v.final_title.contains("Flagship (All-Round)"));
    }

    #[test]
    fn mid_range_c_grade_is_balanced_never_entry_budget() {
        let tel = StabilityTelemetry::default();
        let mut ctx = base_ctx(&tel);
        ctx.scale = ScoreScale::NativeIndex;
        ctx.single_score = 997.0;
        ctx.mem_threads = 2;
        ctx.mem_copy_gbps = Some(14.28);
        ctx.mem_dram_lat_ns = Some(98.8);
        let v = evaluate(&ctx);
        assert_eq!(v.tier, Tier::MidRange);
        assert_eq!(v.scorecard.cpu.grade, Grade::C);
        assert_eq!(v.archetype, "Balanced");

        ctx.single_score = 756.0;
        let v2 = evaluate(&ctx);
        assert_eq!(v2.tier, Tier::MidRange);
        assert_eq!(v2.scorecard.cpu.grade, Grade::C);
        assert_eq!(v2.archetype, "Balanced");
    }

    #[test]
    fn high_qd_nvme_with_fast_4k_and_69ms_1m_p99_stays_pass_while_slow_4k_watches() {
        let tel = StabilityTelemetry::default();
        let mut nvme = base_ctx(&tel);
        nvme.disk_effective_iodepth = 64;
        nvme.disk_4k_iops = Some(66_900.0);
        nvme.disk_4k_p99_ms = Some(2.22);
        nvme.disk_1m_bw_mbps = Some(1_270.0);
        nvme.disk_psi_io_pct = Some(45.5);
        nvme.disk_max_p99_ms = Some(69.12);
        let v_nvme = evaluate(&nvme);
        assert_eq!(v_nvme.scorecard.disk.grade, Grade::A);
        assert_eq!(v_nvme.scorecard.disk.health, HealthStatus::Pass);

        let mut slow4k = base_ctx(&tel);
        slow4k.disk_effective_iodepth = 16;
        slow4k.disk_4k_iops = Some(9_800.0);
        slow4k.disk_4k_p99_ms = Some(52.17);
        slow4k.disk_1m_bw_mbps = Some(1_050.0);
        slow4k.disk_psi_io_pct = Some(26.5);
        slow4k.disk_max_p99_ms = Some(52.17);
        let v_slow = evaluate(&slow4k);
        assert_eq!(v_slow.scorecard.disk.grade, Grade::B);
        assert_eq!(v_slow.scorecard.disk.health, HealthStatus::Watch);
    }

    #[test]
    fn moderate_freq_drop_triggers_cpu_watch() {
        let tel = StabilityTelemetry {
            freq_drop_pct: 14.5,
            ..Default::default()
        };
        let v = evaluate(&base_ctx(&tel));
        assert!(!v.downgraded);
        assert_eq!(v.scorecard.cpu.health, HealthStatus::Watch);
        assert!(v.watches.iter().any(|w| w.contains("Freq drop 14.5%")));
    }

    #[test]
    fn cpu_only_skip_run_classifies_as_cpu_only_not_all_round() {
        let tel = StabilityTelemetry::default();
        let mut ctx = base_ctx(&tel);
        ctx.single_score = 3800.0;
        ctx.mem_copy_gbps = None;
        ctx.mem_dram_lat_ns = None;
        ctx.disk_skipped = true;
        ctx.disk_4k_iops = None;
        let v = evaluate(&ctx);
        assert_eq!(v.archetype, "CPU-Only");
        assert!(!v.recommended_uses.contains("heavy databases"));
        assert!(v.recommended_uses.contains("memory/disk skipped"));
    }

    #[test]
    fn all_core_turbo_freq_drop_without_decay_watches_instead_of_warn() {
        let tel_clean = StabilityTelemetry {
            freq_drop_pct: 18.5,
            burst_to_sustained_decay_pct: 0.0,
            sustained_p95_floor_drop_pct: 0.0,
            ..Default::default()
        };
        let v_clean = evaluate(&base_ctx(&tel_clean));
        assert!(!v_clean.downgraded);
        assert_eq!(v_clean.scorecard.cpu.health, HealthStatus::Watch);
        assert!(v_clean.watches.iter().any(|w| w.contains("18.5%")));

        let tel_decay = StabilityTelemetry {
            freq_drop_pct: 18.5,
            burst_to_sustained_decay_pct: 11.5,
            ..Default::default()
        };
        let v_decay = evaluate(&base_ctx(&tel_decay));
        assert!(v_decay.downgraded);
        assert_eq!(v_decay.scorecard.cpu.health, HealthStatus::Warn);

        let tel_extreme = StabilityTelemetry {
            freq_drop_pct: 32.0,
            ..Default::default()
        };
        let v_ext = evaluate(&base_ctx(&tel_extreme));
        assert!(v_ext.downgraded);
        assert_eq!(v_ext.scorecard.cpu.health, HealthStatus::Warn);
    }

    #[test]
    fn advice_merges_parenthetical_notes_without_double_parens() {
        let tel = StabilityTelemetry {
            psi_cpu_some_pct: Some(24.1),
            ..Default::default()
        };
        let mut ctx = base_ctx(&tel);
        ctx.single_score = 4010.0;
        ctx.mem_copy_gbps = None;
        ctx.mem_dram_lat_ns = None;
        ctx.disk_skipped = true;
        ctx.disk_4k_iops = None;
        let v = evaluate(&ctx);
        assert_eq!(v.archetype, "CPU-Only");
        assert!(
            !v.recommended_uses.contains(") ("),
            "unexpected consecutive parens in advice: {}",
            v.recommended_uses
        );
        assert!(v.recommended_uses.contains("(memory/disk skipped; review Watch"));
    }
}
