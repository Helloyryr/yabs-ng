use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use yabs_core::metric::{Metric, UnavailReason};

pub struct HotReaders {
    proc_stat: Metric<File>,
    cg_cpu_stat: Metric<File>,
    psi_cpu: Metric<File>,
    psi_mem: Metric<File>,
    psi_io: Metric<File>,
    cpufreq_files: Vec<[Metric<File>; 2]>,
    buf: [u8; 4096],
}

impl HotReaders {
    pub fn open(cgroup_cpu_dir: Option<&Path>, cpus: &[usize]) -> Self {
        if cfg!(target_os = "linux") {
            return Self::open_from_root(Path::new("/"), cgroup_cpu_dir, cpus);
        }
        let unsupported = || Metric::Unavailable(UnavailReason::UnsupportedPlatform);
        Self {
            proc_stat: unsupported(),
            cg_cpu_stat: unsupported(),
            psi_cpu: unsupported(),
            psi_mem: unsupported(),
            psi_io: unsupported(),
            cpufreq_files: vec![[unsupported(), unsupported()]],
            buf: [0; 4096],
        }
    }

    fn open_from_root(root: &Path, cgroup_cpu_dir: Option<&Path>, cpus: &[usize]) -> Self {
        Self::open_with(root, cgroup_cpu_dir, cpus, |path| File::open(path))
    }

    fn open_with(
        root: &Path,
        cgroup_cpu_dir: Option<&Path>,
        cpus: &[usize],
        mut open: impl FnMut(&Path) -> io::Result<File>,
    ) -> Self {
        let cg_cpu_stat = cgroup_cpu_dir
            .map(|dir| io_metric(open(&dir.join("cpu.stat"))))
            .unwrap_or(Metric::Unavailable(UnavailReason::KernelUnexposed));
        let cpufreq_dir = |cpu| root.join(format!("sys/devices/system/cpu/cpu{cpu}/cpufreq"));
        let cpufreq_files = cpus
            .iter()
            .map(|&cpu| {
                let dir = cpufreq_dir(cpu);
                ["scaling_cur_freq", "cpuinfo_cur_freq"]
                    .map(|name| io_metric(open(&dir.join(name))))
            })
            .collect();
        Self {
            proc_stat: io_metric(open(&root.join("proc/stat"))),
            cg_cpu_stat,
            psi_cpu: io_metric(open(&root.join("proc/pressure/cpu"))),
            psi_mem: io_metric(open(&root.join("proc/pressure/memory"))),
            psi_io: io_metric(open(&root.join("proc/pressure/io"))),
            cpufreq_files,
            buf: [0u8; 4096],
        }
    }

    pub fn sample_steal_ticks(&mut self) -> Metric<(u64, u64)> {
        read_metric(&mut self.proc_stat, &mut self.buf, |text| {
            parse_proc_stat_cpu_line(text.lines().next()?)
        })
    }

    pub fn sample_busy_ticks(&mut self) -> Metric<(u64, u64)> {
        read_metric(&mut self.proc_stat, &mut self.buf, |text| {
            let (total, _, busy) = cpu_ticks(text.lines().next()?)?;
            Some((total, busy))
        })
    }

    pub fn sample_cgroup_throttled_us(&mut self) -> Metric<u64> {
        read_metric(&mut self.cg_cpu_stat, &mut self.buf, |text| {
            Some(match parse_cgroup_throttled_us(text) {
                Some(us) => Metric::Measured(us),
                None if text.lines().any(|line| {
                    matches!(line.split_whitespace().next(), Some("throttled_usec" | "throttled_time"))
                }) => Metric::Unavailable(UnavailReason::InvalidData),
                None => Metric::Unavailable(UnavailReason::KernelUnexposed),
            })
        })
        .and_then(|metric| metric)
    }

    pub fn sample_cpu_pressure(&mut self) -> Metric<CpuPressure> {
        read_metric(&mut self.psi_cpu, &mut self.buf, |text| {
            let some = text.lines().find(|line| line.starts_with("some "))?;
            let total = some
                .split_whitespace()
                .find_map(|field| field.strip_prefix("total="));
            let total_us = match total {
                Some(value) => Some(value.parse().ok()?),
                None => None,
            };
            let avg10 = some
                .split_whitespace()
                .find_map(|field| field.strip_prefix("avg10="))
                .and_then(|text| text.parse::<f64>().ok())
                .filter(|pct| (0.0..=100.0).contains(pct));
            (total_us.is_some() || avg10.is_some()).then_some(CpuPressure { total_us, avg10 })
        })
    }

    pub fn sample_psi_mem_some_us(&mut self) -> Metric<u64> {
        read_metric(&mut self.psi_mem, &mut self.buf, parse_psi_some_total_us)
    }

    pub fn sample_psi_io_some_us(&mut self) -> Metric<u64> {
        read_metric(&mut self.psi_io, &mut self.buf, parse_psi_some_total_us)
    }

    pub fn sample_avg_freq_mhz(&mut self) -> Metric<u32> {
        let mut sum_khz = 0u64;
        let mut count = 0u64;
        let mut unavailable = Metric::Unavailable(UnavailReason::KernelUnexposed);
        for [primary, fallback] in &mut self.cpufreq_files {
            let parse = |text: &str| text.trim().parse::<u32>().ok().filter(|&khz| khz > 0);
            let first = read_metric(primary, &mut self.buf[..64], parse);
            let sample = if first.value().is_some() {
                first
            } else {
                let second = read_metric(fallback, &mut self.buf[..64], parse);
                match (first, second) {
                    (_, Metric::Measured(_)) => second,
                    (Metric::PermissionDenied, _) | (_, Metric::PermissionDenied) => {
                        Metric::PermissionDenied
                    }
                    (Metric::Unavailable(UnavailReason::KernelUnexposed), _) => second,
                    _ => first,
                }
            };
            match sample {
                Metric::Measured(khz) => {
                    sum_khz += u64::from(khz);
                    count += 1;
                }
                Metric::PermissionDenied => unavailable = Metric::PermissionDenied,
                Metric::Unavailable(reason) if unavailable != Metric::PermissionDenied => {
                    unavailable = Metric::Unavailable(reason);
                }
                _ => {}
            }
        }
        sum_khz.checked_div(count)
            .map_or(unavailable, |mean| Metric::Measured((mean / 1000) as u32))
    }
}

#[derive(Clone, Copy)]
pub struct CpuPressure {
    pub total_us: Option<u64>,
    pub avg10: Option<f64>,
}

fn io_metric<T>(result: io::Result<T>) -> Metric<T> {
    match result {
        Ok(value) => Metric::Measured(value),
        Err(err) if err.kind() == io::ErrorKind::PermissionDenied => Metric::PermissionDenied,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            Metric::Unavailable(UnavailReason::KernelUnexposed)
        }
        Err(_) => Metric::Unavailable(UnavailReason::ReadFailed),
    }
}

fn read_metric<T>(
    file: &mut Metric<File>,
    buf: &mut [u8],
    parse: impl FnOnce(&str) -> Option<T>,
) -> Metric<T> {
    let f = match file {
        Metric::Measured(f) => f,
        Metric::Unavailable(reason) => return Metric::Unavailable(*reason),
        Metric::PermissionDenied => return Metric::PermissionDenied,
    };
    io_metric(f.seek(SeekFrom::Start(0)).and_then(|_| f.read(buf))).and_then(|n| {
        std::str::from_utf8(&buf[..n])
            .ok()
            .and_then(parse)
            .map(Metric::Measured)
            .unwrap_or(Metric::Unavailable(UnavailReason::InvalidData))
    })
}

pub fn parse_proc_stat_cpu_line(line: &str) -> Option<(u64, u64)> {
    cpu_ticks(line).map(|(total, steal, _)| (total, steal))
}

fn cpu_ticks(line: &str) -> Option<(u64, u64, u64)> {
    let mut iter = line.split_whitespace();
    if iter.next()? != "cpu" {
        return None;
    }
    // The kernel already includes guest time in user/nice.
    let mut total = 0u64;
    let mut steal = 0;
    let mut busy = 0;
    for idx in 0..8 {
        let value = iter.next()?.parse::<u64>().ok()?;
        total = total.checked_add(value)?;
        // user, nice, system, irq, softirq. Idle, I/O wait and steal
        // contribute only to the denominator.
        if matches!(idx, 0..=2 | 5 | 6) {
            busy += value;
        }
        if idx == 7 {
            steal = value;
        }
    }
    Some((total, steal, busy))
}

fn parse_kv_u64(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        (fields.next()? == key)
            .then(|| fields.next()?.parse().ok())
            .flatten()
    })
}

pub fn parse_cgroup_throttled_us(text: &str) -> Option<u64> {
    parse_kv_u64(text, "throttled_usec")
        .or_else(|| parse_kv_u64(text, "throttled_time").map(|ns| ns / 1000))
}

pub fn parse_psi_some_total_us(text: &str) -> Option<u64> {
    text.lines()
        .find(|line| line.starts_with("some "))?
        .split_whitespace()
        .find_map(|field| field.strip_prefix("total="))?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proc_stat_excludes_guest_double_count() {
        let line = "cpu  100 0 50 800 0 0 0 50 40 0";
        assert_eq!(parse_proc_stat_cpu_line(line), Some((1000, 50)));
        assert_eq!(cpu_ticks("cpu 100 5 35 700 50 3 7 100 70 5"), Some((1000, 100, 150)));
        assert_eq!(cpu_ticks("cpu 0 0 0 10 20 0 0 70"), Some((100, 70, 0)));
        assert_eq!(cpu_ticks("cpu 1 2 3"), None);
    }

    #[test]
    fn psi_and_cgroup_v1_v2_parsing() {
        let psi = "some avg10=1.20 avg60=0.50 avg300=0.10 total=987654\nfull avg10=0.00 avg60=0.00 avg300=0.00 total=0\n";
        assert_eq!(parse_psi_some_total_us(psi), Some(987_654));

        let cg_v2 = "usage_usec 123456\nnr_periods 100\nnr_throttled 12\nthrottled_usec 450000\n";
        assert_eq!(parse_cgroup_throttled_us(cg_v2), Some(450_000));

        let cg_v1 = "nr_periods 100\nnr_throttled 12\nthrottled_time 450000000\n";
        assert_eq!(parse_cgroup_throttled_us(cg_v1), Some(450_000));
        assert_eq!(parse_cgroup_throttled_us("throttled_usec 0"), Some(0));
        assert_eq!(parse_cgroup_throttled_us("usage_usec 1000"), None);
    }

    #[test]
    fn probe_errors_preserve_permission_denied() {
        assert_eq!(
            io_metric::<u64>(Err(io::ErrorKind::PermissionDenied.into())),
            Metric::PermissionDenied
        );
        assert_eq!(
            io_metric::<u64>(Err(io::ErrorKind::NotFound.into())),
            Metric::Unavailable(UnavailReason::KernelUnexposed)
        );
    }

    #[test]
    fn kernel_without_psi_keeps_unavailable_and_samples_v1_counters() {
        let root = std::env::temp_dir().join(format!("yabs-kernel419-fixture-{}", std::process::id()));
        let controller = root.join("sys/fs/cgroup/cpu/container");
        std::fs::create_dir_all(&controller).unwrap();
        std::fs::write(controller.join("cpu.stat"), "nr_periods 12\nnr_throttled 2\nthrottled_time 1500000\n").unwrap();
        let mut reader = HotReaders::open_from_root(&root, Some(&controller), &[]);
        assert_eq!(reader.sample_cgroup_throttled_us(), Metric::Measured(1500));
        assert!(matches!(reader.sample_cpu_pressure(), Metric::Unavailable(UnavailReason::KernelUnexposed)));
        assert_eq!(reader.sample_psi_mem_some_us(), Metric::Unavailable(UnavailReason::KernelUnexposed));
        assert_eq!(reader.sample_psi_io_some_us(), Metric::Unavailable(UnavailReason::KernelUnexposed));
        std::fs::write(controller.join("cpu.stat"), "usage_usec 50000\n").unwrap();
        assert_eq!(reader.sample_cgroup_throttled_us(), Metric::Unavailable(UnavailReason::KernelUnexposed));
        std::fs::write(controller.join("cpu.stat"), "throttled_usec malformed\n").unwrap();
        assert_eq!(reader.sample_cgroup_throttled_us(), Metric::Unavailable(UnavailReason::InvalidData));
        drop(reader);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn restricted_procfs_and_missing_psi_preserve_the_os_error() {
        let mut reader = HotReaders::open_with(Path::new("/fixture"), None, &[], |path| {
            let errno = if path.ends_with("proc/pressure/io") { libc::ENOENT } else { libc::EACCES };
            Err(io::Error::from_raw_os_error(errno))
        });
        assert_eq!(reader.sample_steal_ticks(), Metric::PermissionDenied);
        assert!(matches!(reader.sample_cpu_pressure(), Metric::PermissionDenied));
        assert_eq!(reader.sample_psi_mem_some_us(), Metric::PermissionDenied);
        assert_eq!(reader.sample_psi_io_some_us(), Metric::Unavailable(UnavailReason::KernelUnexposed));
    }
}

#[cfg(test)]
mod freq_regression {
    use super::*;

    #[test]
    fn allowed_cpuset_freq_falls_back_without_governor() {
        let root = std::env::temp_dir().join(format!("yabs-freq-fixture-{}", std::process::id()));
        let path = root.join("sys/devices/system/cpu/cpu3/cpufreq");
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("cpuinfo_cur_freq"), "2800000\n").unwrap();
        let fallback = HotReaders::open_from_root(&root, None, &[3]).sample_avg_freq_mhz();
        std::fs::write(path.join("scaling_cur_freq"), "3100000\n").unwrap();
        let primary = HotReaders::open_from_root(&root, None, &[3]).sample_avg_freq_mhz();
        let hidden = HotReaders::open_from_root(&root, None, &[7]).sample_avg_freq_mhz();
        std::fs::remove_dir_all(root).unwrap();
        assert_eq!(fallback, Metric::Measured(2800));
        assert_eq!(primary, Metric::Measured(3100));
        assert_eq!(hidden, Metric::Unavailable(UnavailReason::KernelUnexposed));
    }
}
