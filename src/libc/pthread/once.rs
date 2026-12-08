/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `pthread_once`.

use crate::abi::{CallFromHost, GuestFunction};
use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{MutPtr, SafeRead};
use crate::Environment;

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
    let pthread_once_t { magic, init } = env.mem.read(once_control);
    log!(
        "pthread_once: control={:?}, magic={:#010x}, state={:#010x}, routine={:?}, thread={}",
        once_control,
        magic,
        init,
        init_routine,
        env.current_thread
    );
    assert!(magic == MAGIC_ONCE);
    match init {
        0 => {
            log_dbg!(
                "pthread_once_t at {:?} hasn't been run yet, running init routine {:?}",
                once_control,
                init_routine
            );
            let new_once = pthread_once_t {
                magic,
                init: 0xFFFFFFFF,
            };
            env.mem.write(once_control, new_once);
            () = init_routine.call_from_host(env, ());
            log!(
                "pthread_once: init routine {:?} returned; control={:?}",
                init_routine,
                once_control
            );
            log_dbg!("Init routine {:?} done", init_routine);
        }
        0xFFFFFFFF => {
            log_dbg!(
                "pthread_once_t at {:?} has already been run, doing nothing",
                once_control
            );
        }
        _ => panic!(),
    };
    0 // success. TODO: return an error on failure?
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
