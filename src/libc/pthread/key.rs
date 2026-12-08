/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Thread-specific data keys.

use crate::abi::{CallFromHost, GuestFunction};
use crate::dyld::{export_c_func, FunctionExports};
use crate::libc::errno::{EAGAIN, EINVAL};
use crate::mem::{ConstVoidPtr, MutPtr, MutVoidPtr, Ptr};
use crate::{Environment, ThreadId};
use std::collections::HashMap;

const PTHREAD_KEYS_MAX: i32 = 512;

#[derive(Default)]
pub struct State {
    /// The `pthread_key_t` value, with 1 subtracted, is the index into this
    /// vector. The tuple contains the map of thread-specific data pointers plus
    /// the destructor pointer.
    keys: Vec<Option<(HashMap<ThreadId, MutVoidPtr>, GuestFunction)>>,
}
impl State {
    fn get(env: &mut Environment) -> &mut Self {
        &mut env.libc_state.pthread.key
    }
}

type pthread_key_t = u32;

fn pthread_key_create(
    env: &mut Environment,
    key_ptr: MutPtr<pthread_key_t>,
    destructor: GuestFunction, // void (*destructor)(void *), may be NULL
) -> i32 {
    if key_ptr.is_null() {
        return EINVAL;
    }

    let reusable_idx = State::get(env).keys.iter().position(Option::is_none);
    let key_count = State::get(env).keys.len();
    let idx = match reusable_idx {
        Some(idx) => idx,
        None if key_count < PTHREAD_KEYS_MAX as usize => key_count,
        None => return EAGAIN,
    };
    let key: pthread_key_t = (idx + 1).try_into().unwrap();
    if env.mem.try_write(key_ptr, key).is_none() {
        return EINVAL;
    }

    let keys = &mut State::get(env).keys;
    if idx == keys.len() {
        keys.push(Some((HashMap::new(), destructor)));
    } else {
        keys[idx] = Some((HashMap::new(), destructor));
    }
    0
}

/// Run thread-specific-data destructors when a guest thread exits.
///
/// POSIX permits destructors to repopulate keys. Repeat for at most four
/// passes, clearing each value before invoking its destructor so callbacks
/// can safely call pthread_getspecific/pthread_setspecific.
pub fn run_destructors(env: &mut Environment, thread_id: ThreadId) {
    const PTHREAD_DESTRUCTOR_ITERATIONS: usize = 4;

    for iteration in 0..PTHREAD_DESTRUCTOR_ITERATIONS {
        let key_count = State::get(env).keys.len();
        let mut called_any = false;

        for idx in 0..key_count {
            let destructor = {
                let Some(Some((values, destructor))) = State::get(env).keys.get_mut(idx) else {
                    continue;
                };
                match values.remove(&thread_id) {
                    Some(value) if !value.is_null() && !destructor.is_null() => {
                        called_any = true;
                        Some((*destructor, value))
                    }
                    _ => None,
                }
            };

            if let Some((destructor, value)) = destructor {
                log!(
                    "pthread TSD destructor: thread={} key={} iteration={}",
                    thread_id,
                    idx + 1,
                    iteration + 1
                );
                () = destructor.call_from_host(env, (value,));
            }
        }

        if !called_any {
            break;
        }
    }
}

fn pthread_getspecific(env: &mut Environment, key: pthread_key_t) -> MutVoidPtr {
    // Use of invalid key is undefined, panicking is fine.
    let idx: usize = key.checked_sub(1).unwrap().try_into().unwrap();
    let current_thread = env.current_thread;
    match State::get(env).keys.get(idx) {
        Some(Some((map, _))) => map.get(&current_thread).copied().unwrap_or(Ptr::null()),
        _ => Ptr::null(), // failure, NULL for a deleted key, UB for an invalid key
    }
}

fn pthread_setspecific(env: &mut Environment, key: pthread_key_t, value: ConstVoidPtr) -> i32 {
    // TODO: return error instead of panicking if key is invalid?
    let idx: usize = key.checked_sub(1).unwrap().try_into().unwrap();
    let current_thread = env.current_thread;
    match State::get(env).keys.get_mut(idx) {
        Some(Some((map, _))) => {
            map.insert(current_thread, value.cast_mut());
            0 // success
        }
        _ => EINVAL, // failure, unused key or out of bounds
    }
}

fn pthread_key_delete(env: &mut Environment, key: pthread_key_t) -> i32 {
    // Use of invalid key is undefined, panicking is fine.
    let idx: usize = key.checked_sub(1).unwrap().try_into().unwrap();
    match State::get(env).keys.get_mut(idx) {
        Some(slot @ Some(_)) => {
            *slot = None;
            0 // success
        }
        _ => EINVAL, // failure, unused key or out of bounds
    }
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(pthread_key_create(_, _)),
    export_c_func!(pthread_getspecific(_)),
    export_c_func!(pthread_setspecific(_, _)),
    export_c_func!(pthread_key_delete(_)),
];
