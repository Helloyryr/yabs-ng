use yabs_core::rating::{Grade, ScoreScale, Tier};

pub const MEM_DRAM_PRESSURED_LAT_NS: f64 = 130.0;
pub const MEM_DRAM_WATCH_LAT_NS: f64 = 160.0;
pub const MEM_DRAM_WARN_LAT_NS: f64 = 230.0;
pub const MEM_DRAM_FAST_LAT_NS: f64 = 55.0;
pub const DISK_LOW_QUEUE_P99_WATCH_MS: f64 = 5.0;
pub const DISK_LOW_QUEUE_P99_WARN_MS: f64 = 20.0;

pub const NET_RTT_WATCH_MS: f64 = 220.0;
pub const NET_RETR_WATCH_PCT: f64 = 1.0;
pub const NET_RETR_WARN_PCT: f64 = 15.0;
pub const NET_RETR_HEALTHY_MBPS: f64 = 100.0;
// Count-only historical reports do not record per-direction transfer duration.
pub const NET_RETR_WATCH: u64 = 2_000;
pub const NET_RETR_WARN: u64 = 15_000;
pub const NET_RETR_GRADE_LIMIT: u64 = 20_000;
pub const NET_SLOW_REGIONAL_MBPS: f64 = 50.0;

// Calibrated Native v2/v3 grade floors in ascending order, C through S+.
const NATIVE_V2_GRADE_FLOORS: [f64; 5] = [850.0, 1100.0, 1450.0, 2150.0, 3500.0];

pub fn cpu_tier(scale: ScoreScale, single_score: f64, native_v2: bool) -> (Tier, &'static str, &'static str) {
    let (low_max, mid_max, high_max) = match scale {
        ScoreScale::Geekbench5 => (750.0, 1350.0, 2000.0),
        ScoreScale::Geekbench6 | ScoreScale::Geekbench7 => (950.0, 1650.0, 2500.0),
        ScoreScale::NativeIndex if native_v2 => {
            let [c, _, a, s, _] = NATIVE_V2_GRADE_FLOORS;
            (c, a, s)
        }
        ScoreScale::NativeIndex => (800.0, 2200.0, 3400.0),
    };
    if single_score < low_max {
        (Tier::LowEnd, "Low-End / Legacy", "Low-End")
    } else if single_score < mid_max {
        (Tier::MidRange, "Mid-Range / Balanced", "Mid-Range")
    } else if single_score < high_max {
        (Tier::HighEnd, "High-End / Performance", "High-End")
    } else {
        (Tier::Flagship, "Flagship / Extreme", "Flagship")
    }
}

pub fn cpu_profile(grade: Grade) -> &'static str {
    match grade {
        Grade::SPlus => "Apex",
        Grade::S => "Flagship",
        Grade::A => "High-End",
        Grade::B => "Upper Mid-Range",
        Grade::C => "Mid-Range",
        Grade::D => "Entry-Level",
        Grade::Na | Grade::Rtt => "Constrained",
    }
}

pub fn cpu_grade(scale: ScoreScale, single_score: f64, native_v2: bool) -> Grade {
    match scale {
        ScoreScale::Geekbench5 => {
            score_to_grade_6(single_score, 500.0, 850.0, 1350.0, 1950.0, 2500.0)
        }
        ScoreScale::Geekbench6 | ScoreScale::Geekbench7 => {
            score_to_grade_6(single_score, 600.0, 1050.0, 1650.0, 2400.0, 3200.0)
        }
        ScoreScale::NativeIndex if native_v2 => {
            let [c, b, a, s, apex] = NATIVE_V2_GRADE_FLOORS;
            score_to_grade_6(single_score, c, b, a, s, apex)
        }
        // Native Index 6 档锚点：D <800 / C 800-1399 / B 1400-2199 / A 2200-3399 / S 3400-4799 / S+ >=4800
        ScoreScale::NativeIndex => {
            score_to_grade_6(single_score, 800.0, 1400.0, 2200.0, 3400.0, 4800.0)
        }
    }
}

/// 按测试线程数分段归一化内存得分，避免 2T/4T 被多路服务器标尺压到 D 档
pub fn mem_grade(threads: usize, copy_gbps: f64, dram_ns: Option<f64>) -> Grade {
    let (d_max, c_max, b_max, a_max, boost_min_bw) = match threads {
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

    if dram_ns.is_some_and(|ns| ns > MEM_DRAM_WATCH_LAT_NS) {
        pts = (pts - 1).max(1);
    } else if dram_ns.is_some_and(|ns| ns <= MEM_DRAM_FAST_LAT_NS) && copy_gbps >= boost_min_bw {
        pts = (pts + 1).min(5);
    }
    rank_to_grade(pts as u8)
}

/// 按结构化 effective_iodepth 分三档给磁盘定级（高并发 QD32..64 / 中并发 QD8..16 / 低并发 QD1..2）
pub fn disk_grade(effective_iodepth: usize, iops: f64, bw1m: f64) -> Grade {
    if effective_iodepth >= 32 {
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
    } else if effective_iodepth >= 8 {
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
    } else if iops >= 12_000.0 {
        Grade::A
    } else if iops >= 5_000.0 {
        Grade::B
    } else if iops >= 1_500.0 {
        Grade::C
    } else {
        Grade::D
    }
}

/// Grade the best valid path throughput, with a cap for incomplete observations.
pub fn net_iperf3_grade(
    basis_mbps: f64,
    total_nodes: usize,
    failed_nodes: usize,
    partial_nodes: usize,
) -> Grade {
    let full_ok_nodes = total_nodes.saturating_sub(failed_nodes + partial_nodes);
    let has_incomplete_region = failed_nodes > 0 || partial_nodes > 0;

    let mut grade = if basis_mbps >= 1_500.0 {
        Grade::S
    } else if basis_mbps >= 700.0 {
        Grade::A
    } else if basis_mbps >= 250.0 {
        Grade::B
    } else if basis_mbps >= NET_SLOW_REGIONAL_MBPS {
        Grade::C
    } else {
        Grade::D
    };

    if total_nodes >= 2 && full_ok_nodes * 2 < total_nodes {
        if grade.rank() > Grade::C.rank() {
            grade = Grade::C;
        }
    } else if has_incomplete_region && grade.rank() > Grade::B.rank() {
        grade = Grade::B;
    }
    grade
}

pub fn score_to_grade_6(
    score: f64,
    d_max: f64,
    c_max: f64,
    b_max: f64,
    a_max: f64,
    s_max: f64,
) -> Grade {
    if score < d_max {
        Grade::D
    } else if score < c_max {
        Grade::C
    } else if score < b_max {
        Grade::B
    } else if score < a_max {
        Grade::A
    } else if score < s_max {
        Grade::S
    } else {
        Grade::SPlus
    }
}

pub fn rank_to_grade(r: u8) -> Grade {
    match r {
        0 => Grade::Na,
        1 => Grade::D,
        2 => Grade::C,
        3 => Grade::B,
        4 => Grade::A,
        5 => Grade::S,
        _ => Grade::SPlus,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_v2_anchors_grade_on_the_new_scale() {
        for (score, grade) in [
            (650.0, Grade::D), (1050.0, Grade::C), (1226.7, Grade::B),
            (1500.0, Grade::A), (1728.2, Grade::A), (1900.0, Grade::A),
            (2008.3, Grade::A), (2300.0, Grade::S), (2457.5, Grade::S), (3600.0, Grade::SPlus),
        ] {
            assert_eq!(cpu_grade(ScoreScale::NativeIndex, score, true), grade);
        }
        assert_eq!(cpu_grade(ScoreScale::NativeIndex, 2500.0, false), Grade::A);
    }
}
