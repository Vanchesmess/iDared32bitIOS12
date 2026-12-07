/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `Mach-O` related functions.

use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{ConstPtr, ConstVoidPtr, GuestUSize, MutPtr, Ptr};
use crate::Environment;

fn _NSGetExecutablePath(env: &mut Environment, buf: MutPtr<u8>, buf_size: MutPtr<u32>) -> i32 {
    let binding = env.bundle.executable_path();
    let bin_path = binding.as_str();

    let size = env.mem.read(buf_size);
    let len: GuestUSize = bin_path.len().try_into().unwrap();
    assert!(len < size);

    env.mem
        .copy_to_guest(buf.cast_void(), bin_path.as_bytes())
        .expect("_NSGetExecutablePath destination is outside guest memory");
    env.mem.write(buf + len, b'\0');
    0
}

fn get_end(env: &mut Environment) -> u32 {
    // Assume app binary is the first.
    // From https://www.manpagez.com/man/3/get_end/
    // `In a Mach-O file <...> get_end returns the first address after
    // the last segment in the executable`
    // It was confirmed on a real device with the TestApp binary.
    env.bins[0].last_segment_end
}

/// Return a section's address from a loaded Mach-O image, matching
/// Darwin's getsectdatafromheader() API used by libgcc's unwinder.
fn getsectdatafromheader(
    env: &mut Environment,
    header: ConstVoidPtr,
    segment_name: ConstPtr<u8>,
    section_name: ConstPtr<u8>,
    size: MutPtr<GuestUSize>,
) -> MutPtr<u8> {
    let Some(segment_name) = env.mem.try_cstr_at_utf8_owned(segment_name) else {
        if !size.is_null() {
            let _ = env.mem.try_write(size, 0);
        }
        return Ptr::null();
    };
    let Some(section_name) = env.mem.try_cstr_at_utf8_owned(section_name) else {
        if !size.is_null() {
            let _ = env.mem.try_write(size, 0);
        }
        return Ptr::null();
    };

    let Some(bin) = env
        .bins
        .iter()
        .find(|bin| bin.text_segment_base == Some(header.to_bits()))
    else {
        if !size.is_null() {
            let _ = env.mem.try_write(size, 0);
        }
        return Ptr::null();
    };

    let Some(section) = bin.sections.iter().find(|section| {
        section.segment_name.as_bytes() == segment_name.as_bytes()
            && section.name.as_bytes() == section_name.as_bytes()
    }) else {
        if !size.is_null() {
            let _ = env.mem.try_write(size, 0);
        }
        return Ptr::null();
    };

    if !size.is_null() && env.mem.try_write(size, section.size).is_none() {
        log_once!("getsectdatafromheader: could not write section size to guest memory.");
    }
    Ptr::from_bits(section.addr)
}

fn get_etext(env: &mut Environment) -> u32 {
    // Assume app binary is the first.
    let app_sections = &env.bins[0].sections;
    assert_eq!(
        app_sections
            .iter()
            .filter(|s| s.name.to_uppercase() == "__TEXT")
            .count(),
        1
    );
    let text_section = app_sections
        .iter()
        .find(|s| s.name.to_uppercase() == "__TEXT")
        .unwrap();
    text_section.next_section_addr()
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(_NSGetExecutablePath(_, _)),
    export_c_func!(get_end()),
    export_c_func!(get_etext()),
    export_c_func!(getsectdatafromheader(_, _, _, _)),
];
