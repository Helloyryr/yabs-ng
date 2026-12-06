use crate::identity::sha256_bytes;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use yabs_core::model::CpuInfo;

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
    pub aes: bool,
    pub virt: bool,
    pub avx2: bool,
    pub avx512: bool,
}

/// 纯函数解析 /proc/cpuinfo，同时兼容 x86_64、ARM64 与 RISC-V
pub fn parse_proc_cpuinfo(content: &str, arch: &str) -> ParsedCpuinfo {
    let mut model = String::new();
    let mut uarch = String::new();
    let mut isa = String::new();
    let mut cores = 0usize;
    let mut aes = false;
    let mut virt = false;
    let mut avx2 = false;
    let mut avx512 = false;

    for line in content.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "processor" => cores += 1,
            "model name" | "Model" if model.is_empty() => model = val.to_string(),
            "uarch" if uarch.is_empty() => uarch = val.to_string(),
            "isa" if isa.is_empty() => isa = val.to_string(),
            "flags" | "Features" => {
                for flag in val.split_whitespace() {
                    match flag {
                        "aes" | "pmull" => aes = true,
                        "vmx" | "svm" => virt = true,
                        "avx2" => avx2 = true,
                        "avx512f" => avx512 = true,
                        _ => {}
                    }
                }
            }
            _ => {}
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
        aes,
        virt,
        avx2,
        avx512,
    }
}

pub fn collect_cpu_info(cpuset_override: Option<&str>) -> CpuInfo {
    let arch = std::env::consts::ARCH;
    let logical_fallback = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    let parsed = fs::read_to_string("/proc/cpuinfo")
        .map(|c| parse_proc_cpuinfo(&c, arch))
        .unwrap_or_else(|_| ParsedCpuinfo {
            model_name: format!("Host {arch} CPU (non-Linux dev environment)"),
            logical_cores: logical_fallback,
            aes: false,
            virt: false,
            avx2: false,
            avx512: false,
        });

    let logical_cores = if parsed.logical_cores > 0 {
        parsed.logical_cores
    } else {
        logical_fallback
    };

    let available_cpus = cpuset_override
        .map(parse_id_list)
        .filter(|v| !v.is_empty())
        .or_else(|| {
            fs::read_to_string("/sys/devices/system/cpu/online")
                .ok()
                .map(|s| parse_id_list(&s))
                .filter(|v| !v.is_empty())
        })
        .unwrap_or_else(|| (0..logical_cores).collect());

    let max_freq_mhz = fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq")
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|khz| (khz / 1000) as u32);

    let scaling_governor =
        fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "unknown".to_string());

    let numa_nodes = fs::read_to_string("/sys/devices/system/node/online")
        .ok()
        .map(|s| parse_id_list(&s).into_iter().map(|n| n as u32).collect::<Vec<_>>())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| vec![0]);

    let (mitigations_summary, mitigations_hash) = compute_mitigations_info(Path::new("/sys/devices/system/cpu/vulnerabilities"));

    CpuInfo {
        model_name: parsed.model_name,
        logical_cores,
        available_cpus,
        max_freq_mhz,
        scaling_governor,
        aes_supported: parsed.aes,
        virt_extensions: parsed.virt,
        avx2_supported: parsed.avx2,
        avx512_supported: parsed.avx512,
        numa_nodes,
        mitigations_summary,
        mitigations_hash,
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

fn compute_mitigations_info(dir: &Path) -> (String, String) {
    let Ok(entries) = fs::read_dir(dir) else {
        return ("unavailable".to_string(), "unavailable".to_string());
    };
    let mut records: Vec<(String, String)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Ok(val) = fs::read_to_string(entry.path()) {
            records.push((name, val.trim().to_string()));
        }
    }
    if records.is_empty() {
        return ("unavailable".to_string(), "unavailable".to_string());
    }
    records.sort_by(|a, b| a.0.cmp(&b.0));
    let summary = summarize_mitigations(&records);
    let mut joined = String::new();
    for (k, v) in records {
        joined.push_str(&k);
        joined.push('=');
        joined.push_str(&v);
        joined.push('\n');
    }
    let full = sha256_bytes(joined.as_bytes());
    (summary, format!("sha256:{}", &full[..12]))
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
        let x86 = "processor\t: 0\nmodel name\t: AMD EPYC 9654\nflags\t\t: fpu aes avx2 avx512f svm\n";
        let p = parse_proc_cpuinfo(x86, "x86_64");
        assert_eq!(p.model_name, "AMD EPYC 9654");
        assert_eq!(p.logical_cores, 1);
        assert!(p.aes && p.virt && p.avx2 && p.avx512);

        let rv = "processor\t: 0\nisa\t\t: rv64imafdch_zkn_zba\nuarch\t\t: sifive,u74-mc\n";
        let pr = parse_proc_cpuinfo(rv, "riscv64");
        assert!(pr.aes && pr.virt);
        assert!(pr.model_name.contains("sifive,u74-mc"));
    }
}
