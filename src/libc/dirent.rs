/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `dirent.h`

use crate::abi::GuestFunction;
use crate::dyld::FunctionExports;
use crate::fs::{FsNodeType, GuestPath};
use crate::libc::errno::{get_errno, set_errno, EFAULT, EINVAL, ENOMEM, ENOENT, ENOTDIR, EOVERFLOW};
use crate::mem::{guest_size_of, ConstPtr, MutPtr, Ptr, SafeRead, SafeWrite};
use crate::{export_c_func, impl_GuestRet_for_large_struct, Environment};
use std::collections::HashMap;

/// This is an opaque struct and doesn't necessary
/// corresponds the Apple's one
/// TODO: match struct sizes
#[allow(clippy::upper_case_acronyms)]
#[repr(C, packed)]
pub(super) struct DIR {
    // Guest ABI is 32-bit even when the host is 64-bit.
    idx: u32,
}
unsafe impl SafeRead for DIR {}
unsafe impl SafeWrite for DIR {}

// While early iOS is 32-bit system, underling file system uses 64-bit inodes!
pub const MAXPATHLEN: usize = 1024;

type DirentFileType = u8;
const DT_DIR: DirentFileType = 4;
const DT_REG: DirentFileType = 8;

#[allow(non_camel_case_types)]
#[derive(Debug)]
#[repr(C, packed)]
pub(super) struct dirent {
    d_ino: u64,
    d_seekoff: u64,
    d_reclen: u16,
    pub(super) d_namlen: u16,
    d_type: u8,
    pub(super) d_name: [u8; MAXPATHLEN],
}
unsafe impl SafeRead for dirent {}
unsafe impl SafeWrite for dirent {}
impl_GuestRet_for_large_struct!(dirent);

#[derive(Default)]
pub struct State {
    open_dirs: HashMap<MutPtr<DIR>, Vec<(String, FsNodeType)>>,
    read_dirs: HashMap<MutPtr<DIR>, Vec<MutPtr<dirent>>>,
}
impl State {
    fn get_mut(env: &mut Environment) -> &mut Self {
        &mut env.libc_state.dirent
    }
}

/// Copies a host filename into the fixed-size guest `dirent` name field.
/// Keep one byte for the terminating NUL and report the number of copied bytes.
fn copy_dirent_name(name: &str) -> ([u8; MAXPATHLEN], u16) {
    let mut output = [0; MAXPATHLEN];
    let name_bytes = name.as_bytes();
    let copied_len = name_bytes.len().min(MAXPATHLEN.saturating_sub(1));
    output[..copied_len].copy_from_slice(&name_bytes[..copied_len]);
    (output, copied_len as u16)
}

pub(super) fn opendir(env: &mut Environment, filename: ConstPtr<u8>) -> MutPtr<DIR> {
    set_errno(env, 0);

    let Some(path_string) = env.mem.try_cstr_at_utf8_owned(filename) else {
        set_errno(env, EFAULT);
        return Ptr::null();
    };
    log_dbg!("opendir: filename {}", path_string);
    let guest_path = GuestPath::new(&path_string);
    if !env.fs.exists(guest_path) {
        set_errno(env, ENOENT);
        return Ptr::null();
    }
    if !env.fs.is_dir(guest_path) {
        set_errno(env, ENOTDIR);
        return Ptr::null();
    }

    // Consume the filesystem iterator into owned data before mutating env;
    // the iterator borrows env.fs and must be dropped before set_errno().
    let collected = env.fs.enumerate_with_types(guest_path).map(|iter| {
        let mut entries = Vec::new();
        let mut allocation_failed = false;
        for (name, type_) in iter {
            if entries.try_reserve(1).is_err() {
                allocation_failed = true;
                break;
            }
            let mut owned_name = String::new();
            if owned_name.try_reserve(name.len()).is_err() {
                allocation_failed = true;
                break;
            }
            owned_name.push_str(name);
            entries.push((owned_name, type_));
        }
        (entries, allocation_failed)
    });
    let (entries, allocation_failed) = match collected {
        Ok(result) => result,
        Err(()) => {
            set_errno(env, ENOTDIR);
            return Ptr::null();
        }
    };
    if allocation_failed {
        set_errno(env, ENOMEM);
        return Ptr::null();
    }

    let dir = env.mem.alloc(guest_size_of::<DIR>()).cast::<DIR>();
    if dir.is_null() {
        set_errno(env, ENOMEM);
        return Ptr::null();
    }
    if env.mem.try_write(dir, DIR { idx: 0 }).is_none() {
        env.mem.free(dir.cast());
        set_errno(env, EFAULT);
        return Ptr::null();
    }

    let reserve_succeeded = {
        let state = State::get_mut(env);
        state.open_dirs.try_reserve(1).is_ok()
            && state.read_dirs.try_reserve(1).is_ok()
    };
    if !reserve_succeeded {
        env.mem.free(dir.cast());
        set_errno(env, ENOMEM);
        return Ptr::null();
    }
    let state = State::get_mut(env);
    state.open_dirs.insert(dir, entries);
    state.read_dirs.insert(dir, Vec::new());
    log_dbg!("opendir: new DIR ptr: {:?}", dir);
    dir
}

// TODO: return '.' and '..' entries as well
pub(super) fn readdir(env: &mut Environment, dirp: MutPtr<DIR>) -> MutPtr<dirent> {
    // TODO: handle errno properly
    set_errno(env, 0);

    if dirp.is_null() || !env.mem.is_valid_guest_range(dirp.cast_const().cast_void(), guest_size_of::<DIR>())
        || !env.libc_state.dirent.open_dirs.contains_key(&dirp)
    {
        set_errno(env, EFAULT);
        return Ptr::null();
    }
    let Some(mut dir) = env.mem.try_read(dirp) else {
        set_errno(env, EFAULT);
        return Ptr::null();
    };
    let Some(vec) = env.libc_state.dirent.open_dirs.get(&dirp) else {
        set_errno(env, EFAULT);
        return Ptr::null();
    };
    let dir_idx = dir.idx;
    log_dbg!(
        "readdir: dirp {:?}, idx {}, entry '{:?}'",
        dirp,
        dir_idx,
        vec.get(dir_idx as usize)
    );
    if let Some((str, type_)) = vec.get(dir.idx as usize) {
        let (d_name, d_namlen) = copy_dirent_name(str);
        let d_type = match type_ {
            FsNodeType::File => DT_REG,
            FsNodeType::Directory => DT_DIR,
        };
        // TODO: fill other fields
        let mut dirent = dirent {
            d_ino: 0,
            d_seekoff: 0,
            d_reclen: 0,
            d_namlen,
            d_type,
            d_name,
        };
        let res = env.mem.alloc(guest_size_of::<dirent>()).cast::<dirent>();
        if res.is_null() {
            set_errno(env, ENOMEM);
            return Ptr::null();
        }
        if env.mem.try_write(res, dirent).is_none() {
            env.mem.free(res.cast());
            set_errno(env, EFAULT);
            return Ptr::null();
        }
        dir.idx = dir.idx.saturating_add(1);
        if env.mem.try_write(dirp, dir).is_none() {
            env.mem.free(res.cast());
            set_errno(env, EFAULT);
            return Ptr::null();
        }
        let Some(read_dirs) = env.libc_state.dirent.read_dirs.get_mut(&dirp) else {
            env.mem.free(res.cast());
            set_errno(env, EFAULT);
            return Ptr::null();
        };
        read_dirs.push(res);
        res
    } else {
        Ptr::null()
    }
}

pub(super) fn closedir(env: &mut Environment, dirp: MutPtr<DIR>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    log_dbg!("closedir: dirp {:?}", dirp);
    if !env.libc_state.dirent.open_dirs.contains_key(&dirp) {
        set_errno(env, EFAULT);
        return -1;
    }
    if let Some(vec) = env.libc_state.dirent.read_dirs.remove(&dirp) {
        for dirent in vec {
            env.mem.free(dirent.cast());
        }
    }
    if env.libc_state.dirent.open_dirs.remove(&dirp).is_some() {
        // this avoid double free if closedir() is called twice
        env.mem.free(dirp.cast());
    }
    0 // Success
}

fn scandir(
    env: &mut Environment,
    dirname: ConstPtr<u8>,
    list: MutPtr<MutPtr<MutPtr<dirent>>>,
    select: GuestFunction,
    compar: GuestFunction,
) -> i32 {
    set_errno(env, 0);

    if list.is_null() {
        set_errno(env, EFAULT);
        return -1;
    }
    if !select.to_ptr().is_null() || !compar.to_ptr().is_null() {
        set_errno(env, EINVAL);
        return -1;
    }

    let dirp = opendir(env, dirname);
    if dirp.is_null() {
        return -1;
    }

    let mut tmp_vec: Vec<MutPtr<dirent>> = vec![];
    loop {
        let entry = readdir(env, dirp);
        if entry.is_null() {
            break;
        }
        tmp_vec.push(entry);
    }
    let read_error = get_errno(env);

    // scandir transfers entry ownership to the caller.
    env.libc_state.dirent.read_dirs.remove(&dirp);
    env.libc_state.dirent.open_dirs.remove(&dirp);
    env.mem.free(dirp.cast());

    if read_error != 0 {
        for entry in tmp_vec.iter().copied() {
            env.mem.free(entry.cast());
        }
        return -1;
    }

    let Ok(count) = i32::try_from(tmp_vec.len()) else {
        for entry in tmp_vec.iter().copied() {
            env.mem.free(entry.cast());
        }
        set_errno(env, EOVERFLOW);
        return -1;
    };
    if count == 0 {
        if env.mem.try_write(list, MutPtr::null()).is_none() {
            set_errno(env, EFAULT);
            return -1;
        }
        return 0;
    }

    let Some(size) = guest_size_of::<MutPtr<dirent>>().checked_mul(count as u32) else {
        for entry in tmp_vec.iter().copied() {
            env.mem.free(entry.cast());
        }
        set_errno(env, EOVERFLOW);
        return -1;
    };
    let output: MutPtr<MutPtr<dirent>> = env.mem.alloc(size).cast();
    if output.is_null() {
        for entry in tmp_vec.iter().copied() {
            env.mem.free(entry.cast());
        }
        set_errno(env, ENOMEM);
        return -1;
    }

    for (index, entry) in tmp_vec.iter().copied().enumerate() {
        if env.mem.try_write(output + index as u32, entry).is_none() {
            env.mem.free(output.cast());
            for entry in tmp_vec.iter().copied() {
                env.mem.free(entry.cast());
            }
            set_errno(env, EFAULT);
            return -1;
        }
    }
    if env.mem.try_write(list, output).is_none() {
        env.mem.free(output.cast());
        for entry in tmp_vec.iter().copied() {
            env.mem.free(entry.cast());
        }
        set_errno(env, EFAULT);
        return -1;
    }
    count
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(opendir(_)),
    export_c_func!(readdir(_)),
    export_c_func!(closedir(_)),
    export_c_func!(scandir(_, _, _, _)),
];

#[cfg(test)]
mod safe_write_tests {
    use super::*;

    #[test]
    fn directory_names_are_bounded_and_nul_terminated() {
        let short = "South Park";
        let (bytes, len) = copy_dirent_name(short);
        assert_eq!(len, short.len() as u16);
        assert_eq!(&bytes[..short.len()], short.as_bytes());
        assert_eq!(bytes[short.len()], 0);

        let long = "x".repeat(MAXPATHLEN + 32);
        let (bytes, len) = copy_dirent_name(&long);
        assert_eq!(len as usize, MAXPATHLEN - 1);
        assert_eq!(bytes[MAXPATHLEN - 1], 0);
    }

    #[test]
    fn guest_directory_records_use_fixed_width_safe_layouts() {
        fn assert_safe_write<T: crate::mem::SafeWrite>() {}
        assert_safe_write::<DIR>();
        assert_safe_write::<dirent>();
        assert_eq!(std::mem::size_of::<DIR>(), 4);
        assert_eq!(std::mem::size_of::<dirent>(), 8 + 8 + 2 + 2 + 1 + MAXPATHLEN);
    }
}
