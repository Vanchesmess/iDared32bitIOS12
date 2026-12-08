/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Guest mutex interface.
//!
//! See [crate::environment::mutex] for the internal implementation.
#![allow(rustdoc::broken_intra_doc_links)] // https://github.com/rust-lang/rust/issues/83049

use crate::dyld::{export_c_func, FunctionExports};
use crate::libc::errno::{EBUSY, EINVAL};
use crate::mem::{ConstPtr, MutPtr, Ptr, SafeRead, SafeWrite};
use crate::{Environment, MutexId, PTHREAD_MUTEX_DEFAULT};

/// Apple's implementation is a 4-byte magic number followed by an 8-byte opaque
/// region. We only have to match the size theirs has.
#[repr(C)]
pub struct pthread_mutexattr_t {
    /// Magic number (must be [MAGIC_MUTEXATTR])
    magic: u32,
    type_: i32,
    /// Process-sharing attribute (PTHREAD_PROCESS_PRIVATE/SHARED).
    pshared: i32,
}
unsafe impl SafeRead for pthread_mutexattr_t {}
unsafe impl SafeWrite for pthread_mutexattr_t {}

/// 32-bit Darwin's pthread_mutex_t is a 4-byte signature followed by
/// 40 opaque bytes (44 bytes total). We use the first 8 opaque bytes for the
/// host-side mutex identifier and preserve the rest of the guest ABI storage.
#[repr(C, packed(4))]
pub struct pthread_mutex_t {
    /// Magic number (must be [MAGIC_MUTEX])
    magic: u32,
    /// Unique mutex identifier, used in matching the mutex to its host object.
    pub mutex_id: MutexId,
    /// Remaining opaque bytes in the 32-bit Darwin pthread_mutex_t layout.
    _opaque: [u8; 32],
}
unsafe impl SafeRead for pthread_mutex_t {}
unsafe impl SafeWrite for pthread_mutex_t {}

/// Arbitrarily-chosen magic number for `pthread_mutexattr_t` (not Apple's).
const MAGIC_MUTEXATTR: u32 = u32::from_be_bytes(*b"MuAt");
/// Arbitrarily-chosen magic number for `pthread_mutex_t` (not Apple's).
const MAGIC_MUTEX: u32 = u32::from_be_bytes(*b"MUTX");
/// Magic number used by `PTHREAD_MUTEX_INITIALIZER`. This is part of the ABI!
const MAGIC_MUTEX_STATIC: u32 = 0x32AAABA7;

#[allow(dead_code)]
const PTHREAD_PROCESS_SHARED: i32 = 1;
const PTHREAD_PROCESS_PRIVATE: i32 = 2;

fn pthread_mutexattr_init(env: &mut Environment, attr: MutPtr<pthread_mutexattr_t>) -> i32 {
    env.mem.write(
        attr,
        pthread_mutexattr_t {
            magic: MAGIC_MUTEXATTR,
            type_: PTHREAD_MUTEX_DEFAULT as i32,
            pshared: PTHREAD_PROCESS_PRIVATE,
        },
    );
    0 // success
}
fn pthread_mutexattr_setpshared(
    env: &mut Environment,
    attr: MutPtr<pthread_mutexattr_t>,
    pshared: i32,
) -> i32 {
    check_magic!(env, attr, MAGIC_MUTEXATTR);
    if pshared != PTHREAD_PROCESS_PRIVATE && pshared != PTHREAD_PROCESS_SHARED {
        return EINVAL;
    }
    let mut attr_copy = env.mem.read(attr);
    attr_copy.pshared = pshared;
    env.mem.write(attr, attr_copy);
    0 // success
}
fn pthread_mutexattr_settype(
    env: &mut Environment,
    attr: MutPtr<pthread_mutexattr_t>,
    type_: i32,
) -> i32 {
    check_magic!(env, attr, MAGIC_MUTEXATTR);
    if !(0..=2).contains(&type_) {
        return EINVAL;
    }
    let mut attr_copy = env.mem.read(attr);
    attr_copy.type_ = type_;
    env.mem.write(attr, attr_copy);
    0 // success
}
fn pthread_mutexattr_gettype(
    env: &mut Environment,
    attr: ConstPtr<pthread_mutexattr_t>,
    type_ptr: MutPtr<i32>,
) -> i32 {
    check_magic!(env, attr, MAGIC_MUTEXATTR);
    let value = env.mem.read(attr);
    if env.mem.try_write(type_ptr, value.type_).is_none() {
        return EINVAL;
    }
    0
}

fn pthread_mutexattr_getpshared(
    env: &mut Environment,
    attr: ConstPtr<pthread_mutexattr_t>,
    pshared_ptr: MutPtr<i32>,
) -> i32 {
    check_magic!(env, attr, MAGIC_MUTEXATTR);
    let value = env.mem.read(attr);
    if env.mem.try_write(pshared_ptr, value.pshared).is_none() {
        return EINVAL;
    }
    0
}

fn pthread_mutexattr_destroy(env: &mut Environment, attr: MutPtr<pthread_mutexattr_t>) -> i32 {
    check_magic!(env, attr, MAGIC_MUTEXATTR);
    env.mem.write(
        attr,
        pthread_mutexattr_t {
            magic: 0,
            type_: PTHREAD_MUTEX_DEFAULT as i32,
            pshared: PTHREAD_PROCESS_PRIVATE,
        },
    );
    0 // success
}

pub fn pthread_mutex_init(
    env: &mut Environment,
    mutex: MutPtr<pthread_mutex_t>,
    attr: ConstPtr<pthread_mutexattr_t>,
) -> i32 {
    log!(
        "pthread_mutex_init: enter address={:?}, attr={:?}, thread={}",
        mutex,
        attr,
        env.current_thread
    );
    let type_ = if !attr.is_null() {
        check_magic!(env, attr, MAGIC_MUTEXATTR);
        let pthread_mutexattr_t { type_, .. } = env.mem.read(attr);
        match type_.try_into() {
            Ok(type_) => type_,
            Err(_) => return EINVAL,
        }
    } else {
        PTHREAD_MUTEX_DEFAULT
    };
    let mutex_id = env.mutex_state.init_mutex(type_);
    log_dbg!(
        "Mutex #{} created from pthread_mutex_init ({:#x})",
        mutex_id,
        mutex.to_bits()
    );
    env.mem.write(
        mutex,
        pthread_mutex_t {
            magic: MAGIC_MUTEX,
            mutex_id,
            _opaque: [0; 32],
        },
    );
    log!(
        "pthread_mutex_init: complete address={:?}, id={}, size={}, align={}",
        mutex,
        mutex_id,
        std::mem::size_of::<pthread_mutex_t>(),
        std::mem::align_of::<pthread_mutex_t>()
    );

    0 // success
}

fn check_or_register_mutex(
    env: &mut Environment,
    mutex: MutPtr<pthread_mutex_t>,
) -> Result<(), i32> {
    log!(
        "pthread mutex inspect: entering address={:?}, thread={}",
        mutex,
        env.current_thread
    );
    let magic: u32 = env.mem.read(mutex.cast());
    log!(
        "pthread mutex inspect: address={:?}, magic={:#010x}, thread={}",
        mutex,
        magic,
        env.current_thread
    );
    // This is a statically-initialized mutex, we need to register it, and
    // change the magic number in the process.
    if magic == MAGIC_MUTEX_STATIC {
        log_dbg!(
            "Detected statically-initialized mutex at {:?}, registering.",
            mutex
        );
        pthread_mutex_init(env, mutex, Ptr::null());
        Ok(())
    } else if magic == MAGIC_MUTEX {
        Ok(())
    } else {
        Err(EINVAL)
    }
}

pub fn pthread_mutex_lock(env: &mut Environment, mutex: MutPtr<pthread_mutex_t>) -> i32 {
    match check_or_register_mutex(env, mutex) {
        Ok(_) => {}
        Err(e) => {
            return e;
        }
    };
    let mutex_data = env.mem.read(mutex);
    let mutex_id = mutex_data.mutex_id;
    log!("pthread_mutex_lock: address={:?}, id={}, thread={}", mutex, mutex_id, env.current_thread);
    log_dbg!("About to lock mutex #{} ({:#x})", mutex_id, mutex.to_bits());
    env.lock_mutex(mutex_id).err().unwrap_or(0)
}

pub fn pthread_mutex_trylock(env: &mut Environment, mutex: MutPtr<pthread_mutex_t>) -> i32 {
    match check_or_register_mutex(env, mutex) {
        Ok(_) => {}
        Err(e) => {
            return e;
        }
    };
    let mutex_data = env.mem.read(mutex);
    if env.mutex_state.mutex_is_locked(mutex_data.mutex_id)
        && !(env.mutex_state.mutex_is_recursive(mutex_data.mutex_id)
            && env
                .mutex_state
                .mutex_is_locked_by(mutex_data.mutex_id, env.current_thread))
    {
        EBUSY
    } else {
        pthread_mutex_lock(env, mutex)
    }
}

pub fn pthread_mutex_unlock(env: &mut Environment, mutex: MutPtr<pthread_mutex_t>) -> i32 {
    match check_or_register_mutex(env, mutex) {
        Ok(_) => {}
        Err(e) => {
            return e;
        }
    };
    let mutex_data = env.mem.read(mutex);
    let mutex_id = mutex_data.mutex_id;
    log_dbg!(
        "About to unlock mutex #{} ({:#x})",
        mutex_id,
        mutex.to_bits()
    );
    env.unlock_mutex(mutex_id).err().unwrap_or(0)
}

pub fn pthread_mutex_destroy(env: &mut Environment, mutex: MutPtr<pthread_mutex_t>) -> i32 {
    match check_or_register_mutex(env, mutex) {
        Ok(_) => {}
        Err(e) => {
            return e;
        }
    };
    let mutex_id = env.mem.read(mutex).mutex_id;
    env.mem.write(
        mutex,
        pthread_mutex_t {
            magic: 0,
            mutex_id: 0xFFFFFFFFFFFFFFFF,
            _opaque: [0; 32],
        },
    );
    env.mutex_state.destroy_mutex(mutex_id).err().unwrap_or(0)
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(pthread_mutexattr_init(_)),
    export_c_func!(pthread_mutexattr_setpshared(_, _)),
    export_c_func!(pthread_mutexattr_settype(_, _)),
    export_c_func!(pthread_mutexattr_getpshared(_, _)),
    export_c_func!(pthread_mutexattr_gettype(_, _)),
    export_c_func!(pthread_mutexattr_destroy(_)),
    export_c_func!(pthread_mutex_init(_, _)),
    export_c_func!(pthread_mutex_lock(_)),
    export_c_func!(pthread_mutex_trylock(_)),
    export_c_func!(pthread_mutex_unlock(_)),
    export_c_func!(pthread_mutex_destroy(_)),
];

#[cfg(test)]
mod safe_write_tests {
    use super::*;

    #[test]
    fn mutex_records_match_32bit_darwin_layout() {
        fn assert_safe_write<T: crate::mem::SafeWrite>() {}
        assert_safe_write::<pthread_mutexattr_t>();
        assert_safe_write::<pthread_mutex_t>();
        assert_eq!(std::mem::size_of::<pthread_mutexattr_t>(), 12);
        assert_eq!(std::mem::align_of::<pthread_mutexattr_t>(), 4);
        assert_eq!(std::mem::size_of::<pthread_mutex_t>(), 44);
        assert_eq!(std::mem::align_of::<pthread_mutex_t>(), 4);
        assert_eq!(std::mem::offset_of!(pthread_mutex_t, magic), 0);
        assert_eq!(std::mem::offset_of!(pthread_mutex_t, mutex_id), 4);
        assert_eq!(std::mem::offset_of!(pthread_mutex_t, _opaque), 12);
        assert_eq!(std::mem::offset_of!(pthread_mutexattr_t, type_), 4);
        assert_eq!(std::mem::offset_of!(pthread_mutexattr_t, pshared), 8);
    }
}
