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
        cpu_tier(ctx.scale, ctx.single_score).0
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
    } else if contention == HealthStatus::Watch {
        "[WATCH] Elevated CPU queue contention".into()
    } else if ctx.unoptimized_cpu {
        "[WATCH] Partial verification (unoptimized CPU build)".into()
    } else if !watches.is_empty() {
        "[WATCH] Usable with Caveats".into()
    } else if ctx.mem_measurement_incomplete {
        "[WATCH] Partial verification (memory ungraded)".into()
    } else if has_watches {
        "[WATCH] Partial verification".into()
    } else {
        "[PASS] No instability observed".into()
    };
    let final_title = format!("{short_label} · {outcome}");

    let host_or_io_warn = [&scorecard.cpu, &scorecard.memory, &scorecard.disk]
        .into_iter()
        .any(|sub| sub.health == HealthStatus::Warn);
    let net_warn = scorecard.network.health == HealthStatus::Warn;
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
        has_watches,
    );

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
