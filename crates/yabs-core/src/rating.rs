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
    SPlus,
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
    #[serde(default)]
    pub notes: Vec<String>,
    pub recommended_uses: String,
}
