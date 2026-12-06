/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `sys/uio.h`

use crate::dyld::FunctionExports;
use crate::libc::errno::{set_errno, EFAULT, EINVAL, EOVERFLOW};
use crate::libc::posix_io::{write, FileDescriptor};
use crate::mem::{guest_size_of, ConstPtr, GuestISize, GuestUSize, MutVoidPtr, SafeRead};
use crate::{export_c_func, Environment};

#[repr(C, packed)]
struct iovec {
    iov_base: MutVoidPtr,
    iov_len: GuestUSize,
}
unsafe impl SafeRead for iovec {}

fn writev(
    env: &mut Environment,
    fd: FileDescriptor,
    iov: ConstPtr<iovec>,
    iov_cnt: i32,
) -> GuestISize {
    if iov_cnt < 0 {
        set_errno(env, EINVAL);
        return -1;
    }
    if iov_cnt == 0 {
        return 0;
    }
    let Some(iov_bytes) = (iov_cnt as GuestUSize).checked_mul(guest_size_of::<iovec>()) else {
        set_errno(env, EINVAL);
        return -1;
    };
    if !env.mem.is_valid_guest_range(iov.cast(), iov_bytes) {
        set_errno(env, EFAULT);
        return -1;
    }

    let mut res: GuestISize = 0;
    for i in 0..iov_cnt {
        let Some(next) = env.mem.try_read(iov + i as GuestUSize) else {
            set_errno(env, EFAULT);
            return -1;
        };
        let len = next.iov_len;
        let written = write(env, fd, next.iov_base.cast_const(), len);
        if written < 0 {
            return if res == 0 { -1 } else { res };
        }
        let Some(total) = res.checked_add(written) else {
            set_errno(env, EOVERFLOW);
            return -1;
        };
        res = total;
        if (written as GuestUSize) < len {
            break;
        }
    }
    res
}

pub const FUNCTIONS: FunctionExports = &[export_c_func!(writev(_, _, _))];
