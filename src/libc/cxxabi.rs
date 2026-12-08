/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `cxxabi.h`
//!
//! Resources:
//! - [Itanium C++ ABI specification](https://itanium-cxx-abi.github.io/cxx-abi/abi.html#dso-dtor-runtime-api)

use crate::abi::GuestFunction;
use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{MutPtr, MutVoidPtr};
use crate::{Environment, MutexId, ThreadId, PTHREAD_MUTEX_DEFAULT};
use std::collections::HashMap;

/// Host-side state for ARM EABI C++ initialization guards.
#[derive(Default)]
pub struct State {
    guards: HashMap<MutPtr<u32>, Guard>,
}

struct Guard {
    mutex_id: MutexId,
    owner: Option<ThreadId>,
}

impl State {
    fn guard_mutex(env: &mut Environment, guard: MutPtr<u32>) -> MutexId {
        if let Some(state) = env.libc_state.cxxabi.guards.get(&guard) {
            return state.mutex_id;
        }

        let mutex_id = env.mutex_state.init_mutex(PTHREAD_MUTEX_DEFAULT);
        env.libc_state
            .cxxabi
            .guards
            .insert(guard, Guard { mutex_id, owner: None });
        mutex_id
    }
}

/// ARM EABI uses a 32-bit, 4-byte-aligned guard word. Bit zero is the
/// initialized flag; bit one is reserved for the ABI's acquisition protocol.
fn __cxa_guard_acquire(env: &mut Environment, guard: MutPtr<u32>) -> i32 {
    assert!(!guard.is_null(), "__cxa_guard_acquire received a null guard");

    if env.mem.read(guard) & 1 != 0 {
        return 0;
    }

    let mutex_id = State::guard_mutex(env, guard);
    let current_thread = env.current_thread;

    if env
        .libc_state
        .cxxabi
        .guards
        .get(&guard)
        .is_some_and(|state| state.owner == Some(current_thread))
    {
        panic!(
            "__cxa_guard_acquire detected recursive initialization of {:?} on thread {}",
            guard, current_thread
        );
    }

    assert_eq!(env.lock_mutex(mutex_id), Ok(1));

    // Another thread may have completed initialization while this one waited.
    if env.mem.read(guard) & 1 != 0 {
        assert_eq!(env.unlock_mutex_and_yield(mutex_id), Ok(0));
        return 0;
    }

    let state = env.libc_state.cxxabi.guards.get_mut(&guard).unwrap();
    assert!(state.owner.is_none());
    state.owner = Some(current_thread);
    1
}

/// Mark the ARM EABI guard word initialized and release its host mutex.
fn __cxa_guard_release(env: &mut Environment, guard: MutPtr<u32>) {
    let mutex_id = {
        let state = env
            .libc_state
            .cxxabi
            .guards
            .get_mut(&guard)
            .expect("__cxa_guard_release called for an unknown guard");
        assert_eq!(state.owner, Some(env.current_thread));
        state.owner = None;
        state.mutex_id
    };

    let value = env.mem.read(guard);
    env.mem.write(guard, value | 1);
    assert_eq!(env.unlock_mutex_and_yield(mutex_id), Ok(0));
}

/// Release an unfinished ARM EABI guard so a later call can retry.
fn __cxa_guard_abort(env: &mut Environment, guard: MutPtr<u32>) {
    let mutex_id = {
        let state = env
            .libc_state
            .cxxabi
            .guards
            .get_mut(&guard)
            .expect("__cxa_guard_abort called for an unknown guard");
        assert_eq!(state.owner, Some(env.current_thread));
        state.owner = None;
        state.mutex_id
    };

    let value = env.mem.read(guard);
    env.mem.write(guard, value & !3);
    assert_eq!(env.unlock_mutex_and_yield(mutex_id), Ok(0));
}

fn __cxa_atexit(
    _env: &mut Environment,
    func: GuestFunction, // void (*func)(void *)
    p: MutVoidPtr,
    d: MutVoidPtr,
) -> i32 {
    // TODO: when this is implemented, make sure it's properly compatible with
    // C atexit.
    log!(
        "TODO: __cxa_atexit({:?}, {:?}, {:?}) (unimplemented)",
        func,
        p,
        d
    );
    0 // success
}

fn __cxa_finalize(_env: &mut Environment, d: MutVoidPtr) {
    log!("TODO: __cxa_finalize({:?}) (unimplemented)", d);
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(__cxa_atexit(_, _, _)),
    export_c_func!(__cxa_finalize(_)),
    export_c_func!(__cxa_guard_acquire(_)),
    export_c_func!(__cxa_guard_release(_)),
    export_c_func!(__cxa_guard_abort(_)),
];
