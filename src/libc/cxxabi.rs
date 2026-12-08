/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `cxxabi.h`
//!
//! Resources:
//! - [Arm C++ ABI, guard variables](https://github.com/ARM-software/abi-aa/blob/main/cppabi32/cppabi32.rst)
//! - [Itanium C++ ABI, destructor runtime API](https://itanium-cxx-abi.github.io/cxx-abi/abi.html#dso-dtor-runtime-api)

use crate::abi::{CallFromHost, GuestFunction};
use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{MutPtr, MutVoidPtr};
use crate::{Environment, MutexId, ThreadId, PTHREAD_MUTEX_DEFAULT};
use std::collections::HashMap;

/// Host-side state for ARM EABI C++ initialization guards.
#[derive(Default)]
pub struct State {
    guards: HashMap<MutPtr<u32>, Guard>,
    destructors: Vec<Destructor>,
    thread_destructors: HashMap<ThreadId, Vec<ThreadDestructor>>,
}

struct Destructor {
    function: GuestFunction,
    /// Some(object) is a C++ destructor; None is a no-argument atexit callback.
    object: Option<MutVoidPtr>,
    dso: MutVoidPtr,
    called: bool,
}

struct Guard {
    mutex_id: MutexId,
    owner: Option<ThreadId>,
}

#[derive(Copy, Clone)]
struct ThreadDestructor {
    function: GuestFunction,
    object: MutVoidPtr,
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

/// ARM EABI uses a 32-bit, 4-byte-aligned guard word. Only bit zero is
/// defined by the ABI as the initialized flag; other bits must be preserved.
fn guard_word_is_initialized(value: u32) -> bool {
    value & 1 != 0
}

fn guard_word_after_release(value: u32) -> u32 {
    value | 1
}

#[cfg(test)]
fn guard_word_after_abort(value: u32) -> u32 {
    // The ABI only assigns meaning to bit zero. Abort must not clear
    // implementation- or application-owned semaphore bits.
    value
}

fn __cxa_guard_acquire(env: &mut Environment, guard: MutPtr<u32>) -> i32 {
    assert!(!guard.is_null(), "__cxa_guard_acquire received a null guard");
    assert_eq!(
        guard.to_bits() & 3,
        0,
        "__cxa_guard_acquire received an unaligned ARM guard"
    );

    if guard_word_is_initialized(env.mem.read(guard)) {
        log_dbg!("__cxa_guard_acquire: guard {:?} is already initialized", guard);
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
    if guard_word_is_initialized(env.mem.read(guard)) {
        assert_eq!(env.unlock_mutex_and_yield(mutex_id), Ok(0));
        return 0;
    }

    let state = env.libc_state.cxxabi.guards.get_mut(&guard).unwrap();
    assert!(state.owner.is_none());
    state.owner = Some(current_thread);
    log!(
        "__cxa_guard_acquire: acquired guard {:?} with mutex {} on thread {}",
        guard,
        mutex_id,
        current_thread
    );
    1
}

/// Mark the ARM EABI guard word initialized and release its host mutex.
fn __cxa_guard_release(env: &mut Environment, guard: MutPtr<u32>) {
    let (mutex_id, owner) = {
        let state = env
            .libc_state
            .cxxabi
            .guards
            .get(&guard)
            .expect("__cxa_guard_release called for an unknown guard");
        (state.mutex_id, state.owner)
    };
    assert_eq!(owner, Some(env.current_thread));

    let value = env.mem.read(guard);
    env.mem.write(guard, guard_word_after_release(value));
    env.libc_state.cxxabi.guards.get_mut(&guard).unwrap().owner = None;
    log!(
        "__cxa_guard_release: completed guard {:?} with mutex {} on thread {}",
        guard,
        mutex_id,
        env.current_thread
    );
    assert_eq!(env.unlock_mutex_and_yield(mutex_id), Ok(0));
}

/// Release an unfinished ARM EABI guard so a later call can retry.
fn __cxa_guard_abort(env: &mut Environment, guard: MutPtr<u32>) {
    let (mutex_id, owner) = {
        let state = env
            .libc_state
            .cxxabi
            .guards
            .get(&guard)
            .expect("__cxa_guard_abort called for an unknown guard");
        (state.mutex_id, state.owner)
    };
    assert_eq!(owner, Some(env.current_thread));

    env.libc_state.cxxabi.guards.get_mut(&guard).unwrap().owner = None;
    log!(
        "__cxa_guard_abort: reset guard {:?} with mutex {} on thread {}",
        guard,
        mutex_id,
        env.current_thread
    );
    assert_eq!(env.unlock_mutex_and_yield(mutex_id), Ok(0));
}

fn __cxa_atexit(
    env: &mut Environment,
    func: GuestFunction, // void (*func)(void *)
    object: MutVoidPtr,
    dso: MutVoidPtr,
) -> i32 {
    log!(
        "__cxa_atexit: registering destructor {:?} for {:?}, dso={:?}",
        func,
        object,
        dso
    );
    env.libc_state.cxxabi.destructors.push(Destructor {
        function: func,
        object: Some(object),
        dso,
        called: false,
    });
    0 // success
}

/// Register a C `atexit` callback in the same LIFO registry as C++ destructors.
pub fn register_atexit(env: &mut Environment, function: GuestFunction) -> i32 {
    log!("atexit: registering callback {:?}", function);
    env.libc_state.cxxabi.destructors.push(Destructor {
        function,
        object: None,
        dso: MutVoidPtr::null(),
        called: false,
    });
    0
}

/// Register a Darwin thread-local variable destructor for the current guest thread.
/// Clang emits this entry point for Darwin C++ `thread_local` objects.
fn _tlv_atexit(
    env: &mut Environment,
    function: GuestFunction,
    object: MutVoidPtr,
) {
    if function.to_ptr().is_null() {
        return;
    }
    let thread_id = env.current_thread;
    env.libc_state
        .cxxabi
        .thread_destructors
        .entry(thread_id)
        .or_default()
        .push(ThreadDestructor { function, object });
    log!(
        "_tlv_atexit: registered {:?} for object {:?}, thread={}",
        function,
        object,
        thread_id
    );
}

/// Darwin's process-exit hook, called before __cxa_finalize(NULL).
fn _tlv_exit(env: &mut Environment) {
    run_thread_destructors(env, env.current_thread);
}

pub fn tlv_exit(env: &mut Environment) {
    _tlv_exit(env);
}

/// Run the current thread's TLV destructors in reverse registration order.
/// Match dyld's terminator-list behavior: the number of callbacks is fixed when
/// finalization starts, so a destructor cannot extend shutdown indefinitely by
/// registering another thread-local object from inside its own destructor.
pub fn run_thread_destructors(env: &mut Environment, thread_id: ThreadId) {
    // Take the original list before entering guest code. Destructors run in
    // reverse registration order, and new registrations do not extend this
    // finalization pass (matching Darwin dyld's terminator-list behavior).
    let destructors = env
        .libc_state
        .cxxabi
        .thread_destructors
        .remove(&thread_id)
        .unwrap_or_default();

    for destructor in destructors.into_iter().rev() {
        log!(
            "_tlv_atexit: running {:?} for object {:?}, thread={}",
            destructor.function,
            destructor.object,
            thread_id
        );
        () = destructor
            .function
            .call_from_host(env, (destructor.object,));
    }

    // A callback may have registered another TLS terminator during shutdown.
    // Darwin's snapshot loop does not run it in this pass; discard that
    // post-snapshot list rather than leaving stale thread-owned state behind.
    env.libc_state
        .cxxabi
        .thread_destructors
        .remove(&thread_id);
}
pub fn finalize(env: &mut Environment, dso: MutVoidPtr) {
    log!("__cxa_finalize: running destructors for dso={:?}", dso);

    // Mark each entry before calling into guest code: a destructor may itself
    // call __cxa_finalize, and must never be invoked twice.
    for index in (0..env.libc_state.cxxabi.destructors.len()).rev() {
        let destructor = {
            let entry = &mut env.libc_state.cxxabi.destructors[index];
            if entry.called || (!dso.is_null() && entry.dso != dso) {
                None
            } else {
                entry.called = true;
                Some((entry.function, entry.object))
            }
        };

        if let Some((function, object)) = destructor {
            log!(
                "__cxa_finalize: calling callback {:?} with object {:?}",
                function,
                object
            );
            match object {
                Some(object) => () = function.call_from_host(env, (object,)),
                None => () = function.call_from_host(env, ()),
            }
        }
    }
}

fn __cxa_finalize(env: &mut Environment, dso: MutVoidPtr) {
    finalize(env, dso);
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(_tlv_atexit(_, _)),
    export_c_func!(_tlv_exit()),
    export_c_func!(__cxa_atexit(_, _, _)),
    export_c_func!(__cxa_finalize(_)),
    export_c_func!(__cxa_guard_acquire(_)),
    export_c_func!(__cxa_guard_release(_)),
    export_c_func!(__cxa_guard_abort(_)),
];


#[cfg(test)]
mod guard_tests {
    use super::*;

    #[test]
    fn arm_guard_uses_bit_zero_as_initialized_flag() {
        assert!(!guard_word_is_initialized(0));
        assert!(!guard_word_is_initialized(2));
        assert!(guard_word_is_initialized(1));
        assert!(guard_word_is_initialized(0xFFFF_FFFD));
    }

    #[test]
    fn arm_guard_release_sets_only_the_initialized_bit() {
        assert_eq!(guard_word_after_release(0), 1);
        assert_eq!(guard_word_after_release(2), 3);
        assert_eq!(guard_word_after_release(0xA5A5_0002), 0xA5A5_0003);
    }

    #[test]
    fn arm_guard_abort_preserves_all_guard_bits() {
        assert_eq!(guard_word_after_abort(0), 0);
        assert_eq!(guard_word_after_abort(3), 3);
        assert_eq!(guard_word_after_abort(0xA5A5_0003), 0xA5A5_0003);
    }
}
