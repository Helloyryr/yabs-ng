use crate::darwin::sysctl_u64;
use std::ffi::CString;
use yabs_core::bench_model::CacheGeometry;

#[derive(Clone, Copy)]
struct PerfLevelCache {
    l1d_bytes: Option<u64>,
    l2_bytes: Option<u64>,
    l3_bytes: Option<u64>,
    cpus_per_l2: Option<u64>,
    cpus_per_l3: Option<u64>,
    cpus: u64,
}

pub(crate) fn visible_cache_layout() -> Option<(CacheGeometry, Vec<(u64, usize)>)> {
    let count = sysctl_u64(c"hw.nperflevels")
        .value()
        .unwrap_or(1)
        .clamp(1, 8);
    let read = |level, name| {
        let key = CString::new(format!("hw.perflevel{level}.{name}")).ok()?;
        sysctl_u64(&key).value().filter(|&value| value > 0)
    };
    let global = |key| sysctl_u64(key).value().filter(|&value| value > 0);
    let levels: Option<Vec<_>> = (0..count)
        .map(|level| {
            let fallback = |per_level, system_wide| {
                read(level, per_level)
                    .or_else(|| (level + 1 == count).then(|| global(system_wide)).flatten())
            };
            Some(PerfLevelCache {
                l1d_bytes: fallback("l1dcachesize", c"hw.l1dcachesize"),
                l2_bytes: fallback("l2cachesize", c"hw.l2cachesize"),
                l3_bytes: fallback("l3cachesize", c"hw.l3cachesize"),
                cpus_per_l2: read(level, "cpusperl2"),
                cpus_per_l3: read(level, "cpusperl3"),
                cpus: fallback("physicalcpu", c"hw.physicalcpu")?,
            })
        })
        .collect();
    cache_layout(&levels?)
}

fn cache_layout(levels: &[PerfLevelCache]) -> Option<(CacheGeometry, Vec<(u64, usize)>)> {
    let mut domains = Vec::new();
    let mut geometry = CacheGeometry::default();
    for level in levels {
        let (size, sharing, rank) = if let Some(l3) = level.l3_bytes {
            (l3, level.cpus_per_l3, 3)
        } else {
            (level.l2_bytes?, level.cpus_per_l2, 2)
        };
        // Unknown sharing is modeled as private, conservatively raising the
        // working-set target rather than assuming one cache for the system.
        let sharing = sharing.unwrap_or(1).min(level.cpus).max(1);
        let groups = level.cpus.div_ceil(sharing);
        let mut remaining = level.cpus;
        for _ in 0..groups {
            let active = sharing.min(remaining);
            domains.push((size, usize::try_from(active).ok()?));
            remaining -= active;
        }
        if geometry.llc_bytes.is_none_or(|old| size > old) {
            geometry = CacheGeometry {
                l1d_bytes: level.l1d_bytes,
                l2_bytes: level.l2_bytes,
                llc_bytes: Some(size),
                llc_level: Some(rank),
            };
        }
    }
    (!domains.is_empty()).then_some((geometry, domains))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn m4_layout_counts_shared_cache_per_cluster() {
        let mib = 1 << 20;
        let p_cluster = PerfLevelCache {
            l1d_bytes: Some(128 << 10),
            l2_bytes: Some(16 * mib),
            l3_bytes: None,
            cpus_per_l2: Some(4),
            cpus_per_l3: None,
            cpus: 8,
        };
        let e_cluster = PerfLevelCache {
            l2_bytes: Some(4 * mib),
            cpus: 4,
            ..p_cluster
        };
        let (geometry, domains) = cache_layout(&[p_cluster, e_cluster]).unwrap();
        assert_eq!(geometry.llc_bytes, Some(16 * mib));
        assert_eq!(geometry.llc_level, Some(2));
        assert_eq!(domains, vec![(16 * mib, 4), (16 * mib, 4), (4 * mib, 4)]);
    }
}
