/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `pthread_once`.

use crate::abi::{CallFromHost, GuestFunction};
use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{MutPtr, SafeRead};
use crate::{Environment, MutexId, PTHREAD_MUTEX_DEFAULT};
use std::collections::HashMap;

/// Magic number used in `PTHREAD_ONCE_INIT`. This is part of the ABI!
const MAGIC_ONCE: u32 = 0x30B1BCBA;

#[repr(C)]
struct pthread_once_t {
    /// Magic number (must be [MAGIC_ONCE])
    magic: u32,
    /// Boolean marking whether this has been initialised yet. This seems to be
    /// initialized to zero.
    init: u32,
}
unsafe impl SafeRead for pthread_once_t {}
unsafe impl crate::mem::SafeWrite for pthread_once_t {}

/// Host-side locks serialize initialization of each guest once-control.
#[derive(Default)]
pub struct State {
    mutexes: HashMap<MutPtr<pthread_once_t>, MutexId>,
}

impl State {
    fn mutex_for(env: &mut Environment, control: MutPtr<pthread_once_t>) -> MutexId {
        if let Some(mutex_id) = env.libc_state.pthread.once.mutexes.get(&control).copied() {
            return mutex_id;
        }

        let mutex_id = env.mutex_state.init_mutex(PTHREAD_MUTEX_DEFAULT);
        env.libc_state
            .pthread
            .once
            .mutexes
            .insert(control, mutex_id);
        mutex_id
    }
}

fn pthread_once(
    env: &mut Environment,
    once_control: MutPtr<pthread_once_t>,
    init_routine: GuestFunction, // void (*init_routine)(void)
) -> i32 {
    log!(
        "pthread_once: enter control={:?}, routine={:?}, thread={}",
        once_control,
        init_routine,
        env.current_thread
    );

    // pthread_once must not report completion to another thread while the
    // initialization routine is still running. A per-control host mutex makes
    // competing guest threads wait and re-check the control after acquiring it.
    let mutex_id = State::mutex_for(env, once_control);
    log!(
        "pthread_once: locking control={:?} with host mutex {}",
        once_control,
        mutex_id
    );
    assert_eq!(env.lock_mutex(mutex_id), Ok(1));

    let pthread_once_t { magic, init } = env.mem.read(once_control);
    log!(
        concat!(
            "pthread_once: locked control={:?}, magic={:#010x}, state={:#010x}, ",
            "routine={:?}, thread={}"
        ),
        once_control,
        magic,
        init,
        init_routine,
        env.current_thread
    );
    assert_eq!(magic, MAGIC_ONCE);

    match init {
        0 => {
            log_dbg!(
                "pthread_once_t at {:?} hasn't been run yet, running init routine {:?}",
                once_control,
                init_routine
            );
            // Keep the control in the uninitialized state while the routine
            // executes. Other threads block on mutex_id instead of mistaking
            // an in-progress initialization for a completed one.
            () = init_routine.call_from_host(env, ());
            env.mem.write(
                once_control,
                pthread_once_t {
                    magic,
                    init: 0xFFFFFFFF,
                },
            );
            log!(
                "pthread_once: init routine {:?} completed; control={:?}",
                init_routine,
                once_control
            );
            log_dbg!("Init routine {:?} done", init_routine);
        }
        0xFFFFFFFF => {
            log_dbg!(
                "pthread_once_t at {:?} has already completed, doing nothing",
                once_control
            );
        }
        _ => panic!("Invalid pthread_once state {init:#010x}"),
    };

    assert_eq!(env.unlock_mutex_and_yield(mutex_id), Ok(0));
    log!(
        "pthread_once: unlocked control={:?}, host mutex={}, thread={}",
        once_control,
        mutex_id,
        env.current_thread
    );
    0 // success
}

pub const FUNCTIONS: FunctionExports = &[export_c_func!(pthread_once(_, _))];

#[cfg(test)]
mod abi_tests {
    use super::*;

    #[test]
    fn once_control_matches_32bit_darwin_layout() {
        assert_eq!(std::mem::size_of::<pthread_once_t>(), 8);
        assert_eq!(std::mem::align_of::<pthread_once_t>(), 4);
        assert_eq!(std::mem::offset_of!(pthread_once_t, magic), 0);
        assert_eq!(std::mem::offset_of!(pthread_once_t, init), 4);
    }
}
