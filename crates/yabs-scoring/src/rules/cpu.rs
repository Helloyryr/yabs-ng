use super::{fmt_opt_pct, pressure_unobservable, Findings, RatingContext};
use crate::thresholds::cpu_grade;
use yabs_core::bench_model::Confidence;
use yabs_core::rating::{Grade, HealthStatus, SubScore};

pub(super) fn evaluate(
    ctx: &RatingContext<'_>,
    findings: &mut Findings,
) -> (SubScore, HealthStatus) {
    let Findings {
        flags,
        warnings,
        watches,
        notes,
    } = findings;
    let tel = ctx.telemetry;
    let cpu_psi = tel.psi_cpu_some_pct.value();
    let grade_cpu = if ctx.single_score > 0.0 && !ctx.unoptimized_cpu {
        cpu_grade(ctx.scale, ctx.single_score, ctx.native_v2)
    } else {
        Grade::Na
    };

    let signals = tel.cpu_contention();
    let contention = signals
        .first()
        .map_or(HealthStatus::Pass, |signal| signal.2);
    let mut cpu_warn = contention == HealthStatus::Warn;
    let mut cpu_watch = contention == HealthStatus::Watch || ctx.unoptimized_cpu || ctx.single_score <= 0.0;
    if ctx.single_score > 0.0
        && pressure_unobservable(tel.psi_cpu_some_pct)
        && ![tel.idle_cpu_psi_pct, tel.single_core_cpu_psi_pct, tel.multi_core_cpu_psi_pct]
            .into_iter().flatten().any(|pressure| pressure.value().is_some())
    {
        cpu_watch = true;
        watches.push("System CPU PSI unavailable; contention verification is limited".into());
    }
    if ctx.multi_core_capped {
        cpu_watch = true;
        watches.push("Multi-core CPU benchmark did not complete (wall-clock cap reached)".into());
    }
    if ctx.single_score <= 0.0 {
        watches.push("CPU measurement incomplete".into());
    }
    if ctx.unoptimized_cpu {
        watches.push("CPU score is ungraded because the benchmark build has opt-level=0".into());
    }
    if ctx.local_load() && !cpu_warn {
        cpu_watch = true;
        watches.push("Local background load may affect CPU results. Retest when idle.".into());
    }
    if contention != HealthStatus::Pass {
        let sources = signals
            .iter()
            .filter(|(_, _, health)| *health != HealthStatus::Pass)
            .map(|(name, value, _)| format!("{value:.1}% {name}"))
            .collect::<Vec<_>>()
            .join(", ");
        if cpu_warn && ctx.local_load() {
            flags.push("Local background load");
            warnings.push(format!("CPU queue pressure with local background load ({sources})"));
        } else if cpu_warn {
            flags.push("Active CPU contention");
            warnings.push(format!("Active CPU contention ({sources})"));
        } else {
            watches.push(format!("Elevated CPU queue contention ({sources})"));
        }
    }
    if let Some(cv) = ctx.cpu_max_cv_pct {
        match ctx.cpu_confidence.unwrap_or_else(|| Confidence::from_cv(cv)) {
            Confidence::High if cv >= 8.0 => notes.push(format!(
                "Isolated single-core variance ({cv:.1}% CV) with narrow IQR and stable multi-core throughput"
            )),

            Confidence::Noisy if cv < 15.0 => {
                cpu_watch = true;
                watches.push("High CPU throughput dispersion (IQR or sustained floor)".into());
            }
            Confidence::Moderate if cv < 8.0 => {
                notes.push("Moderate CPU throughput dispersion (IQR or sustained floor)".into());
            }
            Confidence::Noisy => {
                cpu_watch = true;
                watches.push(format!("High measurement variance (±{cv:.1}% CV) — noisy host or turbo fluctuation"));
            }
            Confidence::Moderate => notes.push(format!("Moderate measurement variance (±{cv:.1}% CV)")),
            Confidence::High => {}
        }
    }
    let bursty_steal = tel.avg_steal_pct.value().is_some_and(|v| v < 2.0)
        && (tel.p95_steal_pct.value().is_some_and(|v| v >= 5.0)
            || tel.steal_over_5_time_pct.value().is_some_and(|v| v >= 5.0));
    if bursty_steal {
        cpu_watch = true;
        watches.push(format!(
            "Bursty host CPU steal (P95 {}, peak {})",
            fmt_opt_pct(tel.p95_steal_pct.value()),
            fmt_opt_pct(tel.max_steal_pct.value())
        ));
    } else if tel.max_steal_pct.value().is_some_and(|v| v > 10.0) {
        notes.push(format!(
            "Peak host CPU steal {}",
            fmt_opt_pct(tel.max_steal_pct.value())
        ));
    }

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

    let long_window_decay = ctx.cpu_observation_window.is_some_and(|window| window.is_long())
        && tel.burst_to_sustained_decay_pct.value().is_some_and(|pct| pct >= 20.0);
    if long_window_decay {
        flags.push("Sustained CPU slowdown");
        cpu_warn = true;
        warnings.push(format!(
            "Late CPU throughput fell {} versus the early window. Possible burst credit exhaustion or sustained thermal throttling.",
            fmt_opt_pct(tel.burst_to_sustained_decay_pct.value()),
        ));
    } else if freq_drop_severe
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
    } else if tel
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

    let jitter = tel.throughput_jitter(ctx.is_shared_low_core);
    if jitter == HealthStatus::Warn {
        flags.push("High Jitter");
        cpu_warn = true;
        let bad = tel.sustained_jitter_bad_samples.max(1);
        let unit = if bad == 1 { "sample" } else { "samples" };
        warnings.push(format!(
            "Sustained throughput floor was {} below P50 ({bad} degraded {unit})",
            fmt_opt_pct(tel.sustained_p95_floor_drop_pct.value())
        ));
    } else if jitter == HealthStatus::Watch {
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

    (cpu_sub, contention)
}
