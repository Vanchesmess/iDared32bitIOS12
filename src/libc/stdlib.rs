/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `stdlib.h`

use crate::abi::{CallFromHost, GuestFunction};
use crate::dyld::{
    export_c_func, export_c_func_aliased, ConstantExports, FunctionExports, HostConstant,
};
use crate::fs::{resolve_path, GuestPath};
use crate::libc::clocale::{setlocale, LC_CTYPE};
use crate::libc::errno::{set_errno, EEXIST, EFAULT, EINVAL, ENAMETOOLONG, ENOMEM, ENOTDIR, ENOTSUP, EOVERFLOW};
use crate::libc::string::strlen;
use crate::libc::wchar::wchar_t;
use crate::mem::{ConstPtr, ConstVoidPtr, GuestUSize, MutPtr, MutVoidPtr, Ptr, SafeRead};
use crate::{impl_GuestRet_for_large_struct, Environment};
use std::str::FromStr;
use std::time::SystemTime;

pub mod qsort;

#[derive(Default)]
pub struct State {
    rand: u32,
    random: u32,
    arc4random: u32,
    fcvt_buf: Option<MutPtr<u8>>,
    basename_buf: Option<MutPtr<u8>>,
}

// Sizes of zero are implementation-defined. macOS will happily give you back
// an allocation for any of these, so presumably iPhone OS does too.
// (touchHLE's allocator will round up allocations to at least 16 bytes.)

fn malloc(env: &mut Environment, size: GuestUSize) -> MutVoidPtr {
    set_errno(env, 0);

    let ptr = env.mem.alloc(size);
    if ptr.is_null() {
        set_errno(env, ENOMEM);
    }
    ptr
}

fn malloc_size(env: &mut Environment, ptr: ConstVoidPtr) -> GuestUSize {
    env.mem.malloc_size(ptr)
}

fn calloc(env: &mut Environment, count: GuestUSize, size: GuestUSize) -> MutVoidPtr {
    set_errno(env, 0);

    let Some(total) = size.checked_mul(count) else {
        set_errno(env, EOVERFLOW);
        return MutVoidPtr::null();
    };
    let ptr = env.mem.calloc(total);
    if ptr.is_null() {
        set_errno(env, ENOMEM);
    }
    ptr
}

fn valloc(env: &mut Environment, size: GuestUSize) -> MutVoidPtr {
    set_errno(env, 0);

    let ptr = env.mem.valloc(size);
    if ptr.is_null() {
        set_errno(env, ENOMEM);
    }
    ptr
}

fn realloc(env: &mut Environment, ptr: MutVoidPtr, size: GuestUSize) -> MutVoidPtr {
    // TODO: handle errno properly
    set_errno(env, 0);

    if ptr.is_null() {
        return malloc(env, size);
    }
    let new_ptr = env.mem.realloc(ptr, size);
    if new_ptr.is_null() && size != 0 {
        set_errno(env, ENOMEM);
    }
    new_ptr
}

fn free(env: &mut Environment, ptr: MutVoidPtr) {
    // We need to catch situations of freeing NSObjects early!
    if env.objc.get_host_object(ptr.cast()).is_some() {
        log!(
            "App attempted to call free({:?}) on an object, calling dealloc_object() instead!",
            ptr
        );
        env.objc.dealloc_object(ptr.cast(), &mut env.mem);
        return;
    }

    // TODO: handle errno properly
    set_errno(env, 0);

    if ptr.is_null() {
        // "If ptr is a NULL pointer, no operation is performed."
        return;
    }
    env.mem.free(ptr);
}

fn atexit(
    env: &mut Environment,
    func: GuestFunction, // void (*func)(void)
) -> i32 {
    crate::libc::cxxabi::register_atexit(env, func)
}

#[allow(rustdoc::broken_intra_doc_links)] // https://github.com/rust-lang/rust/issues/83049
/// Counts whitespaces in `subject` starting from `offset`.
///
/// `getc_fn` is a callback to get next character from `subject`.
/// 3rd parameter in this callback is a index which is safe to ignore
/// (for example, in case of a file stream).
/// Error signifies an abnormal stop of input,
/// such as [crate::libc::stdio::EOF] in the file stream.
/// Note: `'\0'` does not necessary expect to produce an error!
///
/// `ungetc_fn` is a callback to un-get character from `subject`.
/// Could be ignored entirely (for example, in case of a string).
///
/// `subject` is either C string or file stream (for now).
///
/// `offset` defines an offset in `subject` from which conversion starts.
/// Could be ignored entirely (for example, in case of a file stream).
///
/// Returns count of whitespaces. Error returned from `getc_fn` is propagated
/// but count is retuned too.
fn count_whitespace_generic<
    T,
    U,
    F1: Fn(&mut Environment, MutPtr<U>, GuestUSize) -> Result<T, ()>,
    F2: Fn(&mut Environment, MutPtr<U>, u8), // TODO: make last param generic too?
>(
    env: &mut Environment,
    getc_fn: F1,
    ungetc_fn: F2,
    subject: MutPtr<U>,
    offset: GuestUSize,
) -> Result<GuestUSize, GuestUSize>
where
    u8: From<T>,
{
    let mut count: GuestUSize = offset;
    loop {
        let Ok(c) = getc_fn(env, subject, count) else {
            return Err(count - offset);
        };
        let c: u8 = c.into();
        // Rust's definition of whitespace excludes vertical tab, unlike C's
        if c.is_ascii_whitespace() || c == b'\x0b' {
            count += 1;
        } else {
            ungetc_fn(env, subject, c);
            break;
        }
    }
    Ok(count - offset)
}

fn atoi(env: &mut Environment, s: ConstPtr<u8>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    // conveniently, overflow is undefined, so 0 is as valid a result as any
    let (res, _) = strtol_inner(env, s, 10).unwrap_or((0, 0));
    res
}

fn atol(env: &mut Environment, s: ConstPtr<u8>) -> i32 {
    atoi(env, s)
}

fn atof(env: &mut Environment, s: ConstPtr<u8>) -> f64 {
    strtod(env, s, Ptr::null())
}

fn strtod(env: &mut Environment, nptr: ConstPtr<u8>, endptr: MutPtr<MutPtr<u8>>) -> f64 {
    set_errno(env, 0);
    let Some(input) = env.mem.try_cstr_at_utf8_owned(nptr) else {
        set_errno(env, EFAULT);
        return 0.0;
    };
    if !endptr.is_null() && !env.mem.is_valid_guest_range(endptr.cast_const().cast_void(), crate::mem::guest_size_of::<MutPtr<u8>>()) {
        set_errno(env, EFAULT);
        return 0.0;
    }
    log_dbg!("strtod nptr {}", input);
    let (res, len) = atof_inner(env, nptr).unwrap_or((0.0, 0));
    if !endptr.is_null() && env.mem.try_write(endptr, (nptr + len).cast_mut()).is_none() {
        set_errno(env, EFAULT);
        return 0.0;
    }
    res
}

fn prng(state: u32) -> u32 {
    // The state must not be zero for this algorithm to work. This also makes
    // the default seed be 1, which matches the C standard.
    let mut state: u32 = state.max(1);
    // https://en.wikipedia.org/wiki/Xorshift#Example_implementation
    // xorshift32 is not a good random number generator, but it is cute one!
    // It's not like anyone expects the C stdlib `rand()` to be good.
    state ^= state << 13;
    state ^= state >> 17;
    state ^= state << 5;
    state
}

const RAND_MAX: i32 = i32::MAX;

fn srand(env: &mut Environment, seed: u32) {
    env.libc_state.stdlib.rand = seed;
}

// BSD's rand() seed function — we just use host system time,
// good enough for games that want fresh "fake" randomness each run.
fn sranddev(env: &mut Environment) {
    let time = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let seed = (time ^ (time >> 32)) as u32;
    env.libc_state.stdlib.rand = seed;
}

fn rand(env: &mut Environment) -> i32 {
    env.libc_state.stdlib.rand = prng(env.libc_state.stdlib.rand);
    (env.libc_state.stdlib.rand as i32) & RAND_MAX
}
fn rand_r(env: &mut Environment, seed_ptr: MutPtr<u32>) -> i32 {
    let Some(mut seed) = env.mem.try_read(seed_ptr) else {
        set_errno(env, EFAULT);
        return 0;
    };
    seed = prng(seed);
    if env.mem.try_write(seed_ptr, seed).is_none() {
        set_errno(env, EFAULT);
        return 0;
    }
    (seed as i32) & RAND_MAX
}

// BSD's "better" random number generator, with an implementation that is not
// actually better.
fn srandom(env: &mut Environment, seed: u32) {
    // TODO: handle errno properly
    set_errno(env, 0);

    env.libc_state.stdlib.random = seed;
}
fn random(env: &mut Environment) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    env.libc_state.stdlib.random = prng(env.libc_state.stdlib.random);
    (env.libc_state.stdlib.random as i32) & RAND_MAX
}

fn arc4random(env: &mut Environment) -> u32 {
    env.libc_state.stdlib.arc4random = prng(env.libc_state.stdlib.arc4random);
    env.libc_state.stdlib.arc4random
}

#[allow(non_camel_case_types)]
#[derive(Debug)]
#[repr(C, packed)]
struct div_t {
    quot: i32,
    rem: i32,
}
unsafe impl SafeRead for div_t {}
unsafe impl crate::mem::SafeWrite for div_t {}
impl_GuestRet_for_large_struct!(div_t);

fn div(_env: &mut Environment, numer: i32, denom: i32) -> div_t {
    div_t {
        quot: numer.wrapping_div(denom),
        rem: numer.wrapping_rem(denom),
    }
}

fn getenv(env: &mut Environment, name: ConstPtr<u8>) -> MutPtr<u8> {
    let Some(name_cstr) = env.mem.try_cstr_at_owned(name) else {
        set_errno(env, EFAULT);
        return Ptr::null();
    };
    let Some(&value) = env.env_vars.get(&name_cstr) else {
        log!(
            "Warning: getenv() for {:?} ({:?}) unhandled",
            name,
            std::str::from_utf8(&name_cstr)
        );
        return Ptr::null();
    };

    log_dbg!(
        "getenv({:?} ({:?})) => {:?} ({:?})",
        name,
        name_cstr,
        value,
        env.mem.cstr_at_utf8_owned(value),
    );
    // Caller should not modify the result
    value
}
fn setenv(env: &mut Environment, name: ConstPtr<u8>, value: ConstPtr<u8>, overwrite: i32) -> i32 {
    set_errno(env, 0);
    let Some(name_bytes) = env.mem.try_cstr_at_owned(name) else {
        set_errno(env, EFAULT);
        return -1;
    };
    let Some(value_bytes) = env.mem.try_cstr_at_owned(value) else {
        set_errno(env, EFAULT);
        return -1;
    };
    if name_bytes.is_empty() || name_bytes.contains(&b'=') {
        set_errno(env, EINVAL);
        return -1;
    }
    if env.env_vars.contains_key(&name_bytes) && overwrite == 0 {
        return 0;
    }
    let Ok(value_len) = GuestUSize::try_from(value_bytes.len()) else {
        set_errno(env, EOVERFLOW);
        return -1;
    };
    let Some(value_size) = value_len.checked_add(1) else {
        set_errno(env, EOVERFLOW);
        return -1;
    };
    let value_ptr = env.mem.alloc(value_size).cast::<u8>();
    if value_ptr.is_null() {
        set_errno(env, ENOMEM);
        return -1;
    }
    if env.mem.copy_to_guest(value_ptr.cast_void(), &value_bytes).is_none()
        || env.mem.try_write(value_ptr + value_len, 0u8).is_none()
    {
        env.mem.free(value_ptr.cast());
        set_errno(env, EFAULT);
        return -1;
    }
    if let Some(existing) = env.env_vars.insert(name_bytes, value_ptr) {
        env.mem.free(existing.cast());
    }
    0
}
fn unsetenv(env: &mut Environment, name: ConstPtr<u8>) -> i32 {
    set_errno(env, 0);
    let Some(name_bytes) = env.mem.try_cstr_at_owned(name) else {
        set_errno(env, EFAULT);
        return -1;
    };
    if name_bytes.is_empty() || name_bytes.contains(&b'=') {
        set_errno(env, EINVAL);
        return -1;
    }
    if let Some(value) = env.env_vars.remove(&name_bytes) {
        env.mem.free(value.cast());
    }
    0
}

fn exit(env: &mut Environment, exit_code: i32) {
    // Run the calling thread's TLS and pthread-key destructors before
    // process-wide C/C++ termination callbacks.
    crate::libc::cxxabi::run_thread_destructors(env, env.current_thread);
    crate::libc::pthread::key::run_destructors(env, env.current_thread);
    crate::libc::cxxabi::finalize(env, MutVoidPtr::null());

    // TODO: handle errno properly
    set_errno(env, 0);

    // Headless, there's no app picker to return to, and the exit code is how
    // command-line apps report failure, as the integration tests do.
    if env.options.headless {
        echo!("App called exit({}), exiting.", exit_code);
        std::process::exit(exit_code);
    }

    echo!("App called exit({}), returning to app picker.", exit_code);
    env.return_to_app_picker = true;
}

/// `assert.h`'s failure handler: as on iOS, the game crashes.
fn __assert_rtn(
    env: &mut Environment,
    func: ConstPtr<u8>,
    file: ConstPtr<u8>,
    line: i32,
    expr: ConstPtr<u8>,
) {
    let cstr = |env: &Environment, s: ConstPtr<u8>| {
        String::from_utf8_lossy(&env.mem.cstr_at_owned(s)).into_owned()
    };
    let expr = cstr(env, expr);
    let file = cstr(env, file);
    if func.is_null() {
        panic!("Assertion failed: ({expr}), file {file}, line {line}.");
    }
    let func = cstr(env, func);
    panic!("Assertion failed: ({expr}), function {func}, file {file}, line {line}.");
}

/// Called by code built with stack protection when the canary in
/// `__stack_chk_guard` was overwritten: as on iOS, the game crashes.
fn __stack_chk_fail(_env: &mut Environment) {
    panic!("Stack buffer overflow detected (__stack_chk_fail).");
}

fn bsearch(
    env: &mut Environment,
    key: ConstVoidPtr,
    items: ConstVoidPtr,
    item_count: GuestUSize,
    item_size: GuestUSize,
    compare_callback: GuestFunction, // (*int)(const void*, const void*)
) -> ConstVoidPtr {
    log_dbg!(
        "binary search for {:?} in {} items of size {:#x} starting at {:?}",
        key,
        item_count,
        item_size,
        items
    );
    let mut low = 0;
    let mut len = item_count;
    while len > 0 {
        let half_len = len / 2;
        let item: ConstVoidPtr = (items.cast::<u8>() + item_size * (low + half_len)).cast();
        // key must be first argument
        let cmp_result: i32 = compare_callback.call_from_host(env, (key, item));
        (low, len) = match cmp_result.signum() {
            0 => {
                log_dbg!("=> {:?}", item);
                return item;
            }
            1 => (low + half_len + 1, len - half_len - 1),
            -1 => (low, half_len),
            _ => unreachable!(),
        }
    }
    log_dbg!("=> NULL (not found)");
    Ptr::null()
}

fn strtof(env: &mut Environment, nptr: ConstPtr<u8>, endptr: MutPtr<ConstPtr<u8>>) -> f32 {
    set_errno(env, 0);
    if env.mem.try_cstr_at_owned(nptr).is_none()
        || (!endptr.is_null() && !env.mem.is_valid_guest_range(endptr.cast_const().cast_void(), crate::mem::guest_size_of::<ConstPtr<u8>>()))
    {
        set_errno(env, EFAULT);
        return 0.0;
    }
    let (number, length) = atof_inner(env, nptr).unwrap_or((0.0, 0));
    if !endptr.is_null() && env.mem.try_write(endptr, (nptr + length)).is_none() {
        set_errno(env, EFAULT);
        return 0.0;
    }
    number as f32
}
pub fn strtoul(env: &mut Environment, str: ConstPtr<u8>, endptr: MutPtr<MutPtr<u8>>, base: i32) -> u32 {
    set_errno(env, 0);
    if env.mem.try_cstr_at_owned(str).is_none()
        || (!endptr.is_null() && !env.mem.is_valid_guest_range(endptr.cast_const().cast_void(), crate::mem::guest_size_of::<MutPtr<u8>>()))
    {
        set_errno(env, EFAULT);
        return 0;
    }
    if base != 0 && !(2..=36).contains(&base) {
        set_errno(env, EINVAL);
        if !endptr.is_null() { let _ = env.mem.try_write(endptr, str.cast_mut()); }
        return 0;
    }
    let parse_res = str_to_int_inner_generic(
        env,
        |env, s, idx| env.mem.try_read(s + idx).ok_or(()),
        |_, _, _| (),
        str.cast_mut(),
        0,
        base as u32,
        u32::MAX,
        |value, radix| u32::from_str_radix(value, radix).unwrap_or(u32::MAX),
        |value| value.wrapping_neg(),
    );
    match parse_res {
        Ok((value, len)) => {
            if !endptr.is_null() && env.mem.try_write(endptr, (str + len).cast_mut()).is_none() {
                set_errno(env, EFAULT);
                return 0;
            }
            value
        }
        Err(_) => {
            if !endptr.is_null() && env.mem.try_write(endptr, str.cast_mut()).is_none() {
                set_errno(env, EFAULT);
                return 0;
            }
            0
        }
    }
}
fn try_wide_c_string_ascii(env: &mut Environment, ptr: ConstPtr<wchar_t>) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut offset: GuestUSize = 0;
    loop {
        let ch = env.mem.try_read(ptr + offset)?;
        if ch == 0 { return Some(bytes); }
        let byte = u8::try_from(ch).ok()?;
        if !byte.is_ascii() { return None; }
        bytes.try_reserve(1).ok()?;
        bytes.push(byte);
        offset = offset.checked_add(1)?;
    }
}

fn wcstoul(
    env: &mut Environment,
    nptr: ConstPtr<wchar_t>,
    endptr: MutPtr<MutPtr<wchar_t>>,
    base: i32,
) -> u32 {
    set_errno(env, 0);
    let locale = setlocale(env, LC_CTYPE, Ptr::null());
    if env.mem.try_read(locale) != Some(b'C') {
        set_errno(env, EINVAL); return 0;
    }
    let Some(bytes) = try_wide_c_string_ascii(env, nptr) else {
        set_errno(env, EFAULT); return 0;
    };
    if !endptr.is_null() && !env.mem.is_valid_guest_range(endptr.cast_const().cast_void(), crate::mem::guest_size_of::<MutPtr<wchar_t>>()) {
        set_errno(env, EFAULT); return 0;
    }
    if base != 0 && !(2..=36).contains(&base) {
        set_errno(env, EINVAL);
        if !endptr.is_null() { let _ = env.mem.try_write(endptr, nptr.cast_mut()); }
        return 0;
    }
    let Some(size) = GuestUSize::try_from(bytes.len()).ok().and_then(|n| n.checked_add(1)) else {
        set_errno(env, EOVERFLOW); return 0;
    };
    let temp = env.mem.alloc(size).cast::<u8>();
    if temp.is_null() { set_errno(env, ENOMEM); return 0; }
    if env.mem.copy_to_guest(temp.cast(), &bytes).is_none() || env.mem.try_write(temp + (size - 1), 0u8).is_none() {
        env.mem.free(temp.cast()); set_errno(env, EFAULT); return 0;
    }
    let parsed = str_to_int_inner_generic(
        env,
        |env, s, idx| env.mem.try_read(s + idx).ok_or(()),
        |_, _, _| (),
        temp,
        0,
        base as u32,
        u32::MAX,
        |value, radix| u32::from_str_radix(value, radix).unwrap_or(u32::MAX),
        |value| value.wrapping_neg(),
    );
    env.mem.free(temp.cast());
    match parsed {
        Ok((value, length)) => {
            if !endptr.is_null() && env.mem.try_write(endptr, (nptr + length).cast_mut()).is_none() {
                set_errno(env, EFAULT); return 0;
            }
            value
        }
        Err(_) => {
            if !endptr.is_null() { let _ = env.mem.try_write(endptr, nptr.cast_mut()); }
            0
        }
    }
}
fn strtoull(env: &mut Environment, str: ConstPtr<u8>, endptr: MutPtr<MutPtr<u8>>, base: i32) -> u64 {
    set_errno(env, 0);
    if env.mem.try_cstr_at_owned(str).is_none()
        || (!endptr.is_null() && !env.mem.is_valid_guest_range(endptr.cast_const().cast_void(), crate::mem::guest_size_of::<MutPtr<u8>>()))
    {
        set_errno(env, EFAULT);
        return 0;
    }
    if base != 0 && !(2..=36).contains(&base) {
        set_errno(env, EINVAL);
        if !endptr.is_null() { let _ = env.mem.try_write(endptr, str.cast_mut()); }
        return 0;
    }
    let parse_res = str_to_int_inner_generic(
        env,
        |env, s, idx| env.mem.try_read(s + idx).ok_or(()),
        |_, _, _| (),
        str.cast_mut(),
        0,
        base as u32,
        u32::MAX,
        |value, radix| u64::from_str_radix(value, radix).unwrap_or(u64::MAX),
        |value| value.wrapping_neg(),
    );
    match parse_res {
        Ok((value, len)) => {
            if !endptr.is_null() && env.mem.try_write(endptr, (str + len).cast_mut()).is_none() {
                set_errno(env, EFAULT);
                return 0;
            }
            value
        }
        Err(_) => {
            if !endptr.is_null() && env.mem.try_write(endptr, str.cast_mut()).is_none() {
                set_errno(env, EFAULT);
                return 0;
            }
            0
        }
    }
}
fn strtol(env: &mut Environment, str: ConstPtr<u8>, endptr: MutPtr<MutPtr<u8>>, base: i32) -> i32 {
    set_errno(env, 0);
    if env.mem.try_cstr_at_owned(str).is_none()
        || (!endptr.is_null()
            && !env.mem.is_valid_guest_range(endptr.cast_const().cast_void(), crate::mem::guest_size_of::<MutPtr<u8>>()))
    {
        set_errno(env, EFAULT);
        return 0;
    }
    let (result, consumed) = match strtol_inner(env, str, base as u32) {
        Ok((value, length)) => (value, length),
        Err(_) => (0, 0),
    };
    if !endptr.is_null() && env.mem.try_write(endptr, (str + consumed).cast_mut()).is_none() {
        set_errno(env, EFAULT);
        return 0;
    }
    result
}

fn strtoll(env: &mut Environment, str: ConstPtr<u8>, endptr: MutPtr<MutPtr<u8>>, base: i32) -> i64 {
    set_errno(env, 0);
    if env.mem.try_cstr_at_owned(str).is_none()
        || (!endptr.is_null() && !env.mem.is_valid_guest_range(endptr.cast_const().cast_void(), crate::mem::guest_size_of::<MutPtr<u8>>()))
    {
        set_errno(env, EFAULT);
        return 0;
    }
    if base != 0 && !(2..=36).contains(&base) {
        set_errno(env, EINVAL);
        if !endptr.is_null() { let _ = env.mem.try_write(endptr, str.cast_mut()); }
        return 0;
    }
    let parse_res = str_to_int_inner_generic(
        env,
        |env, s, idx| env.mem.try_read(s + idx).ok_or(()),
        |_, _, _| (),
        str.cast_mut(),
        0,
        base as u32,
        u32::MAX,
        |value, radix| i64::from_str_radix(value, radix).unwrap_or(i64::MAX),
        |value| value.checked_mul(-1).unwrap_or(i64::MIN),
    );
    match parse_res {
        Ok((value, len)) => {
            if !endptr.is_null() && env.mem.try_write(endptr, (str + len).cast_mut()).is_none() {
                set_errno(env, EFAULT);
                return 0;
            }
            value
        }
        Err(_) => {
            if !endptr.is_null() && env.mem.try_write(endptr, str.cast_mut()).is_none() {
                set_errno(env, EFAULT);
                return 0;
            }
            0
        }
    }
}
fn wcstol(
    env: &mut Environment,
    nptr: ConstPtr<wchar_t>,
    endptr: MutPtr<MutPtr<wchar_t>>,
    base: i32,
) -> i32 {
    set_errno(env, 0);
    let locale = setlocale(env, LC_CTYPE, Ptr::null());
    if env.mem.try_read(locale) != Some(b'C') {
        set_errno(env, EINVAL); return 0;
    }
    let Some(bytes) = try_wide_c_string_ascii(env, nptr) else {
        set_errno(env, EFAULT); return 0;
    };
    if !endptr.is_null() && !env.mem.is_valid_guest_range(endptr.cast_const().cast_void(), crate::mem::guest_size_of::<MutPtr<wchar_t>>()) {
        set_errno(env, EFAULT); return 0;
    }
    if base != 0 && !(2..=36).contains(&base) {
        set_errno(env, EINVAL);
        if !endptr.is_null() { let _ = env.mem.try_write(endptr, nptr.cast_mut()); }
        return 0;
    }
    let Some(size) = GuestUSize::try_from(bytes.len()).ok().and_then(|n| n.checked_add(1)) else {
        set_errno(env, EOVERFLOW); return 0;
    };
    let temp = env.mem.alloc(size).cast::<u8>();
    if temp.is_null() { set_errno(env, ENOMEM); return 0; }
    if env.mem.copy_to_guest(temp.cast(), &bytes).is_none() || env.mem.try_write(temp + (size - 1), 0u8).is_none() {
        env.mem.free(temp.cast()); set_errno(env, EFAULT); return 0;
    }
    let parsed = strtol_inner(env, temp.cast_const(), base as u32);
    env.mem.free(temp.cast());
    match parsed {
        Ok((value, length)) => {
            if !endptr.is_null() && env.mem.try_write(endptr, (nptr + length).cast_mut()).is_none() {
                set_errno(env, EFAULT); return 0;
            }
            value
        }
        Err(_) => {
            if !endptr.is_null() { let _ = env.mem.try_write(endptr, nptr.cast_mut()); }
            0
        }
    }
}
fn realpath(
    env: &mut Environment,
    file_name: ConstPtr<u8>,
    resolve_name: MutPtr<u8>,
) -> MutPtr<u8> {
    set_errno(env, 0);
    if resolve_name.is_null() {
        set_errno(env, EFAULT);
        return Ptr::null();
    }
    let Some(file_name_str) = env.mem.try_cstr_at_utf8_owned(file_name) else {
        set_errno(env, EFAULT);
        return Ptr::null();
    };
    let resolved = resolve_path(
        GuestPath::new(&file_name_str),
        Some(env.fs.working_directory()),
    );
    let result = format!("/{}", resolved.join("/"));
    let Ok(result_len) = GuestUSize::try_from(result.len()) else {
        set_errno(env, EOVERFLOW);
        return Ptr::null();
    };
    let Some(required) = result_len.checked_add(1) else {
        set_errno(env, EOVERFLOW);
        return Ptr::null();
    };
    if !env.mem.is_valid_guest_range(resolve_name.cast_const().cast_void(), required) {
        set_errno(env, EFAULT);
        return Ptr::null();
    }
    if env.mem.copy_to_guest(resolve_name.cast_void(), result.as_bytes()).is_none()
        || env.mem.try_write(resolve_name + result_len, b'\0').is_none()
    {
        set_errno(env, EFAULT);
        return Ptr::null();
    }
    log_dbg!("realpath resolved '{}'", result);
    resolve_name
}

pub fn mbstowcs(
    env: &mut Environment,
    pwcs: MutPtr<wchar_t>,
    s: ConstPtr<u8>,
    n: GuestUSize,
) -> GuestUSize {
    set_errno(env, 0);
    let Some(source) = env.mem.try_cstr_at_owned(s) else {
        set_errno(env, EFAULT);
        return GuestUSize::MAX;
    };
    let Ok(source_len) = GuestUSize::try_from(source.len()) else {
        set_errno(env, EOVERFLOW);
        return GuestUSize::MAX;
    };
    let to_write = source_len.min(n);
    if to_write > 0 || to_write < n {
        if pwcs.is_null() {
            set_errno(env, EFAULT);
            return GuestUSize::MAX;
        }
        let Some(units) = to_write.checked_add(if to_write < n { 1 } else { 0 }) else {
            set_errno(env, EOVERFLOW);
            return GuestUSize::MAX;
        };
        let Some(bytes) = units.checked_mul(crate::mem::guest_size_of::<wchar_t>()) else {
            set_errno(env, EOVERFLOW);
            return GuestUSize::MAX;
        };
        if !env.mem.is_valid_guest_range(pwcs.cast_const().cast_void(), bytes) {
            set_errno(env, EFAULT);
            return GuestUSize::MAX;
        }
        for (i, byte) in source.iter().take(to_write as usize).enumerate() {
            if env.mem.try_write(pwcs + i as GuestUSize, *byte as wchar_t).is_none() {
                set_errno(env, EFAULT);
                return GuestUSize::MAX;
            }
        }
        if to_write < n && env.mem.try_write(pwcs + to_write, wchar_t::default()).is_none() {
            set_errno(env, EFAULT);
            return GuestUSize::MAX;
        }
    }
    to_write
}

fn wcstombs(
    env: &mut Environment,
    s: ConstPtr<u8>,
    pwcs: MutPtr<wchar_t>,
    n: GuestUSize,
) -> GuestUSize {
    set_errno(env, 0);
    if n == 0 {
        return 0;
    }
    let mut bytes = Vec::new();
    let mut offset: GuestUSize = 0;
    let mut terminated = false;
    loop {
        let Some(ch) = env.mem.try_read(pwcs + offset) else {
            set_errno(env, EFAULT);
            return GuestUSize::MAX;
        };
        if ch == 0 {
            terminated = true;
            break;
        }
        let Ok(byte) = u8::try_from(ch) else {
            set_errno(env, EINVAL);
            return GuestUSize::MAX;
        };
        if !byte.is_ascii() {
            set_errno(env, EINVAL);
            return GuestUSize::MAX;
        }
        if bytes.try_reserve(1).is_err() {
            set_errno(env, ENOMEM);
            return GuestUSize::MAX;
        }
        bytes.push(byte);
        if GuestUSize::try_from(bytes.len()).ok() == Some(n) {
            break;
        }
        let Some(next) = offset.checked_add(1) else {
            set_errno(env, EOVERFLOW);
            return GuestUSize::MAX;
        };
        offset = next;
    }
    let Ok(len) = GuestUSize::try_from(bytes.len()) else {
        set_errno(env, EOVERFLOW);
        return GuestUSize::MAX;
    };
    let written = len;
    let Some(required) = written.checked_add(if terminated { 1 } else { 0 }) else {
        set_errno(env, EOVERFLOW);
        return GuestUSize::MAX;
    };
    if required > 0 && !env.mem.is_valid_guest_range(s.cast_mut().cast_void(), required) {
        set_errno(env, EFAULT);
        return GuestUSize::MAX;
    }
    if env.mem.copy_to_guest(s.cast_mut().cast_void(), &bytes[..written as usize]).is_none() {
        set_errno(env, EFAULT);
        return GuestUSize::MAX;
    }
    if terminated && env.mem.try_write((s + written).cast_mut(), b'\0').is_none() {
        set_errno(env, EFAULT);
        return GuestUSize::MAX;
    }
    written
}

fn system(env: &mut Environment, cmd: ConstPtr<u8>) -> i32 {
    set_errno(env, 0);
    if cmd.is_null() {
        // This runtime does not provide a command processor.
        return 0;
    }
    let Some(command) = env.mem.try_cstr_at_utf8_owned(cmd) else {
        set_errno(env, EFAULT);
        return -1;
    };
    log!("system({:?})", command);
    // Never execute guest command strings in the host process.
    set_errno(env, ENOTSUP);
    -1
}

fn fcvt(
    env: &mut Environment,
    value: f64,
    ndigit: i32,
    decpt: MutPtr<i32>,
    sign: MutPtr<i32>,
) -> MutPtr<u8> {
    set_errno(env, 0);
    log_dbg!("fcvt({}, {}, {:?}, {:?})", value, ndigit, decpt, sign);

    if decpt.is_null()
        || sign.is_null()
        || !env.mem.is_valid_guest_range(decpt.cast_const().cast_void(), crate::mem::guest_size_of::<i32>())
        || !env.mem.is_valid_guest_range(sign.cast_const().cast_void(), crate::mem::guest_size_of::<i32>())
    {
        set_errno(env, EFAULT);
        return Ptr::null();
    }
    // The implementation uses a fixed 64-byte per-environment result buffer.
    if ndigit <= 0 || ndigit >= 63 || !value.is_finite() {
        set_errno(env, EINVAL);
        return Ptr::null();
    }

    let mut formatted = format!("{:.1$}", value.abs(), ndigit as usize);
    let Some(dot_idx) = formatted.find('.') else {
        set_errno(env, EOVERFLOW);
        return Ptr::null();
    };
    formatted.remove(dot_idx);
    let leading_zeros_trimmed = formatted.trim_start_matches('0');
    let leading_zeros_idx = formatted.len() - leading_zeros_trimmed.len();
    let zero_digits;
    let digits = if value == 0.0 {
        zero_digits = "0".repeat(ndigit as usize);
        zero_digits.as_str()
    } else if leading_zeros_trimmed.is_empty() {
        "0"
    } else {
        leading_zeros_trimmed
    };
    let Ok(len) = GuestUSize::try_from(digits.len()) else {
        set_errno(env, EOVERFLOW);
        return Ptr::null();
    };
    let Some(required) = len.checked_add(1) else {
        set_errno(env, EOVERFLOW);
        return Ptr::null();
    };
    if required > 64 {
        set_errno(env, EOVERFLOW);
        return Ptr::null();
    }

    let mut buffer = match env.libc_state.stdlib.fcvt_buf {
        Some(buffer) => buffer,
        None => Ptr::null(),
    };
    if buffer.is_null() {
        buffer = env.mem.alloc(64).cast();
        if buffer.is_null() {
            set_errno(env, ENOMEM);
            return Ptr::null();
        }
        env.libc_state.stdlib.fcvt_buf = Some(buffer);
    }

    let decimal_position = if value == 0.0 {
        0
    } else {
        dot_idx as i32 - leading_zeros_idx as i32
    };
    if env.mem.try_write(sign, if value.is_sign_negative() { 1 } else { 0 }).is_none()
        || env.mem.try_write(decpt, decimal_position).is_none()
        || env.mem.copy_to_guest(buffer.cast_void(), digits.as_bytes()).is_none()
        || env.mem.try_write(buffer + len, b'\0').is_none()
    {
        set_errno(env, EFAULT);
        return Ptr::null();
    }
    buffer
}

/// Replaces the `X`s at the end of `template` to make the name of a file
/// that doesn't exist yet. Like iOS, it doesn't create the file.
fn mktemp(env: &mut Environment, template: MutPtr<u8>) -> MutPtr<u8> {
    set_errno(env, 0);
    let Some(mut name) = env.mem.try_cstr_at_owned(template.cast_const()) else {
        set_errno(env, EFAULT);
        return Ptr::null();
    };
    let x_count = name.iter().rev().take_while(|&&c| c == b'X').count();
    let start = name.len() - x_count;

    // As on iOS, a missing folder is fine (only mkstemp() checks), but not
    // one that's a file, where looking the name up fails.
    if let Some(slash) = name.iter().rposition(|&c| c == b'/') {
        let folder = String::from_utf8_lossy(&name[..slash.max(1)]).into_owned();
        let folder = GuestPath::new(&folder);
        if env.fs.exists(folder) && !env.fs.is_dir(folder) {
            set_errno(env, ENOTDIR);
            return Ptr::null();
        }
    }

    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    for _ in 0..1000 {
        let random = uuid::Uuid::new_v4().as_u128();
        for (i, c) in name[start..].iter_mut().enumerate() {
            *c = CHARS[((random >> (i % 21 * 6)) % CHARS.len() as u128) as usize];
        }
        let path = String::from_utf8_lossy(&name).into_owned();
        if !env.fs.exists(GuestPath::new(&path)) {
            if env.mem.copy_to_guest(template.cast_void(), &name).is_none() {
                set_errno(env, EFAULT);
                return Ptr::null();
            }
            log_dbg!("mktemp() => {:?}", path);
            return template;
        }
        if x_count == 0 {
            break;
        }
    }
    set_errno(env, EEXIST);
    Ptr::null()
}

/// `libgen.h`: the last part of a path. As on iOS, it's in a buffer that the
/// next call overwrites.
fn basename(env: &mut Environment, path: ConstPtr<u8>) -> MutPtr<u8> {
    const MAXPATHLEN: GuestUSize = 1024;
    set_errno(env, 0);
    let path = if path.is_null() {
        Vec::new()
    } else if let Some(path) = env.mem.try_cstr_at_owned(path) {
        path
    } else {
        set_errno(env, EFAULT);
        return Ptr::null();
    };
    let trimmed = &path[..path.iter().rposition(|&c| c != b'/').map_or(0, |i| i + 1)];
    let result = if path.is_empty() {
        b".".to_vec()
    } else if trimmed.is_empty() {
        b"/".to_vec()
    } else {
        let start = trimmed.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1);
        trimmed[start..].to_vec()
    };
    if result.len() as GuestUSize >= MAXPATHLEN {
        set_errno(env, ENAMETOOLONG);
        return Ptr::null();
    }

    let mut buffer = match env.libc_state.stdlib.basename_buf {
        Some(buffer) => buffer,
        None => Ptr::null(),
    };
    if buffer.is_null() {
        buffer = env.mem.alloc(MAXPATHLEN).cast();
        if buffer.is_null() {
            set_errno(env, ENOMEM);
            return Ptr::null();
        }
        env.libc_state.stdlib.basename_buf = Some(buffer);
    }
    let Ok(len) = GuestUSize::try_from(result.len()) else {
        set_errno(env, EOVERFLOW);
        return Ptr::null();
    };
    if env.mem.copy_to_guest(buffer.cast_void(), &result).is_none()
        || env.mem.try_write(buffer + len, b'\0').is_none()
    {
        set_errno(env, EFAULT);
        return Ptr::null();
    }
    buffer
}

pub const CONSTANTS: ConstantExports = &[(
    "___stack_chk_guard",
    // The canary that stack-protected code puts in each stack frame. iOS
    // picks a random one; any nonzero value works.
    HostConstant::Custom(|env| env.mem.alloc_and_write(0x00ff0a0du32).cast().cast_const()),
)];

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(__stack_chk_fail()),
    export_c_func!(malloc(_)),
    export_c_func!(malloc_size(_)),
    export_c_func!(calloc(_, _)),
    export_c_func!(valloc(_)),
    export_c_func!(realloc(_, _)),
    export_c_func!(free(_)),
    export_c_func!(atexit(_)),
    export_c_func!(atoi(_)),
    export_c_func!(atol(_)),
    export_c_func!(atof(_)),
    export_c_func!(strtod(_, _)),
    export_c_func!(srand(_)),
    export_c_func!(sranddev()),
    export_c_func!(rand()),
    export_c_func!(rand_r(_)),
    export_c_func!(srandom(_)),
    export_c_func!(random()),
    export_c_func!(arc4random()),
    export_c_func!(div(_, _)),
    export_c_func!(getenv(_)),
    export_c_func!(setenv(_, _, _)),
    export_c_func!(unsetenv(_)),
    export_c_func!(exit(_)),
    export_c_func!(__assert_rtn(_, _, _, _)),
    export_c_func!(bsearch(_, _, _, _, _)),
    export_c_func!(strtof(_, _)),
    export_c_func!(strtoul(_, _, _)),
    export_c_func!(wcstoul(_, _, _)),
    export_c_func!(strtoull(_, _, _)),
    export_c_func!(strtol(_, _, _)),
    export_c_func!(strtoll(_, _, _)),
    export_c_func!(wcstol(_, _, _)),
    export_c_func!(realpath(_, _)),
    export_c_func_aliased!("realpath$DARWIN_EXTSN", realpath(_, _)),
    export_c_func!(mbstowcs(_, _, _)),
    export_c_func!(wcstombs(_, _, _)),
    export_c_func!(system(_)),
    export_c_func!(fcvt(_, _, _, _)),
    export_c_func!(mktemp(_)),
    export_c_func!(basename(_)),
];

/// A simple wrapper around [atof_inner_generic] for the case of C string.
pub fn atof_inner(
    env: &mut Environment,
    s: ConstPtr<u8>,
) -> Result<(f64, u32), <f64 as FromStr>::Err> {
    atof_inner_generic(
        env,
        |env, s, idx| env.mem.try_read(s + idx).ok_or(()),
        |_, _, _| (),
        s.cast_mut(),
        0,
    )
}

#[allow(rustdoc::broken_intra_doc_links)] // https://github.com/rust-lang/rust/issues/83049
/// Generic implementation of a conversion helper to `double`.
///
/// `getc_fn` is a callback to get next character from `subject`.
/// 3rd parameter in this callback is a index which is safe to ignore
/// (for example, in case of a file stream).
/// Error signifies an abnormal stop of input,
/// such as [crate::libc::stdio::EOF] in the file stream.
/// Note: `'\0'` does not necessary expect to produce an error!
///
/// `ungetc_fn` is a callback to un-get character from `subject`.
/// Could be ignored entirely (for example, in case of a string).
///
/// `subject` is either C string or file stream (for now).
///
/// `offset` defines an offset in `subject` from which conversion starts.
/// Could be ignored entirely (for example, in case of a file stream).
///
/// Returns a tuple containing the parsed number and the length of the number in
/// the string.
///
/// See also a TODO comment in [str_to_int_inner_generic].
pub fn atof_inner_generic<
    T,
    U,
    F1: Fn(&mut Environment, MutPtr<U>, GuestUSize) -> Result<T, ()>,
    F2: Fn(&mut Environment, MutPtr<U>, u8), // TODO: make last param generic too?
>(
    env: &mut Environment,
    getc_fn: F1,
    ungetc_fn: F2,
    subject: MutPtr<U>,
    offset: GuestUSize,
) -> Result<(f64, u32), <f64 as FromStr>::Err>
where
    u8: From<T>,
{
    let mut whitespace_len = 0;
    let mut len = 0;
    let mut chars = Vec::new();

    // Helper is needed to support early returns on `getc_fn` errors
    // (e.g. EOF in the input stream)
    // We don't care about return of helper because modified vars are
    // captured indirectly.
    let _ = || -> Result<(), ()> {
        // atof() is similar to atoi().
        // FIXME: no C99 hexfloat, INF, NAN support
        match count_whitespace_generic(env, &getc_fn, &ungetc_fn, subject, offset) {
            Ok(count) => {
                whitespace_len = count;
            }
            Err(count) => {
                whitespace_len = count;
                return Err(());
            }
        }

        let maybe_sign: u8 = getc_fn(env, subject, offset + whitespace_len + len)?.into();
        if maybe_sign == b'+' || maybe_sign == b'-' || maybe_sign.is_ascii_digit() {
            chars.push(maybe_sign);
            len += 1;
        } else {
            ungetc_fn(env, subject, maybe_sign);
        }

        let mut curr: u8 = getc_fn(env, subject, offset + whitespace_len + len)?.into();
        while (curr as char).is_ascii_digit() {
            chars.push(curr);
            len += 1;
            curr = getc_fn(env, subject, offset + whitespace_len + len)?.into();
        }

        // TODO: assert C locale
        if curr == b'.' {
            chars.push(curr);
            len += 1;
            curr = getc_fn(env, subject, offset + whitespace_len + len)?.into();
            while (curr as char).is_ascii_digit() {
                chars.push(curr);
                len += 1;
                curr = getc_fn(env, subject, offset + whitespace_len + len)?.into();
            }
        }

        if curr.eq_ignore_ascii_case(&b'e') {
            chars.push(curr);
            len += 1;

            let maybe_sign: u8 = getc_fn(env, subject, offset + whitespace_len + len)?.into();
            if maybe_sign == b'+' || maybe_sign == b'-' || maybe_sign.is_ascii_digit() {
                chars.push(maybe_sign);
                len += 1;
            } else {
                ungetc_fn(env, subject, maybe_sign);
            }

            curr = getc_fn(env, subject, offset + whitespace_len + len)?.into();
            while (curr as char).is_ascii_digit() {
                chars.push(curr);
                len += 1;
                curr = getc_fn(env, subject, offset + whitespace_len + len)?.into();
            }
        }
        ungetc_fn(env, subject, curr);

        assert_eq!(chars.len() as u32, len);
        Ok(())
    }();

    let s = String::from_utf8_lossy(&chars);
    log_dbg!("atof_inner_generic('{}')", s);
    s.parse().map(|result| (result, whitespace_len + len))
}

/// A simple wrapper around [str_to_int_inner_generic]
/// for the case of C string and i32.
pub fn strtol_inner(env: &mut Environment, str: ConstPtr<u8>, base: u32) -> Result<(i32, u32), ()> {
    if base != 0 && !(2..=36).contains(&base) { return Err(()); }
    str_to_int_inner_generic(
        env,
        |env, s, idx| env.mem.try_read(s + idx).ok_or(()),
        |_, _, _| (), // could be ignored
        str.cast_mut(),
        0, // starting offset
        base,
        u32::MAX, // max_length
        |s, base| i32::from_str_radix(s, base).unwrap_or(i32::MAX),
        |num| num.checked_mul(-1).unwrap_or(i32::MIN),
    )
}

#[allow(rustdoc::broken_intra_doc_links)] // https://github.com/rust-lang/rust/issues/83049
/// Generic implementation of a conversion helper from string to an integer.
///
/// `getc_fn` is a callback to get next character from `subject`.
/// 3rd parameter in this callback is a index which is safe to ignore
/// (for example, in case of a file stream).
/// Error signifies an abnormal stop of input,
/// such as [crate::libc::stdio::EOF] in the file stream.
/// Note: `'\0'` does not necessary expect to produce an error!
///
/// `ungetc_fn` is a callback to un-get character from `subject`.
/// Could be ignored entirely (for example, in case of a string).
///
/// `subject` is either C string or file stream (for now).
///
/// `offset` defines an offset in `subject` from which conversion starts.
/// Could be ignored entirely (for example, in case of a file stream).
///
/// `base` of conversion.
/// Is mutable because in case of base 0 we need to auto-detect it.
///
/// `from_str_radix_fn` is a callback to actually convert accumulated string
/// to the number.
///
/// `negation_fn` is a callback which specifies how '-' is treated.
///
/// Returns a tuple containing the parsed number in the given base and
/// the length of the number in the string.
///
/// Right now this function is a bit of the mess... We bridge together the
/// worlds of string indexing and file stream processing with questionable
/// results. We have fair amount of integration tests for `strtoul`
/// and `sscanf`/`fscanf`, but some of corner cases are definitely not covered.
/// One idea for cleaning that would be to fully embrace `getc`/`ungetc`
/// approach and get rid of indexing.
/// (Like, let caller to deal with indexing and override `offset` somehow?)
/// TODO: find a more powerful abstraction for generalization
#[allow(clippy::too_many_arguments)]
pub fn str_to_int_inner_generic<
    T,
    U,
    Q,
    F1: Fn(&mut Environment, MutPtr<U>, GuestUSize) -> Result<T, ()>,
    F2: Fn(&mut Environment, MutPtr<U>, u8), // TODO: make last param generic too?
    F3: Fn(&str, u32) -> Q,
    F4: Fn(Q) -> Q,
>(
    env: &mut Environment,
    getc_fn: F1,
    ungetc_fn: F2,
    subject: MutPtr<U>,
    offset: GuestUSize,
    mut base: u32,
    max_length: GuestUSize,
    from_str_radix_fn: F3,
    negation_fn: F4,
) -> Result<(Q, u32), ()>
where
    u8: From<T>,
    Q: Default,
{
    let mut whitespace_len = 0;
    let mut len = 0;
    let mut sign = None;
    let mut prefix_length = 0;
    let mut chars = Vec::new();

    // Helper is needed to support early returns on `getc_fn` errors
    // (e.g. EOF in the input stream)
    // We don't care about return of helper because modified vars are
    // captured indirectly.
    let _ = || -> Result<(), ()> {
        // strtol() doesn't work with a null-terminated string,
        // instead it stops once it hits something that's not a digit,
        // so we have to do some parsing ourselves.
        match count_whitespace_generic(env, &getc_fn, &ungetc_fn, subject, offset) {
            Ok(count) => {
                whitespace_len = count;
            }
            Err(count) => {
                whitespace_len = count;
                return Err(());
            }
        }

        let maybe_sign: u8 = getc_fn(env, subject, offset + whitespace_len + len)?.into();
        if maybe_sign == b'+' || maybe_sign == b'-' {
            sign = Some(maybe_sign);
            prefix_length += 1;
            len += 1;
            if len == max_length {
                return Ok(());
            }
        } else {
            ungetc_fn(env, subject, maybe_sign);
        }
        // We need to do base detection before we can start counting
        // the number length, but after we maybe skipped the sign
        // TODO: detect base and skip prefix in one pass
        if base == 0 {
            let curr: u8 = getc_fn(env, subject, offset + whitespace_len + len)?.into();
            base = if curr == b'0' {
                let next: u8 = getc_fn(env, subject, offset + whitespace_len + len + 1)?.into();
                ungetc_fn(env, subject, next);
                ungetc_fn(env, subject, curr);
                if next == b'x' || next == b'X' {
                    16
                } else {
                    8
                }
            } else {
                ungetc_fn(env, subject, curr);
                10
            }
        }
        // Skipping prefix if needed
        if base == 8 || base == 16 {
            let curr: u8 = getc_fn(env, subject, offset + whitespace_len + len)?.into();
            if curr == b'0' {
                len += 1;
                if len == max_length {
                    return Ok(());
                }
                prefix_length += 1;
                if base == 16 {
                    let next: u8 = getc_fn(env, subject, offset + whitespace_len + len)?.into();
                    if next == b'x' || next == b'X' {
                        len += 1;
                        if len == max_length {
                            return Ok(());
                        }
                        prefix_length += 1;
                    } else {
                        ungetc_fn(env, subject, next);
                    }
                } else {
                    ungetc_fn(env, subject, curr);
                }
            } else {
                ungetc_fn(env, subject, curr);
            }
        }
        let mut curr: u8 = getc_fn(env, subject, offset + whitespace_len + len)?.into();
        while (curr as char).is_digit(base) {
            chars.push(curr);
            len += 1;
            if len == max_length {
                return Ok(());
            }
            curr = getc_fn(env, subject, offset + whitespace_len + len)?.into();
        }
        ungetc_fn(env, subject, curr);
        if chars.len() as u32 != len - prefix_length {
            return Err(());
        }
        Ok(())
    }();

    let Ok(s) = std::str::from_utf8(&chars) else { return Err(()); };
    log_dbg!("strtol_inner_generic('{}', {})", s, base);

    if !(2..=36).contains(&base) {
        return Err(());
    }
    let magnitude_len = len - prefix_length;
    let res = if magnitude_len > 0 {
        // TODO: set errno on range errors
        let mut res = from_str_radix_fn(s, base);
        if sign == Some(b'-') {
            res = negation_fn(res);
        }
        res
    } else {
        // Special case - prefix of invalid octal number is a valid number 0
        if base == 8 && prefix_length > 0 {
            return Ok((Q::default(), whitespace_len + prefix_length));
        }
        return Err(());
    };
    Ok((res, whitespace_len + len))
}
