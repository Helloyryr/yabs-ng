use crate::identity::sha256_bytes;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use yabs_core::metric::{Metric, UnavailReason};
use yabs_core::model::{CpuInfo, CpuTopology};

/// 解析 Linux sysfs/cpuset 列表格式，例如 "0-3,6,8-9" -> [0, 1, 2, 3, 6, 8, 9]
pub fn parse_id_list(raw: &str) -> Vec<usize> {
    let mut ids = BTreeSet::new();
    for part in raw.trim().split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        if let Some((start_s, end_s)) = p.split_once('-') {
            if let (Ok(start), Ok(end)) = (start_s.trim().parse::<usize>(), end_s.trim().parse::<usize>()) {
                if start <= end && end - start <= 4096 {
                    for id in start..=end {
                        ids.insert(id);
                    }
                }
            }
        } else if let Ok(id) = p.parse::<usize>() {
            ids.insert(id);
        }
    }
    ids.into_iter().collect()
}

pub fn format_id_list(ids: &[usize]) -> String {
    if ids.is_empty() {
        return "none".to_string();
    }
    let mut parts = Vec::new();
    let mut start = ids[0];
    let mut prev = ids[0];
    for &id in &ids[1..] {
        if id == prev + 1 {
            prev = id;
        } else {
            parts.push(if start == prev {
                format!("{start}")
            } else {
                format!("{start}-{prev}")
            });
            start = id;
            prev = id;
        }
    }
    parts.push(if start == prev {
        format!("{start}")
    } else {
        format!("{start}-{prev}")
    });
    parts.join(",")
}

pub struct ParsedCpuinfo {
    pub model_name: String,
    pub logical_cores: usize,
    pub initial_freq_mhz: Option<u32>,
    pub aes: bool,
    pub virt: bool,
    pub avx2: bool,
    pub avx512: bool,
    pub neon: bool,
    pub sve: bool,
    pub crc32: bool,
}

/// 将 Linux ARM64 /proc/cpuinfo 的 CPU implementer + CPU part 映射为主流云主机与服务器型号
pub fn map_arm64_midr_model(implementer: &str, part: &str) -> Option<&'static str> {
    let imp = u32::from_str_radix(implementer.trim().trim_start_matches("0x").trim_start_matches("0X"), 16).ok()?;
    let pt = u32::from_str_radix(part.trim().trim_start_matches("0x").trim_start_matches("0X"), 16).ok()?;
    match (imp, pt) {
        (0x41, 0xd03) => Some("ARM Cortex-A53"),
        (0x41, 0xd05) => Some("ARM Cortex-A55"),
        (0x41, 0xd08) => Some("ARM Cortex-A72"),
        (0x41, 0xd0b) => Some("ARM Cortex-A76"),
        (0x41, 0xd0c) => Some("ARM Neoverse N1 (Graviton2 / Altra)"),
        (0x41, 0xd0d) => Some("ARM Cortex-A77"),
        (0x41, 0xd40) => Some("ARM Neoverse V1 (Graviton3)"),
        (0x41, 0xd41) => Some("ARM Cortex-A78"),
        (0x41, 0xd44) => Some("ARM Cortex-X1"),
        (0x41, 0xd46) => Some("ARM Cortex-A510"),
        (0x41, 0xd47) => Some("ARM Cortex-A710"),
        (0x41, 0xd49) => Some("ARM Neoverse N2 (Hetzner CAX / Cobalt)"),
        (0x41, 0xd4e) => Some("ARM Cortex-X3"),
        (0x41, 0xd4f) => Some("ARM Neoverse V2 (Graviton4 / Grace)"),
        (0x41, 0xd84) => Some("ARM Neoverse V3"),
        (0x41, 0xd8e) => Some("ARM Neoverse N3"),
        (0xc0, 0xac3) => Some("AmpereOne (Ampere-1)"),
        (0xc0, 0xac4) => Some("AmpereOne (Ampere-1A)"),
        (0x48, 0xd01) => Some("HiSilicon TaiShan v110 (Kunpeng 920)"),
        (0x61, _) => Some("Apple Silicon (ARM64)"),
        (0x51, _) => Some("Qualcomm ARM64 Processor"),
        _ => None,
    }
}

/// 纯函数解析 /proc/cpuinfo，同时兼容 x86_64、ARM64 与 RISC-V
pub fn parse_proc_cpuinfo(content: &str, arch: &str) -> ParsedCpuinfo {
    let mut model = String::new();
    let mut uarch = String::new();
    let mut isa = String::new();
    let mut arm_impl = String::new();
    let mut arm_part = String::new();
    let mut cores = 0usize;
    let mut initial_freq_mhz = None;
    let mut aes = false;
    let mut virt = false;
    let mut avx2 = false;
    let mut avx512 = false;
    let mut neon = false;
    let mut sve = false;
    let mut crc32 = false;

    for line in content.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "processor" => cores += 1,
            "cpu MHz" if initial_freq_mhz.is_none() => {
                initial_freq_mhz = val.parse::<f64>().ok().map(f64::round)
                    .filter(|mhz| (1.0..=f64::from(u32::MAX)).contains(mhz))
                    .map(|mhz| mhz as u32);
            }
            "model name" | "Model" if model.is_empty() => model = val.to_string(),
            "uarch" if uarch.is_empty() => uarch = val.to_string(),
            "isa" if isa.is_empty() => isa = val.to_string(),
            "CPU implementer" if arm_impl.is_empty() => arm_impl = val.to_string(),
            "CPU part" if arm_part.is_empty() => arm_part = val.to_string(),
            "flags" | "Features" => {
                for flag in val.split_whitespace() {
                    match flag {
                        "aes" | "pmull" => aes = true,
                        "vmx" | "svm" => virt = true,
                        "avx2" => avx2 = true,
                        "avx512f" => avx512 = true,
                        "asimd" | "neon" => neon = true,
                        "sve" | "sve2" => sve = true,
                        "crc32" => crc32 = true,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    if model.is_empty() && (arch == "aarch64" || arch == "arm64") && !arm_impl.is_empty() && !arm_part.is_empty() {
        if let Some(mapped) = map_arm64_midr_model(&arm_impl, &arm_part) {
            model = mapped.to_string();
        } else {
            model = format!("ARM64 ({arm_impl}:{arm_part})");
        }
    }

    if arch.starts_with("riscv") && !isa.is_empty() {
        let lower = isa.to_ascii_lowercase();
        if lower.contains("_zkn") {
            aes = true;
        }
        if let Some(base) = lower.split('_').next() {
            if base.contains('h') {
                virt = true;
            }
        }
        if model.is_empty() {
            let base = isa.split('_').next().unwrap_or(&isa);
            model = if uarch.is_empty() {
                format!("RISC-V ({base})")
            } else {
                format!("{uarch} ({base})")
            };
        }
    }

    if model.is_empty() {
        model = format!("Unknown {arch} Processor");
    }

    ParsedCpuinfo {
        model_name: model,
        logical_cores: cores,
        initial_freq_mhz,
        aes,
        virt,
        avx2,
        avx512,
        neon,
        sve,
        crc32,
    }
}

pub fn collect_cpu_info(cpuset_override: Option<&str>) -> CpuInfo {
    collect_cpu_info_from_root(Path::new("/"), std::env::consts::ARCH, cpuset_override)
}

pub fn collect_cpu_info_from_root(
    root: &Path,
    arch: &str,
    cpuset_override: Option<&str>,
) -> CpuInfo {
    let logical_fallback = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    let parsed = fs::read_to_string(root.join("proc/cpuinfo"))
        .map(|c| parse_proc_cpuinfo(&c, arch))
        .unwrap_or_else(|_| ParsedCpuinfo {
            model_name: format!("Host {arch} CPU (non-Linux dev environment)"),
            logical_cores: logical_fallback,
            initial_freq_mhz: None,
            aes: false,
            virt: false,
            avx2: false,
            avx512: false,
            neon: arch == "aarch64",
            sve: false,
            crc32: false,
        });

    let logical_cores = if parsed.logical_cores > 0 {
        parsed.logical_cores
    } else {
        logical_fallback
    };

    let proc_allowed = fs::read_to_string(root.join("proc/self/status"))
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("Cpus_allowed_list:").map(parse_id_list))
        })
        .filter(|cpus| !cpus.is_empty());
    let allowed_cpus = match root == Path::new("/") {
        true => crate::affinity::current_affinity_cpus().or(proc_allowed),
        false => proc_allowed,
    };
    let cpuset = cpuset_override.map(parse_id_list).filter(|cpus| !cpus.is_empty());
    let available_cpus = match (allowed_cpus, cpuset) {
        (Some(allowed), Some(cpuset)) => {
            let intersection: Vec<_> = allowed.iter().copied()
                .filter(|cpu| cpuset.binary_search(cpu).is_ok()).collect();
            // An empty intersection can mean a cgroup migration between reads.
            if intersection.is_empty() { allowed } else { intersection }
        }
        (Some(cpus), None) | (None, Some(cpus)) => cpus,
        (None, None) => fs::read_to_string(root.join("sys/devices/system/cpu/online"))
            .ok().map(|text| parse_id_list(&text)).filter(|cpus| !cpus.is_empty())
            .unwrap_or_else(|| (0..logical_cores).collect()),
    };
    let topology = topology_from_root(root, &available_cpus);
    let physical_cores = topology.physical_cores.value();

    let first_cpu = available_cpus.first().copied().unwrap_or(0);
    let cpufreq_base = root.join(format!("sys/devices/system/cpu/cpu{first_cpu}/cpufreq"));
    let max_freq_mhz = fs::read_to_string(cpufreq_base.join("cpuinfo_max_freq"))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|khz| (khz / 1000) as u32);

    let scaling_governor = fs::read_to_string(cpufreq_base.join("scaling_governor"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string());

    let numa_nodes = fs::read_to_string(root.join("sys/devices/system/node/online"))
        .ok()
        .map(|s| parse_id_list(&s).into_iter().map(|n| n as u32).collect::<Vec<_>>())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| vec![0]);

    let (mitigations_summary, mitigations_hash, mitigations) =
        compute_mitigations_info(&root.join("sys/devices/system/cpu/vulnerabilities"));

    CpuInfo {
        model_name: parsed.model_name,
        logical_cores,
        available_cpus,
        physical_cores,
        topology: Some(topology),
        max_freq_mhz,
        initial_freq_mhz: parsed.initial_freq_mhz,
        scaling_governor,
        aes_supported: parsed.aes,
        virt_extensions: parsed.virt,
        avx2_supported: parsed.avx2,
        avx512_supported: parsed.avx512,
        neon_supported: parsed.neon,
        sve_supported: parsed.sve,
        crc32_supported: parsed.crc32,
        numa_nodes,
        mitigations_summary,
        mitigations_hash,
        mitigations,
    }
}

fn topology_from_root(root: &Path, cpus: &[usize]) -> CpuTopology {
    let mut cores = BTreeSet::new();
    let read_id = |dir: &Path, file: &str| match fs::read_to_string(dir.join(file)) {
        Ok(value) => value.trim().parse::<i32>().ok().filter(|id| *id >= 0)
            .map_or(Metric::Unavailable(UnavailReason::InvalidData), Metric::Measured),
        Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => Metric::PermissionDenied,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Metric::Unavailable(UnavailReason::KernelUnexposed),
        Err(_) => Metric::Unavailable(UnavailReason::ReadFailed),
    };
    let physical_cores = cpus.iter().try_for_each(|cpu| {
        let path = root.join(format!("sys/devices/system/cpu/cpu{cpu}/topology"));
        match read_id(&path, "physical_package_id").and_then(|pkg| read_id(&path, "core_id").map(|core| (pkg, core))) {
            Metric::Measured(core) => { cores.insert(core); Ok(()) }
            Metric::Unavailable(reason) => Err(Metric::Unavailable(reason)),
            Metric::PermissionDenied => Err(Metric::PermissionDenied),
        }
    }).map_or_else(|reason| reason, |()| Metric::Measured(cores.len()));
    CpuTopology {
        logical_cpus: cpus.len(),
        physical_cores,
        smt_active: physical_cores.map(|physical| physical < cpus.len()),
        perf_levels: Vec::new(),
    }
}

pub fn summarize_mitigations(records: &[(String, String)]) -> String {
    if records.is_empty() {
        return "unavailable".to_string();
    }
    let mut mitigated = 0usize;
    let mut not_affected = 0usize;
    let mut vulnerable: Vec<&str> = Vec::new();
    for (name, val) in records {
        let lower = val.to_ascii_lowercase();
        if lower.starts_with("not affected") {
            not_affected += 1;
        } else if lower.starts_with("vulnerable") {
            vulnerable.push(name.as_str());
        } else {
            mitigated += 1;
        }
    }
    if vulnerable.is_empty() {
        format!("{mitigated} mitigated, 0 vuln ({not_affected} n/a)")
    } else {
        let preview: Vec<&str> = vulnerable.iter().copied().take(3).collect();
        let suffix = if vulnerable.len() > 3 { ", ..." } else { "" };
        format!(
            "{mitigated} mitigated, {} vuln [{}{suffix}]",
            vulnerable.len(),
            preview.join(", ")
        )
    }
}

fn compute_mitigations_info(dir: &Path) -> (String, String, Vec<(String, String)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return ("unavailable".to_string(), "unavailable".to_string(), Vec::new());
    };
    let mut records: Vec<(String, String)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Ok(val) = fs::read_to_string(entry.path()) {
            records.push((name, val.trim().to_string()));
        }
    }
    if records.is_empty() {
        return ("unavailable".to_string(), "unavailable".to_string(), Vec::new());
    }
    records.sort_by(|a, b| a.0.cmp(&b.0));
    let summary = summarize_mitigations(&records);
    let mut joined = String::new();
    for (k, v) in &records {
        joined.push_str(k);
        joined.push('=');
        joined.push_str(v);
        joined.push('\n');
    }
    let full = sha256_bytes(joined.as_bytes());
    (summary, format!("sha256:{}", &full[..12]), records)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format_cpuset_roundtrip() {
        let ids = parse_id_list("0-3, 6, 8-9\n");
        assert_eq!(ids, vec![0, 1, 2, 3, 6, 8, 9]);
        assert_eq!(format_id_list(&ids), "0-3,6,8-9");
    }

    #[test]
    fn parse_x86_and_riscv_cpuinfo() {
        let x86 = "processor\t: 0\nmodel name\t: AMD EPYC 9654\ncpu MHz\t: 2400.125\nflags\t\t: fpu aes avx2 avx512f svm\n";
        let p = parse_proc_cpuinfo(x86, "x86_64");
        assert_eq!(p.model_name, "AMD EPYC 9654");
        assert_eq!(p.logical_cores, 1);
        assert_eq!(p.initial_freq_mhz, Some(2400));
        assert!(p.aes && p.virt && p.avx2 && p.avx512);

        let rv = "processor\t: 0\nisa\t\t: rv64imafdch_zkn_zba\nuarch\t\t: sifive,u74-mc\n";
        let pr = parse_proc_cpuinfo(rv, "riscv64");
        assert!(pr.aes && pr.virt);
        assert_eq!(pr.initial_freq_mhz, None);
        assert!(pr.model_name.contains("sifive,u74-mc"));
    }

    #[test]
    fn identifies_neoverse_v3_and_n3_from_cpuinfo() {
        for (arch, implementer, part, expected) in [
            ("aarch64", "0x41", "0xd84", "ARM Neoverse V3"),
            ("arm64", "0x41", "0xd8e", "ARM Neoverse N3"),
            ("aarch64", "0xc0", "0xd84", "ARM64 (0xc0:0xd84)"),
        ] {
            let cpuinfo = format!("processor : 0\nCPU implementer : {implementer}\nCPU part : {part}\n");
            assert_eq!(parse_proc_cpuinfo(&cpuinfo, arch).model_name, expected);
        }
    }

    #[test]
    fn parses_arm64_midr_model_and_features() {
        let arm_cpuinfo = "processor\t: 0
BogoMIPS\t: 200.00
Features\t: fp asimd evtstrm aes pmull sha1 sha2 crc32 sve
CPU implementer\t: 0x41
CPU architecture: 8
CPU variant\t: 0x0
CPU part\t: 0xd49
CPU revision\t: 0
";
        let parsed = parse_proc_cpuinfo(arm_cpuinfo, "aarch64");
        assert_eq!(parsed.model_name, "ARM Neoverse N2 (Hetzner CAX / Cobalt)");
        assert!(parsed.aes);
        assert!(parsed.neon);
        assert!(parsed.sve);
        assert!(parsed.crc32);
        assert!(!parsed.avx2);
    }
}
