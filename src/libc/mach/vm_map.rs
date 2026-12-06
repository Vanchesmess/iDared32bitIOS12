/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Mach VM functions

use crate::dyld::{export_c_func, FunctionExports};
use crate::libc::mach::init::MACH_TASK_SELF;
use crate::libc::mach::port::mach_port_t;
use crate::libc::mach::thread_info::{kern_return_t, KERN_SUCCESS};
use crate::mem::{guest_size_of, MutPtr, Ptr, VMAllocError, PAGE_SIZE, PAGE_SIZE_ALIGN_MASK};
use crate::Environment;
use std::collections::HashMap;

type vm_map_t = mach_port_t;
type vm_purgable_t = i32;
type mach_vm_address_t = u32;
type mach_vm_size_t = u32;

const VM_FLAGS_ANYWHERE: i32 = 0x1;

// Mach kernel return values used by the VM entry points.
const KERN_INVALID_ADDRESS: kern_return_t = 1;
const KERN_NO_SPACE: kern_return_t = 3;
const KERN_INVALID_ARGUMENT: kern_return_t = 4;
const KERN_INVALID_TASK: kern_return_t = 16;

#[derive(Default)]
pub struct State {
    /// Keeping track of `vm_allocate` allocations
    allocations: HashMap<mach_vm_address_t, mach_vm_size_t>,
}

pub fn vm_allocate(
    env: &mut Environment,
    target_task: vm_map_t,
    address_ptr: MutPtr<mach_vm_address_t>,
    size: mach_vm_size_t,
    flags: i32,
) -> kern_return_t {
    if target_task != MACH_TASK_SELF {
        return KERN_INVALID_TASK;
    }
    if address_ptr.is_null()
        || !env.mem.is_valid_guest_range(address_ptr.cast_const().cast_void(), guest_size_of::<mach_vm_address_t>())
        || size == 0
        || flags & !VM_FLAGS_ANYWHERE != 0
    {
        return KERN_INVALID_ARGUMENT;
    }

    let Some(mapped_size) = size
        .checked_add(PAGE_SIZE - 1)
        .map(|rounded| rounded & !(PAGE_SIZE - 1))
    else {
        return KERN_INVALID_ARGUMENT;
    };

    let address = if flags & VM_FLAGS_ANYWHERE == 0 {
        let Some(requested) = env.mem.try_read(address_ptr) else {
            return KERN_INVALID_ARGUMENT;
        };
        if requested & PAGE_SIZE_ALIGN_MASK != 0 {
            return KERN_INVALID_ARGUMENT;
        }
        Some(requested)
    } else {
        None
    };

    let allocated = match env.mem.vm_alloc(address, mapped_size) {
        Ok(address) => address,
        Err(VMAllocError::AddressUnavailable) => return KERN_INVALID_ADDRESS,
        Err(VMAllocError::NoSpace) => return KERN_NO_SPACE,
    };
    let address = allocated.to_bits();

    // The VM allocator returns page-aligned addresses and owns the rounded
    // extent. Keep the same extent in Mach bookkeeping for exact cleanup.
    if address & PAGE_SIZE_ALIGN_MASK != 0 {
        env.mem.vm_free(allocated, mapped_size);
        return KERN_INVALID_ARGUMENT;
    }

    if env.libc_state.mach_vm.allocations.contains_key(&address) {
        env.mem.vm_free(allocated, mapped_size);
        return KERN_INVALID_ARGUMENT;
    }

    env.libc_state.mach_vm.allocations.insert(address, mapped_size);
    if env.mem.try_write(address_ptr, address).is_none() {
        env.libc_state.mach_vm.allocations.remove(&address);
        env.mem.vm_free(allocated, mapped_size);
        return KERN_INVALID_ARGUMENT;
    }
    KERN_SUCCESS
}

fn vm_deallocate(
    env: &mut Environment,
    target_task: vm_map_t,
    address: mach_vm_address_t,
    size: mach_vm_size_t,
) -> kern_return_t {
    if target_task != MACH_TASK_SELF {
        return KERN_INVALID_TASK;
    }
    if size == 0 || address & PAGE_SIZE_ALIGN_MASK != 0 {
        return KERN_INVALID_ARGUMENT;
    }

    let Some(mapped_size) = size
        .checked_add(PAGE_SIZE - 1)
        .map(|rounded| rounded & !(PAGE_SIZE - 1))
    else {
        return KERN_INVALID_ARGUMENT;
    };
    let start = u64::from(address);
    let end = start + u64::from(mapped_size);
    if end > u64::from(u32::MAX) + 1 {
        return KERN_INVALID_ARGUMENT;
    }

    // Validate the entire requested interval before mutating either the Mach
    // allocation records or the VM allocator.
    let mut cursor = start;
    while cursor < end {
        let next = env
            .libc_state
            .mach_vm
            .allocations
            .iter()
            .filter_map(|(base, allocation_size)| {
                let allocation_start = u64::from(*base);
                let allocation_end = allocation_start + u64::from(*allocation_size);
                (allocation_start <= cursor && cursor < allocation_end)
                    .then_some(allocation_end.min(end))
            })
            .max();
        let Some(next) = next else {
            return KERN_INVALID_ADDRESS;
        };
        if next <= cursor {
            return KERN_INVALID_ADDRESS;
        }
        cursor = next;
    }

    let affected: Vec<(mach_vm_address_t, mach_vm_size_t)> = env
        .libc_state
        .mach_vm
        .allocations
        .iter()
        .filter_map(|(base, allocation_size)| {
            let allocation_start = u64::from(*base);
            let allocation_end = allocation_start + u64::from(*allocation_size);
            (allocation_start < end && start < allocation_end)
                .then_some((*base, *allocation_size))
        })
        .collect();

    for (base, allocation_size) in affected {
        let allocation_start = u64::from(base);
        let allocation_end = allocation_start + u64::from(allocation_size);
        env.libc_state.mach_vm.allocations.remove(&base);

        if allocation_start < start {
            env.libc_state.mach_vm.allocations.insert(
                base,
                (start - allocation_start) as mach_vm_size_t,
            );
        }
        if allocation_end > end {
            env.libc_state.mach_vm.allocations.insert(
                end as mach_vm_address_t,
                (allocation_end - end) as mach_vm_size_t,
            );
        }
    }

    env.mem.vm_free(Ptr::from_bits(address), mapped_size);
    KERN_SUCCESS
}

fn vm_purgable_control(
    env: &mut Environment,
    target_task: vm_map_t,
    address: mach_vm_address_t,
    control: vm_purgable_t,
    state: MutPtr<vm_purgable_t>,
) -> kern_return_t {
    if target_task != MACH_TASK_SELF {
        return KERN_INVALID_TASK;
    }
    if !state.is_null()
        && !env.mem.is_valid_guest_range(
            state.cast_const().cast_void(),
            guest_size_of::<vm_purgable_t>(),
        )
    {
        return KERN_INVALID_ARGUMENT;
    }
    log!("TODO: vm_purgable_control({target_task:#x}, {address:#x}, {control:#x}, {state:?})");
    KERN_SUCCESS
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(vm_allocate(_, _, _, _)),
    export_c_func!(vm_deallocate(_, _, _)),
    export_c_func!(vm_purgable_control(_, _, _, _)),
];
