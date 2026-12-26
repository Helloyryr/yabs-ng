mod cpu;
mod disk;
mod mem;
mod net;
mod verdict;

use yabs_core::bench_model::{CpuObservationWindow, NetworkIpFamily, NetworkNodeProbe};
use yabs_core::rating::{ScoreScale, Scorecard, StabilityTelemetry, Verdict};
use yabs_core::metric::{Metric, UnavailReason};

pub enum MemoryUngraded {
    IncompleteWorkload,
    BudgetBelowDram { budget_bytes: u64, target_bytes: u64 },
    CacheCoverage,
}

pub enum HttpOnlyCoverage {
    Cloudflare,
    Other,
}

pub struct RatingContext<'a> {
    pub scale: ScoreScale,
    pub native_v2: bool,
    pub single_score: f64,
    pub cpu_max_cv_pct: Option<f64>,
    pub cpu_confidence: Option<yabs_core::bench_model::Confidence>,
    pub cpu_observation_window: Option<CpuObservationWindow>,
    pub unoptimized_cpu: bool,
    pub multi_core_capped: bool,
    pub telemetry: &'a StabilityTelemetry,
    pub has_avx2: bool,
    pub is_shared_low_core: bool,
    pub cpu_cores: usize,
    pub load_per_core: Option<f64>,
    pub mem_avail_gib: f64,
    pub mem_threads: usize,
    pub mem_copy_gbps: Option<f64>,
    pub mem_dram_lat_ns: Option<f64>,
    pub mem_ungraded: Option<MemoryUngraded>,
    pub total_disk_gib: f64,
    pub disk_4k_iops: Option<f64>,
    pub disk_4k_p99_ms: Option<f64>,
    pub disk_qd1_p99_ms: Option<f64>,
    pub disk_low_queue_p99_ms: Option<f64>,
    pub disk_large_block_tail: Option<(&'a str, f64)>,
    pub reduced_disk: Option<(u64, String)>,
    pub disk_1m_bw_mbps: Option<f64>,
    pub disk_effective_iodepth: usize,
    pub disk_direct_io_effective: bool,
    pub disk_psi_io_pct: Option<f64>,
    pub disk_skipped: bool,
    pub disk_throughput_capped: bool,
    pub net_offline: bool,
    pub net_unverified: bool,
    pub net_handshake_observed: bool,
    pub net_throughput_used: bool,
    pub net_has_bidirectional_50m: bool,
    pub net_best_path_mbps: Option<f64>,
    pub net_http_only: Option<HttpOnlyCoverage>,
    pub net_dual_stack_regional_coverage: Option<(NetworkIpFamily, bool)>,
    pub net_median_rtt_ms: Option<f64>,
    /// Count-only legacy reports without a measurable transfer window.
    pub net_max_retransmits: Option<u64>,
    pub net_retransmission: Option<Retransmission<'a>>,
    pub net_failed_nodes: usize,
    pub net_failed_regions: usize,
    pub net_slow_regions: usize,
    pub net_busy_pools: usize,
    pub net_unavailable_public_pools: usize,
    pub net_endpoint_failures: usize,
    pub net_partial_nodes: usize,
    pub net_partial_http_nodes: usize,
    pub net_partial_iperf3_nodes: usize,
    pub net_total_nodes: usize,
}

pub struct Retransmission<'a> {
    pub peak: (&'a NetworkNodeProbe, f64),
    pub congestion: Option<(&'a NetworkNodeProbe, f64)>,
}

impl Retransmission<'_> {
    pub fn elevated(&self) -> bool {
        self.peak.1 >= crate::thresholds::NET_RETR_WATCH_PCT
    }

    pub fn severe(&self) -> bool {
        self.congestion.is_some()
    }
}

impl RatingContext<'_> {
    fn local_load(&self) -> bool {
        let tel = self.telemetry;
        let high_load = self.load_per_core.is_some_and(|load| load >= 0.5);
        // PSI measures queueing, not who caused it. Load can also outlive
        // the job that caused it, so require current pressure when available.
        let guest_busy = tel.idle_cpu_busy_pct.is_some_and(|v| v >= 20.0);
        let pressure = tel.idle_cpu_psi_pct.and_then(Metric::value).map_or(high_load, |idle| {
            idle >= 2.0
                || tel.single_core_cpu_psi_pct.and_then(Metric::value).is_some_and(|v| v >= 5.0)
                || (tel.self_induced_cpu_psi != Some(true)
                    && tel.multi_core_cpu_psi_pct.and_then(Metric::value).is_some_and(|v| v >= 5.0))
        });
        (high_load || guest_busy) && pressure
            && tel.avg_steal_pct.value().is_some_and(|steal| steal < 3.0)
            && tel.cgroup_throttled_pct.value().is_none_or(|pct| pct < 2.0)
    }
}

#[derive(Default)]
struct Findings {
    flags: Vec<&'static str>,
    warnings: Vec<String>,
    watches: Vec<String>,
    notes: Vec<String>,
}

fn fmt_opt_pct(v: Option<f64>) -> String {
    match v {
        Some(x) => format!("{x:.1}%"),
        None => "N/A".to_string(),
    }
}

fn pressure_unobservable(pressure: Metric<f64>) -> bool {
    matches!(
        pressure,
        Metric::PermissionDenied | Metric::Unavailable(UnavailReason::KernelUnexposed)
    )
}

pub fn evaluate_context(ctx: &RatingContext<'_>) -> Verdict {
    let mut findings = Findings::default();
    let (cpu, contention) = cpu::evaluate(ctx, &mut findings);
    let scorecard = Scorecard {
        cpu,
        memory: mem::evaluate(ctx, &mut findings),
        disk: disk::evaluate(ctx, &mut findings),
        network: net::evaluate(ctx, &mut findings),
    };
    verdict::assemble(ctx, scorecard, findings, contention)
}

#[cfg(test)]
mod tests;
