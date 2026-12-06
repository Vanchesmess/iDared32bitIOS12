/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `stdio.h`

use super::posix_io::{
    self, off_t, O_APPEND, O_CREAT, O_EXCL, O_RDONLY, O_RDWR, O_TRUNC, O_WRONLY, STDERR_FILENO,
    STDIN_FILENO, STDOUT_FILENO,
};
use crate::dyld::{export_c_func, ConstantExports, FunctionExports, HostConstant};
use crate::fs::GuestPath;
use crate::libc::errno::{set_errno, EBUSY, EFAULT, EINVAL, ENOMEM, EOVERFLOW};
use crate::mem::{guest_size_of, ConstPtr, ConstVoidPtr, GuestUSize, Mem, MutPtr, MutVoidPtr, Ptr, SafeRead, SafeWrite};
use crate::Environment;

use crate::environment::{ThreadBlock, ThreadId};
use crate::libc::mach::time::mach_absolute_time;
use std::collections::HashMap;
use std::io::Write;

// Standard C functions

pub mod printf;

const EOF: i32 = -1;

struct FILEHostObject {
    /// `ungetc()` implementation
    pushbacks: Vec<u8>,
    lock_count: u32,
    owning_thread: Option<ThreadId>,
}

#[allow(clippy::upper_case_acronyms)]
/// C `FILE` struct. This is an opaque type in C, so the definition here is our
/// own.
#[repr(C, packed)]
pub(crate) struct FILE {
    fd: posix_io::FileDescriptor,
}
unsafe impl SafeRead for FILE {}
unsafe impl SafeWrite for FILE {}

#[derive(Default)]
pub struct State {
    file_streams: HashMap<MutPtr<FILE>, FILEHostObject>,
}
impl State {
    fn get_mut(env: &mut Environment) -> &mut Self {
        &mut env.libc_state.stdio
    }
    fn try_get_file_host_obj_mut(
        &mut self,
        mem: &mut Mem,
        file_ptr: MutPtr<FILE>,
    ) -> Option<&mut FILEHostObject> {
        if file_ptr.is_null()
            || !mem.is_valid_guest_range(file_ptr.cast_const().cast_void(), crate::mem::guest_size_of::<FILE>())
        {
            return None;
        }
        let FILE { fd } = mem.try_read(file_ptr)?;
        if matches!(fd, STDIN_FILENO | STDOUT_FILENO | STDERR_FILENO)
            && !self.file_streams.contains_key(&file_ptr)
        {
            // Special case, need to do a lazy creation of host object
            self.file_streams.insert(
                file_ptr,
                FILEHostObject {
                    pushbacks: Vec::new(),
                    lock_count: 0,
                    owning_thread: None,
                },
            );
        }
        self.file_streams.get_mut(&file_ptr)
    }
    fn get_file_host_obj_mut(
        &mut self,
        mem: &mut Mem,
        file_ptr: MutPtr<FILE>,
    ) -> &mut FILEHostObject {
        self.try_get_file_host_obj_mut(mem, file_ptr)
            .expect("FILE pointer must be validated by libc entry point")
    }
    pub(crate) fn try_acquire_file_object_lock(
        &mut self,
        mem: &mut Mem,
        file_ptr: MutPtr<FILE>,
        thread_id: ThreadId,
    ) -> bool {
        let Some(FILEHostObject {
            lock_count,
            owning_thread,
            ..
        }) = self.try_get_file_host_obj_mut(mem, file_ptr) else {
            return false;
        };
        if *lock_count == 0 {
            if owning_thread.is_some() {
                return false;
            }
            *lock_count = 1;
            *owning_thread = Some(thread_id);
            true
        } else {
            false
        }
    }
}

fn _touchHLE_check_file_object_lock(env: &mut Environment, file_ptr: MutPtr<FILE>) -> bool {
    let Some(FILEHostObject {
        lock_count,
        owning_thread,
        ..
    }) = env.libc_state.stdio.try_get_file_host_obj_mut(&mut env.mem, file_ptr) else {
        set_errno(env, EFAULT);
        return false;
    };
    // Technically, stdio should use same locking mechanism as `flockfile`.
    // Practically, we don't need that as we are single host threaded.
    //
    // Still, an app can call a stdio function with currently
    // `flockfile`-locked FILE object from another thread.
    // TODO: handle indirect locking
    if !((owning_thread.is_none() && *lock_count == 0)
        || *owning_thread == Some(env.current_thread))
    {
        set_errno(env, EBUSY);
        return false;
    }
    true
}

#[allow(non_camel_case_types)]
type fpos_t = off_t;

fn fopen(env: &mut Environment, filename: ConstPtr<u8>, mode: ConstPtr<u8>) -> MutPtr<FILE> {
    // Some testing on macOS suggests Apple's implementation will just ignore
    // flags it doesn't know about, and unfortunately real-world apps seem to
    // rely on this, e.g. using "wt" to mean open for writing in text mode,
    // even though that's not a real flag. The one thing that is required is for
    // a known basic mode (r/w/a) to come first.

    let Some(mode) = env.mem.try_cstr_at_owned(mode) else {
        set_errno(env, EFAULT);
        return Ptr::null();
    };
    let mode = mode.as_slice();
    let [basic_mode @ (b'r' | b'w' | b'a'), flags @ ..] = mode else {
        set_errno(env, EINVAL);
        return Ptr::null();
    };
    let mut plus = false;
    for &flag in flags {
        match flag {
            // binary flag does nothing on UNIX
            b'b' => (),
            b'+' => plus = true,
            other => {
                log!("Tolerating unrecognized fopen() mode flag: {:?}", other);
            }
        }
    }

    let flags = match (basic_mode, plus) {
        (b'r', false) => O_RDONLY,
        (b'r', true) => O_RDWR,
        (b'w', false) => O_WRONLY | O_CREAT | O_TRUNC,
        (b'w', true) => O_RDWR | O_CREAT | O_TRUNC,
        (b'a', false) => O_WRONLY | O_APPEND | O_CREAT,
        (b'a', true) => O_RDWR | O_APPEND | O_CREAT,
        _ => unreachable!(),
    };

    match posix_io::open_direct(env, filename, flags) {
        -1 => Ptr::null(),
        fd => {
            let res = env.mem.alloc(guest_size_of::<FILE>()).cast::<FILE>();
            if res.is_null() {
                let _ = posix_io::close(env, fd);
                set_errno(env, ENOMEM);
                return Ptr::null();
            }
            if env.mem.try_write(res, FILE { fd }).is_none() {
                env.mem.free(res.cast());
                let _ = posix_io::close(env, fd);
                set_errno(env, EFAULT);
                return Ptr::null();
            }
            State::get_mut(env).file_streams.insert(
                res,
                FILEHostObject {
                    pushbacks: Vec::new(),
                    lock_count: 0,
                    owning_thread: None,
                },
            );
            res
        }
    }
}

fn fread(
    env: &mut Environment,
    mut buffer: MutVoidPtr,
    item_size: GuestUSize,
    n_items: GuestUSize,
    file_ptr: MutPtr<FILE>,
) -> GuestUSize {
    // TODO: handle errno properly
    set_errno(env, 0);

    if !_touchHLE_check_file_object_lock(env, file_ptr) { return 0; }

    if item_size == 0 {
        return 0;
    }

    // Yes, the item_size/n_items split doesn't mean anything. The C standard
    // really does expect you to just multiply and divide like this, with no
    // attempt being made to ensure a whole number are read or written!
    let Some(mut total_size) = item_size.checked_mul(n_items) else {
        set_errno(env, EOVERFLOW);
        return 0;
    };
    if total_size > 0 && !env.mem.is_valid_guest_range(buffer.cast_const().cast_void(), total_size) {
        set_errno(env, EFAULT);
        return 0;
    }
    let FILEHostObject {
        ref mut pushbacks, ..
    } = env
        .libc_state
        .stdio
        .get_file_host_obj_mut(&mut env.mem, file_ptr);
    let already_read = if !pushbacks.is_empty() {
        let to_copy = pushbacks.len().min(total_size as usize);
        let offset = pushbacks.len() - to_copy;

        pushbacks[offset..].reverse();
        let to_copy = to_copy as GuestUSize;
        if env.mem.copy_to_guest(buffer.cast(), &pushbacks[offset..]).is_none() {
            // Restore pushback order if the guest destination is not writable.
            pushbacks[offset..].reverse();
            set_errno(env, EFAULT);
            return 0;
        }
        pushbacks.truncate(offset);

        if total_size == to_copy {
            return total_size;
        }
        total_size -= to_copy;
        let ptr: MutPtr<u8> = buffer.cast();
        buffer = (ptr + to_copy).cast();
        to_copy
    } else {
        0
    };
    let FILE { fd } = env.mem.read(file_ptr);
    match posix_io::read(env, fd, buffer, total_size) {
        // TODO: ferror() support.
        -1 => already_read / item_size,
        bytes_read => {
            let Ok(bytes_read) = GuestUSize::try_from(bytes_read) else {
                set_errno(env, EOVERFLOW);
                return already_read / item_size;
            };
            let Some(total_read) = bytes_read.checked_add(already_read) else {
                set_errno(env, EOVERFLOW);
                return 0;
            };
            total_read / item_size
        }
    }
}

fn fgetc(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if !_touchHLE_check_file_object_lock(env, file_ptr) { return EOF; }
    let FILE { fd } = env.mem.read(file_ptr);
    let FILEHostObject {
        ref mut pushbacks, ..
    } = env
        .libc_state
        .stdio
        .get_file_host_obj_mut(&mut env.mem, file_ptr);
    if let Some(pushback) = pushbacks.pop() {
        let new_offset = posix_io::lseek(env, fd, 1, SEEK_CUR);
        if new_offset == -1 {
            return EOF;
        }
        return pushback.into();
    }

    let buffer = env.mem.alloc(1);
    if buffer.is_null() {
        set_errno(env, crate::libc::errno::ENOMEM);
        return EOF;
    }

    let result = match posix_io::read(env, fd, buffer, 1) {
        -1 => EOF,
        bytes_read => {
            let Ok(bytes_read) = GuestUSize::try_from(bytes_read) else {
                set_errno(env, EOVERFLOW);
                return EOF;
            };
            if bytes_read < 1 {
                EOF
            } else {
                let buf: MutPtr<u8> = buffer.cast();
                env.mem.try_read(buf).map(i32::from).unwrap_or(EOF)
            }
        }
    };
    env.mem.free(buffer);
    result
}

fn getc(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    // `getc` is essentially identical to the `fgetc`
    fgetc(env, file_ptr)
}

/// `Handle getc() when the buffer ran out`
/// Ref <https://github.com/openbsd/src/blob/3b5bd91ebfd321ca2ed72ebf0b0debf1f4192118/lib/libc/stdio/rget.c#L43>
fn __srget(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    // OpenBSD implementation refills the internal buffer, but we don't
    getc(env, file_ptr)
}

fn ungetc(env: &mut Environment, c: i32, file_ptr: MutPtr<FILE>) -> i32 {
    if !(0..=255).contains(&c) {
        set_errno(env, EINVAL);
        return EOF;
    }
    if !_touchHLE_check_file_object_lock(env, file_ptr) { return EOF; }
    let FILE { fd } = env.mem.read(file_ptr);
    let curr_offset = posix_io::lseek(env, fd, 0, SEEK_CUR);
    if curr_offset <= 0 {
        return EOF;
    }
    // Note: successful seeking clears EOF indicator
    let new_offset = posix_io::lseek(env, fd, -1, SEEK_CUR);
    if new_offset < 0 {
        return EOF;
    }
    let FILEHostObject {
        ref mut pushbacks, ..
    } = env
        .libc_state
        .stdio
        .get_file_host_obj_mut(&mut env.mem, file_ptr);
    pushbacks.push(c as u8);
    log_dbg!("ungetc pushbacks: {:?}", pushbacks);
    c
}

fn fgets(
    env: &mut Environment,
    str: MutPtr<u8>,
    size: GuestUSize,
    stream: MutPtr<FILE>,
) -> MutPtr<u8> {
    if size == 0 {
        set_errno(env, EINVAL);
        return Ptr::null();
    }
    if str.is_null() || !env.mem.is_valid_guest_range(str.cast_const().cast_void(), size) {
        set_errno(env, EFAULT);
        return Ptr::null();
    }
    let mut read = 0;
    let mut tmp = str;
    while read < size - 1 && fread(env, tmp.cast(), 1, 1, stream) != 0 {
        tmp += 1;
        read += 1;
        if env.mem.try_read(tmp - 1) == Some(b'\n') {
            break;
        }
    }

    if read == 0 {
        return Ptr::null();
    } else {
        if env.mem.try_write(tmp, b'\0').is_none() {
            set_errno(env, EFAULT);
            return Ptr::null();
        }
    }
    str
}

fn fputs(env: &mut Environment, str: ConstPtr<u8>, stream: MutPtr<FILE>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    // TODO: this function doesn't set errno or return EOF yet
    let Some(bytes) = env.mem.try_cstr_at_owned(str) else {
        set_errno(env, EFAULT);
        return EOF;
    };
    let Ok(str_len) = GuestUSize::try_from(bytes.len()) else {
        set_errno(env, EOVERFLOW);
        return EOF;
    };
    fwrite(env, str.cast(), str_len, 1, stream)
        .try_into()
        .unwrap_or(EOF)
}

fn fputc(env: &mut Environment, c: i32, stream: MutPtr<FILE>) -> i32 {
    set_errno(env, 0);
    let Ok(byte) = u8::try_from(c) else {
        set_errno(env, EINVAL);
        return EOF;
    };
    let ptr = env.mem.alloc(1).cast::<u8>();
    if ptr.is_null() {
        set_errno(env, crate::libc::errno::ENOMEM);
        return EOF;
    }
    if env.mem.try_write(ptr, byte).is_none() {
        env.mem.free(ptr.cast());
        set_errno(env, EFAULT);
        return EOF;
    }
    let res = i32::try_from(fwrite(env, ptr.cast_const().cast(), 1, 1, stream)).unwrap_or(EOF);
    env.mem.free(ptr.cast());
    res
}

fn putc(env: &mut Environment, c: i32, stream: MutPtr<FILE>) -> i32 {
    fputc(env, c, stream)
}

fn fwrite(
    env: &mut Environment,
    buffer: ConstVoidPtr,
    item_size: GuestUSize,
    n_items: GuestUSize,
    file_ptr: MutPtr<FILE>,
) -> GuestUSize {
    // TODO: handle errno properly
    set_errno(env, 0);

    if item_size == 0 || buffer.is_null() {
        return 0;
    }

    if !_touchHLE_check_file_object_lock(env, file_ptr) { return 0; }
    let FILE { fd } = env.mem.read(file_ptr);

    let Some(total_size) = item_size.checked_mul(n_items) else {
        set_errno(env, EOVERFLOW);
        return 0;
    };
    if !env.mem.is_valid_guest_range(buffer, total_size) {
        set_errno(env, EFAULT);
        return 0;
    }

    // TODO: Refactor, use traits instead of this hack
    match fd {
        STDOUT_FILENO => {
            let mut buffer_bytes = Vec::new();
            if buffer_bytes.try_reserve_exact(total_size as usize).is_err() {
                set_errno(env, ENOMEM);
                return 0;
            }
            buffer_bytes.resize(total_size as usize, 0);
            if env.mem.copy_from_guest(buffer, &mut buffer_bytes).is_none() {
                set_errno(env, EFAULT);
                return 0;
            }
            match std::io::stdout().write(&buffer_bytes) {
                Ok(bytes_written) => (bytes_written / (item_size as usize)) as GuestUSize,
                Err(_err) => 0,
            }
        }
        STDERR_FILENO => {
            let mut buffer_bytes = Vec::new();
            if buffer_bytes.try_reserve_exact(total_size as usize).is_err() {
                set_errno(env, ENOMEM);
                return 0;
            }
            buffer_bytes.resize(total_size as usize, 0);
            if env.mem.copy_from_guest(buffer, &mut buffer_bytes).is_none() {
                set_errno(env, EFAULT);
                return 0;
            }
            match std::io::stderr().write(&buffer_bytes) {
                Ok(bytes_written) => (bytes_written / (item_size as usize)) as GuestUSize,
                Err(_err) => 0,
            }
        }
        _ => {
            // The comment about the item_size/n_items split in fread() applies
            // here too.
            match posix_io::write(env, fd, buffer, total_size) {
                // TODO: ferror() support.
                -1 => 0,
                bytes_written => {
                    let Ok(bytes_written) = GuestUSize::try_from(bytes_written) else {
                        set_errno(env, EOVERFLOW);
                        return 0;
                    };
                    bytes_written / item_size
                }
            }
        }
    }
}

const SEEK_SET: i32 = posix_io::SEEK_SET;
const SEEK_CUR: i32 = posix_io::SEEK_CUR;
const SEEK_END: i32 = posix_io::SEEK_END;
fn fseek(env: &mut Environment, file_ptr: MutPtr<FILE>, offset: i32, whence: i32) -> i32 {
    fseeko(env, file_ptr, offset.into(), whence)
}
fn fseeko(env: &mut Environment, file_ptr: MutPtr<FILE>, offset: off_t, whence: i32) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if !_touchHLE_check_file_object_lock(env, file_ptr) { return -1; }
    let FILE { fd } = env.mem.read(file_ptr);

    if ![SEEK_SET, SEEK_CUR, SEEK_END].contains(&whence) {
        set_errno(env, EINVAL);
        return -1;
    }
    match posix_io::lseek(env, fd, offset, whence) {
        -1 => -1,
        _cur_pos => {
            let FILEHostObject {
                ref mut pushbacks, ..
            } = env
                .libc_state
                .stdio
                .get_file_host_obj_mut(&mut env.mem, file_ptr);
            pushbacks.clear();
            0
        }
    }
}

fn ftell(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    // TODO: What's the correct behaviour if the position is beyond 2GiB?
    match i32::try_from(ftello(env, file_ptr)) {
        Ok(position) => position,
        Err(_) => {
            set_errno(env, EOVERFLOW);
            -1
        }
    }
}
fn ftello(env: &mut Environment, file_ptr: MutPtr<FILE>) -> off_t {
    // TODO: handle errno properly
    set_errno(env, 0);

    if !_touchHLE_check_file_object_lock(env, file_ptr) { return -1; }
    let FILE { fd } = env.mem.read(file_ptr);
    posix_io::lseek(env, fd, 0, posix_io::SEEK_CUR)
}

fn rewind(env: &mut Environment, file_ptr: MutPtr<FILE>) {
    // TODO: handle errno properly
    set_errno(env, 0);

    // Note: this call will clean pushbacks as well
    fseek(env, file_ptr, 0, SEEK_SET);
}

fn fclose(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if file_ptr.is_null() {
        // According to the docs, this should segfault.
        // But as tested on iPhone Simulator, it doesn't
        log!("fclose(NULL) => EOF");
        return EOF;
    }

    if !_touchHLE_check_file_object_lock(env, file_ptr) { return EOF; }

    // This is needed in order to force lazy instantiation
    // of stdin-like host object.
    // Why the app may need to close stdin?
    // The answer is left as an exercise for the reader.
    _ = env
        .libc_state
        .stdio
        .get_file_host_obj_mut(&mut env.mem, file_ptr);

    let FILE { fd } = env.mem.read(file_ptr);
    if matches!(fd, STDIN_FILENO | STDOUT_FILENO | STDERR_FILENO) {
        log!(
            "Warning! fclose({:?}) is called for standard descriptor {}.",
            file_ptr,
            fd
        );
    }
    if State::get_mut(env).file_streams.remove(&file_ptr).is_none() {
        set_errno(env, EFAULT);
        return EOF;
    }

    env.mem.free(file_ptr.cast());

    match posix_io::close(env, fd) {
        0 => 0,
        -1 => EOF,
        _ => unreachable!(),
    }
}

fn ferror(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if !_touchHLE_check_file_object_lock(env, file_ptr) { return 0; }

    log!("TODO: ferror() support.");
    0
}

fn fsetpos(env: &mut Environment, file_ptr: MutPtr<FILE>, pos: ConstPtr<fpos_t>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if !_touchHLE_check_file_object_lock(env, file_ptr) { return -1; }
    let FILE { fd } = env.mem.read(file_ptr);
    let Some(position) = env.mem.try_read(pos) else {
        set_errno(env, EFAULT);
        return -1;
    };

    let res = posix_io::lseek(env, fd, position, SEEK_SET);
    if res == -1 {
        -1
    } else {
        let FILEHostObject {
            ref mut pushbacks, ..
        } = env
            .libc_state
            .stdio
            .get_file_host_obj_mut(&mut env.mem, file_ptr);
        pushbacks.clear();
        0
    }
}

fn fgetpos(env: &mut Environment, file_ptr: MutPtr<FILE>, pos: MutPtr<fpos_t>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if !_touchHLE_check_file_object_lock(env, file_ptr) { return -1; }
    let FILE { fd } = env.mem.read(file_ptr);

    let res = posix_io::lseek(env, fd, 0, posix_io::SEEK_CUR);
    if res == -1 {
        return -1;
    }
    if env.mem.try_write(pos, res).is_none() {
        set_errno(env, EFAULT);
        return -1;
    }
    0
}

fn feof(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if !_touchHLE_check_file_object_lock(env, file_ptr) { return 0; }
    let FILE { fd } = env.mem.read(file_ptr);
    posix_io::eof(env, fd)
}

fn clearerr(env: &mut Environment, file_ptr: MutPtr<FILE>) {
    // TODO: handle errno properly
    set_errno(env, 0);

    if !_touchHLE_check_file_object_lock(env, file_ptr) { return; }
    let FILE { fd } = env.mem.read(file_ptr);
    posix_io::clearerr(env, fd)
}

fn fflush(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if !_touchHLE_check_file_object_lock(env, file_ptr) { return -1; }
    let FILE { fd } = env.mem.read(file_ptr);
    posix_io::fflush(env, fd)
}

fn puts(env: &mut Environment, s: ConstPtr<u8>) -> i32 {
    set_errno(env, 0);

    let Some(bytes) = env.mem.try_cstr_at_owned(s) else {
        set_errno(env, EFAULT);
        return EOF;
    };
    let _ = std::io::stdout().write_all(&bytes);
    let _ = std::io::stdout().write_all(b"\n");
    // TODO: I/O error handling and exact iPhone OS return value.
    0
}

fn putchar(env: &mut Environment, c: u8) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    let _ = std::io::stdout().write(std::slice::from_ref(&c));
    0
}

fn remove(env: &mut Environment, path: ConstPtr<u8>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if path.is_null() {
        set_errno(env, EFAULT);
        return -1;
    }
    let Some(path_string) = env.mem.try_cstr_at_utf8_owned(path) else {
        set_errno(env, EFAULT);
        return -1;
    };

    match env.fs.remove(GuestPath::new(&path_string))
    {
        Ok(()) => {
            log_dbg!("remove({:?}) => 0", path);
            0
        }
        Err(_) => {
            // TODO: set errno
            log!("Warning: remove({:?}) failed, returning -1", path);
            -1
        }
    }
}

fn setbuf(env: &mut Environment, file_ptr: MutPtr<FILE>, buf: ConstPtr<u8>) {
    // TODO: handle errno properly
    set_errno(env, 0);

    if !_touchHLE_check_file_object_lock(env, file_ptr) { return; }

    if !buf.is_null() {
        set_errno(env, EINVAL);
        return;
    }
    log!(
        "Warning: ignoring a setbuf() for {:?} with NULL (unbuffered)",
        file_ptr
    );
}

fn tmpfile(env: &mut Environment) -> MutPtr<FILE> {
    // TODO: use `/tmp` instead of app specific tmp location
    let tmp_dir = env.fs.home_directory().join("tmp");
    let time = mach_absolute_time(env);
    let file = tmp_dir.join(time.to_string());
    log_dbg!("tmpfile {:?}", file);

    let filename_bytes = file.as_str().as_bytes();
    let Ok(filename_len) = GuestUSize::try_from(filename_bytes.len()) else {
        set_errno(env, EOVERFLOW);
        return Ptr::null();
    };
    let Some(filename_size) = filename_len.checked_add(1) else {
        set_errno(env, EOVERFLOW);
        return Ptr::null();
    };
    let tmp_filename = env.mem.alloc(filename_size).cast::<u8>();
    if tmp_filename.is_null() {
        set_errno(env, ENOMEM);
        return Ptr::null();
    }
    if env.mem.copy_to_guest(tmp_filename.cast_void(), filename_bytes).is_none()
        || env.mem.try_write(tmp_filename + filename_len, b'\\0').is_none()
    {
        env.mem.free(tmp_filename.cast());
        set_errno(env, EFAULT);
        return Ptr::null();
    }

    let fd = posix_io::open_direct(env, tmp_filename.cast_const(), O_RDWR | O_CREAT | O_EXCL);
    if fd == -1 {
        env.mem.free(tmp_filename.cast());
        return Ptr::null();
    }

    let res = env.mem.alloc(guest_size_of::<FILE>()).cast::<FILE>();
    if res.is_null() {
        let _ = posix_io::close(env, fd);
        let _ = env.fs.remove(&file);
        env.mem.free(tmp_filename.cast());
        set_errno(env, ENOMEM);
        return Ptr::null();
    }
    if env.mem.try_write(res, FILE { fd }).is_none() {
        env.mem.free(res.cast());
        let _ = posix_io::close(env, fd);
        let _ = env.fs.remove(&file);
        env.mem.free(tmp_filename.cast());
        set_errno(env, EFAULT);
        return Ptr::null();
    }

    State::get_mut(env).file_streams.insert(
        res,
        FILEHostObject {
            pushbacks: Vec::new(),
            lock_count: 0,
            owning_thread: None,
        },
    );
    // Unlinking the file immediately; retain the open descriptor if the
    // virtual filesystem does not support unlinking this open file.
    if env.fs.remove(&file).is_err() {
        log!("Warning: could not unlink tmpfile {:?}", file);
    }
    env.mem.free(tmp_filename.cast());
    res
}

// POSIX-specific functions

fn fileno(env: &mut Environment, file_ptr: MutPtr<FILE>) -> posix_io::FileDescriptor {
    if !_touchHLE_check_file_object_lock(env, file_ptr) { return -1; }
    let FILE { fd } = env.mem.read(file_ptr);
    fd
}

fn flockfile(env: &mut Environment, file_ptr: MutPtr<FILE>) {
    let Some(FILEHostObject {
        lock_count,
        owning_thread,
        ..
    }) = env.libc_state.stdio.try_get_file_host_obj_mut(&mut env.mem, file_ptr) else {
        set_errno(env, EFAULT);
        return;
    };
    match owning_thread {
        Some(thread_id) if *thread_id != env.current_thread => {
            env.yield_thread(ThreadBlock::FileObjectLock(file_ptr));
        }
        _ => {
            if let Some(next) = lock_count.checked_add(1) {
                *lock_count = next;
                *owning_thread = Some(env.current_thread);
            } else {
                set_errno(env, EOVERFLOW);
            }
        }
    }
}

fn ftrylockfile(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    let Some(FILEHostObject {
        lock_count,
        owning_thread,
        ..
    }) = env.libc_state.stdio.try_get_file_host_obj_mut(&mut env.mem, file_ptr) else {
        set_errno(env, EFAULT);
        return EFAULT;
    };
    match owning_thread {
        Some(thread_id) if *thread_id != env.current_thread => EBUSY,
        _ => {
            if let Some(next) = lock_count.checked_add(1) {
                *lock_count = next;
                *owning_thread = Some(env.current_thread);
                0
            } else {
                set_errno(env, EOVERFLOW);
                EFAULT
            }
        }
    }
}

fn funlockfile(env: &mut Environment, file_ptr: MutPtr<FILE>) {
    let Some(FILEHostObject {
        lock_count,
        owning_thread,
        ..
    }) = env.libc_state.stdio.try_get_file_host_obj_mut(&mut env.mem, file_ptr) else {
        set_errno(env, EFAULT);
        return;
    };
    if *owning_thread != Some(env.current_thread) || *lock_count == 0 {
        set_errno(env, EBUSY);
        return;
    }
    *lock_count -= 1;
    if *lock_count == 0 {
        *owning_thread = None;
    }
}

pub const CONSTANTS: ConstantExports = &[
    (
        "___stdinp",
        HostConstant::Custom(|env| -> ConstVoidPtr {
            let ptr = env.mem.alloc_and_write(FILE { fd: STDIN_FILENO });
            // Note: Host object would be created lazily
            env.mem.alloc_and_write(ptr).cast().cast_const()
        }),
    ),
    (
        "___stdoutp",
        HostConstant::Custom(|env| -> ConstVoidPtr {
            let ptr = env.mem.alloc_and_write(FILE { fd: STDOUT_FILENO });
            // Note: Host object would be created lazily
            env.mem.alloc_and_write(ptr).cast().cast_const()
        }),
    ),
    (
        "___stderrp",
        HostConstant::Custom(|env| -> ConstVoidPtr {
            let ptr = env.mem.alloc_and_write(FILE { fd: STDERR_FILENO });
            // Note: Host object would be created lazily
            env.mem.alloc_and_write(ptr).cast().cast_const()
        }),
    ),
];

pub const FUNCTIONS: FunctionExports = &[
    // Standard C functions
    export_c_func!(fopen(_, _)),
    export_c_func!(fread(_, _, _, _)),
    export_c_func!(fgetc(_)),
    export_c_func!(getc(_)),
    export_c_func!(__srget(_)),
    export_c_func!(ungetc(_, _)),
    export_c_func!(fgets(_, _, _)),
    export_c_func!(fputs(_, _)),
    export_c_func!(fputc(_, _)),
    export_c_func!(putc(_, _)),
    export_c_func!(fwrite(_, _, _, _)),
    export_c_func!(fseek(_, _, _)),
    export_c_func!(fseeko(_, _, _)),
    export_c_func!(ftell(_)),
    export_c_func!(ftello(_)),
    export_c_func!(rewind(_)),
    export_c_func!(fsetpos(_, _)),
    export_c_func!(fgetpos(_, _)),
    export_c_func!(feof(_)),
    export_c_func!(clearerr(_)),
    export_c_func!(fflush(_)),
    export_c_func!(fclose(_)),
    export_c_func!(ferror(_)),
    export_c_func!(puts(_)),
    export_c_func!(putchar(_)),
    export_c_func!(remove(_)),
    export_c_func!(setbuf(_, _)),
    export_c_func!(tmpfile()),
    // POSIX-specific functions
    export_c_func!(fileno(_)),
    export_c_func!(flockfile(_)),
    export_c_func!(ftrylockfile(_)),
    export_c_func!(funlockfile(_)),
];

#[cfg(test)]
mod safe_write_tests {
    use super::*;

    #[test]
    fn opaque_guest_file_record_has_fixed_safe_layout() {
        fn assert_safe_write<T: crate::mem::SafeWrite>() {}
        assert_safe_write::<FILE>();
        assert_eq!(std::mem::size_of::<FILE>(), 4);
    }
}
