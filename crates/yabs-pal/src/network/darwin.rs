use std::ffi::CStr;
use std::mem::size_of;
use std::ptr;

pub(super) fn default_interface(family: libc::c_int) -> Option<String> {
    let mut mib = [libc::CTL_NET, libc::PF_ROUTE, 0, family, libc::NET_RT_DUMP2, 0];
    let mut len = 0;
    // SAFETY: the MIB and size pointer are valid. A null buffer queries its size.
    let status = unsafe {
        libc::sysctl(mib.as_mut_ptr(), mib.len() as _, ptr::null_mut(), &mut len, ptr::null_mut(), 0)
    };
    if status != 0 || len == 0 || len > 8 * 1024 * 1024 {
        return None;
    }
    let mut routes = vec![0u8; len];
    // SAFETY: the buffer holds len writable bytes.
    let status = unsafe {
        libc::sysctl(mib.as_mut_ptr(), mib.len() as _, routes.as_mut_ptr().cast(), &mut len, ptr::null_mut(), 0)
    };
    if status != 0 {
        return None;
    }
    let index = default_index(routes.get(..len)?, family)?;
    let mut name = [0; libc::IF_NAMESIZE];
    // SAFETY: if_indextoname initializes the IF_NAMESIZE buffer on success.
    unsafe {
        let name = libc::if_indextoname(u32::from(index), name.as_mut_ptr());
        (!name.is_null()).then(|| CStr::from_ptr(name).to_string_lossy().into_owned())
    }
}

fn default_index(mut routes: &[u8], family: libc::c_int) -> Option<u16> {
    let header_len = size_of::<libc::rt_msghdr2>();
    while routes.len() >= header_len {
        // SAFETY: the complete header is present and its fields are integers.
        let header = unsafe { routes.as_ptr().cast::<libc::rt_msghdr2>().read_unaligned() };
        let len = usize::from(header.rtm_msglen);
        let addrs = routes.get(header_len..len)?;
        routes = routes.get(len..)?;
        let invalid = libc::RTF_REJECT | libc::RTF_BLACKHOLE | libc::RTF_HOST | libc::RTF_IFSCOPE;
        if i32::from(header.rtm_version) == libc::RTM_VERSION
            && header.rtm_flags & (libc::RTF_UP | invalid) == libc::RTF_UP
            && header.rtm_index != 0
            && is_default_destination(addrs, header.rtm_addrs, family)
        {
            return Some(header.rtm_index);
        }
    }
    None
}

fn is_default_destination(mut data: &[u8], mask: libc::c_int, family: libc::c_int) -> bool {
    if mask & libc::RTA_DST == 0 {
        return false;
    }
    for kind in [libc::RTA_DST, libc::RTA_GATEWAY, libc::RTA_NETMASK] {
        if mask & kind == 0 {
            continue;
        }
        let Some(&length) = data.first() else { return false };
        let length = usize::from(length);
        let Some(addr) = data.get(..length) else { return false };
        if kind == libc::RTA_DST {
            let address = if family == libc::AF_INET { 4..8 } else { 8..24 };
            if addr.get(1) != Some(&(family as u8))
                || !addr.get(address).is_some_and(|bytes| bytes.iter().all(|byte| *byte == 0))
            {
                return false;
            }
        }
        if kind == libc::RTA_NETMASK {
            return addr.iter().skip(2).all(|byte| *byte == 0);
        }
        // Darwin's routing messages round sockaddr lengths to 32-bit alignment.
        let Some(rest) = data.get(length.max(1).next_multiple_of(4)..) else { return false };
        data = rest;
    }
    true
}
