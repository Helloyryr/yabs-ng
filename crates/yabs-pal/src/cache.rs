use crate::cpu::parse_id_list;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use yabs_core::bench_model::CacheGeometry;

#[derive(Default)]
struct CpuCache {
    pub geometry: CacheGeometry,
    pub shared_cpus: Vec<usize>,
}

pub fn cache_geometry(cpu: usize) -> CacheGeometry {
    if cfg!(target_os = "linux") {
        read_cpu_cache(Path::new("/"), cpu).geometry
    } else {
        CacheGeometry::default()
    }
}

pub fn latency_cache_geometry(cpu: Option<usize>) -> CacheGeometry {
    #[cfg(target_os = "macos")]
    if let Some((geometry, _)) = crate::darwin_cache::visible_cache_layout() {
        return geometry;
    }
    cpu.map(cache_geometry).unwrap_or_default()
}

fn read_cpu_cache(root: &Path, cpu: usize) -> CpuCache {
    let path = root.join(format!("sys/devices/system/cpu/cpu{cpu}/cache"));
    let mut cache = CpuCache::default();
    let Ok(entries) = fs::read_dir(path) else {
        return cache;
    };
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with("index") {
            continue;
        }
        let dir = entry.path();
        let kind = fs::read_to_string(dir.join("type")).unwrap_or_default();
        if !matches!(kind.trim(), "Data" | "Unified") {
            continue;
        }
        let level = fs::read_to_string(dir.join("level"))
            .ok()
            .and_then(|value| value.trim().parse::<u8>().ok());
        let size = fs::read_to_string(dir.join("size"))
            .ok()
            .and_then(|value| parse_cache_size(&value));
        let (Some(level), Some(bytes)) = (level, size) else {
            continue;
        };
        if level == 1 {
            cache.geometry.l1d_bytes = cache.geometry.l1d_bytes.max(Some(bytes));
        }
        if level == 2 {
            cache.geometry.l2_bytes = cache.geometry.l2_bytes.max(Some(bytes));
        }
        if cache.geometry.llc_level.map_or(true, |old| level > old)
            || (cache.geometry.llc_level == Some(level) && cache.geometry.llc_bytes < Some(bytes))
        {
            cache.geometry.llc_level = Some(level);
            cache.geometry.llc_bytes = Some(bytes);
            cache.shared_cpus = fs::read_to_string(dir.join("shared_cpu_list"))
                .map(|value| parse_id_list(&value))
                .unwrap_or_default();
        }
    }
    cache
}

pub struct BandwidthCachePlan {
    pub llc_bytes: u64,
    pub target_array_bytes: u64,
}

pub fn bandwidth_cache_plan(
    cpus: &[usize],
    threads: usize,
    pinned: bool,
) -> Option<BandwidthCachePlan> {
    #[cfg(target_os = "macos")]
    if let Some((_, domains)) = crate::darwin_cache::visible_cache_layout() {
        return plan_for_cache_domains(domains, threads, false);
    }
    if !cfg!(target_os = "linux") {
        return None;
    }
    let root = Path::new("/");
    if cpus.len() == 1 {
        let bytes = read_cpu_cache(root, cpus[0]).geometry.llc_bytes?;
        return plan_for_cache_domains([(bytes, 1)], threads, false);
    }
    let mut domains = BTreeMap::<Vec<usize>, (u64, usize)>::new();
    for &cpu in cpus {
        // The full shared mask identifies a cache, even when task affinity is sparse.
        if let Some((_, (_, workers))) = domains
            .iter_mut()
            .find(|(mask, _)| mask.binary_search(&cpu).is_ok())
        {
            *workers += 1;
            continue;
        }
        let cache = read_cpu_cache(root, cpu);
        if cache.shared_cpus.binary_search(&cpu).is_err() {
            return None;
        }
        domains.insert(cache.shared_cpus, (cache.geometry.llc_bytes?, 1));
    }
    plan_for_cache_domains(domains.into_values(), threads, pinned)
}

fn plan_for_cache_domains(
    domains: impl IntoIterator<Item = (u64, usize)>,
    threads: usize,
    pinned: bool,
) -> Option<BandwidthCachePlan> {
    let mut domains = domains.into_iter().peekable();
    let first = domains.next()?;
    let multiple_domains = domains.peek().is_some();
    let mut plan = BandwidthCachePlan {
        llc_bytes: 0,
        target_array_bytes: 0,
    };
    for (bytes, workers) in std::iter::once(first).chain(domains) {
        let workers = if pinned {
            workers
        } else if multiple_domains {
            1
        } else {
            threads
        };
        // An unbound worker can be the only worker accessing a given LLC.
        // With pinned workers, each domain must have enough data of its own.
        let target = bytes
            .saturating_mul(2)
            .div_ceil(workers as u64)
            .saturating_mul(threads as u64);
        plan.llc_bytes = plan.llc_bytes.checked_add(bytes)?;
        plan.target_array_bytes = plan.target_array_bytes.max(target);
    }
    Some(plan)
}

fn parse_cache_size(raw: &str) -> Option<u64> {
    let s = raw.trim();
    let (number, factor) = match s.as_bytes().last()? {
        b'K' | b'k' => (&s[..s.len() - 1], 1 << 10),
        b'M' | b'm' => (&s[..s.len() - 1], 1 << 20),
        b'G' | b'g' => (&s[..s.len() - 1], 1 << 30),
        _ => (s, 1),
    };
    number
        .trim()
        .parse::<u64>()
        .ok()?
        .checked_mul(factor)
        .filter(|&size| size > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sizes_and_rejects_unusable_values() {
        assert_eq!(parse_cache_size("32K\n"), Some(32 * 1024));
        assert_eq!(parse_cache_size("25600K"), Some(25600 * 1024));
        assert_eq!(parse_cache_size("0"), None);
        assert_eq!(parse_cache_size("9999999999999999G"), None);
    }

    #[test]
    fn bandwidth_working_sets_account_for_the_busiest_cache_per_worker() {
        let mib = 1 << 20;
        let plan = plan_for_cache_domains([(96 * mib, 1), (32 * mib, 3)], 4, true).unwrap();
        assert_eq!(plan.llc_bytes, 128 * mib);
        assert_eq!(plan.target_array_bytes, 768 * mib);

        let unbound = plan_for_cache_domains([(32 * mib, 2), (32 * mib, 2)], 4, false).unwrap();
        assert_eq!(unbound.target_array_bytes, 256 * mib);

        let single_llc = plan_for_cache_domains([(32 * mib, 8)], 4, false).unwrap();
        assert_eq!(single_llc.target_array_bytes, 64 * mib);
    }
}
