use std::collections::HashSet;
use std::ffi::CString;
use std::fs;
use std::path::Path;
use yabs_core::model::StorageInfo;

const LOCAL_FS_TYPES: &[&str] = &[
    "simfs", "ext2", "ext3", "ext4", "btrfs", "xfs", "vfat", "exfat", "ntfs", "zfs",
];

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
    let workdir_avail_bytes = statvfs_bytes(&workdir_str).map(|(_, a)| a).unwrap_or(0);

    let total_local_disk_bytes = fs::read_to_string("/proc/mounts")
        .map(|content| {
            extract_unique_local_mounts(&content)
                .into_iter()
                .filter_map(|(_, mnt)| statvfs_bytes(&mnt).map(|(total, _)| total))
                .sum()
        })
        .unwrap_or_else(|_| statvfs_bytes(&workdir_str).map(|(t, _)| t).unwrap_or(0));

    let zfs_recommended_min_gb = fs::read_to_string("/sys/module/zfs/parameters/spa_asize_inflation")
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|inflation| inflation.saturating_mul(2));

    StorageInfo {
        total_local_disk_bytes,
        workdir_avail_bytes,
        zfs_detected: zfs_recommended_min_gb.is_some(),
        zfs_recommended_min_gb,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
