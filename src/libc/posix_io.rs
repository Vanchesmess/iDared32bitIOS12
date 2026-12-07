/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! POSIX I/O functions (`fcntl.h`, parts of `unistd.h`, etc)

pub mod pipe;
pub mod stat;
pub mod statvfs;

use crate::abi::DotDotDot;
use crate::dyld::{export_c_func, FunctionExports};
use crate::fs::{FsError, GuestFile, GuestOpenOptions, GuestPath};
use crate::libc::errno::{
    set_errno, EACCES, EAGAIN, EBADF, EEXIST, EFAULT, EINTR, EINVAL, EIO, EISDIR, ENOENT, ENOTDIR,
    ENOMEM, EOVERFLOW, EPIPE, ESPIPE,
};
use crate::libc::sys::socket::close_socket;
use crate::libc::unistd::pid_t;
use crate::mem::{
    guest_size_of, ConstPtr, ConstVoidPtr, GuestISize, GuestUSize, MutPtr, MutVoidPtr, Ptr,
    SafeRead,
};
use crate::Environment;
use pipe::PipeEnd;
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::time::Duration;

#[derive(Default)]
pub struct State {
    /// File descriptors _other than stdin, stdout, and stderr_
    files: Vec<Option<PosixFileHostObject>>,
}
impl State {
    fn file_for_fd(&mut self, fd: FileDescriptor) -> Option<&mut PosixFileHostObject> {
        self.files
            .get_mut(fd_to_file_idx(fd))
            .and_then(|file_or_none| file_or_none.as_mut())
    }

    pub(crate) fn is_fd_open(&mut self, fd: FileDescriptor) -> bool {
        self.files
            .get(fd_to_file_idx(fd))
            .is_some_and(Option::is_some)
    }
}

struct PosixFileHostObject {
    file: GuestFile,
    needs_flush: bool,
    reached_eof: bool,
    /// File descriptor flags (`F_GETFD`/`F_SETFD`).
    flags: i32,
    /// File status flags (`F_GETFL`/`F_SETFL`): the access mode, and
    /// [O_APPEND] and [O_NONBLOCK].
    status_flags: i32,
}

// TODO: stdin/stdout/stderr handling somehow
fn file_idx_to_fd(idx: usize) -> Option<FileDescriptor> {
    FileDescriptor::try_from(idx)
        .ok()
        .and_then(|index| index.checked_add(NORMAL_FILENO_BASE))
}
fn fd_to_file_idx(fd: FileDescriptor) -> usize {
    fd.checked_sub(NORMAL_FILENO_BASE)
        .and_then(|index| usize::try_from(index).ok())
        .unwrap_or(usize::MAX)
}

fn try_zeroed_buffer(size: GuestUSize) -> Option<Vec<u8>> {
    let size = usize::try_from(size).ok()?;
    let mut buffer = Vec::new();
    buffer.try_reserve_exact(size).ok()?;
    buffer.resize(size, 0);
    Some(buffer)
}

/// File descriptor type. This alias is for readability, POSIX just uses `int`.
pub type FileDescriptor = i32;
pub const STDIN_FILENO: FileDescriptor = 0;
pub const STDOUT_FILENO: FileDescriptor = 1;
pub const STDERR_FILENO: FileDescriptor = 2;
const NORMAL_FILENO_BASE: FileDescriptor = STDERR_FILENO + 1;

/// Flags bitfield for `open`. This alias is for readability, POSIX just uses
/// `int`.
pub type OpenFlag = i32;
pub const O_RDONLY: OpenFlag = 0x0;
pub const O_WRONLY: OpenFlag = 0x1;
pub const O_RDWR: OpenFlag = 0x2;
pub const O_ACCMODE: OpenFlag = O_RDWR | O_WRONLY | O_RDONLY;

pub const O_NONBLOCK: OpenFlag = 0x4;
pub const O_APPEND: OpenFlag = 0x8;
pub const O_SHLOCK: OpenFlag = 0x10;
pub const O_NOFOLLOW: OpenFlag = 0x100;
pub const O_CREAT: OpenFlag = 0x200;
pub const O_TRUNC: OpenFlag = 0x400;
pub const O_EXCL: OpenFlag = 0x800;

/// File control command flags.
/// This alias is for readability, POSIX just uses `int`.
pub type FileControlCommand = i32;
const F_GETFD: FileControlCommand = 1;
const F_SETFD: FileControlCommand = 2;
const F_GETFL: FileControlCommand = 3;
const F_SETFL: FileControlCommand = 4;
const F_GETLK: FileControlCommand = 7;
const F_SETLK: FileControlCommand = 8;
const F_RDADVISE: FileControlCommand = 44;
const F_NOCACHE: FileControlCommand = 48;

/// File Descriptor flags.
/// This alias is for readability, POSIX just uses `int`.
pub type FDFlag = i32;
pub const FD_CLOEXEC: FDFlag = 1;

/// Record Locking flags.
/// This alias is for readability, POSIX just uses `short`
pub type RecordLockingFlag = i16;
pub const F_RDLCK: RecordLockingFlag = 1;
pub const F_UNLCK: RecordLockingFlag = 2;
pub const F_WRLCK: RecordLockingFlag = 3;

#[repr(C, packed)]
#[derive(Debug)]
#[allow(non_camel_case_types)]
struct flock {
    start: off_t,
    len: off_t,
    pid: pid_t,
    lock_type: i16,
    whence: i16,
}
unsafe impl SafeRead for flock {}
unsafe impl crate::mem::SafeWrite for flock {}

pub type FLockFlag = i32;
pub const LOCK_SH: FLockFlag = 1;
#[allow(dead_code)]
pub const LOCK_EX: FLockFlag = 2;
#[allow(dead_code)]
pub const LOCK_NB: FLockFlag = 4;
#[allow(dead_code)]
pub const LOCK_UN: FLockFlag = 8;

fn open(env: &mut Environment, path: ConstPtr<u8>, flags: i32, _args: DotDotDot) -> FileDescriptor {
    // TODO: handle errno properly
    set_errno(env, 0);

    // TODO: parse variadic arguments and pass them on (file creation mode)
    self::open_direct(env, path, flags)
}

/// Special extension for host code: [open] without the [DotDotDot].
pub fn open_direct(env: &mut Environment, path: ConstPtr<u8>, flags: i32) -> FileDescriptor {
    // Reject unsupported flags rather than letting guest input panic the host.
    if flags
        & !(O_ACCMODE
            | O_NONBLOCK
            | O_APPEND
            | O_SHLOCK
            | O_NOFOLLOW
            | O_CREAT
            | O_TRUNC
            | O_EXCL)
        != 0
    {
        set_errno(env, EINVAL);
        return -1;
    }

    if path.is_null() {
        log_dbg!("open({:?}, {:#x}) => -1", path, flags);
        set_errno(env, EFAULT);
        return -1;
    }

    // TODO: respect the mode (in the variadic arguments) when creating a file
    // Note: NONBLOCK flag is ignored, assumption is all file I/O is fast
    let mut needs_flush = false;
    let mut options = GuestOpenOptions::new();
    match flags & O_ACCMODE {
        O_RDONLY => {
            options.read();
        }
        O_WRONLY => {
            options.write();
            needs_flush = true;
        }
        O_RDWR => {
            options.read().write();
            needs_flush = true;
        }
        _ => {
            set_errno(env, EINVAL);
            return -1;
        }
    };
    if (flags & O_APPEND) != 0 {
        options.append();
    }
    if (flags & O_CREAT) != 0 {
        options.create();
    }
    if (flags & O_TRUNC) != 0 {
        options.truncate();
    }
    if (flags & O_EXCL) != 0 {
        options.exclusive();
    }

    let Some(path_string) = env.mem.try_cstr_at_utf8_owned(path) else {
        set_errno(env, EFAULT);
        log!("open() error, invalid or non-UTF-8 guest path at {:?}", path);
        return -1;
    };
    // TODO: symlinks don't exist in the FS yet, so we can't "not follow" them.
    if flags & O_NOFOLLOW != 0 {
        log!("Ignoring O_NOFOLLOW when opening {:?}", path_string);
    }
    let res = match env
        .fs
        .open_with_options(GuestPath::new(&path_string), options)
    {
        Ok(file) => {
            let host_object = PosixFileHostObject {
                file,
                needs_flush,
                reached_eof: false,
                flags: 0,
                status_flags: flags & (O_ACCMODE | O_APPEND | O_NONBLOCK),
            };

            find_or_create_fd(env, host_object)
        }
        Err(error) => {
            log!("Warning: open({path:?} {path_string:?}, {flags:#x}) failed with: {error:?}, returning -1");
            let errno = match error {
                FsError::AccessDenied => EACCES,
                FsError::AlreadyExist => EEXIST,
                FsError::DoesNotExist => ENOENT,
                FsError::InvalidParentDir => ENOTDIR,
                FsError::IsDirectory => EISDIR,
                FsError::NonexistentParentDir => ENOENT,
                FsError::ReadonlyParentDir => EACCES,
                FsError::IoError(_) | FsError::DirectoryNotEmpty => EIO,
            };
            set_errno(env, errno);
            -1
        }
    };
    if res != -1 && (flags & O_SHLOCK) != 0 {
        // TODO: Handle possible errors
        flock(env, res, LOCK_SH);
    }
    log_dbg!(
        "open({:?} {:?}, {:#x}) => {:?}",
        path,
        path_string,
        flags,
        res
    );
    res
}

pub fn read(
    env: &mut Environment,
    fd: FileDescriptor,
    buffer: MutVoidPtr,
    size: GuestUSize,
) -> GuestISize {
    // TODO: handle errno properly
    set_errno(env, 0);

    if size != 0
        && !env.mem.is_valid_guest_range(buffer.cast(), size)
    {
        set_errno(env, EFAULT);
        return -1;
    }

    let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
        log!(
            "Warning: read({:?}, {:?}, {:#x}) called with unknown fd, returning -1",
            fd,
            buffer,
            size,
        );
        set_errno(env, EBADF);
        return -1;
    };
    if matches!(file.file, GuestFile::Pipe(_)) {
        return read_pipe(env, fd, buffer, size);
    }

    let Some(mut buffer_copy) = try_zeroed_buffer(size) else {
        set_errno(env, ENOMEM);
        return -1;
    };
    match file.file.read(&mut buffer_copy) {
        Ok(bytes_read) => {
            if env.mem.copy_to_guest(buffer.cast(), &buffer_copy[..bytes_read]).is_none() {
                set_errno(env, EFAULT);
                return -1;
            }
            if bytes_read == 0 && size != 0 {
                // need to set EOF
                file.reached_eof = true;
            }
            if bytes_read < buffer_copy.len() {
                log!(
                    "Warning: read({:?}, {:?}, {:#x}) read only {:#x} bytes",
                    fd,
                    buffer,
                    size,
                    bytes_read,
                );
            } else {
                log_dbg!(
                    "read({:?}, {:?}, {:#x}) => {:#x}",
                    fd,
                    buffer,
                    size,
                    bytes_read,
                );
            }
            match bytes_read.try_into() {
                Ok(count) => count,
                Err(_) => {
                    set_errno(env, EOVERFLOW);
                    -1
                }
            }
        }
        Err(e) => {
            let res = match e.kind() {
                std::io::ErrorKind::IsADirectory => {
                    set_errno(env, EISDIR);
                    // the returned value was validated on iOS
                    0
                }
                std::io::ErrorKind::Interrupted => {
                    set_errno(env, EINTR);
                    -1
                }
                _ => {
                    set_errno(env, EIO);
                    -1
                }
            };
            log!(
                "Warning: read({:?}, {:?}, {:#x}) encountered error {:?}, returning {}",
                fd,
                buffer,
                size,
                e,
                res,
            );
            res
        }
    }
}

pub fn pread(
    env: &mut Environment,
    fd: FileDescriptor,
    buffer: MutVoidPtr,
    size: GuestUSize,
    offset: off_t,
) -> GuestISize {
    // Rust doesn't provide a way of reading at a specific offset on windows
    // without affecting the underlying files cursor. Rather than bringing in a
    // library that does this or dealing with the unsafe windows API directly
    // (ReadFile + Overlapped), we can emulate the behavior with a set of seek
    // and read calls.

    // Errno is set by downstream lseek and read calls
    let original_position = lseek(env, fd, 0, SEEK_CUR);
    if original_position == -1 {
        return -1;
    }

    if lseek(env, fd, offset, SEEK_SET) == -1 {
        return -1;
    }

    let bytes_read = read(env, fd, buffer, size);

    if lseek(env, fd, original_position, SEEK_SET) == -1 {
        log!("pread({}, ...) could not restore the original file position", fd);
        return -1;
    }

    bytes_read
}

/// Helper for C `feof()`.
pub(super) fn eof(env: &mut Environment, fd: FileDescriptor) -> i32 {
    let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
        set_errno(env, EBADF);
        return 0;
    };
    if file.reached_eof {
        1
    } else {
        0
    }
}

/// Helper for C `clearerr()`.
pub(super) fn clearerr(env: &mut Environment, fd: FileDescriptor) {
    // TODO: handle errno properly
    set_errno(env, 0);

    let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
        set_errno(env, EBADF);
        return;
    };
    file.reached_eof = false;
}

/// Helper for C `fflush()`.
pub(super) fn fflush(env: &mut Environment, fd: FileDescriptor) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
        set_errno(env, EBADF);
        return -1;
    };
    match file.file.flush() {
        Ok(_) => 0,
        Err(_) => -1,
    }
}

pub fn write(
    env: &mut Environment,
    fd: FileDescriptor,
    buffer: ConstVoidPtr,
    size: GuestUSize,
) -> GuestISize {
    // TODO: handle errno properly
    set_errno(env, 0);

    let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
        set_errno(env, EBADF);
        return -1;
    };

    if size == 0 {
        return 0;
    }
    if !env.mem.is_valid_guest_range(buffer.cast(), size) {
        set_errno(env, EFAULT);
        return -1;
    }
    if matches!(file.file, GuestFile::Pipe(_)) {
        return write_pipe(env, fd, buffer, size);
    }

    let Some(mut buffer_copy) = try_zeroed_buffer(size) else {
        set_errno(env, ENOMEM);
        return -1;
    };
    if env.mem.copy_from_guest(buffer.cast(), &mut buffer_copy).is_none() {
        set_errno(env, EFAULT);
        return -1;
    }
    match file.file.write(&buffer_copy) {
        Ok(bytes_written) => {
            if bytes_written < buffer_copy.len() {
                log!(
                    "Warning: write({:?}, {:?}, {:#x}) wrote only {:#x} bytes",
                    fd,
                    buffer,
                    size,
                    bytes_written,
                );
            } else {
                log_dbg!(
                    "write({:?}, {:?}, {:#x}) => {:#x}",
                    fd,
                    buffer,
                    size,
                    bytes_written,
                );
            }
            match bytes_written.try_into() {
                Ok(count) => count,
                Err(_) => {
                    set_errno(env, EOVERFLOW);
                    -1
                }
            }
        }
        Err(e) => {
            set_errno(env, match e.kind() {
                std::io::ErrorKind::Interrupted => EINTR,
                std::io::ErrorKind::BrokenPipe => EPIPE,
                std::io::ErrorKind::PermissionDenied => EACCES,
                _ => EIO,
            });
            log!(
                "Warning: write({:?}, {:?}, {:#x}) encountered error {:?}, returning -1",
                fd,
                buffer,
                size,
                e,
            );
            -1
        }
    }
}

pub fn pwrite(
    env: &mut Environment,
    fd: FileDescriptor,
    buffer: ConstVoidPtr,
    size: GuestUSize,
    offset: off_t,
) -> GuestISize {
    // Rust doesn't provide a way of writing at a specific offset on windows
    // without affecting the underlying files cursor. Rather than bringing in a
    // library that does this or dealing with the unsafe windows API directly
    // (WriteFile + Overlapped), we can emulate the behavior with a set of seek
    // and write calls.

    // Errno is set by downstream lseek and write calls
    let original_position = lseek(env, fd, 0, SEEK_CUR);
    if original_position == -1 {
        return -1;
    }

    if lseek(env, fd, offset, SEEK_SET) == -1 {
        return -1;
    }

    let bytes_written = write(env, fd, buffer, size);

    if lseek(env, fd, original_position, SEEK_SET) == -1 {
        log!("pwrite({}, ...) could not restore the original file position", fd);
        return -1;
    }

    bytes_written
}

#[allow(non_camel_case_types)]
pub type off_t = i64;
pub const SEEK_SET: i32 = 0;
pub const SEEK_CUR: i32 = 1;
pub const SEEK_END: i32 = 2;
pub fn lseek(env: &mut Environment, fd: FileDescriptor, offset: off_t, whence: i32) -> off_t {
    let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
        log!("lseek({:?}, {:#x}, {}) => {}", fd, offset, whence, -1);
        set_errno(env, EBADF);
        return -1;
    };

    if !file.file.is_seekable() {
        log!(
            "Warning: lseek({:?}, {:#x}, {}) => -1. Called with unseekable fd.",
            fd,
            offset,
            whence
        );
        set_errno(env, ESPIPE);
        return -1;
    }

    let start_position = match whence {
        SEEK_SET => 0,
        SEEK_CUR => match file.file.stream_position() {
            Ok(pos) => pos,
            Err(seek_error) => {
                set_errno(env, match seek_error.kind() {
                    std::io::ErrorKind::IsADirectory => EISDIR,
                    std::io::ErrorKind::InvalidInput => EINVAL,
                    std::io::ErrorKind::Interrupted => EINTR,
                    _ => EIO,
                });
                return -1;
            }
        },
        SEEK_END => match file.file.stream_len() {
            Ok(len) => len,
            Err(seek_error) => {
                set_errno(env, match seek_error.kind() {
                    std::io::ErrorKind::IsADirectory => EISDIR,
                    std::io::ErrorKind::InvalidInput => EINVAL,
                    std::io::ErrorKind::Interrupted => EINTR,
                    _ => EIO,
                });
                return -1;
            }
        },
        _ => {
            log!(
                "Warning: lseek({:?}, {:#x}, {}) => -1. Called with invalid \"whence\".",
                fd,
                offset,
                whence
            );
            set_errno(env, EINVAL);
            return -1;
        }
    };

    let seek_position = match start_position.checked_add_signed(offset) {
        Some(position) => position,
        None => {
            let (error_msg, errno) = if offset >= 0 {
                ("Seek position does not fit in off_t.", EOVERFLOW)
            } else {
                ("Negative seek position.", EINVAL)
            };
            log!(
                "Warning: lseek({:?}, {:#x}, {}) => -1. {}",
                fd,
                offset,
                whence,
                error_msg
            );
            set_errno(env, errno);
            return -1;
        }
    };

    if seek_position > off_t::MAX as u64 {
        log!(
            "Warning: lseek({:?}, {:#x}, {}) => -1. Seek position does not fit in off_t.",
            fd,
            offset,
            whence
        );
        set_errno(env, EOVERFLOW);
        return -1;
    }

    let res = match file.file.seek(SeekFrom::Start(seek_position)) {
        Ok(new_offset) => {
            // TODO: this side-effect should be tightened to `fseek`
            // "A successful call to the fseek() function clears
            // the end-of-file indicator for the stream..."
            file.reached_eof = false;

            match new_offset.try_into() {
                Ok(offset) => offset,
                Err(_) => {
                    set_errno(env, EOVERFLOW);
                    return -1;
                }
            }
        }
        Err(seek_error) => {
            match seek_error.kind() {
                std::io::ErrorKind::InvalidInput => set_errno(env, EINVAL),
                std::io::ErrorKind::IsADirectory => set_errno(env, EISDIR),
                std::io::ErrorKind::Interrupted => set_errno(env, EINTR),
                _ => set_errno(env, EIO),
            }
            log!(
                "Warning: lseek({:?}, {:#x}, {}) failed with error: {:?}, returning -1",
                fd,
                offset,
                whence,
                seek_error
            );
            return -1;
        }
    };
    log_dbg!("lseek({:?}, {:#x}, {}) => {}", fd, offset, whence, res);
    res
}

pub fn close(env: &mut Environment, fd: FileDescriptor) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if matches!(fd, STDIN_FILENO | STDOUT_FILENO | STDERR_FILENO) {
        log_dbg!("close({:?}) => 0", fd);
        return 0;
    }

    if fd < 0
        || env
            .libc_state
            .posix_io
            .files
            .get(fd_to_file_idx(fd))
            .is_none()
    {
        set_errno(env, EBADF);
        log!("Warning: close({:?}) failed, returning -1", fd);
        return -1;
    }

    let result = match env.libc_state.posix_io.files[fd_to_file_idx(fd)].take() {
        Some(file) => {
            // The actual closing of the file happens implicitly when `file`
            // falls out of scope. The return value is about whether actions
            // performed before closing succeed or not.
            match file.file {
                // Closing directories requires no other actions
                GuestFile::Directory => 0,
                // Socket is a special case
                GuestFile::Socket => {
                    close_socket(env, fd);
                    0
                }
                // Files must be synced if they require flushing
                _ => {
                    if !file.needs_flush {
                        0
                    } else {
                        match file.file.sync_all() {
                            Ok(()) => 0,
                            Err(_) => {
                                // TODO: set errno
                                -1
                            }
                        }
                    }
                }
            }
        }
        None => {
            set_errno(env, EBADF);
            -1
        }
    };

    if result == 0 {
        log_dbg!("close({:?}) => 0", fd);
    } else {
        log!("Warning: close({:?}) failed, returning -1", fd);
    }
    result
}

fn rename(env: &mut Environment, old: ConstPtr<u8>, new: ConstPtr<u8>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    let (Some(old), Some(new)) = (
        env.mem.try_cstr_at_utf8_owned(old),
        env.mem.try_cstr_at_utf8_owned(new),
    ) else {
        set_errno(env, EFAULT);
        return -1;
    };
    let res = match env.fs.rename(GuestPath::new(&old), GuestPath::new(&new)) {
        Ok(_) => 0,
        Err(_) => -1,
    };
    log_dbg!("rename('{}', '{}') => {}", old, new, res);
    res
}

pub fn getcwd(env: &mut Environment, buf_ptr: MutPtr<u8>, buf_size: GuestUSize) -> MutPtr<u8> {
    let working_directory = env.fs.working_directory();
    if !env.fs.is_dir(working_directory) {
        set_errno(env, ENOENT);
        log!(
            "Warning: getcwd({:?}, {:#x}) failed, returning NULL",
            buf_ptr,
            buf_size
        );
        return Ptr::null();
    }

    let working_directory = env.fs.working_directory().as_str().as_bytes();

    if buf_ptr.is_null() {
        // The buffer size argument is presumably ignored in this mode.
        // This mode is an extension, which might explain the strange API.
        let res = env.mem.alloc_and_write_cstr(working_directory);
        log_dbg!("getcwd(NULL, _) => {:?} ({:?})", res, working_directory);
        return res;
    }

    // Includes space for null terminator
    let Some(res_size) = u32::try_from(working_directory.len())
        .ok()
        .and_then(|length| length.checked_add(1))
    else {
        set_errno(env, EOVERFLOW);
        return Ptr::null();
    };

    if buf_size < res_size {
        set_errno(env, EINVAL);
        log!(
            "Warning: getcwd({:?}, {:#x}) failed, returning NULL",
            buf_ptr,
            buf_size
        );
        return Ptr::null();
    }

    let mut output = Vec::new();
    if output.try_reserve_exact(res_size as usize).is_err() {
        set_errno(env, ENOMEM);
        return Ptr::null();
    }
    output.extend_from_slice(working_directory);
    output.push(b'\0');
    if env.mem.copy_to_guest(buf_ptr.cast(), &output).is_none() {
        set_errno(env, EFAULT);
        return Ptr::null();
    }

    log_dbg!(
        "getcwd({:?}, {:#x}) => {:?}, wrote {:?} ({:#x} bytes)",
        buf_ptr,
        buf_size,
        buf_ptr,
        working_directory,
        res_size
    );
    buf_ptr
}

fn chdir(env: &mut Environment, path_ptr: ConstPtr<u8>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    let Some(path) = env.mem.try_cstr_at_utf8_owned(path_ptr) else {
        set_errno(env, EFAULT);
        return -1;
    };
    let path = GuestPath::new(&path);
    match env.fs.change_working_directory(path) {
        Ok(new) => {
            log_dbg!(
                "chdir({:?}) => 0, new working directory: {:?}",
                path_ptr,
                new,
            );
            0
        }
        Err(()) => {
            log!("Warning: chdir({:?}) failed, could not change working directory to {:?}, returning -1", path_ptr, path);
            set_errno(env, ENOENT);
            -1
        }
    }
}
// TODO: fchdir(), once open() on a directory is supported.

fn fcntl(
    env: &mut Environment,
    fd: FileDescriptor,
    cmd: FileControlCommand,
    args: DotDotDot,
) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if fd < NORMAL_FILENO_BASE || !env.libc_state.posix_io.is_fd_open(fd) {
        set_errno(env, EBADF);
        return -1;
    }

    match cmd {
        F_GETFD => {
            let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
                set_errno(env, EBADF);
                return -1;
            };
            return file.flags;
        }
        F_SETFD => {
            // SET/GETFD are responsible for managing the CLOEXEC flag on an FD.
            // When set, exec* calls automatically close open FDs to prevent
            // them from leaking. Since touchHLE only runs a single process and
            // non-jailbroken apps can not call exec* functions, it's safe to
            // ignore the flag being set.

            // TODO: When exec* is added implement CLOEXEC functionality
            let flags: i32 = args.start().next(env);
            if !matches!(flags, FD_CLOEXEC | 0) {
                set_errno(env, EINVAL);
                return -1;
            }
            if flags & FD_CLOEXEC == FD_CLOEXEC {
                log!(
                    "TODO: fcntl({}, F_SETFD, {}) called. CLOEXEC currently not supported.",
                    fd,
                    flags
                );
            }
            let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
                set_errno(env, EBADF);
                return -1;
            };
            file.flags = flags;
        }
        F_GETFL => {
            let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
                set_errno(env, EBADF);
                return -1;
            };
            return file.status_flags;
        }
        F_SETFL => {
            // Only these can be changed, the access mode can't.
            const CHANGEABLE: i32 = O_APPEND | O_NONBLOCK;
            let new_flags: i32 = args.start().next(env);
            let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
                set_errno(env, EBADF);
                return -1;
            };
            file.status_flags = (file.status_flags & !CHANGEABLE) | (new_flags & CHANGEABLE);
            log_dbg!("fcntl({}, F_SETFL, {:#x})", fd, new_flags);
        }
        F_GETLK => {
            let lock_ptr: MutPtr<flock> = args.start().next(env);
            let Some(mut lock) = env.mem.try_read(lock_ptr) else {
                set_errno(env, EFAULT);
                return -1;
            };

            if let Err(error_code) = validate_lock(env, fd, &lock) {
                set_errno(env, error_code);
                return -1;
            }

            // Since locks are never set, claim no conflict by setting lock_type
            // to F_UNLCK. For more info check F_SETLK match arm.
            // TODO: actually check locks set by other processes and return
            // a conflict if it exists
            log!(
                "TODO: fcntl({}, F_GETLK, {:?}) called. Locking unimplemented, any conflicts will be unreported.",
                fd,
                lock
            );
            lock.lock_type = F_UNLCK;
            if env.mem.try_write(lock_ptr, lock).is_none() {
                set_errno(env, EFAULT);
                return -1;
            }
        }
        F_SETLK => {
            let lock_ptr: MutPtr<flock> = args.start().next(env);
            let Some(lock) = env.mem.try_read(lock_ptr) else {
                set_errno(env, EFAULT);
                return -1;
            };

            if let Err(error_code) = validate_lock(env, fd, &lock) {
                set_errno(env, error_code);
                return -1;
            }

            // POSIX locks are process based which means that any threads within
            // a process don't conflict with its own process's locks.
            // For example, setting a lock that conflicts with another lock set
            // by a thread in the same process results in the lock being either:
            // upgraded, extended, split, etc., but it will not conflict.
            // Practically, since touchHLE supports only one process, POSIX
            // locks don't do anything, so they can temporarily be ignored.
            // TODO: Actually set locks when multiproccess support is added and
            // the file system supports it.
            log!(
                "TODO: fcntl({}, F_SETLK, {:?}) called. Locking unimplemented, ignoring lock.",
                fd,
                lock
            );
        }
        F_NOCACHE => {
            let mut args = args.start();
            let arg: i32 = args.next(env);
            if arg != 1 {
                set_errno(env, EINVAL);
                return -1;
            }
            log!(
                "TODO: Ignoring enabling F_NOCACHE for file descriptor {}",
                fd
            );
        }
        F_RDADVISE => {
            log_dbg!("TODO: Ignoring F_RDADVISE for file descriptor {}", fd);
        }
        _ => {
            set_errno(env, EINVAL);
            return -1;
        }
    }
    0 // success
}

fn flock(env: &mut Environment, fd: FileDescriptor, operation: FLockFlag) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if !matches!(operation & !(LOCK_SH | LOCK_EX | LOCK_NB | LOCK_UN), 0)
        || (operation & (LOCK_SH | LOCK_EX | LOCK_UN)).count_ones() != 1
    {
        set_errno(env, EINVAL);
        return -1;
    }
    log!("TODO: flock({:?}, {:?})", fd, operation);
    0
}

pub fn fsync(env: &mut Environment, fd: FileDescriptor) -> i32 {
    let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
        log!(
            "Warning: fsync({:?}) called with unknown fd, returning -1",
            fd,
        );
        set_errno(env, EBADF);
        return -1;
    };

    match file.file.sync_all() {
        Ok(()) => 0,
        Err(error) => {
            match error.kind() {
                std::io::ErrorKind::PermissionDenied => {
                    log!(
                        "Warning: fsync({:?}) sync failed with error: {:?}, returning 0 to match expected behavior",
                        fd,
                        error
                    );
                    return 0;
                }
                std::io::ErrorKind::Unsupported => set_errno(env, EINVAL),
                std::io::ErrorKind::Interrupted => set_errno(env, EINTR),
                _ => set_errno(env, EIO),
            }

            log!(
                "Warning: fsync({:?}) sync failed with error: {:?}, returning -1",
                fd,
                error
            );
            -1
        }
    }
}

fn ftruncate(env: &mut Environment, fd: FileDescriptor, len: off_t) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if len < 0 {
        set_errno(env, EINVAL);
        return -1;
    }
    let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
        set_errno(env, EBADF);
        return -1;
    };
    match &file.file {
        GuestFile::File(host_file) => match host_file.set_len(len as u64) {
            Ok(()) => 0,
            Err(error) => {
                set_errno(env, match error.kind() {
                    std::io::ErrorKind::PermissionDenied => EACCES,
                    std::io::ErrorKind::Interrupted => EINTR,
                    _ => EIO,
                });
                -1
            }
        },
        GuestFile::IpaBundleFile(_) | GuestFile::ResourceFile(_) => {
            set_errno(env, EACCES);
            -1
        }
        GuestFile::Directory => {
            set_errno(env, EISDIR);
            -1
        }
        GuestFile::Socket | GuestFile::Pipe(_) => {
            set_errno(env, EINVAL);
            -1
        }
    }
}

fn truncate(env: &mut Environment, path_ptr: ConstPtr<u8>, len: off_t) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    let path_string = match env.mem.try_cstr_at_utf8_owned(path_ptr) {
        Some(path) => path,
        None => {
            set_errno(env, EFAULT);
            return -1;
        }
    };

    let fd = open_direct(env, path_ptr, O_WRONLY);
    if fd < 0 {
        log_dbg!("truncate('{}', {}) => -1", path_string, len);
        return -1;
    }

    let res = ftruncate(env, fd, len);

    close(env, fd);

    log_dbg!("truncate('{}', {}) => {}", path_string, len, res);
    res
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(open(_, _, _)),
    export_c_func!(read(_, _, _)),
    export_c_func!(pread(_, _, _, _)),
    export_c_func!(write(_, _, _)),
    export_c_func!(pwrite(_, _, _, _)),
    export_c_func!(lseek(_, _, _)),
    export_c_func!(close(_)),
    export_c_func!(pipe(_)),
    export_c_func!(rename(_, _)),
    export_c_func!(getcwd(_, _)),
    export_c_func!(chdir(_)),
    export_c_func!(fcntl(_, _, _)),
    export_c_func!(flock(_, _)),
    export_c_func!(fsync(_)),
    export_c_func!(ftruncate(_, _)),
    export_c_func!(truncate(_, _)),
];

/// Helper function, not part of API
fn find_or_create_fd(env: &mut Environment, host_object: PosixFileHostObject) -> FileDescriptor {
    let files = &mut env.libc_state.posix_io.files;
    let allocation = {
        let files = &mut env.libc_state.posix_io.files;
        let idx = if let Some(free_idx) = files.iter().position(Option::is_none) {
            files[free_idx] = Some(host_object);
            Some(free_idx)
        } else if files.try_reserve(1).is_ok() {
            let idx = files.len();
            files.push(Some(host_object));
            Some(idx)
        } else {
            None
        };
        idx.map(|idx| (idx, file_idx_to_fd(idx)))
    };
    match allocation {
        None => {
            set_errno(env, ENOMEM);
            -1
        }
        Some((_idx, Some(fd))) => fd,
        Some((idx, None)) => {
            env.libc_state.posix_io.files[idx] = None;
            set_errno(env, EOVERFLOW);
            -1
        }
    }
}

fn pipe(env: &mut Environment, fds: MutPtr<FileDescriptor>) -> i32 {
    set_errno(env, 0);
    if !env.mem.is_valid_guest_range(
        fds.cast_const().cast_void(),
        2 * guest_size_of::<FileDescriptor>(),
    ) {
        set_errno(env, EFAULT);
        return -1;
    }
    let (read_end, write_end) = PipeEnd::new_pair();
    let host_object = |file, status_flags| PosixFileHostObject {
        file,
        needs_flush: false,
        reached_eof: false,
        flags: 0,
        status_flags,
    };
    let read_fd = find_or_create_fd(env, host_object(GuestFile::Pipe(read_end), O_RDONLY));
    if read_fd == -1 {
        return -1;
    }
    let write_fd = find_or_create_fd(env, host_object(GuestFile::Pipe(write_end), O_WRONLY));
    if write_fd == -1 {
        close(env, read_fd);
        set_errno(env, ENOMEM);
        return -1;
    }
    if env.mem.try_write(fds, read_fd).is_none()
        || env.mem.try_write(fds + 1, write_fd).is_none()
    {
        close(env, read_fd);
        close(env, write_fd);
        set_errno(env, EFAULT);
        return -1;
    }
    log_dbg!("pipe({:?}) => 0, fds {} and {}", fds, read_fd, write_fd);
    0
}

/// Like [read()], for a pipe: waits for a write unless it's non-blocking.
fn read_pipe(
    env: &mut Environment,
    fd: FileDescriptor,
    buffer: MutVoidPtr,
    size: GuestUSize,
) -> GuestISize {
    let Some(mut buffer_copy) = try_zeroed_buffer(size) else {
        set_errno(env, ENOMEM);
        return -1;
    };
    loop {
        let result = {
            let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
                set_errno(env, EBADF);
                return -1;
            };
            let nonblocking = file.status_flags & O_NONBLOCK != 0;
            let GuestFile::Pipe(pipe) = &mut file.file else {
                set_errno(env, EINVAL);
                return -1;
            };
            (nonblocking, pipe.read(&mut buffer_copy))
        };
        match result {
            (_, Ok(count)) => {
                if env.mem.copy_to_guest(buffer.cast(), &buffer_copy[..count]).is_none() {
                    set_errno(env, EFAULT);
                    return -1;
                }
                return match count.try_into() {
                    Ok(count) => count,
                    Err(_) => {
                        set_errno(env, EOVERFLOW);
                        -1
                    }
                };
            }
            (true, Err(e)) if e.kind() == ErrorKind::WouldBlock => {
                set_errno(env, EAGAIN);
                return -1;
            }
            (false, Err(e)) if e.kind() == ErrorKind::WouldBlock => env.sleep(Duration::from_millis(1)),
            (_, Err(error)) => {
                log!("read() from pipe {fd} failed: {error}");
                set_errno(env, EIO);
                return -1;
            }
        }
    }
}

/// Like [write()], for a pipe: waits until it's all written, unless it's
/// non-blocking.
fn write_pipe(
    env: &mut Environment,
    fd: FileDescriptor,
    buffer: ConstVoidPtr,
    size: GuestUSize,
) -> GuestISize {
    let Some(mut input_copy) = try_zeroed_buffer(size) else {
        set_errno(env, ENOMEM);
        return -1;
    };
    if env.mem.copy_from_guest(buffer.cast(), &mut input_copy).is_none() {
        set_errno(env, EFAULT);
        return -1;
    }
    let mut written = 0;
    loop {
        let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
            set_errno(env, EBADF);
            return -1;
        };
        let nonblocking = file.status_flags & O_NONBLOCK != 0;
        let GuestFile::Pipe(pipe) = &mut file.file else {
            set_errno(env, EINVAL);
            return -1;
        };
        let bytes = &input_copy[written..];
        let remaining = bytes.len();
        match pipe.write(bytes) {
            Ok(count) => {
                written += count;
                if count == remaining || nonblocking {
                    return match written.try_into() {
                        Ok(count) => count,
                        Err(_) => {
                            set_errno(env, EOVERFLOW);
                            -1
                        }
                    };
                }
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock && written > 0 && nonblocking => {
                return match written.try_into() {
                    Ok(count) => count,
                    Err(_) => {
                        set_errno(env, EOVERFLOW);
                        -1
                    }
                };
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock && nonblocking => {
                set_errno(env, EAGAIN);
                return -1;
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => env.sleep(Duration::from_millis(1)),
            Err(e) if e.kind() == ErrorKind::BrokenPipe => {
                // iOS would also send SIGPIPE, which games ignore if they
                // write to pipes that may be closed. Signals aren't sent.
                set_errno(env, EPIPE);
                return -1;
            }
            Err(error) => {
                log!("write() to pipe {fd} failed: {error}");
                set_errno(env, EIO);
                return -1;
            }
        }
    }
}

/// Whether a pipe end could be read from (or written to, for a write end)
/// without waiting, for `select()`. [None] if `fd` isn't a pipe.
pub fn pipe_is_ready(env: &mut Environment, fd: FileDescriptor) -> Option<bool> {
    match &env.libc_state.posix_io.file_for_fd(fd)?.file {
        GuestFile::Pipe(pipe) => Some(pipe.is_ready()),
        _ => None,
    }
}

/// Helper function for socket creation, not part of API
pub fn find_or_create_socket(env: &mut Environment) -> FileDescriptor {
    let host_object = PosixFileHostObject {
        file: GuestFile::Socket,
        needs_flush: false,
        reached_eof: false,
        flags: 0,
        status_flags: O_RDWR,
    };
    find_or_create_fd(env, host_object)
}

/// Helper function for socket check, not part of API
/// Whether `O_NONBLOCK` is set for a file descriptor, for sockets.
pub fn is_nonblocking(env: &mut Environment, fd: FileDescriptor) -> bool {
    env.libc_state
        .posix_io
        .file_for_fd(fd)
        .is_some_and(|file| file.status_flags & O_NONBLOCK != 0)
}

pub fn is_socket(env: &mut Environment, fd: FileDescriptor) -> bool {
    env.libc_state
        .posix_io
        .file_for_fd(fd)
        .is_some_and(|file| matches!(file.file, GuestFile::Socket))
}

/// Helper function to validate lock, not part of API. Assumes fd is a valid
/// file descriptor
fn validate_lock(env: &mut Environment, fd: FileDescriptor, lock: &flock) -> Result<(), i32> {
    let lock_type = lock.lock_type;
    if !matches!(lock_type, F_RDLCK | F_UNLCK | F_WRLCK) {
        return Err(EINVAL);
    }

    let whence = lock.whence as i32;
    let lock_start = match whence {
        SEEK_SET => lock.start,
        SEEK_CUR => {
            let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
                return Err(EBADF);
            };
            let file_position = file.file.stream_position().map_err(|error| match error.kind() {
                std::io::ErrorKind::Interrupted => EINTR,
                _ => EIO,
            })?;
            let file_position = i64::try_from(file_position).map_err(|_| EOVERFLOW)?;
            file_position.checked_add(lock.start).ok_or(EOVERFLOW)?
        }
        SEEK_END => {
            let Some(file) = env.libc_state.posix_io.file_for_fd(fd) else {
                return Err(EBADF);
            };
            let size = file.file.stream_len().map_err(|error| match error.kind() {
                std::io::ErrorKind::Interrupted => EINTR,
                _ => EIO,
            })?;
            let size = i64::try_from(size).map_err(|_| EOVERFLOW)?;
            size.checked_add(lock.start).ok_or(EOVERFLOW)?
        }
        _ => {
            return Err(EINVAL);
        }
    };

    if lock_start < 0 {
        return Err(EINVAL);
    }

    Ok(())
}
