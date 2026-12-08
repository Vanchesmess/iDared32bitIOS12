/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Conditional variables.

use super::mutex::pthread_mutex_t;
use crate::dyld::FunctionExports;
use crate::libc::errno::{EBUSY, EINVAL, ETIMEDOUT};
use crate::libc::pthread::mutex::pthread_mutex_unlock;
use crate::mem::{ConstPtr, MutPtr, Ptr, SafeRead, SafeWrite};
use crate::{export_c_func, Environment};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Duration;

use crate::environment::{MutexId, ThreadBlock, ThreadId};
use crate::libc::time::timespec;

/// 32-bit Darwin pthread_condattr_t: 4-byte signature plus pshared value.
#[repr(C)]
pub struct pthread_condattr_t {
    signature: u32,
    pshared: i32,
}
unsafe impl SafeRead for pthread_condattr_t {}
unsafe impl SafeWrite for pthread_condattr_t {}

/// Darwin's pthread_condattr_t signature (`'CNDA'`).
const MAGIC_CONDATTR: u32 = 0x434E4441;
/// Darwin's process-shared attribute values.
const PTHREAD_PROCESS_SHARED: i32 = 1;
const PTHREAD_PROCESS_PRIVATE: i32 = 2;

/// Arbitrarily-chosen magic number for `pthread_cond_t` (not Apple's).
const MAGIC_COND: u32 = u32::from_be_bytes(*b"COND");
/// Magic number used by `PTHREAD_COND_INITIALIZER`. This is part of the ABI!
const MAGIC_COND_STATIC: u32 = 0x3CB0B1BB;

/// Apple's implementation is a 4-byte magic number followed by an 24-byte
/// opaque region. We only have to match the size theirs has.
#[repr(C)]
pub struct pthread_cond_t {
    /// Magic number (must be [MAGIC_COND])
    magic: u32,
    _unused: [u32; 6],
}
unsafe impl SafeRead for pthread_cond_t {}
unsafe impl SafeWrite for pthread_cond_t {}

#[derive(Default)]
pub struct State {
    pub condition_variables: HashMap<MutPtr<pthread_cond_t>, CondHostObject>,
}
impl State {
    fn get(env: &Environment) -> &Self {
        &env.libc_state.pthread.cond
    }
    fn get_mut(env: &mut Environment) -> &mut Self {
        &mut env.libc_state.pthread.cond
    }
}

pub struct CondHostObject {
    pub(crate) waiting: VecDeque<ThreadId>,
    pub(crate) waking: VecDeque<ThreadId>,
    pub(crate) curr_mutex: Option<MutexId>,
    pub(crate) timed_out: HashSet<ThreadId>,
}

fn timespec_to_duration(time: timespec) -> Option<Duration> {
    let seconds = u64::try_from(time.tv_sec).ok()?;
    let nanoseconds = u32::try_from(time.tv_nsec).ok()?;
    if nanoseconds >= 1_000_000_000 {
        return None;
    }
    Duration::from_secs(seconds).checked_add(Duration::from_nanos(nanoseconds.into()))
}

fn pthread_condattr_init(env: &mut Environment, attr: MutPtr<pthread_condattr_t>) -> i32 {
    if env.mem.try_write(
        attr,
        pthread_condattr_t {
            signature: MAGIC_CONDATTR,
            pshared: PTHREAD_PROCESS_PRIVATE,
        },
    ).is_none() {
        return EINVAL;
    }
    0
}

fn pthread_condattr_destroy(env: &mut Environment, attr: MutPtr<pthread_condattr_t>) -> i32 {
    let Some(mut value) = env.mem.try_read(attr) else {
        return EINVAL;
    };
    if value.signature != MAGIC_CONDATTR {
        return EINVAL;
    }
    value.signature = 0;
    if env.mem.try_write(attr, value).is_none() {
        return EINVAL;
    }
    0
}

fn pthread_condattr_getpshared(
    env: &mut Environment,
    attr: ConstPtr<pthread_condattr_t>,
    pshared: MutPtr<i32>,
) -> i32 {
    let Some(value) = env.mem.try_read(attr) else {
        return EINVAL;
    };
    if value.signature != MAGIC_CONDATTR {
        return EINVAL;
    }
    if env.mem.try_write(pshared, value.pshared).is_none() {
        return EINVAL;
    }
    0
}

fn pthread_condattr_setpshared(
    env: &mut Environment,
    attr: MutPtr<pthread_condattr_t>,
    pshared: i32,
) -> i32 {
    let Some(mut value) = env.mem.try_read(attr) else {
        return EINVAL;
    };
    if value.signature != MAGIC_CONDATTR
        || (pshared != PTHREAD_PROCESS_PRIVATE && pshared != PTHREAD_PROCESS_SHARED)
    {
        return EINVAL;
    }
    value.pshared = pshared;
    if env.mem.try_write(attr, value).is_none() {
        return EINVAL;
    }
    0
}

pub fn pthread_cond_init(
    env: &mut Environment,
    cond: MutPtr<pthread_cond_t>,
    attr: ConstPtr<pthread_condattr_t>,
) -> i32 {
    if !attr.is_null() {
        let Some(value) = env.mem.try_read(attr) else {
            return EINVAL;
        };
        if value.signature != MAGIC_CONDATTR
            || (value.pshared != PTHREAD_PROCESS_PRIVATE
                && value.pshared != PTHREAD_PROCESS_SHARED)
        {
            return EINVAL;
        }
    }
    let opaque = pthread_cond_t {
        magic: MAGIC_COND,
        _unused: [0; 6],
    };
    env.mem.write(cond, opaque);

    assert!(!State::get(env).condition_variables.contains_key(&cond));
    State::get_mut(env).condition_variables.insert(
        cond,
        CondHostObject {
            waiting: VecDeque::new(),
            waking: VecDeque::new(),
            curr_mutex: None,
            timed_out: Default::default(),
        },
    );
    0 // success
}

fn check_or_register_cond(env: &mut Environment, cond: MutPtr<pthread_cond_t>) -> Result<(), i32> {
    let magic: u32 = env.mem.read(cond.cast());
    // This is a statically-initialized cond, we need to register it, and
    // change the magic number in the process.
    if magic == MAGIC_COND_STATIC {
        log_dbg!(
            "Detected statically-initialized cond at {:?}, registering.",
            cond
        );
        pthread_cond_init(env, cond, Ptr::null());
        Ok(())
    } else if magic == MAGIC_COND {
        Ok(())
    } else {
        Err(EINVAL)
    }
}

pub fn pthread_cond_timedwait(
    env: &mut Environment,
    cond: MutPtr<pthread_cond_t>,
    mutex: MutPtr<pthread_mutex_t>,
    abs_time: ConstPtr<timespec>,
) -> i32 {
    let Some(time) = env.mem.try_read(abs_time) else {
        return EINVAL;
    };
    let Some(deadline) = timespec_to_duration(time) else {
        return EINVAL;
    };

    match check_or_register_cond(env, cond) {
        Ok(_) => {}
        Err(e) => {
            return e;
        }
    };
    let res = pthread_mutex_unlock(env, mutex);
    assert_eq!(res, 0);
    log_dbg!(
        "Thread {} is blocking on condition variable {:?} with deadline {:?}",
        env.current_thread,
        cond,
        deadline
    );

    let current_thread = env.current_thread;
    let mutex = env.mem.read(mutex).mutex_id;
    let host_object = State::get_mut(env)
        .condition_variables
        .get_mut(&cond)
        .unwrap();
    // The mutex used must be the same as the currently waiting mutex, or there
    // must be no other waiters.
    assert!(
        host_object.curr_mutex == Some(mutex)
            || host_object.waking.is_empty() && host_object.waiting.is_empty()
    );
    host_object.curr_mutex = Some(mutex);
    host_object.waiting.push_back(current_thread);

    env.yield_thread(ThreadBlock::Condition(cond, Some(deadline)));

    let host_object = State::get_mut(env)
        .condition_variables
        .get_mut(&cond)
        .unwrap();
    if host_object.timed_out.contains(&current_thread) {
        host_object.timed_out.remove(&current_thread);
        ETIMEDOUT
    } else {
        0 // success
    }
}

pub fn pthread_cond_wait(
    env: &mut Environment,
    cond: MutPtr<pthread_cond_t>,
    mutex: MutPtr<pthread_mutex_t>,
) -> i32 {
    match check_or_register_cond(env, cond) {
        Ok(_) => {}
        Err(e) => {
            return e;
        }
    };
    let res = pthread_mutex_unlock(env, mutex);
    assert_eq!(res, 0);
    log_dbg!(
        "Thread {} is blocking on condition variable {:?}",
        env.current_thread,
        cond
    );

    let current_thread = env.current_thread;
    let mutex = env.mem.read(mutex).mutex_id;
    let host_object = State::get_mut(env)
        .condition_variables
        .get_mut(&cond)
        .unwrap();
    // The mutex used must be the same as the currently waiting mutex, or there
    // must be no other waiters.
    assert!(
        host_object.curr_mutex == Some(mutex)
            || host_object.waking.is_empty() && host_object.waiting.is_empty()
    );
    host_object.curr_mutex = Some(mutex);
    host_object.waiting.push_back(current_thread);

    env.yield_thread(ThreadBlock::Condition(cond, None));

    let host_object = State::get_mut(env)
        .condition_variables
        .get_mut(&cond)
        .unwrap();
    assert!(!host_object.timed_out.contains(&current_thread));
    0 // success
}

pub fn pthread_cond_signal(env: &mut Environment, cond: MutPtr<pthread_cond_t>) -> i32 {
    match check_or_register_cond(env, cond) {
        Ok(_) => {}
        Err(e) => {
            return e;
        }
    };
    let host_object = State::get_mut(env)
        .condition_variables
        .get_mut(&cond)
        .unwrap();
    if let Some(tid) = host_object.waiting.pop_front() {
        host_object.waking.push_back(tid);
        log_dbg!(
            "Thread {} unblocks one thread ({}) waiting on condition variable {:?}",
            env.current_thread,
            tid,
            cond
        );
    } else {
        log_dbg!(
            "Thread {} signals condition variable {:?}, no waiters",
            env.current_thread,
            cond
        );
    }
    0 // success
}

pub fn pthread_cond_broadcast(env: &mut Environment, cond: MutPtr<pthread_cond_t>) -> i32 {
    match check_or_register_cond(env, cond) {
        Ok(_) => {}
        Err(e) => {
            return e;
        }
    };
    log_dbg!(
        "Thread {} unblocks all threads waiting on condition variable {:?}",
        env.current_thread,
        cond
    );
    let host_object = State::get_mut(env)
        .condition_variables
        .get_mut(&cond)
        .unwrap();
    host_object.waking.extend(host_object.waiting.drain(..));
    0 // success
}

pub fn pthread_cond_destroy(env: &mut Environment, cond: MutPtr<pthread_cond_t>) -> i32 {
    match check_or_register_cond(env, cond) {
        Ok(_) => {}
        Err(e) => {
            return e;
        }
    };
    let conds = &mut State::get_mut(env).condition_variables;
    let old_object = conds.get(&cond).unwrap();
    // As on iOS, which returns this rather than destroy it under a waiter.
    if !old_object.waiting.is_empty() || !old_object.waking.is_empty() {
        log_once!("Warning: pthread_cond_destroy() with waiters, returning EBUSY");
        return EBUSY;
    }
    conds.remove(&cond);
    0 // success
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(pthread_condattr_init(_)),
    export_c_func!(pthread_condattr_destroy(_)),
    export_c_func!(pthread_condattr_getpshared(_, _)),
    export_c_func!(pthread_condattr_setpshared(_, _)),
    export_c_func!(pthread_cond_init(_, _)),
    export_c_func!(pthread_cond_wait(_, _)),
    export_c_func!(pthread_cond_timedwait(_, _, _)),
    export_c_func!(pthread_cond_signal(_)),
    export_c_func!(pthread_cond_broadcast(_)),
    export_c_func!(pthread_cond_destroy(_)),
];

#[cfg(test)]
mod safe_write_tests {
    use super::*;

    #[test]
    fn timespec_deadline_rejects_invalid_values_without_panicking() {
        assert_eq!(
            timespec_to_duration(timespec { tv_sec: 12, tv_nsec: 345_000_000 }),
            Some(Duration::from_millis(12_345))
        );
        assert_eq!(timespec_to_duration(timespec { tv_sec: -1, tv_nsec: 0 }), None);
        assert_eq!(timespec_to_duration(timespec { tv_sec: 0, tv_nsec: -1 }), None);
        assert_eq!(timespec_to_duration(timespec { tv_sec: 0, tv_nsec: 1_000_000_000 }), None);
    }

    #[test]
    fn condition_variable_matches_32bit_darwin_layout() {
        fn assert_safe_write<T: crate::mem::SafeWrite>() {}
        assert_safe_write::<pthread_condattr_t>();
        assert_safe_write::<pthread_cond_t>();
        assert_eq!(std::mem::size_of::<pthread_condattr_t>(), 8);
        assert_eq!(std::mem::align_of::<pthread_condattr_t>(), 4);
        assert_eq!(std::mem::size_of::<pthread_cond_t>(), 28);
        assert_eq!(std::mem::align_of::<pthread_cond_t>(), 4);
        assert_eq!(std::mem::offset_of!(pthread_condattr_t, signature), 0);
        assert_eq!(std::mem::offset_of!(pthread_condattr_t, pshared), 4);
        assert_eq!(std::mem::offset_of!(pthread_cond_t, magic), 0);
        assert_eq!(std::mem::offset_of!(pthread_cond_t, _unused), 4);
    }
}
