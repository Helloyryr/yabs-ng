use super::{Findings, RatingContext};
use crate::archetype::{build_advice, classify_archetype};
use crate::thresholds::{cpu_profile, cpu_tier};
use yabs_core::rating::{Grade, HealthStatus, Scorecard, Tier, Verdict};

pub(super) fn assemble(
    ctx: &RatingContext<'_>,
    scorecard: Scorecard,
    findings: Findings,
    contention: HealthStatus,
) -> Verdict {
    let Findings {
        flags,
        warnings,
        watches,
        notes,
    } = findings;
    let tier = if scorecard.cpu.grade == Grade::SPlus {
        Tier::Apex
    } else {
        cpu_tier(ctx.scale, ctx.single_score, ctx.native_v2).0
    };
    let short_label = if ctx.unoptimized_cpu {
        "CPU ungraded"
    } else {
        cpu_profile(scorecard.cpu.grade)
    };
    let downgraded = !flags.is_empty();
    let archetype = classify_archetype(ctx, tier, &scorecard, downgraded);

    // 6. Final Title & Tailored Advice
    let has_watches = [
        &scorecard.cpu,
        &scorecard.memory,
        &scorecard.disk,
        &scorecard.network,
    ]
    .iter()
    .any(|subscore| subscore.health == HealthStatus::Watch);
    let outcome = if downgraded {
        format!("[WARN] {} (Stability Downgraded)", flags.join(" + "))
    } else if ctx.local_load() {
        "[WATCH] Local background load".into()
    } else if contention == HealthStatus::Watch {
        "[WATCH] Elevated CPU queue contention".into()
    } else if ctx.unoptimized_cpu {
        "[WATCH] Partial verification (unoptimized CPU build)".into()
    } else if !watches.is_empty() {
        "[WATCH] Usable with Caveats".into()
    } else if ctx.mem_ungraded.is_some() {
        "[WATCH] Partial verification (memory ungraded)".into()
    } else if has_watches {
        "[WATCH] Partial verification".into()
    } else {
        ctx.cpu_observation_window.map_or_else(
            || "[PASS] No instability observed".into(),
            |window| format!("[PASS] No instability observed ({})", window.label()),
        )
    };
    let mut final_title = format!("{short_label} · {outcome}");
    if downgraded && ctx.local_load() && !flags.contains(&"Local background load") {
        final_title.push_str(" · Local background load");
    }

    let mut reasons = Vec::new();
    match (
        scorecard.cpu.health == HealthStatus::Warn,
        scorecard.disk.health == HealthStatus::Warn,
        scorecard.memory.health == HealthStatus::Warn,
    ) {
        (true, true, _) if ctx.local_load() => reasons.push("local background load and storage stalls"),
        (true, false, _) if ctx.local_load() => reasons.push("local background load or CPU jitter"),
        (true, true, _) => reasons.push("active host and storage contention"),
        (true, false, _) => reasons.push("active host contention or CPU jitter"),
        (false, true, _) => reasons.push("active storage contention / I/O stalls"),
        (false, false, true) => reasons.push("memory pressure or unstable memory performance"),
        _ => {}
    }
    let net_warn = scorecard.network.health == HealthStatus::Warn;
    if net_warn && !reasons.is_empty() {
        reasons.push("network congestion / packet loss");
    }
    let downgrade_reason = (!reasons.is_empty()).then(|| reasons.join(" and "));
    let review = if !watches.is_empty() {
        Some("review Watch items above before deploying latency-critical production workloads")
    } else if has_watches && !notes.is_empty() {
        Some("review Notes above for unverified subsystems")
    } else {
        None
    };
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

    let mut recommended_uses = build_advice(
        &archetype,
        tier,
        downgrade_reason.as_deref(),
        net_warn,
        disk_weak,
        ctx.has_avx2,
        review,
    );

    if ctx.local_load() {
        recommended_uses.push_str(". Pause local background workloads and retest when idle.");
    }

    Verdict {
        tier,
        tier_name: short_label.to_string(),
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
