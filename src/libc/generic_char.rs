/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Generic versions of string functions for use by [super::string] and
//! [super::wchar].

use crate::libc::errno::{set_errno, EFAULT, EOVERFLOW, ENOMEM};
use crate::mem::{guest_size_of, ConstPtr, GuestUSize, MutPtr, Ptr, SafeRead, SafeWrite};
use crate::Environment;
use std::cmp::Ordering;
use std::fmt::Debug;

/// This type is never actually constructed, it just enables us to move all the
/// bounds on `T` to the `impl` block.
pub(super) struct GenericChar<T> {
    _spooky: std::marker::PhantomData<T>,
}

impl<T: Copy + Default + Eq + Ord + SafeRead + SafeWrite + Debug> GenericChar<T> {
    fn null() -> T {
        Default::default()
    }

    fn read_c_string(env: &mut Environment, src: ConstPtr<T>) -> Option<Vec<T>> {
        let mut result = Vec::new();
        let mut offset: GuestUSize = 0;
        loop {
            let value = env.mem.try_read(src + offset)?;
            if value == Self::null() { return Some(result); }
            result.try_reserve(1).ok()?;
            result.push(value);
            offset = offset.checked_add(1)?;
        }
    }

    pub(super) fn memset(
        env: &mut Environment,
        dest: MutPtr<T>,
        ch: T,
        count: GuestUSize,
        dest_count: GuestUSize,
    ) -> MutPtr<T> {
        if count > dest_count {
            panic!("buffer overflow!");
        }
        let Some(bytes) = count.checked_mul(guest_size_of::<T>()) else {
            set_errno(env, EOVERFLOW);
            return Ptr::null();
        };
        if bytes > 0 && !env.mem.is_valid_guest_range(dest.cast_const().cast_void(), bytes) {
            set_errno(env, EFAULT);
            return Ptr::null();
        }
        for i in 0..count {
            if env.mem.try_write(dest + i, ch).is_none() {
                set_errno(env, EFAULT);
                return Ptr::null();
            }
        }
        dest
    }

    pub(super) fn memcpy(
        env: &mut Environment,
        dest: MutPtr<T>,
        src: ConstPtr<T>,
        size: GuestUSize,
        dest_size: GuestUSize,
    ) -> MutPtr<T> {
        if size > dest_size {
            panic!("buffer overflow!");
        }
        let Some(bytes) = size.checked_mul(guest_size_of::<T>()) else {
            set_errno(env, EOVERFLOW);
            return Ptr::null();
        };
        if bytes > 0
            && (!env.mem.is_valid_guest_range(dest.cast_const().cast_void(), bytes)
                || !env.mem.is_valid_guest_range(src.cast_void(), bytes))
        {
            set_errno(env, EFAULT);
            return Ptr::null();
        }
        env.mem.memmove(dest.cast(), src.cast(), bytes);
        dest
    }

    pub(super) fn memmove(
        env: &mut Environment,
        dest: MutPtr<T>,
        src: ConstPtr<T>,
        size: GuestUSize,
        dest_size: GuestUSize,
    ) -> MutPtr<T> {
        if size > dest_size {
            panic!("buffer overflow!");
        }
        let Some(bytes) = size.checked_mul(guest_size_of::<T>()) else {
            set_errno(env, EOVERFLOW);
            return Ptr::null();
        };
        if bytes > 0
            && (!env.mem.is_valid_guest_range(dest.cast_const().cast_void(), bytes)
                || !env.mem.is_valid_guest_range(src.cast_void(), bytes))
        {
            set_errno(env, EFAULT);
            return Ptr::null();
        }
        env.mem.memmove(dest.cast(), src.cast(), bytes);
        dest
    }

    pub(super) fn memcmp(
        env: &mut Environment,
        a: ConstPtr<T>,
        b: ConstPtr<T>,
        n: GuestUSize,
    ) -> i32 {
        if n == 0 { return 0; }
        let Some(bytes) = n.checked_mul(guest_size_of::<T>()) else {
            set_errno(env, EOVERFLOW);
            return 0;
        };
        if !env.mem.is_valid_guest_range(a.cast_void(), bytes)
            || !env.mem.is_valid_guest_range(b.cast_void(), bytes)
        {
            set_errno(env, EFAULT);
            return 0;
        }
        for offset in 0..n {
            let (Some(char_a), Some(char_b)) =
                (env.mem.try_read(a + offset), env.mem.try_read(b + offset))
            else {
                set_errno(env, EFAULT);
                return 0;
            };
            match char_a.cmp(&char_b) {
                Ordering::Less => return -1,
                Ordering::Greater => return 1,
                Ordering::Equal => {}
            }
        }
        0
    }

    pub(super) fn memchr(
        env: &mut Environment,
        string: ConstPtr<T>,
        c: T,
        size: GuestUSize,
    ) -> ConstPtr<T> {
        let Some(bytes) = size.checked_mul(guest_size_of::<T>()) else {
            set_errno(env, EOVERFLOW);
            return Ptr::null();
        };
        if bytes > 0 && !env.mem.is_valid_guest_range(string.cast_void(), bytes) {
            set_errno(env, EFAULT);
            return Ptr::null();
        }
        for i in 0..size {
            let Some(value) = env.mem.try_read(string + i) else {
                set_errno(env, EFAULT);
                return Ptr::null();
            };
            if value == c { return string + i; }
        }
        Ptr::null()
    }

    pub(super) fn strlen(env: &mut Environment, s: ConstPtr<T>) -> GuestUSize {
        match Self::read_c_string(env, s) {
            Some(value) => match GuestUSize::try_from(value.len()) {
                Ok(len) => len,
                Err(_) => { set_errno(env, EOVERFLOW); 0 }
            },
            None => { set_errno(env, EFAULT); 0 }
        }
    }

    pub(super) fn strcpy(
        env: &mut Environment, dest: MutPtr<T>, src: ConstPtr<T>, bufsz: GuestUSize,
    ) -> MutPtr<T> {
        let Some(source) = Self::read_c_string(env, src) else { set_errno(env, EFAULT); return Ptr::null(); };
        let Some(required) = GuestUSize::try_from(source.len()).ok().and_then(|n| n.checked_add(1)) else {
            set_errno(env, EOVERFLOW); return Ptr::null();
        };
        if required > bufsz { panic!("Buffer overrun"); }
        let Some(bytes) = required.checked_mul(guest_size_of::<T>()) else {
            set_errno(env, EOVERFLOW); return Ptr::null();
        };
        if !env.mem.is_valid_guest_range(dest.cast_const().cast_void(), bytes) {
            set_errno(env, EFAULT); return Ptr::null();
        }
        for (i, value) in source.into_iter().chain(std::iter::once(Self::null())).enumerate() {
            if env.mem.try_write(dest + i as GuestUSize, value).is_none() {
                set_errno(env, EFAULT); return Ptr::null();
            }
        }
        dest
    }

    pub(super) fn strcat(
        env: &mut Environment, dest: MutPtr<T>, src: ConstPtr<T>, bufsz: GuestUSize,
    ) -> MutPtr<T> {
        let Some(mut destination) = Self::read_c_string(env, dest.cast_const()) else { set_errno(env, EFAULT); return Ptr::null(); };
        let Some(source) = Self::read_c_string(env, src) else { set_errno(env, EFAULT); return Ptr::null(); };
        let Some(required) = destination.len().checked_add(source.len()).and_then(|n| n.checked_add(1)) else {
            set_errno(env, EOVERFLOW); return Ptr::null();
        };
        if required as u128 > bufsz as u128 { panic!("strcat overflowed"); }
        let Some(bytes) = GuestUSize::try_from(required).ok().and_then(|n| n.checked_mul(guest_size_of::<T>())) else {
            set_errno(env, EOVERFLOW); return Ptr::null();
        };
        if !env.mem.is_valid_guest_range(dest.cast_const().cast_void(), bytes) {
            set_errno(env, EFAULT); return Ptr::null();
        }
        destination.extend_from_slice(&source);
        destination.push(Self::null());
        for (i, value) in destination.into_iter().enumerate() {
            if env.mem.try_write(dest + i as GuestUSize, value).is_none() {
                set_errno(env, EFAULT); return Ptr::null();
            }
        }
        dest
    }

    pub(super) fn strspn(
        env: &mut Environment, s: ConstPtr<T>, charset: ConstPtr<T>,
    ) -> GuestUSize {
        let (Some(string), Some(set)) = (Self::read_c_string(env, s), Self::read_c_string(env, charset)) else {
            set_errno(env, EFAULT); return 0;
        };
        let mut count = 0usize;
        for ch in string {
            if !set.contains(&ch) { break; }
            count += 1;
        }
        GuestUSize::try_from(count).unwrap_or_else(|_| { set_errno(env, EOVERFLOW); 0 })
    }

    pub(super) fn strcspn(
        env: &mut Environment, s: ConstPtr<T>, charset: ConstPtr<T>,
    ) -> GuestUSize {
        let (Some(string), Some(set)) = (Self::read_c_string(env, s), Self::read_c_string(env, charset)) else {
            set_errno(env, EFAULT); return 0;
        };
        let count = string.iter().take_while(|ch| !set.contains(ch)).count();
        GuestUSize::try_from(count).unwrap_or_else(|_| { set_errno(env, EOVERFLOW); 0 })
    }

    pub(super) fn strncpy(
        env: &mut Environment,
        dest: MutPtr<T>,
        src: ConstPtr<T>,
        size: GuestUSize,
        dest_size: GuestUSize,
    ) -> MutPtr<T> {
        if dest_size < size {
            panic!("Buffer overflow");
        }
        let Some(bytes) = size.checked_mul(guest_size_of::<T>()) else {
            set_errno(env, EOVERFLOW);
            return Ptr::null();
        };
        if bytes > 0 && !env.mem.is_valid_guest_range(dest.cast_const().cast_void(), bytes) {
            set_errno(env, EFAULT);
            return Ptr::null();
        }
        let mut ended = false;
        for i in 0..size {
            let value = if ended {
                Self::null()
            } else {
                let Some(ch) = env.mem.try_read(src + i) else {
                    set_errno(env, EFAULT);
                    return Ptr::null();
                };
                if ch == Self::null() { ended = true; }
                ch
            };
            if env.mem.try_write(dest + i, value).is_none() {
                set_errno(env, EFAULT);
                return Ptr::null();
            }
        }
        dest
    }

    pub(super) fn strdup(env: &mut Environment, src: ConstPtr<T>) -> MutPtr<T> {
        let Some(source) = Self::read_c_string(env, src) else { set_errno(env, EFAULT); return Ptr::null(); };
        let Some(count) = GuestUSize::try_from(source.len()).ok().and_then(|n| n.checked_add(1)) else {
            set_errno(env, EOVERFLOW); return Ptr::null();
        };
        let Some(bytes) = count.checked_mul(guest_size_of::<T>()) else { set_errno(env, EOVERFLOW); return Ptr::null(); };
        let new = env.mem.alloc(bytes).cast::<T>();
        if new.is_null() { set_errno(env, ENOMEM); return Ptr::null(); }
        for (i, value) in source.into_iter().chain(std::iter::once(Self::null())).enumerate() {
            if env.mem.try_write(new + i as GuestUSize, value).is_none() {
                env.mem.free(new.cast());
                set_errno(env, EFAULT);
                return Ptr::null();
            }
        }
        new
    }

    pub(super) fn strcmp(env: &mut Environment, a: ConstPtr<T>, b: ConstPtr<T>) -> i32 {
        let (Some(a), Some(b)) = (Self::read_c_string(env, a), Self::read_c_string(env, b)) else {
            set_errno(env, EFAULT); return 0;
        };
        match a.cmp(&b) { Ordering::Less => -1, Ordering::Equal => 0, Ordering::Greater => 1 }
    }

    pub(super) fn strncmp(
        env: &mut Environment, a: ConstPtr<T>, b: ConstPtr<T>, n: GuestUSize,
    ) -> i32 {
        if n == 0 { return 0; }
        for offset in 0..n {
            let (Some(char_a), Some(char_b)) = (env.mem.try_read(a + offset), env.mem.try_read(b + offset)) else {
                set_errno(env, EFAULT); return 0;
            };
            match char_a.cmp(&char_b) {
                Ordering::Less => return -1,
                Ordering::Greater => return 1,
                Ordering::Equal if char_a == Self::null() => return 0,
                Ordering::Equal => {}
            }
        }
        0
    }

    pub(super) fn strncat(
        env: &mut Environment, s1: MutPtr<T>, s2: ConstPtr<T>, n: GuestUSize,
    ) -> MutPtr<T> {
        let Some(mut first) = Self::read_c_string(env, s1.cast_const()) else { set_errno(env, EFAULT); return Ptr::null(); };
        let mut second = Vec::new();
        for i in 0..n {
            let Some(ch) = env.mem.try_read(s2 + i) else { set_errno(env, EFAULT); return Ptr::null(); };
            if ch == Self::null() { break; }
            if second.try_reserve(1).is_err() { set_errno(env, ENOMEM); return Ptr::null(); }
            second.push(ch);
        }
        let Some(required) = first.len().checked_add(second.len()).and_then(|v| v.checked_add(1)) else {
            set_errno(env, EOVERFLOW); return Ptr::null();
        };
        let Some(bytes) = GuestUSize::try_from(required).ok().and_then(|v| v.checked_mul(guest_size_of::<T>())) else {
            set_errno(env, EOVERFLOW); return Ptr::null();
        };
        if !env.mem.is_valid_guest_range(s1.cast_const().cast_void(), bytes) {
            set_errno(env, EFAULT); return Ptr::null();
        }
        first.extend_from_slice(&second);
        first.push(Self::null());
        for (i, value) in first.into_iter().enumerate() {
            if env.mem.try_write(s1 + i as GuestUSize, value).is_none() {
                set_errno(env, EFAULT); return Ptr::null();
            }
        }
        s1
    }

    pub(super) fn strstr(
        env: &mut Environment, string: ConstPtr<T>, substring: ConstPtr<T>,
    ) -> ConstPtr<T> {
        let (Some(haystack), Some(needle)) = (Self::read_c_string(env, string), Self::read_c_string(env, substring)) else {
            set_errno(env, EFAULT); return Ptr::null();
        };
        if needle.is_empty() { return string; }
        if needle.len() > haystack.len() { return Ptr::null(); }
        for offset in 0..=haystack.len() - needle.len() {
            if haystack[offset..offset + needle.len()] == needle[..] {
                return string + offset as GuestUSize;
            }
        }
        Ptr::null()
    }

    pub(super) fn strchr(env: &mut Environment, string: ConstPtr<T>, char: T) -> ConstPtr<T> {
        let Some(value) = Self::read_c_string(env, string) else { set_errno(env, EFAULT); return Ptr::null(); };
        if char == Self::null() { return string + value.len() as GuestUSize; }
        value.iter().position(|ch| *ch == char)
            .map(|offset| string + offset as GuestUSize).unwrap_or_else(Ptr::null)
    }

    pub(super) fn strrchr(env: &mut Environment, string: ConstPtr<T>, char: T) -> ConstPtr<T> {
        let Some(value) = Self::read_c_string(env, string) else { set_errno(env, EFAULT); return Ptr::null(); };
        if char == Self::null() { return string + value.len() as GuestUSize; }
        value.iter().rposition(|ch| *ch == char)
            .map(|offset| string + offset as GuestUSize).unwrap_or_else(Ptr::null)
    }

    pub(super) fn strpbrk(
        env: &mut Environment, string: ConstPtr<T>, charset: ConstPtr<T>,
    ) -> ConstPtr<T> {
        let (Some(value), Some(set)) = (Self::read_c_string(env, string), Self::read_c_string(env, charset)) else {
            set_errno(env, EFAULT); return Ptr::null();
        };
        value.iter().position(|ch| set.contains(ch))
            .map(|offset| string + offset as GuestUSize).unwrap_or_else(Ptr::null)
    }

    pub(super) fn strlcpy(
        env: &mut Environment, dst: MutPtr<T>, src: ConstPtr<T>, size: GuestUSize,
    ) -> GuestUSize {
        let Some(source) = Self::read_c_string(env, src) else { set_errno(env, EFAULT); return 0; };
        let Ok(source_len) = GuestUSize::try_from(source.len()) else { set_errno(env, EOVERFLOW); return 0; };
        if size == 0 { return source_len; }
        let Some(bytes) = size.checked_mul(guest_size_of::<T>()) else {
            set_errno(env, EOVERFLOW); return 0;
        };
        if !env.mem.is_valid_guest_range(dst.cast_const().cast_void(), bytes) {
            set_errno(env, EFAULT); return 0;
        }
        let count = source.len().min(usize::try_from(size - 1).unwrap_or(usize::MAX));
        for (i, value) in source.iter().take(count).copied().chain(std::iter::once(Self::null())).enumerate() {
            if env.mem.try_write(dst + i as GuestUSize, value).is_none() {
                set_errno(env, EFAULT); return 0;
            }
        }
        source_len
    }
}
