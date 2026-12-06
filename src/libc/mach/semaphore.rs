/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `mach/semaphore.h`
//!
//! Implemented as a wrapper around libc semaphore.

#![allow(non_camel_case_types)]

use crate::dyld::FunctionExports;
use crate::environment::Environment;
use crate::export_c_func;
use crate::libc::mach::arm::task::task_t;
use crate::libc::mach::init::MACH_TASK_SELF;
use crate::libc::mach::thread_info::{
    kern_return_t, KERN_INVALID_ARGUMENT, KERN_SUCCESS,
};
use crate::libc::semaphore::{sem_destroy, sem_init, sem_post, sem_t, sem_wait};
use crate::mem::{guest_size_of, MutPtr};

// Opaque type. Reusing sem_t for convenience.
// TODO: semaphore_t should be mach_port_t.
type semaphore = sem_t;
type semaphore_t = MutPtr<semaphore>;

fn is_open_semaphore(env: &Environment, semaphore: semaphore_t) -> bool {
    !semaphore.is_null()
        && env
            .libc_state
            .semaphore
            .open_semaphores
            .contains_key(&semaphore)
}

fn semaphore_create(
    env: &mut Environment,
    task: task_t,
    semaphore_out: MutPtr<semaphore_t>,
    policy: i32,
    value: i32,
) -> kern_return_t {
    if task != MACH_TASK_SELF
        || semaphore_out.is_null()
        || !env.mem.is_valid_guest_range(
            semaphore_out.cast_const().cast_void(),
            guest_size_of::<semaphore_t>(),
        )
        || policy != 0
        || value < 0
    {
        return KERN_INVALID_ARGUMENT;
    }

    let semaphore: semaphore_t = env.mem.alloc(guest_size_of::<semaphore>()).cast();
    if semaphore.is_null() {
        return KERN_RESOURCE_SHORTAGE;
    }
    env.mem.write(semaphore, 0);
    if sem_init(env, semaphore, 0, value as u32) != 0 {
        env.mem.free(semaphore.cast());
        return KERN_INVALID_ARGUMENT;
    }

    if env.mem.try_write(semaphore_out, semaphore).is_none() {
        let _ = sem_destroy(env, semaphore);
        env.mem.free(semaphore.cast());
        return KERN_INVALID_ARGUMENT;
    }
    log_dbg!(
        "semaphore_create({:?}, {:?}, {:?}, {:?}) -> {:?}",
        task,
        semaphore_out,
        policy,
        value,
        KERN_SUCCESS
    );
    KERN_SUCCESS
}

fn semaphore_signal(env: &mut Environment, semaphore: semaphore_t) -> kern_return_t {
    if !is_open_semaphore(env, semaphore) || sem_post(env, semaphore) != 0 {
        return KERN_INVALID_ARGUMENT;
    }
    log_dbg!("semaphore_signal({:?}) -> {:?}", semaphore, KERN_SUCCESS);
    KERN_SUCCESS
}

fn semaphore_wait(env: &mut Environment, semaphore: semaphore_t) -> kern_return_t {
    if !is_open_semaphore(env, semaphore) || sem_wait(env, semaphore) != 0 {
        return KERN_INVALID_ARGUMENT;
    }
    log_dbg!("semaphore_wait({:?}) -> {:?}", semaphore, KERN_SUCCESS);
    KERN_SUCCESS
}

fn semaphore_destroy(
    env: &mut Environment,
    task: task_t,
    semaphore: semaphore_t,
) -> kern_return_t {
    if task != MACH_TASK_SELF || !is_open_semaphore(env, semaphore) {
        return KERN_INVALID_ARGUMENT;
    }

    if sem_destroy(env, semaphore) != 0 {
        return KERN_INVALID_ARGUMENT;
    }
    env.mem.free(semaphore.cast());
    log_dbg!("semaphore_destroy({:?}) -> {:?}", semaphore, KERN_SUCCESS);
    KERN_SUCCESS
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(semaphore_create(_, _, _, _)),
    export_c_func!(semaphore_signal(_)),
    export_c_func!(semaphore_wait(_)),
    export_c_func!(semaphore_destroy(_, _)),
];

// Mach error returned when the kernel cannot allocate the requested resource.
const KERN_RESOURCE_SHORTAGE: kern_return_t = 3;
