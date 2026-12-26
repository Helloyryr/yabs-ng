use crate::metric::{deserialize_legacy_metric, Metric};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScoreScale {
    #[serde(rename = "geekbench_5", alias = "Geekbench5")]
    Geekbench5,
    #[serde(rename = "geekbench_6", alias = "Geekbench6")]
    Geekbench6,
    #[serde(rename = "geekbench_7", alias = "Geekbench7")]
    Geekbench7,
    /// Honest built-in deterministic score (never disguised as GB6-eq)
    #[serde(alias = "NativeIndex")]
    NativeIndex,
}

impl ScoreScale {
    pub fn geekbench_label(self) -> Option<&'static str> {
        match self {
            Self::Geekbench5 => Some("Geekbench 5"),
            Self::Geekbench6 => Some("Geekbench 6"),
            Self::Geekbench7 => Some("Geekbench 7"),
            Self::NativeIndex => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Tier {
    #[default]
    LowEnd,
    MidRange,
    HighEnd,
    Flagship,
    Apex,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade {
    #[default]
    #[serde(rename = "-", alias = "Na")]
    Na,
    /// Network RTT-only mode (no bandwidth letter grade assigned)
    #[serde(rename = "RTT", alias = "Rtt")]
    Rtt,
    D,
    C,
    B,
    A,
    S,
    #[serde(rename = "S+", alias = "SPlus")]
    SPlus,
}

impl Serialize for Grade {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl std::fmt::Display for Grade {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Grade {
    pub fn as_str(self) -> &'static str {
        match self {
            Grade::SPlus => "S+",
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
            Grade::SPlus => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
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

pub const UNVERIFIED_NETWORK: &str = "Public test endpoints unreachable";
pub const UNVERIFIED_NETWORK_TRANSFER: &str = "Test endpoints accepted TCP connections without yielding throughput";

impl SubScore {
    pub fn status_label(&self) -> &'static str {
        if self.health == HealthStatus::Watch
            && self.grade == Grade::Na
            && matches!(self.detail.as_str(), UNVERIFIED_NETWORK | UNVERIFIED_NETWORK_TRANSFER)
        {
            "UNVERIFIED"
        } else {
            self.health.as_str()
        }
    }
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
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub avg_steal_pct: Metric<f64>,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub p95_steal_pct: Metric<f64>,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub max_steal_pct: Metric<f64>,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub steal_over_5_time_pct: Metric<f64>,
    #[serde(default)]
    pub steal_over_5_secs: usize,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub cgroup_throttled_pct: Metric<f64>,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub psi_cpu_some_pct: Metric<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_psi_basis: Option<CpuPsiBasis>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_cpu_psi_pct: Option<Metric<f64>>,
    /// Guest CPU work during the quiet baseline, excluding steal and I/O wait.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_cpu_busy_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub single_core_cpu_psi_pct: Option<Metric<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multi_core_cpu_psi_pct: Option<Metric<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_psi_capacity: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub self_induced_cpu_psi: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub psi_mem_some_pct: Metric<f64>,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub psi_io_some_pct: Metric<f64>,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub freq_drop_pct: Metric<f64>,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub burst_to_sustained_decay_pct: Metric<f64>,
    #[serde(default, deserialize_with = "deserialize_legacy_metric")]
    pub sustained_p95_floor_drop_pct: Metric<f64>,
    /// Sustained throughput slices at least 15% below P75, counted with eight or more slices.
    #[serde(default)]
    pub sustained_jitter_bad_samples: usize,
    pub balloon_or_ksm_detected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CpuPsiBasis {
    WindowTotal,
    Avg10,
}

impl StabilityTelemetry {
    /// Health evidence from the sustained throughput floor.
    pub fn throughput_jitter(&self, shared_low_core: bool) -> HealthStatus {
        let Some(drop) = self.sustained_p95_floor_drop_pct.value() else {
            return HealthStatus::Pass;
        };
        let repeated = self.sustained_jitter_bad_samples >= 2;
        let warned = if shared_low_core {
            drop > 35.0 && (repeated
                || self.avg_steal_pct.value().is_some_and(|v| v > 2.0)
                || self.cgroup_throttled_pct.value().is_some_and(|v| v > 2.0))
        } else {
            drop > 30.0 && (repeated || drop > 45.0)
        };
        if warned {
            HealthStatus::Warn
        } else if drop > 20.0
            && (self.sustained_jitter_bad_samples >= 1 || self.psi_cpu_some_pct.value().is_some_and(|v| v > 15.0))
        {
            HealthStatus::Watch
        } else {
            HealthStatus::Pass
        }
    }

    /// Whether observed queueing is consistent with a stable, saturated workload.
    /// `None` means the measured phases cannot establish that conclusion.
    pub fn assess_cpu_psi(&self, threads: usize, mc_cv_pct: Option<f64>) -> Option<bool> {
        let multi = self.multi_core_cpu_psi_pct?.value()?;
        let capacity = self.cpu_psi_capacity?;
        let idle = self.idle_cpu_psi_pct.and_then(Metric::value);
        let single = self.single_core_cpu_psi_pct.and_then(Metric::value);
        if multi < 5.0
            || (threads as f64) < capacity
            || self.avg_steal_pct.value().is_some_and(|v| v >= 2.0)
            || self.cgroup_throttled_pct.value().is_some_and(|v| v >= 2.0)
            || idle.is_some_and(|v| v >= 5.0)
            || (capacity > 1.0 && single.is_some_and(|v| v >= 5.0))
        {
            return Some(false);
        }
        Some(idle? < 5.0
            && (capacity <= 1.0 || single? < 5.0)
            && mc_cv_pct? < 3.0
            && self.sustained_p95_floor_drop_pct.value()? < 3.0)
    }

    /// In descending severity and threshold proximity. Missing sensors stay absent.
    pub fn cpu_contention(&self) -> Vec<(&'static str, f64, HealthStatus)> {
        let phased = self.multi_core_cpu_psi_pct.is_some();
        let multi = if self.self_induced_cpu_psi == Some(true) {
            Metric::default()
        } else {
            self.multi_core_cpu_psi_pct.unwrap_or(self.psi_cpu_some_pct)
        };
        let single = self.single_core_cpu_psi_pct.filter(|_| {
            self.cpu_psi_capacity.is_some_and(|capacity| capacity > 1.0)
        });
        let mut observed: Vec<_> = [
            (if phased { "multi-core CPU PSI" } else { "CPU queue wait (PSI)" }, multi, 5.0, 15.0),
            ("idle CPU PSI", self.idle_cpu_psi_pct.unwrap_or_default(), 5.0, 15.0),
            ("single-core CPU PSI", single.unwrap_or_default(), 5.0, 15.0),
            ("host steal", self.avg_steal_pct, 2.0, 5.0),
            ("cgroup throttle", self.cgroup_throttled_pct, 2.0, 10.0),
        ]
        .into_iter()
        .filter_map(|(name, metric, watch, warn)| {
            let value = metric.value()?;
            let state = if value >= warn {
                HealthStatus::Warn
            } else if value >= watch {
                HealthStatus::Watch
            } else {
                HealthStatus::Pass
            };
            Some((name, value, state, value / watch))
        })
        .collect();
        observed.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| b.3.total_cmp(&a.3)));
        observed
            .into_iter()
            .map(|(name, value, state, _)| (name, value, state))
            .collect()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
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
    #[serde(default)]
    pub notes: Vec<String>,
    pub recommended_uses: String,
}

#[cfg(test)]
mod tests {
    use super::Grade;

    #[test]
    fn json_uses_display_grade_and_accepts_historical_labels() {
        for (grade, legacy) in [
            (Grade::SPlus, "SPlus"),
            (Grade::Rtt, "Rtt"),
            (Grade::Na, "Na"),
        ] {
            assert_eq!(serde_json::to_value(grade).unwrap(), grade.as_str());
            assert_eq!(
                serde_json::from_value::<Grade>(legacy.into()).unwrap(),
                grade
            );
        }
    }
}
