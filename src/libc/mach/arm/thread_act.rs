/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Mach thread actions for ARM arch.

use crate::dyld::{export_c_func, FunctionExports};
use crate::environment::ThreadBlock;
use crate::libc::mach::core_types::integer_t;
use crate::libc::mach::port::{mach_port_t, MACH_PORT_DEAD, MACH_PORT_NULL};
use crate::libc::mach::thread_info::{
    kern_return_t, mach_msg_type_number_t, thread_inspect_t, thread_state_flavor_t, thread_state_t,
    KERN_INVALID_ARGUMENT, KERN_SUCCESS,
};
use crate::mem::{guest_size_of, MutPtr, SafeRead, SafeWrite};
use crate::{Environment, ThreadId};

type thread_act_t = mach_port_t;

const ARM_THREAD_STATE: thread_state_flavor_t = 1;
const MACHINE_THREAD_STATE: thread_state_flavor_t = ARM_THREAD_STATE;

#[repr(C, packed)]
struct arm_thread_state {
    r: [u32; 13], // General purpose registers
    sp: u32,      // Stack pointer
    lr: u32,      // Link register
    pc: u32,      // Program counter
    cpsr: u32,    // Current program status register
}
unsafe impl SafeRead for arm_thread_state {}
unsafe impl SafeWrite for arm_thread_state {}

fn thread_suspend(env: &mut Environment, target_thread: thread_inspect_t) -> kern_return_t {
    let Some(thread_id) = target_thread.checked_sub(1).map(|id| id as usize) else {
        return KERN_INVALID_ARGUMENT;
    };
    if target_thread == MACH_PORT_DEAD || env.threads.get(thread_id).is_none() {
        return KERN_INVALID_ARGUMENT;
    }
    env.suspend_thread(thread_id as ThreadId);
    KERN_SUCCESS
}

fn thread_resume(env: &mut Environment, target_thread: thread_inspect_t) -> kern_return_t {
    let Some(thread_id) = target_thread.checked_sub(1).map(|id| id as usize) else {
        return KERN_INVALID_ARGUMENT;
    };
    if target_thread == MACH_PORT_DEAD || env.threads.get(thread_id).is_none() {
        return KERN_INVALID_ARGUMENT;
    }
    env.resume_thread(thread_id as ThreadId);
    KERN_SUCCESS
}

fn thread_get_state(
    env: &mut Environment,
    target_thread: thread_act_t,
    flavor: thread_state_flavor_t,
    old_state: thread_state_t,
    old_state_count: MutPtr<mach_msg_type_number_t>,
) -> kern_return_t {
    if target_thread == MACH_PORT_NULL
        || target_thread == MACH_PORT_DEAD
        || old_state.is_null()
        || old_state_count.is_null()
        || flavor != MACHINE_THREAD_STATE
    {
        return KERN_INVALID_ARGUMENT;
    }

    let Some(thread_id) = target_thread.checked_sub(1).map(|id| id as usize) else {
        return KERN_INVALID_ARGUMENT;
    };
    let Some(thread) = env.threads.get(thread_id) else {
        return KERN_INVALID_ARGUMENT;
    };

    let state_size = guest_size_of::<arm_thread_state>();
    if !env.mem.is_valid_guest_range(old_state.cast_const().cast_void(), state_size)
        || !env.mem.is_valid_guest_range(old_state_count.cast_const().cast_void(), guest_size_of::<mach_msg_type_number_t>())
    {
        return KERN_INVALID_ARGUMENT;
    }
    let Some(out_size_available) = env.mem.try_read(old_state_count) else {
        return KERN_INVALID_ARGUMENT;
    };
    let out_size_expected = state_size / guest_size_of::<integer_t>();
    if out_size_expected > out_size_available {
        return KERN_INVALID_ARGUMENT;
    }
    if !matches!(thread.blocked_by, ThreadBlock::Suspended(_, _)) {
        return KERN_INVALID_ARGUMENT;
    }
    let Some(ctx) = thread.guest_context.as_ref() else {
        return KERN_INVALID_ARGUMENT;
    };
    let Ok(registers) = <[u32; 13]>::try_from(&ctx.regs[..13]) else {
        return KERN_INVALID_ARGUMENT;
    };

    let state = arm_thread_state {
        r: registers,
        sp: ctx.regs[crate::cpu::Cpu::SP],
        lr: ctx.regs[crate::cpu::Cpu::LR],
        pc: ctx.regs[crate::cpu::Cpu::PC],
        cpsr: ctx.cpsr,
    };
    if env.mem.try_write(old_state.cast(), state).is_none()
        || env.mem.try_write(old_state_count, out_size_expected).is_none()
    {
        return KERN_INVALID_ARGUMENT;
    }
    KERN_SUCCESS
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(thread_suspend(_)),
    export_c_func!(thread_resume(_)),
    export_c_func!(thread_get_state(_, _, _, _)),
];

#[cfg(test)]
mod safe_write_tests {
    use super::*;

    #[test]
    fn packed_arm_thread_state_is_safe_to_write() {
        fn assert_safe_write<T: crate::mem::SafeWrite>() {}
        assert_safe_write::<arm_thread_state>();
    }
}
