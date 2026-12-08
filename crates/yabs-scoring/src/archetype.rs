use crate::rules::RatingContext;
use yabs_core::rating::{HealthStatus, Scorecard, Tier};

pub fn classify_archetype(
    ctx: &RatingContext<'_>,
    tier: Tier,
    sc: &Scorecard,
    downgraded: bool,
) -> String {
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

pub fn build_advice(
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
