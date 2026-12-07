/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `arpa/inet.h` (Internet address manipulation routines)

use crate::libc::errno::{set_errno, EINVAL};
use crate::libc::netdb::socklen_t;
use crate::libc::sys::socket::AF_INET;
use crate::mem::{ConstPtr, ConstVoidPtr, GuestUSize, MutPtr, MutVoidPtr, Ptr, SafeRead, SafeWrite};
use crate::{export_c_func, Environment};

use crate::dyld::FunctionExports;
use std::net::{AddrParseError, Ipv4Addr};

#[allow(non_camel_case_types)]
type in_addr_t = u32;

#[derive(Copy, Clone, Debug)]
#[repr(C, packed)]
#[allow(non_camel_case_types)]
struct in_addr {
    s_addr: in_addr_t,
}
unsafe impl SafeRead for in_addr {}
unsafe impl SafeWrite for in_addr {}

fn inet_addr(env: &mut Environment, str: ConstPtr<u8>) -> in_addr_t {
    let Some(inet_addr_str) = env.mem.cstr_at_utf8_owned(str) else {
        return u32::MAX;
    };
    let Ok(address) = inet_addr_str.parse::<Ipv4Addr>() else {
        return u32::MAX;
    };
    let res = u32::from_le_bytes(address.octets());
    log_dbg!("inet_addr({:?}) => {}", inet_addr_str, res);
    res
}

fn inet_aton(env: &mut Environment, cp: ConstPtr<u8>, pin: MutPtr<in_addr>) -> i32 {
    let Some(str) = env.mem.cstr_at_utf8_owned(cp.cast()) else {
        return 0;
    };
    log_dbg!("inet_aton '{}'", str);
    let Ok(address) = str.parse::<Ipv4Addr>() else {
        log_dbg!("inet_aton: '{}' is not a valid IP address", str);
        return 0;
    };
    let addr = in_addr {
        s_addr: u32::from_le_bytes(address.octets()),
    };
    if env.mem.try_write(pin, addr).is_none() {
        return 0;
    }
    1
}

fn inet_ntop(
    env: &mut Environment,
    af: i32,
    src: ConstVoidPtr,
    dst: MutPtr<u8>,
    size: socklen_t,
) -> ConstPtr<u8> {
    if af != AF_INET {
        set_errno(env, EINVAL);
        return Ptr::null();
    }
    let addr_ptr: ConstPtr<in_addr> = src.cast();
    let Some(addr) = env.mem.try_read(addr_ptr) else {
        set_errno(env, EINVAL);
        return Ptr::null();
    };
    let ipv4_addr = Ipv4Addr::from_bits(u32::from_be(addr.s_addr));
    log_dbg!("inet_ntop: addr = {:?}", ipv4_addr);
    let binding = ipv4_addr.to_string();
    let addr_bytes = binding.as_bytes();
    let Ok(len) = GuestUSize::try_from(addr_bytes.len()) else {
        set_errno(env, EINVAL);
        return Ptr::null();
    };
    let Some(write_size) = len.checked_add(1) else {
        set_errno(env, EINVAL);
        return Ptr::null();
    };
    if write_size > size || !env.mem.is_valid_guest_range(dst.cast(), write_size) {
        set_errno(env, EINVAL);
        return Ptr::null();
    }
    if env.mem.copy_to_guest(dst.cast_void(), addr_bytes).is_none()
        || env.mem.try_write(dst + len, b'\0').is_none()
    {
        set_errno(env, EINVAL);
        return Ptr::null();
    }
    dst.cast_const()
}

fn inet_pton(env: &mut Environment, af: i32, src: ConstPtr<u8>, dst: MutVoidPtr) -> i32 {
    if af != AF_INET {
        set_errno(env, EINVAL);
        return -1;
    }
    let Some(str) = env.mem.cstr_at_utf8_owned(src.cast()) else {
        set_errno(env, EINVAL);
        return 0;
    };
    log_dbg!("inet_pton '{}'", str);
    let Ok(address) = str.parse::<Ipv4Addr>() else {
        return 0;
    };
    let addr = in_addr {
        s_addr: u32::from_le_bytes(address.octets()),
    };
    let addr_ptr: MutPtr<in_addr> = dst.cast();
    if env.mem.try_write(addr_ptr, addr).is_none() {
        set_errno(env, EINVAL);
        return -1;
    }
    1 // address was valid, success
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(inet_addr(_)),
    export_c_func!(inet_aton(_, _)),
    export_c_func!(inet_ntop(_, _, _, _)),
    export_c_func!(inet_pton(_, _, _)),
];
