use super::*;
use yabs_core::rating::{Grade, HealthStatus};

#[test]
fn cpu_variance_escalates_only_at_the_severe_threshold() {
    use yabs_core::bench_model::Confidence;
    let stability = StabilityTelemetry::default();
    for (cv, confidence) in [
        (7.9, Confidence::High),
        (8.0, Confidence::Moderate),
        (14.9, Confidence::Moderate),
        (15.0, Confidence::Noisy),
        (21.0, Confidence::Noisy),
    ] {
        let mut ctx = base_ctx(&stability);
        ctx.cpu_max_cv_pct = Some(cv);
        let verdict = evaluate_context(&ctx);
        assert_eq!(Confidence::from_cv(cv), confidence);
        assert_eq!(verdict.notes.iter().any(|note| note == &format!("Moderate measurement variance (±{cv:.1}% CV)")),
            confidence == Confidence::Moderate);
        assert_eq!(verdict.watches.iter().any(|watch| watch.starts_with("High measurement variance")),
            confidence == Confidence::Noisy);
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
    let v = evaluate_context(&base_ctx(&tel));
    assert_eq!(v.tier, Tier::HighEnd);
    assert_eq!(v.scorecard.cpu.grade, Grade::A);
    assert_eq!(v.scorecard.cpu.health, HealthStatus::Warn);
    assert!(v.downgraded);
    assert!(v.final_title.contains("Active CPU contention"));
    assert!(v
        .recommended_uses
        .contains("avoid latency-sensitive databases"));
}

#[test]
fn four_core_clean_cpu_psi_alone_can_warn() {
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
    let v = evaluate_context(&base_ctx(&tel));
    assert!(v.downgraded);
    assert_eq!(v.scorecard.cpu.health, HealthStatus::Warn);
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
    let v = evaluate_context(&base_ctx(&tel));
    assert_eq!(v.scorecard.memory.health, HealthStatus::Pass);
    assert!(!v.final_title.contains("Memory Pressure"));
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
    let v = evaluate_context(&ctx);
    assert_eq!(v.tier, Tier::Flagship);
    assert_eq!(v.archetype, "All-Round");
    assert_eq!(v.scorecard.cpu.grade, Grade::S);
    assert_eq!(v.scorecard.memory.grade, Grade::S);
    assert_eq!(v.scorecard.disk.grade, Grade::S);
    assert!(!v.downgraded);
    assert!(v.final_title.starts_with("Flagship ·"));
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
    let v = evaluate_context(&ctx);
    assert_eq!(v.tier, Tier::MidRange);
    assert_eq!(v.scorecard.cpu.grade, Grade::C);
    assert_eq!(v.archetype, "Balanced");

    ctx.single_score = 850.0;
    let v2 = evaluate_context(&ctx);
    assert_eq!(v2.tier, Tier::MidRange);
    assert_eq!(v2.scorecard.cpu.grade, Grade::C);
    assert_eq!(v2.archetype, "Balanced");

    // 新 6 档 Native Index 标尺防通胀验证：Zen 3 (~2600) 落 A/High-End，Zen 4 (~3800) 落 S/Flagship，Zen 5 (~5200) 落 S+/Flagship
    ctx.single_score = 2600.0;
    let v_a = evaluate_context(&ctx);
    assert_eq!(v_a.tier, Tier::HighEnd);
    assert_eq!(v_a.scorecard.cpu.grade, Grade::A);

    ctx.single_score = 3820.0;
    let v_s = evaluate_context(&ctx);
    assert_eq!(v_s.tier, Tier::Flagship);
    assert_eq!(v_s.scorecard.cpu.grade, Grade::S);

    ctx.single_score = 5200.0;
    let v_sp = evaluate_context(&ctx);
    assert_eq!(v_sp.tier, Tier::Apex);
    assert_eq!(v_sp.scorecard.cpu.grade, Grade::SPlus);
}

#[test]
fn clean_freq_drop_stays_pass_with_note_while_corroborated_drop_watches() {
    let tel_clean = StabilityTelemetry {
        freq_drop_pct: Metric::Measured(14.5),
        ..Default::default()
    };
    let v_clean = evaluate_context(&base_ctx(&tel_clean));
    assert!(!v_clean.downgraded);
    assert_eq!(v_clean.scorecard.cpu.health, HealthStatus::Pass);
    assert!(v_clean.watches.is_empty());
    assert!(v_clean.notes.iter().any(|n| n.contains("14.5%")));

    let tel_mild = StabilityTelemetry {
        freq_drop_pct: Metric::Measured(14.5),
        burst_to_sustained_decay_pct: Metric::Measured(6.5),
        ..Default::default()
    };
    let v_mild = evaluate_context(&base_ctx(&tel_mild));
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
    let v = evaluate_context(&ctx);
    assert_eq!(v.archetype, "CPU-Only");
    assert!(!v.recommended_uses.contains("heavy databases"));
    assert!(!v.recommended_uses.contains("skipped"));
}

#[test]
fn all_core_turbo_freq_drop_without_decay_stays_pass_with_note() {
    let tel_clean = StabilityTelemetry {
        freq_drop_pct: Metric::Measured(19.2),
        burst_to_sustained_decay_pct: Metric::Measured(0.0),
        sustained_p95_floor_drop_pct: Metric::Measured(0.0),
        ..Default::default()
    };
    let v_clean = evaluate_context(&base_ctx(&tel_clean));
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
    let v_decay = evaluate_context(&base_ctx(&tel_decay));
    assert!(v_decay.downgraded);
    assert_eq!(v_decay.scorecard.cpu.health, HealthStatus::Warn);

    let tel_extreme = StabilityTelemetry {
        freq_drop_pct: Metric::Measured(36.0),
        ..Default::default()
    };
    let v_ext = evaluate_context(&base_ctx(&tel_extreme));
    assert!(v_ext.downgraded);
    assert_eq!(v_ext.scorecard.cpu.health, HealthStatus::Warn);
}

#[test]
fn advice_merges_parenthetical_notes_without_double_parens() {
    let tel = StabilityTelemetry {
        psi_cpu_some_pct: Metric::Measured(9.8),
        ..Default::default()
    };
    let mut ctx = base_ctx(&tel);
    ctx.single_score = 4010.0;
    ctx.mem_copy_gbps = None;
    ctx.mem_dram_lat_ns = None;
    ctx.disk_skipped = true;
    ctx.disk_4k_iops = None;
    let v = evaluate_context(&ctx);
    assert_eq!(v.archetype, "CPU-Only");
    assert!(
        !v.recommended_uses.contains(") ("),
        "unexpected consecutive parens in advice: {}",
        v.recommended_uses
    );
    assert!(v.recommended_uses.contains("(review Watch"));
}

#[test]
fn ion_low_memory_advice_refers_to_the_note_that_exists() {
    let telemetry = StabilityTelemetry::default();
    let mut ctx = base_ctx(&telemetry);
    ctx.mem_avail_gib = 248.1 / 1024.0;
    ctx.mem_copy_gbps = None;
    ctx.mem_dram_lat_ns = None;
    ctx.mem_ungraded = Some(MemoryUngraded::BudgetBelowDram { budget_bytes: 67_003_187, target_bytes: 64 << 20 });
    ctx.net_offline = false;
    ctx.net_total_nodes = 1;
    ctx.net_median_rtt_ms = Some(30.0);
    let verdict = evaluate_context(&ctx);
    assert_eq!(verdict.scorecard.memory.health, HealthStatus::Watch);
    assert!(verdict.watches.is_empty() && !verdict.notes.is_empty());
    assert!(verdict.notes.iter().any(|note| note.contains("63.9 MiB < DRAM target 64.0 MiB")));
    assert!(verdict.recommended_uses.contains("review Notes above for unverified subsystems"));
    assert!(!verdict.recommended_uses.contains("review Watch items above"));
}

#[test]
fn bursty_steal_is_a_watch_even_when_the_average_is_low() {
    for (p95, time_over_five) in [(8.0, 2.0), (4.0, 5.0)] {
        let telemetry = StabilityTelemetry {
            avg_steal_pct: Metric::Measured(1.1),
            p95_steal_pct: Metric::Measured(p95),
            max_steal_pct: Metric::Measured(12.0),
            steal_over_5_time_pct: Metric::Measured(time_over_five),
            ..Default::default()
        };
        let verdict = evaluate_context(&base_ctx(&telemetry));
        assert_eq!(verdict.scorecard.cpu.health, HealthStatus::Watch);
        assert!(verdict.watches.iter().any(|line| line == &format!("Bursty host CPU steal (P95 {p95:.1}%, peak 12.0%)")));
    }
}

#[test]
fn short_window_flags_throughput_dip_without_claiming_sustained_decay() {
    let telemetry = StabilityTelemetry {
        psi_cpu_some_pct: Metric::Measured(9.8),
        sustained_p95_floor_drop_pct: Metric::Measured(23.0),
        sustained_jitter_bad_samples: 1,
        ..Default::default()
    };
    let mut ctx = base_ctx(&telemetry);
    ctx.is_shared_low_core = true;
    let verdict = evaluate_context(&ctx);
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
#[test]
fn missing_psi_limits_pressure_verification_without_fabricating_contention() {
    use yabs_core::metric::UnavailReason;
    for missing in [Metric::Unavailable(UnavailReason::KernelUnexposed), Metric::PermissionDenied] {
        let tel = StabilityTelemetry {
            psi_cpu_some_pct: missing,
            psi_mem_some_pct: missing,
            psi_io_some_pct: missing,
            avg_steal_pct: Metric::Measured(0.0),
            ..Default::default()
        };
        let verdict = evaluate_context(&base_ctx(&tel));
        assert_eq!(verdict.scorecard.cpu.health, HealthStatus::Watch);
        assert_eq!(verdict.scorecard.memory.health, HealthStatus::Watch);
        assert!(verdict.warnings.is_empty() && !verdict.downgraded);
        assert!(verdict.final_title.contains("[WATCH]"));
    }
}

#[test]
fn long_cpu_windows_warn_on_tail_decay_and_describe_the_observed_interval() {
    for decay in [20.0, 35.0] {
        let telemetry = StabilityTelemetry {
            burst_to_sustained_decay_pct: Metric::Measured(decay),
            ..Default::default()
        };
        let mut ctx = base_ctx(&telemetry);
        ctx.cpu_observation_window = Some(CpuObservationWindow::Sustained(120_000));
        let verdict = evaluate_context(&ctx);
        assert_eq!(verdict.scorecard.cpu.health, HealthStatus::Warn);
        assert!(verdict.final_title.contains("Sustained CPU slowdown"));
        assert!(verdict.warnings.iter().any(|warning| {
            warning.contains(&format!("{decay:.1}%")) && warning.contains("burst credit exhaustion")
        }));
    }
    let telemetry = StabilityTelemetry::default();
    for ms in [6_008, 24_014, 120_017] {
        let mut ctx = base_ctx(&telemetry);
        ctx.cpu_observation_window = Some(CpuObservationWindow::Sustained(ms));
        let verdict = evaluate_context(&ctx);
        assert!(verdict.final_title.contains(&format!("No instability observed ({}s sustained window)", ms / 1000)),
                "{}", verdict.final_title);
    }
}
