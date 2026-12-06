/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

use crate::abi::DotDotDot;
use crate::dyld::FunctionExports;
use crate::environment::Environment;
use crate::export_c_func;
use crate::libc::errno::{get_errno, set_errno, EBADF, EIO, EINVAL, ENOMEM, ENOTSUP};
use crate::libc::posix_io;
use crate::libc::posix_io::{off_t, FileDescriptor, SEEK_SET};
use crate::mem::VMAllocError;
use crate::mem::{ConstPtr, GuestUSize, MutVoidPtr, PAGE_SIZE, PAGE_SIZE_ALIGN_MASK};
use std::collections::HashMap;

#[allow(dead_code)]
const MAP_FILE: i32 = 0x0000;
const MAP_FIXED: i32 = 0x0010;
const MAP_ANON: i32 = 0x1000;

#[derive(Default)]
pub struct State {
    /// Keeping track of `mmap` allocations
    mmap_allocations: HashMap<MutVoidPtr, GuestUSize>,
}

/// For files, our implementation of mmap is really simple:
/// it's just load entirety of file in memory!
fn mmap(
    env: &mut Environment,
    addr: MutVoidPtr,
    len: GuestUSize,
    prot: i32,
    flags: i32,
    fd: FileDescriptor,
    offset: off_t,
) -> MutVoidPtr {
    // TODO: handle errno properly
    set_errno(env, 0);

    log_dbg!(
        "mmap({:?}, {}, {}, {}, {}, {})",
        addr,
        len,
        prot,
        flags,
        fd,
        offset
    );

    if len == 0 || offset != 0 {
        set_errno(env, EINVAL);
        return MutVoidPtr::null();
    }

    let Some(mapped_len) = len
        .checked_add(PAGE_SIZE - 1)
        .map(|rounded| rounded & !(PAGE_SIZE - 1))
    else {
        set_errno(env, EINVAL);
        return MutVoidPtr::null();
    };

    let allocation = if addr.is_null() {
        env.mem.vm_alloc(None, len)
    } else {
        match env.mem.vm_alloc(Some(addr.to_bits()), len) {
            // The hint may also be free but too small for len.
            Err(VMAllocError::AddressUnavailable | VMAllocError::NoSpace)
                if flags & MAP_FIXED == 0 =>
            {
                match env.mem.vm_alloc(None, len) {
                    Ok(ptr) => {
                        log!("Warning: mmap could not allocate at hint {addr:?}, allocated at {ptr:?}",);
                        Ok(ptr)
                    }
                    Err(error) => Err(error),
                }
            }
            result => result,
        }
    };
    let ptr = match allocation {
        Ok(ptr) => ptr,
        Err(_) => {
            set_errno(env, if flags & MAP_FIXED != 0 { EINVAL } else { ENOMEM });
            return MutVoidPtr::null();
        }
    };

    assert!(ptr.to_bits() & PAGE_SIZE_ALIGN_MASK == 0);

    if (flags & MAP_ANON) != 0 {
        if fd != -1 {
            env.mem.vm_free(ptr, mapped_len);
            set_errno(env, EINVAL);
            return MutVoidPtr::null();
        }
    } else {
        let new_offset = posix_io::lseek(env, fd, offset, SEEK_SET);
        if new_offset < 0 {
            env.mem.vm_free(ptr, mapped_len);
            if get_errno(env) == 0 {
                set_errno(env, EBADF);
            }
            return MutVoidPtr::null();
        }

        let read = posix_io::read(env, fd, ptr, len);
        if read < 0 {
            let read_errno = get_errno(env);
            env.mem.vm_free(ptr, mapped_len);
            if read_errno == 0 {
                set_errno(env, EIO);
            }
            return MutVoidPtr::null();
        }
        // vm_alloc zeroes the full page-rounded mapping, so a short read
        // naturally leaves the remainder zero-filled.
    }
    assert!(!env.libc_state.mman.mmap_allocations.contains_key(&ptr));
    env.libc_state.mman.mmap_allocations.insert(ptr, mapped_len);

    ptr
}

fn munmap(env: &mut Environment, addr: MutVoidPtr, len: GuestUSize) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    log_dbg!("munmap({:?}, {})", addr, len);

    if len == 0 || addr.to_bits() & PAGE_SIZE_ALIGN_MASK != 0 {
        set_errno(env, EINVAL);
        return -1;
    }

    let Some(mapped_len) = len
        .checked_add(PAGE_SIZE - 1)
        .map(|rounded| rounded & !(PAGE_SIZE - 1))
    else {
        set_errno(env, EINVAL);
        return -1;
    };
    let start = u64::from(addr.to_bits());
    let end = start + u64::from(mapped_len);
    if end > (u64::from(u32::MAX) + 1) {
        set_errno(env, EINVAL);
        return -1;
    }

    // POSIX permits unmapping a subrange or a range spanning adjacent
    // mappings. Verify complete coverage before changing either bookkeeping
    // or guest memory, so invalid requests are failure-atomic.
    let mut cursor = start;
    while cursor < end {
        let next = env
            .libc_state
            .mman
            .mmap_allocations
            .iter()
            .filter_map(|(base, size)| {
                let mapping_start = u64::from(base.to_bits());
                let mapping_end = mapping_start + u64::from(*size);
                (mapping_start <= cursor && cursor < mapping_end)
                    .then_some(mapping_end.min(end))
            })
            .max();
        let Some(next) = next else {
            set_errno(env, EINVAL);
            return -1;
        };
        if next <= cursor {
            set_errno(env, EINVAL);
            return -1;
        }
        cursor = next;
    }

    let affected: Vec<(MutVoidPtr, GuestUSize)> = env
        .libc_state
        .mman
        .mmap_allocations
        .iter()
        .filter_map(|(base, size)| {
            let mapping_start = u64::from(base.to_bits());
            let mapping_end = mapping_start + u64::from(*size);
            (mapping_start < end && start < mapping_end).then_some((*base, *size))
        })
        .collect();

    for (base, size) in affected {
        let mapping_start = u64::from(base.to_bits());
        let mapping_end = mapping_start + u64::from(size);
        env.libc_state.mman.mmap_allocations.remove(&base);

        if mapping_start < start {
            env.libc_state.mman.mmap_allocations.insert(
                base,
                (start - mapping_start) as GuestUSize,
            );
        }
        if mapping_end > end {
            let right_base = MutVoidPtr::from_bits(end as GuestUSize);
            env.libc_state.mman.mmap_allocations.insert(
                right_base,
                (mapping_end - end) as GuestUSize,
            );
        }
    }

    env.mem.vm_free(addr, mapped_len);
    0 // success
}

fn madvise(env: &mut Environment, addr: MutVoidPtr, len: GuestUSize, advice: i32) -> i32 {
    log!("TODO: madvise({:?}, {}, {}) -> -1", addr, len, advice);
    set_errno(env, ENOTSUP);
    -1
}

fn shm_open(env: &mut Environment, name: ConstPtr<u8>, oflag: i32, _dots: DotDotDot) -> i32 {
    log!(
        "TODO: shm_open({:?} '{:?}', {}, ...) -> -1",
        name,
        env.mem.cstr_at_utf8_owned(name),
        oflag
    );
    set_errno(env, EINVAL);
    -1
}

fn mprotect(env: &mut Environment, addr: MutVoidPtr, len: GuestUSize, prot: i32) -> i32 {
    log!("TODO: mprotect({:?}, {}, {}) -> -1", addr, len, prot);
    set_errno(env, ENOTSUP);
    -1
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(mmap(_, _, _, _, _, _)),
    export_c_func!(munmap(_, _)),
    export_c_func!(madvise(_, _, _)),
    export_c_func!(shm_open(_, _, _)),
    export_c_func!(mprotect(_, _, _)),
];
