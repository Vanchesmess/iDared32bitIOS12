/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `wchar.h`

use crate::dyld::{export_c_func, FunctionExports};
use crate::libc::clocale::{setlocale, LC_CTYPE};
use crate::libc::errno::{set_errno, EFAULT, EINVAL, ENOMEM, EOVERFLOW};
use crate::libc::stdlib::mbstowcs;
use crate::libc::time::{strftime, tm};
use crate::mem::{guest_size_of, ConstPtr, GuestUSize, MutPtr, Ptr};
use crate::Environment;

use super::generic_char::GenericChar;

#[allow(non_camel_case_types)]
pub type wchar_t = i32; // not sure if this signedness is correct

#[allow(non_camel_case_types)]
type wint_t = i32;

const WEOF: wint_t = -1;

fn btowc(_env: &mut Environment, c: i32) -> wint_t {
    let c = c as u8;
    // Assuming ASCII locale, like in ctype.rs.
    if c.is_ascii() {
        c as wint_t
    } else {
        WEOF
    }
}

fn wctob(_env: &mut Environment, c: wint_t) -> i32 {
    // Assuming ASCII locale, like in ctype.rs.
    if u32::try_from(c)
        .ok()
        .and_then(char::from_u32)
        .is_some_and(|c| c.is_ascii())
    {
        c
    } else {
        WEOF
    }
}

// Functions shared with string.rs

fn wmemset(
    env: &mut Environment,
    dest: MutPtr<wchar_t>,
    ch: wchar_t,
    count: GuestUSize,
) -> MutPtr<wchar_t> {
    GenericChar::<wchar_t>::memset(env, dest, ch, count, GuestUSize::MAX)
}
fn wmemcpy(
    env: &mut Environment,
    dest: MutPtr<wchar_t>,
    src: ConstPtr<wchar_t>,
    size: GuestUSize,
) -> MutPtr<wchar_t> {
    GenericChar::<wchar_t>::memcpy(env, dest, src, size, GuestUSize::MAX)
}
fn __wmemcpy_chk(
    env: &mut Environment,
    dest: MutPtr<wchar_t>,
    src: ConstPtr<wchar_t>,
    size: GuestUSize,
    dest_size: GuestUSize,
) -> MutPtr<wchar_t> {
    GenericChar::<wchar_t>::memcpy(env, dest, src, size, dest_size)
}
fn wmemmove(
    env: &mut Environment,
    dest: MutPtr<wchar_t>,
    src: ConstPtr<wchar_t>,
    size: GuestUSize,
) -> MutPtr<wchar_t> {
    GenericChar::<wchar_t>::memmove(env, dest, src, size, GuestUSize::MAX)
}
fn __wmemmove_chk(
    env: &mut Environment,
    dest: MutPtr<wchar_t>,
    src: ConstPtr<wchar_t>,
    size: GuestUSize,
    dest_size: GuestUSize,
) -> MutPtr<wchar_t> {
    GenericChar::<wchar_t>::memmove(env, dest, src, size, dest_size)
}
fn wmemchr(
    env: &mut Environment,
    string: ConstPtr<wchar_t>,
    c: wchar_t,
    size: GuestUSize,
) -> ConstPtr<wchar_t> {
    GenericChar::<wchar_t>::memchr(env, string, c, size)
}
fn wmemcmp(
    env: &mut Environment,
    a: ConstPtr<wchar_t>,
    b: ConstPtr<wchar_t>,
    size: GuestUSize,
) -> i32 {
    GenericChar::<wchar_t>::memcmp(env, a, b, size)
}
fn wcslen(env: &mut Environment, s: ConstPtr<wchar_t>) -> GuestUSize {
    GenericChar::<wchar_t>::strlen(env, s)
}
fn wcscpy(env: &mut Environment, dest: MutPtr<wchar_t>, src: ConstPtr<wchar_t>) -> MutPtr<wchar_t> {
    GenericChar::<wchar_t>::strcpy(env, dest, src, GuestUSize::MAX)
}
fn wcscat(env: &mut Environment, dest: MutPtr<wchar_t>, src: ConstPtr<wchar_t>) -> MutPtr<wchar_t> {
    GenericChar::<wchar_t>::strcat(env, dest, src, GuestUSize::MAX)
}
fn wcsspn(env: &mut Environment, s: ConstPtr<wchar_t>, charset: ConstPtr<wchar_t>) -> GuestUSize {
    GenericChar::<wchar_t>::strspn(env, s, charset)
}
fn wcscspn(
    env: &mut Environment,
    str: ConstPtr<wchar_t>,
    charset: ConstPtr<wchar_t>,
) -> GuestUSize {
    GenericChar::<wchar_t>::strcspn(env, str, charset)
}
fn wcsncpy(
    env: &mut Environment,
    dest: MutPtr<wchar_t>,
    src: ConstPtr<wchar_t>,
    size: GuestUSize,
) -> MutPtr<wchar_t> {
    GenericChar::<wchar_t>::strncpy(env, dest, src, size, GuestUSize::MAX)
}
fn __wcsncpy_chk(
    env: &mut Environment,
    dest: MutPtr<wchar_t>,
    src: ConstPtr<wchar_t>,
    size: GuestUSize,
    dest_size: GuestUSize,
) -> MutPtr<wchar_t> {
    GenericChar::<wchar_t>::strncpy(env, dest, src, size, dest_size)
}
fn wcsdup(env: &mut Environment, src: ConstPtr<wchar_t>) -> MutPtr<wchar_t> {
    GenericChar::<wchar_t>::strdup(env, src)
}
fn wcscmp(env: &mut Environment, a: ConstPtr<wchar_t>, b: ConstPtr<wchar_t>) -> i32 {
    GenericChar::<wchar_t>::strcmp(env, a, b)
}
fn wcsncmp(
    env: &mut Environment,
    a: ConstPtr<wchar_t>,
    b: ConstPtr<wchar_t>,
    n: GuestUSize,
) -> i32 {
    GenericChar::<wchar_t>::strncmp(env, a, b, n)
}
fn wcsncat(
    env: &mut Environment,
    s1: MutPtr<wchar_t>,
    s2: ConstPtr<wchar_t>,
    n: GuestUSize,
) -> MutPtr<wchar_t> {
    GenericChar::<wchar_t>::strncat(env, s1, s2, n)
}
fn wcsstr(
    env: &mut Environment,
    wcsing: ConstPtr<wchar_t>,
    subwcsing: ConstPtr<wchar_t>,
) -> ConstPtr<wchar_t> {
    GenericChar::<wchar_t>::strstr(env, wcsing, subwcsing)
}
fn wcschr(env: &mut Environment, wcsing: ConstPtr<wchar_t>, wchar: wchar_t) -> ConstPtr<wchar_t> {
    GenericChar::<wchar_t>::strchr(env, wcsing, wchar)
}
fn wcsrchr(env: &mut Environment, wcsing: ConstPtr<wchar_t>, wchar: wchar_t) -> ConstPtr<wchar_t> {
    GenericChar::<wchar_t>::strrchr(env, wcsing, wchar)
}
fn wcspbrk(
    env: &mut Environment,
    s: ConstPtr<wchar_t>,
    charset: ConstPtr<wchar_t>,
) -> ConstPtr<wchar_t> {
    GenericChar::<wchar_t>::strpbrk(env, s, charset)
}
fn wcslcpy(
    env: &mut Environment,
    dst: MutPtr<wchar_t>,
    src: ConstPtr<wchar_t>,
    size: GuestUSize,
) -> GuestUSize {
    GenericChar::<wchar_t>::strlcpy(env, dst, src, size)
}

// Other functions

fn wcsftime(
    env: &mut Environment,
    wcs: MutPtr<wchar_t>,
    max_size: GuestUSize,
    format: ConstPtr<wchar_t>,
    time_ptr: ConstPtr<tm>,
) -> GuestUSize {
    set_errno(env, 0);
    let ctype_locale = setlocale(env, LC_CTYPE, Ptr::null());
    if env.mem.try_read(ctype_locale) != Some(b'C') {
        set_errno(env, EINVAL);
        return 0;
    }
    let mut format_bytes = Vec::new();
    let mut offset: GuestUSize = 0;
    loop {
        let Some(ch) = env.mem.try_read(format + offset) else {
            set_errno(env, EFAULT);
            return 0;
        };
        if ch == 0 {
            break;
        }
        let Ok(byte) = u8::try_from(ch) else {
            set_errno(env, EINVAL);
            return 0;
        };
        if !byte.is_ascii() {
            set_errno(env, EINVAL);
            return 0;
        }
        if format_bytes.try_reserve(1).is_err() {
            set_errno(env, ENOMEM);
            return 0;
        }
        format_bytes.push(byte);
        let Some(next) = offset.checked_add(1) else {
            set_errno(env, EOVERFLOW);
            return 0;
        };
        offset = next;
    }
    let Ok(format_len) = GuestUSize::try_from(format_bytes.len()) else {
        set_errno(env, EOVERFLOW);
        return 0;
    };
    let Some(format_size) = format_len.checked_add(1) else {
        set_errno(env, EOVERFLOW);
        return 0;
    };
    let Some(wide_bytes) = max_size.checked_mul(guest_size_of::<wchar_t>()) else {
        set_errno(env, EOVERFLOW);
        return 0;
    };
    if max_size > 0 && !env.mem.is_valid_guest_range(wcs.cast_const().cast_void(), wide_bytes) {
        set_errno(env, EFAULT);
        return 0;
    }
    if !time_ptr.is_null()
        && !env.mem.is_valid_guest_range(time_ptr.cast_void(), guest_size_of::<tm>())
    {
        set_errno(env, EFAULT);
        return 0;
    }
    let c_format = env.mem.alloc(format_size).cast::<u8>();
    if c_format.is_null() {
        set_errno(env, ENOMEM);
        return 0;
    }
    if env.mem.copy_to_guest(c_format.cast_void(), &format_bytes).is_none()
        || env.mem.try_write(c_format + format_len, 0u8).is_none()
    {
        env.mem.free(c_format.cast());
        set_errno(env, EFAULT);
        return 0;
    }
    let c_output = env.mem.alloc(max_size).cast::<u8>();
    if max_size > 0 && c_output.is_null() {
        env.mem.free(c_format.cast());
        set_errno(env, ENOMEM);
        return 0;
    }
    let result = strftime(env, c_output.cast_mut(), max_size, c_format.cast_const(), time_ptr);
    env.mem.free(c_format.cast());
    if result > 0 {
        let converted = mbstowcs(env, wcs, c_output.cast_const(), max_size);
        if converted == GuestUSize::MAX {
            env.mem.free(c_output.cast());
            return 0;
        }
    }
    env.mem.free(c_output.cast());
    result
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(btowc(_)),
    export_c_func!(wctob(_)),
    // Functions shared with string.rs
    export_c_func!(wmemset(_, _, _)),
    export_c_func!(wmemcpy(_, _, _)),
    export_c_func!(__wmemcpy_chk(_, _, _, _)),
    export_c_func!(wmemmove(_, _, _)),
    export_c_func!(__wmemmove_chk(_, _, _, _)),
    export_c_func!(wmemchr(_, _, _)),
    export_c_func!(wmemcmp(_, _, _)),
    export_c_func!(wcslen(_)),
    export_c_func!(wcscpy(_, _)),
    export_c_func!(wcscat(_, _)),
    export_c_func!(wcsspn(_, _)),
    export_c_func!(wcscspn(_, _)),
    export_c_func!(wcsncpy(_, _, _)),
    export_c_func!(__wcsncpy_chk(_, _, _, _)),
    export_c_func!(wcsdup(_)),
    export_c_func!(wcscmp(_, _)),
    export_c_func!(wcsncmp(_, _, _)),
    export_c_func!(wcsncat(_, _, _)),
    export_c_func!(wcsstr(_, _)),
    export_c_func!(wcschr(_, _)),
    export_c_func!(wcsrchr(_, _)),
    export_c_func!(wcspbrk(_, _)),
    export_c_func!(wcslcpy(_, _, _)),
    // Other functions
    export_c_func!(wcsftime(_, _, _, _)),
];
