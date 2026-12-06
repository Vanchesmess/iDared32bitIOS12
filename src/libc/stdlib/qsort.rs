/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! stdlib's qsort

use crate::abi::{CallFromHost, GuestFunction};
use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{ConstVoidPtr, MutPtr};
use crate::Environment;

fn qsort(
    env: &mut Environment,
    base: MutPtr<u8>,
    nitems: u32,
    size: u32,
    compar: GuestFunction, // int (*compar)(const void *, const void*))
) {
    if nitems < 2 || size == 0 {
        return;
    }
    let Some(total_size) = nitems.checked_mul(size) else {
        return;
    };
    if !env.mem.is_valid_guest_range(base.cast_const().cast_void(), total_size) {
        return;
    }
    qsort_generic(
        env,
        nitems,
        &mut |env, i, j| {
            let i_ptr = base + i * size;
            let j_ptr = base + j * size;
            compar.call_from_host(env, (i_ptr.cast_const(), j_ptr.cast_const()))
        },
        &mut |env: &mut Environment, mut i: u32, mut j: u32| {
            if i == j {
                return;
            }
            if i > j {
                std::mem::swap(&mut i, &mut j);
            }
            let i_ptr = base + i * size;
            let j_ptr = base + j * size;
            let mut item = Vec::new();
            if item.try_reserve_exact(size as usize).is_err() {
                return;
            }
            item.resize(size as usize, 0);
            if env.mem.copy_from_guest(ConstVoidPtr::from_bits(i_ptr.to_bits()), &mut item).is_none() {
                return;
            }
            env.mem.memmove(
                i_ptr.cast(),
                ConstVoidPtr::from_bits(j_ptr.to_bits()),
                size,
            );
            let _ = env.mem.copy_to_guest(j_ptr.cast(), &item);
        },
    );
}

pub fn qsort_generic<T, Compare, Swap>(
    user_data: &mut T,
    nitems: u32,
    compar: &mut Compare, // int (*compar)(const void *, const void*))
    swap: &mut Swap,
) where
    Compare: FnMut(&mut T, u32, u32) -> i32,
    Swap: FnMut(&mut T, u32, u32),
{
    if nitems < 2 {
        return;
    }
    qsort_rec(user_data, compar, swap, 0, nitems - 1);
}

fn qsort_rec<T, Compare, Swap>(
    user_data: &mut T,
    compar: &mut Compare, // int (*compar)(const void *, const void*))
    swap: &mut Swap,
    low: u32,
    hi: u32,
) where
    Compare: FnMut(&mut T, u32, u32) -> i32,
    Swap: FnMut(&mut T, u32, u32),
{
    if low >= hi {
        return;
    }
    // TODO: use median selection
    let pivot = low;
    let mut separator = low + 1;
    for i in low + 1..=hi {
        if compar(user_data, i, pivot) < 0 {
            swap(user_data, i, separator);
            separator += 1;
        }
    }
    swap(user_data, pivot, separator - 1);
    if separator > 1 {
        qsort_rec(user_data, compar, swap, low, separator - 2);
    }
    qsort_rec(user_data, compar, swap, separator, hi);
}

pub const FUNCTIONS: FunctionExports = &[export_c_func!(qsort(_, _, _, _))];
