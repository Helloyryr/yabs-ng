use crate::archetype::{build_advice, classify_archetype};
use crate::thresholds::{
    cpu_grade, cpu_tier, disk_grade, mem_grade, net_iperf3_grade, DISK_LOW_QUEUE_P99_WARN_MS,
    DISK_LOW_QUEUE_P99_WATCH_MS, MEM_DRAM_HIGH_LAT_NS, NET_RETR_WARN, NET_RETR_WATCH,
    NET_RTT_WATCH_MS,
};
use yabs_core::rating::{
    Grade, HealthStatus, ScoreScale, Scorecard, StabilityTelemetry, SubScore, Verdict,
};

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
    pub disk_low_queue_p99_ms: Option<f64>,
    pub disk_1m_bw_mbps: Option<f64>,
    pub disk_effective_iodepth: usize,
    pub disk_direct_io_effective: bool,
    pub disk_psi_io_pct: Option<f64>,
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

fn fmt_opt_pct(v: Option<f64>) -> String {
    match v {
        Some(x) => format!("{x:.1}%"),
        None => "N/A".to_string(),
    }
}

pub fn evaluate(ctx: &RatingContext<'_>) -> Verdict {
    let tel = ctx.telemetry;
    let cpu_psi = tel.psi_cpu_some_pct.value();
    let mem_psi = tel.psi_mem_some_pct.value();

    let mut flags: Vec<&str> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut watches: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();

    // 1. CPU Tier & Grade
    let (tier, tier_name, short_label) = cpu_tier(ctx.scale, ctx.single_score);
    let grade_cpu = cpu_grade(ctx.scale, ctx.single_score);

    let mut cpu_warn = false;
    let mut cpu_watch = false;

    if tel.avg_steal_pct.value().is_some_and(|v| v > 5.0)
        || tel.p95_steal_pct.value().is_some_and(|v| v > 10.0)
    {
        flags.push("Severe Oversell");
        cpu_warn = true;
        warnings.push(format!(
            "Host CPU steal (time above 5% {}, average {}, P95 {}, peak {})",
            fmt_opt_pct(tel.steal_over_5_time_pct.value()),
            fmt_opt_pct(tel.avg_steal_pct.value()),
            fmt_opt_pct(tel.p95_steal_pct.value()),
            fmt_opt_pct(tel.max_steal_pct.max(tel.p95_steal_pct).value())
        ));
    } else if tel.max_steal_pct.value().is_some_and(|v| v > 10.0)
        || tel.steal_over_5_secs >= 2
        || tel.avg_steal_pct.value().is_some_and(|v| v > 2.0)
    {
        cpu_watch = true;
        watches.push(format!(
            "Transient host CPU steal spikes detected (average {}, peak {}, {}s above 5%)",
            fmt_opt_pct(tel.avg_steal_pct.value()),
            fmt_opt_pct(tel.max_steal_pct.max(tel.p95_steal_pct).value()),
            tel.steal_over_5_secs
        ));
    }

    // CPU PSI some 必须与其他争抢/限流信号联合确认，避免 KVM 共享核满载时仅凭 PSI some 误发红牌
    let cpu_psi_severe = if ctx.is_shared_low_core {
        cpu_psi.is_some_and(|v| v > 15.0)
            && (tel.avg_steal_pct.value().is_some_and(|v| v > 2.0)
                || tel.cgroup_throttled_pct.value().is_some_and(|v| v > 2.0)
                || (tel
                    .sustained_p95_floor_drop_pct
                    .value()
                    .is_some_and(|v| v > 30.0)
                    && tel.sustained_jitter_bad_samples >= 2))
    } else {
        cpu_psi.is_some_and(|v| v > 15.0)
            && (tel.avg_steal_pct.value().is_some_and(|v| v > 2.0)
                || tel.cgroup_throttled_pct.value().is_some_and(|v| v > 2.0)
                || tel.freq_drop_pct.value().is_some_and(|v| v > 10.0)
                || tel
                    .sustained_p95_floor_drop_pct
                    .value()
                    .is_some_and(|v| v > 20.0))
    };

    // 现代多核满载睿频低于标称单核峰值属正常机制：仅在极端降频（>=35%）或伴随吞吐/争抢佐证时判红
    let freq_drop_severe = tel.freq_drop_pct.value().is_some_and(|v| v >= 35.0)
        || (tel.freq_drop_pct.value().is_some_and(|v| v >= 15.0)
            && (tel
                .burst_to_sustained_decay_pct
                .value()
                .is_some_and(|v| v > 8.0)
                || tel
                    .sustained_p95_floor_drop_pct
                    .value()
                    .is_some_and(|v| v > 15.0)
                || tel.avg_steal_pct.value().is_some_and(|v| v > 2.0)
                || tel.cgroup_throttled_pct.value().is_some_and(|v| v > 2.0)));

    if tel.cgroup_throttled_pct.value().is_some_and(|v| v > 5.0)
        || cpu_psi_severe
        || freq_drop_severe
        || tel
            .burst_to_sustained_decay_pct
            .value()
            .is_some_and(|v| v > 20.0)
    {
        flags.push("Contention");
        cpu_warn = true;
        warnings.push(format!(
            "Compute throttling or contention detected (cgroup {}, system CPU PSI {}, frequency drop {}, sustained decay {}, throughput floor drop {})",
            fmt_opt_pct(tel.cgroup_throttled_pct.value()),
            fmt_opt_pct(cpu_psi),
            fmt_opt_pct(tel.freq_drop_pct.value()),
            fmt_opt_pct(tel.burst_to_sustained_decay_pct.value()),
            fmt_opt_pct(tel.sustained_p95_floor_drop_pct.value())
        ));
    } else if (!ctx.is_shared_low_core && cpu_psi.is_some_and(|v| v > 10.0))
        || (ctx.is_shared_low_core && cpu_psi.is_some_and(|v| v > 45.0))
        || tel.cgroup_throttled_pct.value().is_some_and(|v| v > 2.0)
        || tel
            .burst_to_sustained_decay_pct
            .value()
            .is_some_and(|v| v > 12.0)
    {
        cpu_watch = true;
        watches.push(format!(
            "CPU scheduling or stability needs review (system CPU PSI {}, cgroup {}, sustained decay {}, throughput floor drop {})",
            fmt_opt_pct(cpu_psi),
            fmt_opt_pct(tel.cgroup_throttled_pct.value()),
            fmt_opt_pct(tel.burst_to_sustained_decay_pct.value()),
            fmt_opt_pct(tel.sustained_p95_floor_drop_pct.value())
        ));
    }

    if !cpu_warn && tel.freq_drop_pct.value().is_some_and(|v| v >= 10.0) {
        let freq_corroborated = tel
            .burst_to_sustained_decay_pct
            .value()
            .is_some_and(|v| v > 5.0)
            || tel
                .sustained_p95_floor_drop_pct
                .value()
                .is_some_and(|v| v > 10.0)
            || tel.avg_steal_pct.value().is_some_and(|v| v > 1.0)
            || tel.cgroup_throttled_pct.value().is_some_and(|v| v > 1.0);
        if freq_corroborated {
            cpu_watch = true;
            watches.push(format!(
                "CPU frequency dropped {} with throughput/scheduling variance (sustained decay {}, throughput floor drop {})",
                fmt_opt_pct(tel.freq_drop_pct.value()),
                fmt_opt_pct(tel.burst_to_sustained_decay_pct.value()),
                fmt_opt_pct(tel.sustained_p95_floor_drop_pct.value())
            ));
        } else {
            notes.push(format!(
                "All-core turbo frequency varied by {} without corroborating evidence of contention",
                fmt_opt_pct(tel.freq_drop_pct.value())
            ));
        }
    }

    let jitter_confirmed = if ctx.is_shared_low_core {
        tel.sustained_p95_floor_drop_pct
            .value()
            .is_some_and(|v| v > 35.0)
            && (tel.sustained_jitter_bad_samples >= 2
                || tel.avg_steal_pct.value().is_some_and(|v| v > 2.0)
                || tel.cgroup_throttled_pct.value().is_some_and(|v| v > 2.0))
    } else {
        tel.sustained_p95_floor_drop_pct
            .value()
            .is_some_and(|v| v > 30.0)
            && (tel.sustained_jitter_bad_samples >= 2
                || tel
                    .sustained_p95_floor_drop_pct
                    .value()
                    .is_some_and(|v| v > 45.0))
    };
    if jitter_confirmed {
        flags.push("High Jitter");
        cpu_warn = true;
        let bad = tel.sustained_jitter_bad_samples.max(1);
        let unit = if bad == 1 { "sample" } else { "samples" };
        warnings.push(format!(
            "Sustained throughput floor was {} below P50 ({bad} degraded {unit})",
            fmt_opt_pct(tel.sustained_p95_floor_drop_pct.value())
        ));
    } else if tel
        .sustained_p95_floor_drop_pct
        .value()
        .is_some_and(|v| v > 20.0)
        && (tel.sustained_jitter_bad_samples >= 1 || cpu_psi.is_some_and(|v| v > 15.0))
    {
        cpu_watch = true;
        watches.push(format!(
            "Occasional CPU throughput dips observed (P95 floor {} below P50)",
            fmt_opt_pct(tel.sustained_p95_floor_drop_pct.value())
        ));
    }

    let cpu_sub = SubScore {
        grade: grade_cpu,
        health: if cpu_warn {
            HealthStatus::Warn
        } else if cpu_watch {
            HealthStatus::Watch
        } else {
            HealthStatus::Pass
        },
        detail: format!("SC {:.0}", ctx.single_score),
    };

    // 2. Memory Sub-Score
    let mut mem_warn = false;
    let mem_sub = if let (Some(copy_gbps), Some(dram_ns)) = (ctx.mem_copy_gbps, ctx.mem_dram_lat_ns)
    {
        let grade = mem_grade(ctx.mem_threads, copy_gbps, dram_ns);

        // 内存超售必须由内存侧指标触发（不再因 KVM 默认 virtio_balloon + CPU Steal 误报）
        let mut mem_watch = false;
        if (tel.balloon_or_ksm_detected && mem_psi.is_some_and(|v| v > 5.0))
            || mem_psi.is_some_and(|v| v > 10.0)
        {
            flags.push("Mem Oversell");
            mem_warn = true;
            warnings.push(format!(
                "Memory oversell or active pressure detected (Mem PSI {}, balloon/KSM={})",
                fmt_opt_pct(mem_psi),
                tel.balloon_or_ksm_detected
            ));
        } else if mem_psi.is_some_and(|v| v > 2.0) || dram_ns > MEM_DRAM_HIGH_LAT_NS {
            mem_watch = true;
            watches.push(format!(
                "Elevated memory latency or pressure (DRAM {:.1} ns, Mem PSI {})",
                dram_ns,
                fmt_opt_pct(mem_psi)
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
        if (tel.balloon_or_ksm_detected && mem_psi.is_some_and(|v| v > 5.0))
            || mem_psi.is_some_and(|v| v > 10.0)
        {
            flags.push("Mem Oversell");
            mem_warn = true;
            warnings.push(format!(
                "Active memory pressure detected while memory benchmark was skipped (Mem PSI {})",
                fmt_opt_pct(mem_psi)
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

    // 3. Disk Sub-Score（Direct-IO 失效锁死为 [- · WATCH]）
    let mut disk_warn = false;
    let disk_sub = if ctx.disk_skipped {
        SubScore {
            grade: Grade::Na,
            health: HealthStatus::Skip,
            detail: "skipped".to_string(),
        }
    } else if ctx.disk_4k_iops.is_none() {
        watches.push("Disk benchmark did not complete the 4K throughput workload".to_string());
        SubScore {
            grade: Grade::Na,
            health: HealthStatus::Watch,
            detail: "4K throughput unavailable".to_string(),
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
        let grade = disk_grade(ctx.disk_effective_iodepth, iops, bw1m);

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
    };

    // 4. Network Sub-Score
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
        let high_rtt = ctx
            .net_median_rtt_ms
            .map(|r| r > NET_RTT_WATCH_MS)
            .unwrap_or(false);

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
        let has_incomplete_region = ctx.net_failed_nodes > 0 || ctx.net_partial_nodes > 0;

        let grade = net_iperf3_grade(
            basis_mbps,
            ctx.net_total_nodes,
            ctx.net_failed_nodes,
            ctx.net_partial_nodes,
        );

        let mut net_watch = false;
        if let Some(max_retr) = ctx.net_max_retransmits {
            if max_retr >= NET_RETR_WARN {
                flags.push("Net Congestion");
                net_warn = true;
                warnings.push(format!(
                    "Heavy TCP retransmissions observed during iperf3 (peak {max_retr} retr); route policing or packet loss likely"
                ));
            } else if max_retr >= NET_RETR_WATCH {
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
        format!(
            "{} ({}) · [PASS] No instability observed",
            short_label, archetype
        )
    };

    let host_or_io_warn = cpu_warn || mem_warn || disk_warn;
    let disk_weak = if !ctx.disk_direct_io_effective {
        false
    } else {
        match (
            ctx.disk_4k_iops,
            ctx.disk_low_queue_p99_ms,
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
        notes,
        recommended_uses,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yabs_core::metric::Metric;
    use yabs_core::rating::Tier;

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
            disk_low_queue_p99_ms: Some(1.2),
            disk_1m_bw_mbps: Some(900.0),
            disk_effective_iodepth: 64,
            disk_direct_io_effective: true,
            disk_psi_io_pct: Some(1.0),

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
            avg_steal_pct: Metric::Measured(9.4),
            p95_steal_pct: Metric::Measured(19.2),
            max_steal_pct: Metric::Measured(22.0),
            steal_over_5_time_pct: Metric::Measured(26.7),
            steal_over_5_secs: 4,
            cgroup_throttled_pct: Metric::Measured(6.2),
            psi_cpu_some_pct: Metric::Measured(12.0),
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
            avg_steal_pct: Metric::Measured(0.3),
            p95_steal_pct: Metric::Measured(1.2),
            max_steal_pct: Metric::Measured(1.2),
            cgroup_throttled_pct: Metric::Measured(0.0),
            psi_cpu_some_pct: Metric::Measured(61.4),
            psi_mem_some_pct: Metric::Measured(0.1),
            freq_drop_pct: Metric::Measured(0.0),
            sustained_p95_floor_drop_pct: Metric::Measured(7.0),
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
            avg_steal_pct: Metric::Measured(8.0),
            p95_steal_pct: Metric::Measured(14.0),
            psi_mem_some_pct: Metric::Measured(0.0),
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
        ctx.disk_low_queue_p99_ms = Some(0.39);
        ctx.disk_1m_bw_mbps = Some(2_030.0);
        ctx.disk_psi_io_pct = Some(43.9);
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
        ctx.disk_low_queue_p99_ms = Some(10_804.5);
        let v = evaluate(&ctx);
        assert!(v.downgraded);
        assert_eq!(v.scorecard.disk.health, HealthStatus::Warn);
        assert!(v.final_title.contains("I/O Stalled"));
    }

    #[test]
    fn flagship_stable_stays_clean() {
        let tel = StabilityTelemetry {
            avg_steal_pct: Metric::Measured(0.2),
            p95_steal_pct: Metric::Measured(0.6),
            max_steal_pct: Metric::Measured(0.9),
            freq_drop_pct: Metric::Measured(2.0),
            burst_to_sustained_decay_pct: Metric::Measured(3.5),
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

        ctx.single_score = 850.0;
        let v2 = evaluate(&ctx);
        assert_eq!(v2.tier, Tier::MidRange);
        assert_eq!(v2.scorecard.cpu.grade, Grade::C);
        assert_eq!(v2.archetype, "Balanced");

        // 新 6 档 Native Index 标尺防通胀验证：Zen 3 (~2600) 落 A/High-End，Zen 4 (~3800) 落 S/Flagship，Zen 5 (~5200) 落 S+/Flagship
        ctx.single_score = 2600.0;
        let v_a = evaluate(&ctx);
        assert_eq!(v_a.tier, Tier::HighEnd);
        assert_eq!(v_a.scorecard.cpu.grade, Grade::A);

        ctx.single_score = 3820.0;
        let v_s = evaluate(&ctx);
        assert_eq!(v_s.tier, Tier::Flagship);
        assert_eq!(v_s.scorecard.cpu.grade, Grade::S);

        ctx.single_score = 5200.0;
        let v_sp = evaluate(&ctx);
        assert_eq!(v_sp.tier, Tier::Flagship);
        assert_eq!(v_sp.scorecard.cpu.grade, Grade::SPlus);
    }

    #[test]
    fn high_qd_nvme_with_fast_4k_and_high_system_psi_stays_pass_while_slow_low_queue_4k_warns() {
        let tel = StabilityTelemetry::default();
        let mut nvme = base_ctx(&tel);
        nvme.disk_effective_iodepth = 64;
        nvme.disk_4k_iops = Some(66_900.0);
        nvme.disk_low_queue_p99_ms = Some(2.22);
        nvme.disk_1m_bw_mbps = Some(1_270.0);
        nvme.disk_psi_io_pct = Some(45.5);
        let v_nvme = evaluate(&nvme);
        assert_eq!(v_nvme.scorecard.disk.grade, Grade::A);
        assert_eq!(v_nvme.scorecard.disk.health, HealthStatus::Pass);

        let mut slow4k = base_ctx(&tel);
        slow4k.disk_effective_iodepth = 16;
        slow4k.disk_4k_iops = Some(9_800.0);
        slow4k.disk_low_queue_p99_ms = Some(52.17);
        slow4k.disk_1m_bw_mbps = Some(1_050.0);
        slow4k.disk_psi_io_pct = Some(26.5);
        let v_slow = evaluate(&slow4k);
        assert_eq!(v_slow.scorecard.disk.grade, Grade::B);
        assert_eq!(v_slow.scorecard.disk.health, HealthStatus::Warn);
    }

    #[test]
    fn clean_freq_drop_stays_pass_with_note_while_corroborated_drop_watches() {
        let tel_clean = StabilityTelemetry {
            freq_drop_pct: Metric::Measured(14.5),
            ..Default::default()
        };
        let v_clean = evaluate(&base_ctx(&tel_clean));
        assert!(!v_clean.downgraded);
        assert_eq!(v_clean.scorecard.cpu.health, HealthStatus::Pass);
        assert!(v_clean.watches.is_empty());
        assert!(v_clean.notes.iter().any(|n| n.contains("14.5%")));

        let tel_mild = StabilityTelemetry {
            freq_drop_pct: Metric::Measured(14.5),
            burst_to_sustained_decay_pct: Metric::Measured(6.5),
            ..Default::default()
        };
        let v_mild = evaluate(&base_ctx(&tel_mild));
        assert!(!v_mild.downgraded);
        assert_eq!(v_mild.scorecard.cpu.health, HealthStatus::Watch);
        assert!(v_mild.watches.iter().any(|w| w.contains("14.5%")));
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
    fn all_core_turbo_freq_drop_without_decay_stays_pass_with_note() {
        let tel_clean = StabilityTelemetry {
            freq_drop_pct: Metric::Measured(19.2),
            burst_to_sustained_decay_pct: Metric::Measured(0.0),
            sustained_p95_floor_drop_pct: Metric::Measured(0.0),
            ..Default::default()
        };
        let v_clean = evaluate(&base_ctx(&tel_clean));
        assert!(!v_clean.downgraded);
        assert_eq!(v_clean.scorecard.cpu.health, HealthStatus::Pass);
        assert!(v_clean.watches.is_empty());
        assert!(v_clean.notes.iter().any(|n| n.contains("19.2%")));
        assert!(v_clean.final_title.contains("[PASS]"));

        let tel_decay = StabilityTelemetry {
            freq_drop_pct: Metric::Measured(18.5),
            burst_to_sustained_decay_pct: Metric::Measured(11.5),
            ..Default::default()
        };
        let v_decay = evaluate(&base_ctx(&tel_decay));
        assert!(v_decay.downgraded);
        assert_eq!(v_decay.scorecard.cpu.health, HealthStatus::Warn);

        let tel_extreme = StabilityTelemetry {
            freq_drop_pct: Metric::Measured(36.0),
            ..Default::default()
        };
        let v_ext = evaluate(&base_ctx(&tel_extreme));
        assert!(v_ext.downgraded);
        assert_eq!(v_ext.scorecard.cpu.health, HealthStatus::Warn);
    }

    #[test]
    fn advice_merges_parenthetical_notes_without_double_parens() {
        let tel = StabilityTelemetry {
            psi_cpu_some_pct: Metric::Measured(24.1),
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

    #[test]
    fn short_window_flags_throughput_dip_without_claiming_sustained_decay() {
        let telemetry = StabilityTelemetry {
            psi_cpu_some_pct: Metric::Measured(37.7),
            sustained_p95_floor_drop_pct: Metric::Measured(23.0),
            ..Default::default()
        };
        let mut ctx = base_ctx(&telemetry);
        ctx.is_shared_low_core = true;
        let verdict = evaluate(&ctx);
        assert_eq!(verdict.scorecard.cpu.health, HealthStatus::Watch);
        assert!(verdict
            .watches
            .iter()
            .any(|watch| watch.contains("23.0% below P50")));
        assert!(!verdict
            .watches
            .iter()
            .any(|watch| watch.contains("decay 0.0%")));
    }
}
