/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! glob? glob. glob-glob

use super::dirent::{closedir, dirent, opendir, readdir, DIR};
use super::fnmatch::fnmatch;
use crate::abi::GuestFunction;
use crate::dyld::{export_c_func, FunctionExports};
use crate::libc::errno::{set_errno, EFAULT, EINVAL, ENOMEM, EOVERFLOW};
use crate::mem::{guest_size_of, ConstPtr, GuestUSize, MutPtr, SafeRead};
use crate::Environment;

// Our internal type.
type GlobFlagType = i32;
const GLOB_DOOFFS: GlobFlagType = 0x2;
const GLOB_NOSORT: GlobFlagType = 0x20;
const GLOB_MAGCHAR: GlobFlagType = 0x100;
const GLOB_NOESCAPE: GlobFlagType = 0x2000;

const GLOB_NOMATCH: i32 = -3;

#[repr(C, packed)]
struct glob_t {
    gl_pathc: GuestUSize,
    gl_matchc: i32,
    gl_offs: GuestUSize,
    gl_flags: i32,
    gl_pathv: MutPtr<MutPtr<u8>>,
    gl_errfunc: GuestFunction,  // TODO
    gl_closedir: GuestFunction, // TODO
    gl_readdir: GuestFunction,  // TODO
    gl_opendir: GuestFunction,  // TODO
    gl_lstat: GuestFunction,    // TODO
    gl_stat: GuestFunction,     // TODO
}
unsafe impl SafeRead for glob_t {}
unsafe impl crate::mem::SafeWrite for glob_t {}

fn glob(
    env: &mut Environment,
    pattern: ConstPtr<u8>,
    flags: GlobFlagType,
    err_func: GuestFunction,
    pglob: MutPtr<glob_t>,
) -> i32 {
    set_errno(env, 0);
    if pattern.is_null() || pglob.is_null()
        || !env.mem.is_valid_guest_range(pglob.cast_const().cast_void(), guest_size_of::<glob_t>())
    {
        set_errno(env, EFAULT);
        return -1;
    }
    if !err_func.to_ptr().is_null()
        || flags & !(GLOB_DOOFFS | GLOB_NOSORT | GLOB_NOESCAPE) != 0
        || flags & (GLOB_NOSORT | GLOB_NOESCAPE) != (GLOB_NOSORT | GLOB_NOESCAPE)
    {
        set_errno(env, EINVAL);
        return -1;
    }
    let Some(pattern_str) = env.mem.try_cstr_at_utf8_owned(pattern) else {
        set_errno(env, EFAULT);
        return -1;
    };
    if pattern_str.contains('\\') || !pattern_str.starts_with('/') {
        set_errno(env, EINVAL);
        return -1;
    }
    let Some((directory, subpattern)) = pattern_str.rsplit_once('/') else {
        set_errno(env, EINVAL);
        return -1;
    };
    let directory = if directory.is_empty() { "/" } else { directory };
    if directory.contains('*') || directory.contains('?') || directory.contains('[')
        || subpattern.contains('?') || subpattern.contains('[') || subpattern.contains('/')
    {
        set_errno(env, EINVAL);
        return -1;
    }
    let has_star_wildcard = subpattern.contains('*');
    let mut tmp_glob = match env.mem.try_read(pglob) {
        Some(value) => value,
        None => { set_errno(env, EFAULT); return -1; }
    };
    let offs = if flags & GLOB_DOOFFS != 0 { tmp_glob.gl_offs } else { 0 };

    let dir_len = match GuestUSize::try_from(directory.len()) {
        Ok(value) => value,
        Err(_) => { set_errno(env, EOVERFLOW); return -1; }
    };
    let Some(dir_cstr_size) = dir_len.checked_add(1) else {
        set_errno(env, EOVERFLOW); return -1;
    };
    let directory_c_str = env.mem.alloc(dir_cstr_size).cast::<u8>();
    if directory_c_str.is_null() { set_errno(env, ENOMEM); return -1; }
    if env.mem.copy_to_guest(directory_c_str.cast(), directory.as_bytes()).is_none()
        || env.mem.try_write(directory_c_str + dir_len, 0u8).is_none()
    {
        env.mem.free(directory_c_str.cast());
        set_errno(env, EFAULT);
        return -1;
    }
    let dirp: MutPtr<DIR> = opendir(env, directory_c_str.cast_const());
    env.mem.free(directory_c_str.cast());
    if dirp.is_null() { return -1; }

    let subpattern_len = match GuestUSize::try_from(subpattern.len()) {
        Ok(value) => value,
        Err(_) => { closedir(env, dirp); set_errno(env, EOVERFLOW); return -1; }
    };
    let Some(subpattern_size) = subpattern_len.checked_add(1) else {
        closedir(env, dirp); set_errno(env, EOVERFLOW); return -1;
    };
    let subpattern_c_str = env.mem.alloc(subpattern_size).cast::<u8>();
    if subpattern_c_str.is_null() {
        closedir(env, dirp); set_errno(env, ENOMEM); return -1;
    }
    if env.mem.copy_to_guest(subpattern_c_str.cast(), subpattern.as_bytes()).is_none()
        || env.mem.try_write(subpattern_c_str + subpattern_len, 0u8).is_none()
    {
        env.mem.free(subpattern_c_str.cast());
        closedir(env, dirp);
        set_errno(env, EFAULT);
        return -1;
    }

    let dirent_name_offset = std::mem::offset_of!(dirent, d_name) as GuestUSize;
    let mut matches: Vec<MutPtr<u8>> = Vec::new();
    let mut read_error = 0;
    loop {
        let entry = readdir(env, dirp);
        if entry.is_null() {
            read_error = crate::libc::errno::get_errno(env);
            break;
        }
        let name_ptr: ConstPtr<u8> = entry.cast_const().cast() + dirent_name_offset;
        let Some(name_bytes) = env.mem.try_cstr_at_owned(name_ptr) else {
            set_errno(env, EFAULT);
            read_error = EFAULT;
            break;
        };
        if fnmatch(env, subpattern_c_str.cast_const(), name_ptr, 0) == 0 {
            let Some(name_len) = GuestUSize::try_from(name_bytes.len()).ok() else {
                set_errno(env, EOVERFLOW); read_error = EOVERFLOW; break;
            };
            let separator_len: GuestUSize = if directory == "/" { 0 } else { 1 };
            let Some(path_size) = dir_len.checked_add(separator_len).and_then(|v| v.checked_add(name_len)).and_then(|v| v.checked_add(1)) else {
                set_errno(env, EOVERFLOW); read_error = EOVERFLOW; break;
            };
            let path = env.mem.alloc(path_size).cast::<u8>();
            if path.is_null() { set_errno(env, ENOMEM); read_error = ENOMEM; break; }
            let mut path_bytes = Vec::new();
            let Ok(host_size) = usize::try_from(path_size - 1) else {
                env.mem.free(path.cast()); set_errno(env, EOVERFLOW); read_error = EOVERFLOW; break;
            };
            if path_bytes.try_reserve_exact(host_size).is_err() {
                env.mem.free(path.cast()); set_errno(env, ENOMEM); read_error = ENOMEM; break;
            }
            path_bytes.extend_from_slice(directory.as_bytes());
            if directory != "/" { path_bytes.push(b'/'); }
            path_bytes.extend_from_slice(&name_bytes);
            if env.mem.copy_to_guest(path.cast(), &path_bytes).is_none()
                || env.mem.try_write(path + (path_size - 1), 0u8).is_none()
            {
                env.mem.free(path.cast()); set_errno(env, EFAULT); read_error = EFAULT; break;
            }
            if matches.try_reserve(1).is_err() {
                env.mem.free(path.cast()); set_errno(env, ENOMEM); read_error = ENOMEM; break;
            }
            matches.push(path);
        }
    }
    env.mem.free(subpattern_c_str.cast());
    closedir(env, dirp);
    if read_error != 0 {
        for path in matches { env.mem.free(path.cast()); }
        set_errno(env, read_error);
        return -1;
    }

    let Ok(out_count) = GuestUSize::try_from(matches.len()) else {
        for path in matches { env.mem.free(path.cast()); }
        set_errno(env, EOVERFLOW);
        return -1;
    };
    let Some(total_count) = out_count.checked_add(offs) else {
        for path in matches { env.mem.free(path.cast()); }
        set_errno(env, EOVERFLOW);
        return -1;
    };
    let Some(pointer_count) = total_count.checked_add(1) else {
        for path in matches { env.mem.free(path.cast()); }
        set_errno(env, EOVERFLOW);
        return -1;
    };
    let Some(pointer_bytes) = pointer_count.checked_mul(guest_size_of::<MutPtr<u8>>()) else {
        for path in matches { env.mem.free(path.cast()); }
        set_errno(env, EOVERFLOW);
        return -1;
    };
    let list_out: MutPtr<MutPtr<u8>> = env.mem.calloc(pointer_bytes).cast();
    if list_out.is_null() {
        for path in matches { env.mem.free(path.cast()); }
        set_errno(env, ENOMEM);
        return -1;
    }
    let start = list_out + offs;
    for (idx, path) in matches.iter().copied().enumerate() {
        if env.mem.try_write(start + idx as GuestUSize, path).is_none() {
            env.mem.free(list_out.cast());
            for path in matches.iter().copied() { env.mem.free(path.cast()); }
            set_errno(env, EFAULT);
            return -1;
        }
    }
    let Ok(match_count) = i32::try_from(out_count) else {
        env.mem.free(list_out.cast());
        for path in matches { env.mem.free(path.cast()); }
        set_errno(env, EOVERFLOW);
        return -1;
    };
    tmp_glob.gl_pathc = out_count;
    tmp_glob.gl_matchc = match_count;
    tmp_glob.gl_flags = if has_star_wildcard { flags | GLOB_MAGCHAR } else { flags & !GLOB_MAGCHAR };
    tmp_glob.gl_pathv = list_out;
    if env.mem.try_write(pglob, tmp_glob).is_none() {
        env.mem.free(list_out.cast());
        for path in matches { env.mem.free(path.cast()); }
        set_errno(env, EFAULT);
        return -1;
    }
    if out_count > 0 { 0 } else { GLOB_NOMATCH }
}

fn globfree(env: &mut Environment, pglob: MutPtr<glob_t>) {
    if pglob.is_null() || !env.mem.is_valid_guest_range(pglob.cast_const().cast_void(), guest_size_of::<glob_t>()) {
        set_errno(env, EFAULT);
        return;
    }
    let Some(tmp_glob) = env.mem.try_read(pglob) else {
        set_errno(env, EFAULT);
        return;
    };
    if tmp_glob.gl_pathv.is_null() { return; }
    let offs = if tmp_glob.gl_flags & GLOB_DOOFFS != 0 { tmp_glob.gl_offs } else { 0 };
    for i in 0..tmp_glob.gl_pathc {
        let Some(index) = offs.checked_add(i) else { set_errno(env, EOVERFLOW); break; };
        let Some(match_) = env.mem.try_read(tmp_glob.gl_pathv + index) else {
            set_errno(env, EFAULT);
            break;
        };
        if !match_.is_null() { env.mem.free(match_.cast()); }
    }
    env.mem.free(tmp_glob.gl_pathv.cast());
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(glob(_, _, _, _)),
    export_c_func!(globfree(_)),
];
