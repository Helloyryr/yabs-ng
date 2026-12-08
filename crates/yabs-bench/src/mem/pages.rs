use super::CacheLineNode;
use std::io;
use yabs_core::metric::{Metric, UnavailReason};

pub(super) fn page_size() -> usize {
    // SAFETY: sysconf takes a constant selector and has no pointer arguments.
    let size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    usize::try_from(size)
        .ok()
        .filter(|&size| size > 0)
        .unwrap_or(4096)
}

#[cfg(target_os = "linux")]
pub(super) struct RingStorage {
    nodes: std::ptr::NonNull<CacheLineNode>,
    count: usize,
    mapped_bytes: usize,
    pub advice: Metric<bool>,
}

#[cfg(target_os = "linux")]
impl RingStorage {
    pub fn allocate(bytes: usize, page: usize) -> io::Result<Self> {
        let mapped_bytes = bytes.div_ceil(page) * page;
        // SAFETY: an anonymous private mapping has no external owner and starts zeroed.
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                mapped_bytes,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
                -1,
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        let Some(nodes) = std::ptr::NonNull::new(ptr.cast::<CacheLineNode>()) else {
            // SAFETY: this address and length belong to the mapping just returned.
            unsafe { libc::munmap(ptr, mapped_bytes) };
            return Err(io::Error::other("anonymous mapping at the null address"));
        };
        let advice = if bytes < 2 * 1024 * 1024 {
            Metric::Unavailable(UnavailReason::NotApplicable)
        // SAFETY: ptr is page-aligned and mapped_bytes is the length of this mapping.
        } else if unsafe { libc::madvise(ptr, mapped_bytes, libc::MADV_HUGEPAGE) } == 0 {
            Metric::Measured(true)
        } else {
            match io::Error::last_os_error().raw_os_error() {
                Some(libc::EINVAL | libc::ENOSYS) => {
                    Metric::Unavailable(UnavailReason::KernelUnexposed)
                }
                Some(libc::EACCES | libc::EPERM) => Metric::PermissionDenied,
                _ => Metric::Measured(false),
            }
        };
        Ok(Self {
            nodes,
            count: bytes / std::mem::size_of::<CacheLineNode>(),
            mapped_bytes,
            advice,
        })
    }

    pub fn nodes_mut(&mut self) -> &mut [CacheLineNode] {
        // SAFETY: the mapping is suitably aligned, initialized with valid zeroed nodes,
        // and exclusively owned by self. The slice never exceeds the mapping.
        unsafe { std::slice::from_raw_parts_mut(self.nodes.as_ptr(), self.count) }
    }

    pub fn pmd_bytes(&self) -> Metric<u64> {
        use std::io::BufReader;
        let start = self.nodes.as_ptr() as usize;
        let file = match std::fs::File::open("/proc/self/smaps") {
            Ok(file) => file,
            Err(err) if err.kind() == io::ErrorKind::PermissionDenied => {
                return Metric::PermissionDenied
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                return Metric::Unavailable(UnavailReason::KernelUnexposed);
            }
            Err(_) => return Metric::Unavailable(UnavailReason::ReadFailed),
        };
        match smaps_pmd_bytes(BufReader::new(file), start, start + self.mapped_bytes) {
            Ok(Some(bytes)) => Metric::Measured(bytes),
            Ok(None) => Metric::Unavailable(UnavailReason::KernelUnexposed),
            Err(_) => Metric::Unavailable(UnavailReason::ReadFailed),
        }
    }
}

#[cfg(target_os = "linux")]
impl Drop for RingStorage {
    fn drop(&mut self) {
        // SAFETY: self owns the complete mapping and no slice outlives self.
        unsafe { libc::munmap(self.nodes.as_ptr().cast(), self.mapped_bytes) };
    }
}

#[cfg(any(target_os = "linux", test))]
fn smaps_pmd_bytes(reader: impl io::BufRead, start: usize, end: usize) -> io::Result<Option<u64>> {
    let mut matching = false;
    for line in reader.lines() {
        let line = line?;
        if let Some((lo, hi)) = line
            .split_whitespace()
            .next()
            .and_then(|range| range.split_once('-'))
        {
            if let (Ok(lo), Ok(hi)) = (usize::from_str_radix(lo, 16), usize::from_str_radix(hi, 16))
            {
                if matching || lo > start {
                    break;
                }
                // Never attribute a merged VMA's huge pages to this workload.
                matching = lo == start && hi == end;
            }
        } else if matching {
            if let Some(raw) = line.strip_prefix("AnonHugePages:") {
                return Ok(raw
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse::<u64>().ok())
                    .and_then(|kb| kb.checked_mul(1024)));
            }
        }
    }
    Ok(None)
}

#[cfg(not(target_os = "linux"))]
pub(super) struct RingStorage {
    nodes: Vec<CacheLineNode>,
    pub advice: Metric<bool>,
}

#[cfg(not(target_os = "linux"))]
impl RingStorage {
    pub fn allocate(bytes: usize, _page: usize) -> io::Result<Self> {
        let count = bytes / std::mem::size_of::<CacheLineNode>();
        let mut nodes = Vec::new();
        nodes.try_reserve_exact(count).map_err(io::Error::other)?;
        nodes.resize(count, CacheLineNode::default());
        Ok(Self {
            nodes,
            advice: Metric::Unavailable(UnavailReason::UnsupportedPlatform),
        })
    }

    pub fn nodes_mut(&mut self) -> &mut [CacheLineNode] {
        &mut self.nodes
    }

    pub fn pmd_bytes(&self) -> Metric<u64> {
        Metric::Unavailable(UnavailReason::UnsupportedPlatform)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_only_the_exact_mapping_and_preserves_measured_zero() {
        let data = b"1000-2000 rw-p 0000 00:00 0\nAnonHugePages: 0 kB\n2000-210000 rw-p 0000 00:00 0\nAnonHugePages: 2048 kB\n";
        assert_eq!(smaps_pmd_bytes(&data[..], 0x1000, 0x2000).unwrap(), Some(0));
        assert_eq!(
            smaps_pmd_bytes(&data[..], 0x2000, 0x210000).unwrap(),
            Some(2 << 20)
        );
        assert_eq!(smaps_pmd_bytes(&data[..], 0x3000, 0x210000).unwrap(), None);
    }
}
