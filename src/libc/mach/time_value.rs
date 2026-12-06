/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Time value struct

use crate::libc::mach::core_types::integer_t;
use crate::mem::{SafeRead, SafeWrite};

#[repr(C, packed)]
pub struct time_value_t {
    pub seconds: integer_t,
    pub microseconds: integer_t,
}
unsafe impl SafeRead for time_value_t {}
unsafe impl SafeWrite for time_value_t {}

#[cfg(test)]
mod safe_write_tests {
    use super::*;

    #[test]
    fn packed_time_value_is_safe_to_write() {
        fn assert_safe_write<T: crate::mem::SafeWrite>() {}
        assert_safe_write::<time_value_t>();
    }
}
