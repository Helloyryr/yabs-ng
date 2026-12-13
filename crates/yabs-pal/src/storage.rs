use std::collections::HashSet;
use std::ffi::CString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use yabs_core::model::StorageInfo;

const LOCAL_FS_TYPES: &[&str] = &[
    "simfs", "ext2", "ext3", "ext4", "btrfs", "xfs", "vfat", "exfat", "ntfs", "zfs",
];

// Linux statfs.f_type 魔数（统一用 u64 避免不同 musl 架构下 i64/u64 符号差异）
const TMPFS_MAGIC: u64 = 0x0102_1994;
const RAMFS_MAGIC: u64 = 0x8584_58f6;
const NFS_SUPER_MAGIC: u64 = 0x0000_6969;
const CIFS_MAGIC_NUMBER: u64 = 0xff53_4d42;
const SMB2_MAGIC_NUMBER: u64 = 0xfe53_4d42;
const MIB: u64 = 1024 * 1024;
const MIN_TEST_MIB: u64 = 32;

#[derive(Debug, Clone, Copy, Default)]
pub struct DiskSpace {
    pub total_bytes: u64,
    pub available_bytes: u64,
}

impl DiskSpace {
    pub fn at(path: &Path) -> io::Result<Self> {
        let (total_bytes, available_bytes) = statvfs_bytes(&path.to_string_lossy())
            .ok_or_else(|| io::Error::other("cannot read filesystem capacity"))?;
        Ok(Self { total_bytes, available_bytes })
    }

    pub fn reserve(self) -> u64 {
        if self.total_bytes > 0 && self.total_bytes < 1024 * MIB {
            (128 * MIB).max(self.total_bytes.div_ceil(5))
        } else {
            512 * MIB
        }
    }

    pub fn safe_mib(self) -> u64 {
        self.available_bytes.saturating_sub(self.reserve()).min(self.available_bytes / 2) / MIB
    }

    pub fn workload_mib(self, buffered: bool) -> u64 {
        let safe = self.safe_mib();
        // Buffered tmpfs never opens a ring or needs a second inode.
        if buffered || safe < MIN_TEST_MIB {
            return safe;
        }
        // A closed io_uring can still hold an unlinked file during cancellation.
        // Leave room for its replacement as well as the filesystem reserve.
        safe.min((self.available_bytes.saturating_sub(self.reserve()) / (2 * MIB)).max(MIN_TEST_MIB))
    }

    pub fn skip_reason(self) -> Option<String> {
        (self.safe_mib() < MIN_TEST_MIB).then(|| format!(
            "insufficient free disk space ({:.1} MiB avail; preserving {:.1} MiB safety headroom)",
            self.available_bytes as f64 / MIB as f64, self.reserve() as f64 / MIB as f64,
        ))
    }
}

/// 识别不适合做真实磁盘基准的内存盘或网络文件系统魔数
pub fn classify_non_local_fs_magic(magic: u64) -> Option<&'static str> {
    match magic {
        TMPFS_MAGIC => Some("tmpfs (in-memory)"),
        RAMFS_MAGIC => Some("ramfs (in-memory)"),
        NFS_SUPER_MAGIC => Some("NFS (network)"),
        CIFS_MAGIC_NUMBER | SMB2_MAGIC_NUMBER => Some("CIFS/SMB (network)"),
        _ => None,
    }
}

#[cfg(target_os = "linux")]
pub fn detect_non_local_fs(path: &Path) -> Option<&'static str> {
    let cpath = CString::new(path.to_string_lossy().as_bytes()).ok()?;
    // SAFETY: statfs struct is zero-initialized and filled by Linux statfs(2)
    unsafe {
        let mut st: libc::statfs = std::mem::zeroed();
        if libc::statfs(cpath.as_ptr(), &mut st) != 0 {
            return None;
        }
        classify_non_local_fs_magic(st.f_type as u64)
    }
}

#[cfg(target_os = "macos")]
pub fn detect_non_local_fs(path: &Path) -> Option<&'static str> {
    let (name, flags) = macos_mount_info(path)?;
    match name.as_str() {
        "nfs" => Some("NFS (network)"),
        "smbfs" => Some("SMB (network)"),
        "webdav" | "afpfs" => Some("network filesystem"),
        _ if flags & libc::MNT_LOCAL as u32 == 0 => Some("nonlocal filesystem"),
        _ => None,
    }
}

#[cfg(target_os = "macos")]
fn macos_mount_info(path: &Path) -> Option<(String, u32)> {
    use std::ffi::CStr;
    use std::os::unix::ffi::OsStrExt;
    let path = CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: statfs fills a writable POD struct for this NUL-terminated path.
    let mut stats: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(path.as_ptr(), &mut stats) } != 0 {
        return None;
    }
    // SAFETY: the fixed array is fully initialized. Bounded slicing handles a missing NUL.
    let name = unsafe { std::slice::from_raw_parts(stats.f_fstypename.as_ptr().cast(), stats.f_fstypename.len()) };
    let name = CStr::from_bytes_until_nul(name).ok()?.to_str().ok()?.to_owned();
    Some((name, stats.f_flags))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn detect_non_local_fs(_path: &Path) -> Option<&'static str> {
    None
}

pub fn is_tmpfs(path: &Path) -> bool {
    detect_non_local_fs(path) == Some("tmpfs (in-memory)")
}

fn writable_dir(dir: &Path) -> io::Result<()> {
    if !fs::metadata(dir)?.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotADirectory, "expected a directory"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let path = CString::new(dir.as_os_str().as_bytes())?;
        // SAFETY: access reads a valid C path and does not create a probe file.
        if unsafe { libc::access(path.as_ptr(), libc::W_OK | libc::X_OK) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

/// Honor an explicit directory or find the first local one with safe headroom.
/// Keep the first low-space candidate if none can fit the minimum workload.
pub fn select_disk_workdir(explicit: Option<&Path>, cwd: &Path) -> io::Result<(PathBuf, DiskSpace)> {
    if let Some(dir) = explicit {
        writable_dir(dir)?;
        return Ok((dir.to_owned(), DiskSpace::at(dir)?));
    }
    let candidates = std::env::var_os("TMPDIR").filter(|s| !s.is_empty()).map(PathBuf::from)
        .into_iter().chain([PathBuf::from("/tmp"), PathBuf::from("/var/tmp"), cwd.to_owned()]);
    let mut low_space = None;
    for dir in candidates {
        if detect_non_local_fs(&dir).is_none() && writable_dir(&dir).is_ok() {
            if let Ok(space) = DiskSpace::at(&dir) {
                if space.skip_reason().is_none() {
                    return Ok((dir, space));
                }
                low_space.get_or_insert((dir, space));
            }
        }
    }
    low_space.ok_or_else(|| io::Error::new(io::ErrorKind::PermissionDenied, "no writable local disk directory was found"))
}

/// 解码 /proc/mounts 中的八进制转义（例如 "\040" -> 空格）
pub fn unescape_mount_path(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 3 < bytes.len() {
            let slice = &raw[i + 1..i + 4];
            if slice.bytes().all(|b| (b'0'..=b'7').contains(&b)) {
                if let Ok(val) = u8::from_str_radix(slice, 8) {
                    out.push(val);
                    i += 4;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// 提取本地挂载点列表并按源设备去重，防止 Btrfs subvolume / bind mount 重复计量，且绝不触碰 NFS/CIFS
pub fn extract_unique_local_mounts(proc_mounts: &str) -> Vec<(String, String)> {
    let mut seen_sources = HashSet::new();
    let mut mounts = Vec::new();
    for line in proc_mounts.lines() {
        let mut fields = line.split_whitespace();
        let (Some(src), Some(mnt), Some(fstype)) = (fields.next(), fields.next(), fields.next()) else {
            continue;
        };
        if LOCAL_FS_TYPES.contains(&fstype) && seen_sources.insert(src.to_string()) {
            mounts.push((src.to_string(), unescape_mount_path(mnt)));
        }
    }
    mounts
}

fn mount_type<'a>(path: &Path, mounts: &'a str) -> Option<&'a str> {
    mounts.lines().filter_map(|line| {
        let mut fields = line.split_whitespace().skip(1);
        let mount = PathBuf::from(unescape_mount_path(fields.next()?));
        let name = fields.next()?;
        path.starts_with(&mount).then(|| (mount.components().count(), name))
    }).max_by_key(|&(depth, _)| depth).map(|(_, name)| name)
}

#[cfg(unix)]
pub fn statvfs_bytes(path: &str) -> Option<(u64, u64)> {
    let cpath = CString::new(path).ok()?;
    // SAFETY: statvfs struct is zero-initialized and populated by libc::statvfs
    unsafe {
        let mut st: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(cpath.as_ptr(), &mut st) != 0 {
            return None;
        }
        let unit = if st.f_frsize > 0 {
            st.f_frsize as u64
        } else {
            st.f_bsize as u64
        };
        let total = (st.f_blocks as u64).saturating_mul(unit);
        let avail = (st.f_bavail as u64).saturating_mul(unit);
        Some((total, avail))
    }
}

#[cfg(not(unix))]
pub fn statvfs_bytes(_path: &str) -> Option<(u64, u64)> {
    None
}

pub fn collect_storage_info(workdir: &Path) -> StorageInfo {
    let workdir_str = workdir.to_string_lossy();
    let capacity = statvfs_bytes(&workdir_str);
    let (workdir_bytes, workdir_avail_bytes) = capacity.unwrap_or_default();
    let workdir_total_bytes = capacity.map(|(total, _)| total);

    if !cfg!(target_os = "linux") {
        #[cfg(target_os = "macos")]
        let workdir_fs_type = macos_mount_info(workdir).map(|(name, _)| name);
        #[cfg(not(target_os = "macos"))]
        let workdir_fs_type = None;
        return StorageInfo {
            total_local_disk_bytes: if detect_non_local_fs(workdir).is_none() { workdir_bytes } else { 0 },
            workdir_total_bytes,
            workdir_avail_bytes,
            workdir_fs_type,
            zfs_detected: false,
            zfs_recommended_min_gb: None,
        };
    }
    let mounts = fs::read_to_string("/proc/mounts");
    let total_local_disk_bytes = mounts.as_ref()
        .map(|content| {
            extract_unique_local_mounts(content)
                .into_iter()
                .filter_map(|(_, mnt)| statvfs_bytes(&mnt).map(|(total, _)| total))
                .sum()
        })
        .unwrap_or(workdir_bytes);
    let workdir_fs_type = mounts.ok().and_then(|mounts| {
        mount_type(&workdir.canonicalize().ok()?, &mounts).map(str::to_owned)
    });

    let zfs_recommended_min_gb = fs::read_to_string("/sys/module/zfs/parameters/spa_asize_inflation")
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|inflation| inflation.saturating_mul(2));

    StorageInfo {
        total_local_disk_bytes,
        workdir_total_bytes,
        workdir_avail_bytes,
        workdir_fs_type,
        zfs_detected: zfs_recommended_min_gb.is_some(),
        zfs_recommended_min_gb,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_filesystems_reserve_at_least_128_mib_and_one_fifth() {
        let space = |total_mib, available_mib| DiskSpace {
            total_bytes: total_mib * MIB,
            available_bytes: available_mib * MIB,
        };
        assert_eq!(space(300, 300).safe_mib(), 150);
        assert!(space(300, 140).skip_reason().is_some());
        assert_eq!(space(640, 640).safe_mib(), 320);
        assert_eq!(space(640, 640).workload_mib(true), 320);
        assert_eq!(space(640, 640).workload_mib(false), 256);
        assert_eq!(space(900, 400).reserve(), 180 * MIB);
        assert_eq!(space(1024, 1024).reserve(), 512 * MIB);
    }

    #[test]
    fn tight_space_leaves_a_replacement_file_without_touching_the_reserve() {
        let space = |available_mib| DiskSpace {
            total_bytes: 20 * 1024 * MIB,
            available_bytes: available_mib * MIB,
        };
        assert_eq!(space(1535).workload_mib(false), 511);
        assert_eq!(space(1536).workload_mib(false), 512);
        assert_eq!(space(560).workload_mib(false), 32);
        assert!(space(543).skip_reason().is_some());
    }

    #[test]
    fn mount_unescape_and_dedup() {
        assert_eq!(unescape_mount_path("/mnt/my\\040disk"), "/mnt/my disk");
        let sample = "\
/dev/vda1 / ext4 rw 0 0
/dev/vda1 /var/lib/docker ext4 rw 0 0
10.0.0.1:/export /mnt/nfs nfs4 rw 0 0
/dev/nvme0n1p1 /data\\040vol xfs rw 0 0
";
        let parsed = extract_unique_local_mounts(sample);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].1, "/");
        assert_eq!(parsed[1].1, "/data vol");
    }

    #[test]
    fn workdir_filesystem_matches_the_longest_mount_path() {
        let mounts = "overlay / overlay rw 0 0\n/dev/a /data xfs rw 0 0\n/dev/b /data/my\\040disk ext4 rw 0 0\n";
        assert_eq!(mount_type(Path::new("/data/my disk/work"), mounts), Some("ext4"));
        assert_eq!(mount_type(Path::new("/data/my disks"), mounts), Some("xfs"));
        assert_eq!(mount_type(Path::new("/database"), mounts), Some("overlay"));
    }

    #[test]
    fn classifies_tmpfs_ramfs_and_network_fs_magics() {
        assert_eq!(classify_non_local_fs_magic(TMPFS_MAGIC), Some("tmpfs (in-memory)"));
        assert_eq!(classify_non_local_fs_magic(RAMFS_MAGIC), Some("ramfs (in-memory)"));
        assert_eq!(classify_non_local_fs_magic(NFS_SUPER_MAGIC), Some("NFS (network)"));
        assert_eq!(classify_non_local_fs_magic(0xef53), None); // ext4
    }
}
