/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Cross-platform memory management wrappers using the host's system calls.

/// Return the current task port on iOS. In the iOS SDK, mach_task_self()
/// is a macro over the exported mach_task_self_ data symbol; libc only
/// exposes the function wrapper on macOS targets.
#[cfg(target_os = "ios")]
#[allow(deprecated)]
fn current_task_port() -> libc::mach_port_t {
    unsafe { libc::mach_task_self_ }
}

/// Cross-platform memory allocation using the host's system calls.
/// Returns an address aligned to the guest's 4KB page boundaries.
///
/// - The function returns a raw pointer to allocated memory.
///   The caller is responsible for managing that memory.
/// - The returned pointer must be freed using the corresponding
///   [`free_memory`] call.
#[cfg(windows)]
pub(super) unsafe fn allocate_memory(size: usize) -> std::io::Result<*mut core::ffi::c_void> {
    use windows_sys::Win32::System::Memory::{
        VirtualAlloc, MEM_COMMIT, MEM_RESERVE, PAGE_READWRITE,
    };

    let ptr = unsafe {
        VirtualAlloc(
            std::ptr::null(),
            size,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        )
    };

    if ptr.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    Ok(ptr)
}

#[cfg(unix)]
pub(super) unsafe fn allocate_memory(size: usize) -> std::io::Result<*mut core::ffi::c_void> {
    use libc::{mmap, sysconf, MAP_ANONYMOUS, MAP_PRIVATE, PROT_READ, PROT_WRITE};

    const PAGE_SIZE: usize = crate::mem::PAGE_SIZE as usize;
    let host_page_size = unsafe { sysconf(libc::_SC_PAGESIZE) as usize };

    assert!(
        host_page_size >= PAGE_SIZE,
        "Hosts with smaller than 4KiB pages are not supported."
    );

    let ptr = unsafe {
        mmap(
            std::ptr::null_mut(),
            size,
            PROT_READ | PROT_WRITE,
            MAP_PRIVATE | MAP_ANONYMOUS,
            -1,
            0,
        )
    };

    if ptr == libc::MAP_FAILED {
        // Keep the original allocation error, but probe smaller contiguous
        // ranges to distinguish an address-space limit from the extra 1 MiB
        // required by the guest's OpenGL stack over-read workaround.
        let allocation_error = std::io::Error::last_os_error();
        let probe_sizes = [
            4 * 1024 * 1024 * 1024usize,
            3 * 1024 * 1024 * 1024usize,
            2 * 1024 * 1024 * 1024usize,
            1 * 1024 * 1024 * 1024usize,
            512 * 1024 * 1024usize,
        ];
        let mut probe_results = Vec::new();

        // Compare mmap with the native Mach VM allocator. On Darwin,
        // mmap is layered on Mach VM, but this probe verifies whether the
        // public vm_allocate path behaves differently on older iOS releases.
        #[cfg(target_os = "ios")]
        for probe_size in [
            4 * 1024 * 1024 * 1024usize + 1024 * 1024,
            4 * 1024 * 1024 * 1024usize,
            2 * 1024 * 1024 * 1024usize,
        ] {
            let mut address: libc::vm_address_t = 0;
            let result = unsafe {
                libc::vm_allocate(
                    current_task_port(),
                    &mut address,
                    probe_size,
                    libc::VM_FLAGS_ANYWHERE,
                )
            };

            if result == libc::KERN_SUCCESS {
                let free_result = unsafe {
                    libc::vm_deallocate(current_task_port(), address, probe_size)
                };
                probe_results.push(format!(
                    "{} MiB: Mach vm_allocate succeeded at {address:#x}; vm_deallocate={free_result}",
                    probe_size / 1024 / 1024
                ));
            } else {
                probe_results.push(format!(
                    "{} MiB: Mach vm_allocate failed (kern_return_t={result})",
                    probe_size / 1024 / 1024
                ));
            }
        }

        // On iOS, also test reserving the guest range without access and then
        // enabling read/write access. This distinguishes a VM reservation
        // limit from a limit specific to initially writable mappings.
        #[cfg(target_os = "ios")]
        for probe_size in [
            4 * 1024 * 1024 * 1024usize + 1024 * 1024,
            4 * 1024 * 1024 * 1024usize,
            2 * 1024 * 1024 * 1024usize,
        ] {
            let probe = unsafe {
                mmap(
                    std::ptr::null_mut(),
                    probe_size,
                    libc::PROT_NONE,
                    MAP_PRIVATE | MAP_ANONYMOUS,
                    -1,
                    0,
                )
            };

            if probe == libc::MAP_FAILED {
                let error = std::io::Error::last_os_error();
                probe_results.push(format!(
                    "{} MiB: PROT_NONE reservation failed ({error})",
                    probe_size / 1024 / 1024
                ));
                continue;
            }

            let protect_result = unsafe {
                libc::mprotect(probe, probe_size, PROT_READ | PROT_WRITE)
            };
            if protect_result == -1 {
                let error = std::io::Error::last_os_error();
                probe_results.push(format!(
                    "{} MiB: PROT_NONE reserved, RW mprotect failed ({error})",
                    probe_size / 1024 / 1024
                ));
            } else {
                probe_results.push(format!(
                    "{} MiB: PROT_NONE reserved and RW mprotect succeeded",
                    probe_size / 1024 / 1024
                ));
            }

            let free_result = unsafe { libc::munmap(probe, probe_size) };
            if free_result == -1 {
                let error = std::io::Error::last_os_error();
                probe_results.push(format!(
                    "{} MiB: munmap failed ({error})",
                    probe_size / 1024 / 1024
                ));
            }
        }

        for probe_size in probe_sizes {
            let probe = unsafe {
                mmap(
                    std::ptr::null_mut(),
                    probe_size,
                    PROT_READ | PROT_WRITE,
                    MAP_PRIVATE | MAP_ANONYMOUS,
                    -1,
                    0,
                )
            };

            if probe == libc::MAP_FAILED {
                let error = std::io::Error::last_os_error();
                probe_results.push(format!("{} MiB: failed ({error})", probe_size / 1024 / 1024));
            } else {
                let free_result = unsafe { libc::munmap(probe, probe_size) };
                if free_result == -1 {
                    let error = std::io::Error::last_os_error();
                    probe_results.push(format!(
                        "{} MiB: mapped, but munmap failed ({error})",
                        probe_size / 1024 / 1024
                    ));
                } else {
                    probe_results.push(format!("{} MiB: mapped", probe_size / 1024 / 1024));
                }
            }
        }

        return Err(std::io::Error::new(
            allocation_error.kind(),
            format!(
                "mmap of {size} bytes failed on {}-bit {} (host page size {host_page_size}): {allocation_error}; follow-up contiguous mapping probes: {}",
                usize::BITS,
                std::env::consts::ARCH,
                probe_results.join(", ")
            ),
        ));
    }
    Ok(ptr)
}

/// Cross-platform memory free using the host's system calls.
///
/// # Safety
/// - The address and size should match parameters and result of the
///   [`allocate_memory`] call.
#[cfg(windows)]
pub(super) unsafe fn free_memory(
    address: *mut core::ffi::c_void,
    _size: usize,
) -> std::io::Result<()> {
    use windows_sys::Win32::System::Memory::{VirtualFree, MEM_RELEASE};

    let res = unsafe { VirtualFree(address, 0, MEM_RELEASE) };

    if res == 0 {
        return Err(std::io::Error::last_os_error());
    }

    Ok(())
}

#[cfg(unix)]
pub(super) unsafe fn free_memory(
    address: *mut core::ffi::c_void,
    size: usize,
) -> std::io::Result<()> {
    use libc::munmap;

    let res = unsafe { munmap(address, size) };

    if res == -1 {
        return Err(std::io::Error::last_os_error());
    }

    Ok(())
}
