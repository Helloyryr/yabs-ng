use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// 预打开文件描述符 + 复用固定缓冲区，确保 1Hz 采样热路径零堆分配、零 open() 开销
pub struct HotReaders {
    proc_stat: Option<File>,
    cg_cpu_stat: Option<File>,
    psi_cpu: Option<File>,
    psi_mem: Option<File>,
    psi_io: Option<File>,
    cpufreq_files: Vec<File>,
    buf: [u8; 4096],
}

impl HotReaders {
    pub fn open(cgroup_cpu_dir: Option<&Path>, cpus: &[usize]) -> Self {
        let cg_cpu_stat = cgroup_cpu_dir
            .and_then(|d| File::open(d.join("cpu.stat")).ok())
            .or_else(|| File::open("/sys/fs/cgroup/cpu.stat").ok())
            .or_else(|| File::open("/sys/fs/cgroup/cpu,cpuacct/cpu.stat").ok())
            .or_else(|| File::open("/sys/fs/cgroup/cpuacct,cpu/cpu.stat").ok())
            .or_else(|| File::open("/sys/fs/cgroup/cpu/cpu.stat").ok());

        let mut cpufreq_files = Vec::with_capacity(cpus.len());
        for &cpu in cpus {
            let path = format!("/sys/devices/system/cpu/cpu{cpu}/cpufreq/scaling_cur_freq");
            if let Ok(f) = File::open(path) {
                cpufreq_files.push(f);
            }
        }

        Self {
            proc_stat: File::open("/proc/stat").ok(),
            cg_cpu_stat,
            psi_cpu: File::open("/proc/pressure/cpu").ok(),
            psi_mem: File::open("/proc/pressure/memory").ok(),
            psi_io: File::open("/proc/pressure/io").ok(),
            cpufreq_files,
            buf: [0u8; 4096],
        }
    }

    /// 返回内核是否暴露了 /proc/pressure/{cpu,memory,io}（Rocky 8 / 4.18 内核返回 false）
    pub fn psi_availability(&self) -> (bool, bool, bool) {
        (self.psi_cpu.is_some(), self.psi_mem.is_some(), self.psi_io.is_some())
    }

    fn read_file_str<'a>(file: &mut Option<File>, buf: &'a mut [u8]) -> &'a str {
        let Some(f) = file.as_mut() else {
            return "";
        };
        if f.seek(SeekFrom::Start(0)).is_err() {
            return "";
        }
        match f.read(buf) {
            Ok(n) => std::str::from_utf8(&buf[..n]).unwrap_or(""),
            Err(_) => "",
        }
    }

    pub fn sample_steal_ticks(&mut self) -> (u64, u64) {
        let text = Self::read_file_str(&mut self.proc_stat, &mut self.buf);
        text.lines()
            .next()
            .map(parse_proc_stat_cpu_line)
            .unwrap_or((0, 0))
    }

    pub fn sample_cgroup_throttled_us(&mut self) -> u64 {
        let text = Self::read_file_str(&mut self.cg_cpu_stat, &mut self.buf);
        parse_cgroup_throttled_us(text)
    }

    pub fn sample_psi_cpu_some_us(&mut self) -> u64 {
        let text = Self::read_file_str(&mut self.psi_cpu, &mut self.buf);
        parse_psi_some_total_us(text)
    }

    pub fn sample_psi_mem_some_us(&mut self) -> u64 {
        let text = Self::read_file_str(&mut self.psi_mem, &mut self.buf);
        parse_psi_some_total_us(text)
    }

    pub fn sample_psi_io_some_us(&mut self) -> u64 {
        let text = Self::read_file_str(&mut self.psi_io, &mut self.buf);
        parse_psi_some_total_us(text)
    }

    pub fn sample_avg_freq_mhz(&mut self) -> u32 {
        if self.cpufreq_files.is_empty() {
            return 0;
        }
        let mut sum_khz = 0u64;
        let mut count = 0u64;
        for f in &mut self.cpufreq_files {
            if f.seek(SeekFrom::Start(0)).is_err() {
                continue;
            }
            if let Ok(n) = f.read(&mut self.buf[..64]) {
                if let Ok(s) = std::str::from_utf8(&self.buf[..n]) {
                    if let Ok(khz) = s.trim().parse::<u64>() {
                        if khz > 0 {
                            sum_khz += khz;
                            count += 1;
                        }
                    }
                }
            }
        }
        if count == 0 {
            0
        } else {
            (sum_khz / count / 1000) as u32
        }
    }
}

/// 解析 /proc/stat 首行：仅累加 user..=steal 共 8 项，避免重复计入已包含在 user 中的 guest
pub fn parse_proc_stat_cpu_line(line: &str) -> (u64, u64) {
    let mut iter = line.split_whitespace();
    if iter.next() != Some("cpu") {
        return (0, 0);
    }
    let (mut total, mut steal) = (0u64, 0u64);
    for idx in 0..8 {
        let v = iter.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        total = total.saturating_add(v);
        if idx == 7 {
            steal = v;
        }
    }
    (total, steal)
}

pub fn parse_kv_u64(text: &str, key: &str) -> u64 {
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            if let Some(v) = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok())
            {
                return v;
            }
        }
    }
    0
}

/// 兼容 cgroup v2 (`throttled_usec` 微秒) 与 cgroup v1 (`throttled_time` 纳秒)
pub fn parse_cgroup_throttled_us(text: &str) -> u64 {
    let v2 = parse_kv_u64(text, "throttled_usec");
    if v2 > 0 {
        return v2;
    }
    parse_kv_u64(text, "throttled_time") / 1_000
}

pub fn parse_psi_some_total_us(text: &str) -> u64 {
    for line in text.lines() {
        if line.starts_with("some ") {
            if let Some(pos) = line.find("total=") {
                return line[pos + 6..]
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proc_stat_excludes_guest_double_count() {
        let line = "cpu  100 0 50 800 0 0 0 50 40 0";
        let (total, steal) = parse_proc_stat_cpu_line(line);
        assert_eq!(total, 1000);
        assert_eq!(steal, 50);
    }

    #[test]
    fn psi_and_cgroup_v1_v2_parsing() {
        let psi = "some avg10=1.20 avg60=0.50 avg300=0.10 total=987654\nfull avg10=0.00 avg60=0.00 avg300=0.00 total=0\n";
        assert_eq!(parse_psi_some_total_us(psi), 987_654);

        let cg_v2 = "usage_usec 123456\nnr_periods 100\nnr_throttled 12\nthrottled_usec 450000\n";
        assert_eq!(parse_cgroup_throttled_us(cg_v2), 450_000);

        let cg_v1 = "nr_periods 100\nnr_throttled 12\nthrottled_time 450000000\n";
        assert_eq!(parse_cgroup_throttled_us(cg_v1), 450_000);
    }
}
