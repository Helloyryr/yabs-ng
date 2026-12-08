use std::io;
use std::ptr::NonNull;
use yabs_core::metric::{Metric, UnavailReason};

pub fn page_size() -> usize {
    // SAFETY: sysconf takes a constant selector and has no pointer arguments.
    let size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    usize::try_from(size)
        .ok()
        .filter(|&size| size > 0)
        .unwrap_or(4096)
}

/// Exclusively owned, page-aligned, zero-initialized anonymous memory.
pub struct AnonymousPages {
    start: NonNull<u8>,
    mapped_bytes: usize,
    pub advice: Metric<bool>,
}

impl AnonymousPages {
    pub fn allocate(bytes: usize) -> io::Result<Self> {
        let page = page_size();
        let mapped_bytes = bytes
            .div_ceil(page)
            .checked_mul(page)
            .filter(|&len| len != 0 && len <= isize::MAX as usize)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid mapping length"))?;
        // SAFETY: the private anonymous mapping is exclusively owned.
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
        let Some(start) = NonNull::new(ptr.cast::<u8>()) else {
            // SAFETY: this address and length belong to the mapping just returned.
            unsafe { libc::munmap(ptr, mapped_bytes) };
            return Err(io::Error::other("anonymous mapping at the null address"));
        };
        Ok(Self {
            start,
            mapped_bytes,
            advice: advise_huge_pages(start, mapped_bytes),
        })
    }

    pub fn as_mut_bytes(&mut self) -> &mut [u8] {
        // SAFETY: self owns this readable, initialized mapping and this borrow is exclusive.
        unsafe { std::slice::from_raw_parts_mut(self.start.as_ptr(), self.mapped_bytes) }
    }

    #[cfg(target_os = "linux")]
    pub fn pmd_bytes(&self) -> Metric<u64> {
        use std::io::BufReader;
        let start = self.start.as_ptr() as usize;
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

    #[cfg(not(target_os = "linux"))]
    pub fn pmd_bytes(&self) -> Metric<u64> {
        Metric::Unavailable(UnavailReason::UnsupportedPlatform)
    }
}

impl Drop for AnonymousPages {
    fn drop(&mut self) {
        // SAFETY: self owns the complete mapping and no borrow can outlive self.
        unsafe { libc::munmap(self.start.as_ptr().cast(), self.mapped_bytes) };
    }
}

#[cfg(target_os = "linux")]
fn advise_huge_pages(start: NonNull<u8>, len: usize) -> Metric<bool> {
    if len < 2 * 1024 * 1024 {
        return Metric::Unavailable(UnavailReason::NotApplicable);
    }
    // SAFETY: start and len identify an anonymous mapping owned by the caller.
    if unsafe { libc::madvise(start.as_ptr().cast(), len, libc::MADV_HUGEPAGE) } == 0 {
        return Metric::Measured(true);
    }
    match io::Error::last_os_error().raw_os_error() {
        Some(libc::EINVAL | libc::ENOSYS) => Metric::Unavailable(UnavailReason::KernelUnexposed),
        Some(libc::EACCES | libc::EPERM) => Metric::PermissionDenied,
        _ => Metric::Measured(false),
    }
}

#[cfg(not(target_os = "linux"))]
fn advise_huge_pages(_: NonNull<u8>, _: usize) -> Metric<bool> {
    Metric::Unavailable(UnavailReason::UnsupportedPlatform)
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
