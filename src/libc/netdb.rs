/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `netdb.h`

use crate::dyld::FunctionExports;
use crate::export_c_func;
use crate::libc::sys::socket::{sockaddr, AF_INET, SOCK_DGRAM, SOCK_STREAM};
use crate::mem::{guest_size_of, ConstPtr, MutPtr, Ptr, SafeRead, SafeWrite};
use crate::Environment;

const AI_PASSIVE: i32 = 0x1;

pub const IPPROTO_TCP: i32 = 6;
pub const IPPROTO_UDP: i32 = 17;

const EAI_FAIL: i32 = 4;

#[allow(non_camel_case_types)]
pub type socklen_t = u32;

#[derive(Default)]
pub struct State {
    /// Static storage for `gethostbyname`'s result, which the next call may
    /// overwrite: the [hostent] and what it points to.
    hostent_tmp: Option<MutPtr<u8>>,
}

#[repr(C, packed)]
#[allow(non_camel_case_types)]
struct hostent {
    h_name: MutPtr<u8>,
    h_aliases: MutPtr<MutPtr<u8>>,
    h_addrtype: i32,
    h_length: i32,
    h_addr_list: MutPtr<MutPtr<u8>>,
}
unsafe impl SafeRead for hostent {}
unsafe impl SafeWrite for hostent {}

#[derive(Copy, Clone, Debug)]
#[repr(C, packed)]
#[allow(non_camel_case_types)]
pub struct addrinfo {
    ai_flags: i32,
    ai_family: i32,
    ai_socktype: i32,
    ai_protocol: i32,
    ai_addrlen: socklen_t,
    ai_canonname: MutPtr<u8>,
    ai_addr: MutPtr<sockaddr>,
    ai_next: MutPtr<addrinfo>,
}
unsafe impl SafeRead for addrinfo {}
unsafe impl SafeWrite for addrinfo {}

fn getaddrinfo(
    env: &mut Environment,
    node_name: MutPtr<u8>,
    serv_name: MutPtr<u8>,
    hints: ConstPtr<addrinfo>,
    res: MutPtr<MutPtr<addrinfo>>,
) -> i32 {
    if !env.options.network_access {
        log_dbg!(
            "Network access is disabled, getaddrinfo({:?}, {:?}, {:?}, {:?}) -> EAI_FAIL",
            node_name,
            serv_name,
            hints,
            res
        );
        return EAI_FAIL;
    }

    if !node_name.is_null()
        || res.is_null()
        || !env.mem.is_valid_guest_range(
            res.cast_const().cast_void(),
            guest_size_of::<MutPtr<addrinfo>>(),
        )
    {
        return EAI_FAIL;
    }

    let Some(hint) = env.mem.try_read(hints) else {
        return EAI_FAIL;
    };
    let ai_flags = hint.ai_flags;
    if ai_flags != AI_PASSIVE || hint.ai_family != AF_INET
        || (hint.ai_socktype != SOCK_STREAM && hint.ai_socktype != SOCK_DGRAM)
        || (hint.ai_protocol != IPPROTO_TCP && hint.ai_protocol != IPPROTO_UDP && hint.ai_protocol != 0)
        || hint.ai_addrlen != 0
        || !hint.ai_canonname.is_null()
        || !hint.ai_addr.is_null()
        || !hint.ai_next.is_null()
    {
        return EAI_FAIL;
    }

    let Some(service) = env.mem.cstr_at_utf8_owned(serv_name) else {
        return EAI_FAIL;
    };
    let Ok(port) = service.parse::<u16>() else {
        return EAI_FAIL;
    };
    log_dbg!("getaddrinfo: port {}", port);
    let addr = sockaddr::from_ipv4_parts([0; 4], port);

    let tmp_addr: MutPtr<sockaddr> = env.mem.alloc(guest_size_of::<sockaddr>()).cast();
    if tmp_addr.is_null() || env.mem.try_write(tmp_addr, addr).is_none() {
        if !tmp_addr.is_null() {
            env.mem.free(tmp_addr.cast());
        }
        return EAI_FAIL;
    }
    let mut addr_info = hint;
    addr_info.ai_addr = tmp_addr;
    addr_info.ai_addrlen = guest_size_of::<sockaddr>();

    let tmp_addr_info: MutPtr<addrinfo> =
        env.mem.alloc(guest_size_of::<addrinfo>()).cast();
    if tmp_addr_info.is_null() || env.mem.try_write(tmp_addr_info, addr_info).is_none() {
        if !tmp_addr_info.is_null() {
            env.mem.free(tmp_addr_info.cast());
        }
        env.mem.free(tmp_addr.cast());
        return EAI_FAIL;
    }
    if env.mem.try_write(res, tmp_addr_info).is_none() {
        env.mem.free(tmp_addr_info.cast());
        env.mem.free(tmp_addr.cast());
        return EAI_FAIL;
    }

    0 // Success
}

fn freeaddrinfo(env: &mut Environment, addrinfo: MutPtr<addrinfo>) {
    let Some(addrinfo_val) = env.mem.try_read(addrinfo) else {
        return;
    };
    if !addrinfo_val.ai_next.is_null()
        || addrinfo_val.ai_addrlen != guest_size_of::<sockaddr>()
        || addrinfo_val.ai_addr.is_null()
    {
        return;
    }
    env.mem.free(addrinfo_val.ai_addr.cast());
    env.mem.free(addrinfo.cast());
}

fn gethostbyname(env: &mut Environment, name: ConstPtr<u8>) -> MutPtr<hostent> {
    let Some(name_str) = env.mem.cstr_at_utf8_owned(name) else {
        return Ptr::null();
    };
    // A numeric address needs no lookup, so it works even in airplane mode.
    let Ok(ip) = name_str.parse::<std::net::Ipv4Addr>() else {
        log!("TODO: gethostbyname({:?} {:?}) => NULL", name, name_str);
        // TODO: set h_errno
        return Ptr::null();
    };
    let name_str = ip.to_string();

    // The hostent, then: aliases (just NULL), addresses (one, then NULL),
    // the address, and the name (at most 16 bytes).
    const SIZE: u32 = 20 + 4 + 8 + 4 + 16;
    let base = if let Some(base) = env.libc_state.netdb.hostent_tmp {
        base
    } else {
        let base = env.mem.alloc(SIZE).cast::<u8>();
        if base.is_null() {
            return Ptr::null();
        }
        env.libc_state.netdb.hostent_tmp = Some(base);
        base
    };
    let aliases: MutPtr<MutPtr<u8>> = (base + 20).cast();
    let addr_list: MutPtr<MutPtr<u8>> = (base + 24).cast();
    let addr = base + 32;
    let h_name = base + 36;
    if env.mem.try_write(aliases, Ptr::null()).is_none()
        || env.mem.try_write(addr_list, addr).is_none()
        || env.mem.try_write(addr_list + 1, Ptr::null()).is_none()
        || env.mem.copy_to_guest(addr.cast_void(), &ip.octets()).is_none()
        || env.mem.fill_guest(h_name.cast(), 16, 0).is_none()
        || env.mem.copy_to_guest(h_name.cast_void(), name_str.as_bytes()).is_none()
    {
        return Ptr::null();
    }
    let entry = hostent {
        h_name,
        h_aliases: aliases,
        h_addrtype: AF_INET,
        h_length: 4,
        h_addr_list: addr_list,
    };
    let entry_ptr: MutPtr<hostent> = base.cast();
    if env.mem.try_write(entry_ptr, entry).is_none() {
        return Ptr::null();
    }
    entry_ptr
}

fn gethostent(_env: &mut Environment) -> MutPtr<hostent> {
    log!("TODO: gethostent() => NULL");
    // TODO: set h_errno
    Ptr::null()
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(getaddrinfo(_, _, _, _)),
    export_c_func!(freeaddrinfo(_)),
    export_c_func!(gethostbyname(_)),
    export_c_func!(gethostent()),
];

#[cfg(test)]
mod safe_write_tests {
    use super::*;

    #[test]
    fn packed_name_service_records_are_safe_to_write() {
        fn assert_safe_write<T: crate::mem::SafeWrite>() {}
        assert_safe_write::<hostent>();
        assert_safe_write::<addrinfo>();
        assert_eq!(std::mem::size_of::<addrinfo>(), 8 * 4);
    }
}
