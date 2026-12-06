/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Generic versions of string functions for use by [super::string] and
//! [super::wchar].

use crate::libc::errno::{set_errno, EFAULT, EOVERFLOW, ENOMEM};
use crate::mem::{guest_size_of, ConstPtr, GuestUSize, MutPtr, Ptr, SafeRead};
use crate::Environment;
use std::cmp::Ordering;
use std::fmt::Debug;

/// This type is never actually constructed, it just enables us to move all the
/// bounds on `T` to the `impl` block.
pub(super) struct GenericChar<T> {
    _spooky: std::marker::PhantomData<T>,
}

impl<T: Copy + Default + Eq + Ord + SafeRead + Debug> GenericChar<T> {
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
        env: &mut Environment,
        s: ConstPtr<T>,
        charset: ConstPtr<T>,
    ) -> GuestUSize {
        let mut i = 0;
        loop {
            let c = env.mem.read(s + i);
            if c == Self::null() {
                break;
            }
            let mut j = 0;
            loop {
                let cc = env.mem.read(charset + j);
                if c == cc {
                    break;
                }
                if cc == Self::null() {
                    return i;
                }
                j += 1;
            }
            i += 1;
        }
        i
    }

    pub(super) fn strcspn(
        env: &mut Environment,
        s: ConstPtr<T>,
        charset: ConstPtr<T>,
    ) -> GuestUSize {
        let mut i = 0;
        loop {
            let c = env.mem.read(s + i);
            if c == Self::null() {
                break;
            }
            let mut j = 0;
            loop {
                let cc = env.mem.read(charset + j);
                if c == cc {
                    return i;
                }
                if cc == Self::null() {
                    break;
                }
                j += 1;
            }
            i += 1;
        }
        i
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
        let mut offset = 0;
        loop {
            let char_a = env.mem.read(a + offset);
            let char_b = env.mem.read(b + offset);
            offset += 1;

            match char_a.cmp(&char_b) {
                Ordering::Less => return -1,
                Ordering::Greater => return 1,
                Ordering::Equal => {
                    if char_a == Self::null() {
                        return 0;
                    } else {
                        continue;
                    }
                }
            }
        }
    }

    pub(super) fn strncmp(
        env: &mut Environment,
        a: ConstPtr<T>,
        b: ConstPtr<T>,
        n: GuestUSize,
    ) -> i32 {
        if n == 0 {
            return 0;
        }

        let mut offset = 0;
        loop {
            let char_a = env.mem.read(a + offset);
            let char_b = env.mem.read(b + offset);
            offset += 1;

            match char_a.cmp(&char_b) {
                Ordering::Less => return -1,
                Ordering::Greater => return 1,
                Ordering::Equal => {
                    if offset == n || char_a == Self::null() {
                        return 0;
                    } else {
                        continue;
                    }
                }
            }
        }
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
        env: &mut Environment,
        string: ConstPtr<T>,
        substring: ConstPtr<T>,
    ) -> ConstPtr<T> {
        let mut offset = 0;
        loop {
            let mut inner_offset = 0;
            loop {
                let char_string = env.mem.read(string + offset + inner_offset);
                let char_substring = env.mem.read(substring + inner_offset);
                if char_substring == Self::null() {
                    return string + offset;
                } else if char_string == Self::null() {
                    return Ptr::null();
                } else if char_string != char_substring {
                    break;
                } else {
                    inner_offset += 1;
                }
            }
            offset += 1;
        }
    }

    pub(super) fn strchr(env: &mut Environment, string: ConstPtr<T>, char: T) -> ConstPtr<T> {
        let len = Self::strlen(env, string);
        let mut offset = 0;
        loop {
            // if c is '\0', the function should locate the terminating '\0'
            if env.mem.read(string + offset) == char {
                return string + offset;
            }
            if offset == len {
                return Ptr::null();
            }
            offset += 1;
        }
    }

    pub(super) fn strrchr(env: &mut Environment, string: ConstPtr<T>, char: T) -> ConstPtr<T> {
        let mut offset = Self::strlen(env, string);
        loop {
            if env.mem.read(string + offset) == char {
                return string + offset;
            }
            if offset == 0 {
                return Ptr::null();
            }
            offset -= 1;
        }
    }

    pub(super) fn strpbrk(
        env: &mut Environment,
        string: ConstPtr<T>,
        charset: ConstPtr<T>,
    ) -> ConstPtr<T> {
        let mut i = 0;
        loop {
            let c = env.mem.read(string + i);
            if c == Self::null() {
                return Ptr::null();
            }
            let mut j = 0;
            loop {
                let cc = env.mem.read(charset + j);
                if cc == Self::null() {
                    break;
                }
                if c == cc {
                    return string + i;
                }
                j += 1;
            }
            i += 1;
        }
    }

    pub(super) fn strlcpy(
        env: &mut Environment,
        dst: MutPtr<T>,
        src: ConstPtr<T>,
        size: GuestUSize,
    ) -> GuestUSize {
        let mut i = 0;
        loop {
            let c = env.mem.read(src + i);

            match i.cmp(&(size - 1)) {
                Ordering::Less => env.mem.write(dst + i, c),
                Ordering::Equal => env.mem.write(dst + i, Self::null()),
                _ => {}
            }

            if c == Self::null() {
                break;
            }
            i += 1;
        }
        i
    }
}
