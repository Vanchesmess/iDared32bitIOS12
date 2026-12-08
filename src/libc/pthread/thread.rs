/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Threads.

use crate::abi::GuestFunction;
use crate::dyld::{export_c_func, FunctionExports};
use crate::libc::errno::{EAGAIN, EDEADLK, EINVAL, ESRCH};
use crate::mem::{self, ConstPtr, GuestUSize, MutPtr, MutVoidPtr, Ptr, SafeRead, SafeWrite, PAGE_SIZE};
use crate::{Environment, ThreadId};
use std::collections::HashMap;

#[derive(Default)]
pub struct State {
    threads: HashMap<pthread_t, ThreadHostObject>,
    main_thread_object_created: bool,
}
impl State {
    fn get(env: &mut Environment) -> &mut Self {
        &mut env.libc_state.pthread.thread
    }
}

/// Apple's implementation is a 4-byte magic number followed by an 36-byte
/// opaque region. We only have to match the size theirs has.
#[derive(Copy, Clone, Debug)]
#[repr(C)]
pub struct pthread_attr_t {
    /// Magic number (must be [MAGIC_ATTR])
    magic: u32,
    detachstate: i32,
    stacksize: GuestUSize,
    policy: i32,
    schedparam: sched_param,
    _unused: [u32; 5],
}
unsafe impl SafeRead for pthread_attr_t {}
unsafe impl SafeWrite for pthread_attr_t {}

#[derive(Copy, Clone, Debug, Default)]
#[repr(C)]
pub struct sched_param {
    pub sched_priority: i32,
}
unsafe impl SafeRead for sched_param {}
unsafe impl SafeWrite for sched_param {}

const PTHREAD_INHERIT_SCHED: i32 = 1;
const PTHREAD_EXPLICIT_SCHED: i32 = 2;
const SCHED_OTHER: i32 = 1;
const SCHED_RR: i32 = 2;
const SCHED_FIFO: i32 = 4;

const DEFAULT_ATTR: pthread_attr_t = pthread_attr_t {
    magic: MAGIC_ATTR,
    detachstate: PTHREAD_CREATE_JOINABLE,
    stacksize: mem::Mem::SECONDARY_THREAD_DEFAULT_STACK_SIZE,
    policy: SCHED_OTHER,
    schedparam: sched_param { sched_priority: 0 },
    // Keep Darwin's opaque layout while storing the supported inherit-sched
    // value in the first reserved word.
    _unused: [PTHREAD_INHERIT_SCHED as u32, 0, 0, 0, 0],
};

/// 32-bit Darwin's pthread object contains a 4-byte signature, a 4-byte
/// cleanup-handler pointer, and 4088 opaque bytes (4096 bytes total).
///
/// The emulator keeps scheduling state on the host, but reserves the complete
/// guest object so public Darwin pthread macros can safely access its prefix.
#[repr(C)]
pub struct OpaqueThread {
    /// Signature (must be [MAGIC_THREAD]).
    magic: u32,
    /// Guest pointer to the top of the pthread cleanup-handler stack.
    cleanup_stack: u32,
    /// Remaining opaque bytes in the 32-bit Darwin pthread object.
    _opaque: [u8; 4088],
}
unsafe impl SafeRead for OpaqueThread {}
unsafe impl SafeWrite for OpaqueThread {}

#[allow(non_camel_case_types)]
pub type pthread_t = MutPtr<OpaqueThread>;

struct ThreadHostObject {
    thread_id: ThreadId,
    joined_by: Option<ThreadId>,
    attr: pthread_attr_t,
}

/// Arbitrarily-chosen magic number for `pthread_attr_t` (not Apple's).
const MAGIC_ATTR: u32 = u32::from_be_bytes(*b"ThAt");
/// Arbitrarily-chosen magic number for `pthread_t` (not Apple's).
const MAGIC_THREAD: u32 = u32::from_be_bytes(*b"THRD");

/// Custom typedef for readability (the C API just uses `int`)
type DetachState = i32;
const PTHREAD_CREATE_JOINABLE: DetachState = 1;
pub const PTHREAD_CREATE_DETACHED: DetachState = 2;

/// Value taken from an iOS 2.0 simulator
const PTHREAD_STACK_MIN: GuestUSize = 2 * PAGE_SIZE;

pub fn pthread_attr_init(env: &mut Environment, attr: MutPtr<pthread_attr_t>) -> i32 {
    if env.mem.try_write(attr, DEFAULT_ATTR).is_none() { return EINVAL; }
    0 // success
}
fn pthread_attr_getdetachstate(
    env: &mut Environment,
    attr: MutPtr<pthread_attr_t>,
    detachstate_ptr: MutPtr<DetachState>,
) -> i32 {
    check_magic!(env, attr, MAGIC_ATTR);
    let Some(attr_value) = env.mem.try_read(attr) else { return EINVAL; };
    let detachstate = attr_value.detachstate;
    if detachstate != PTHREAD_CREATE_JOINABLE && detachstate != PTHREAD_CREATE_DETACHED { return EINVAL; }
    if env.mem.try_write(detachstate_ptr, detachstate).is_none() { return EINVAL; }
    0 // success
}
pub fn pthread_attr_setdetachstate(
    env: &mut Environment,
    attr: MutPtr<pthread_attr_t>,
    detachstate: DetachState,
) -> i32 {
    check_magic!(env, attr, MAGIC_ATTR);
    if detachstate != PTHREAD_CREATE_JOINABLE && detachstate != PTHREAD_CREATE_DETACHED {
        return EINVAL;
    }
    let Some(mut attr_copy) = env.mem.try_read(attr) else { return EINVAL; };
    attr_copy.detachstate = detachstate;
    if env.mem.try_write(attr, attr_copy).is_none() { return EINVAL; }
    0 // success
}
fn pthread_attr_getstacksize(
    env: &mut Environment,
    attr: MutPtr<pthread_attr_t>,
    stacksize: MutPtr<GuestUSize>,
) -> i32 {
    if attr.is_null() {
        return EINVAL;
    }
    check_magic!(env, attr, MAGIC_ATTR);
    let Some(attr_value) = env.mem.try_read(attr) else { return EINVAL; };
    let size = attr_value.stacksize;
    if env.mem.try_write(stacksize, size).is_none() { return EINVAL; }
    0 // success
}
pub fn pthread_attr_setstacksize(
    env: &mut Environment,
    attr: MutPtr<pthread_attr_t>,
    stacksize: GuestUSize,
) -> i32 {
    if attr.is_null() || stacksize < PTHREAD_STACK_MIN || !stacksize.is_multiple_of(PAGE_SIZE) {
        return EINVAL;
    }
    check_magic!(env, attr, MAGIC_ATTR);
    let Some(mut attr_copy) = env.mem.try_read(attr) else { return EINVAL; };
    attr_copy.stacksize = stacksize;
    if env.mem.try_write(attr, attr_copy).is_none() { return EINVAL; }
    0 // success
}
fn pthread_attr_setinheritsched(
    env: &mut Environment,
    attr: MutPtr<pthread_attr_t>,
    inheritsched: i32,
) -> i32 {
    check_magic!(env, attr, MAGIC_ATTR);
    if inheritsched != PTHREAD_INHERIT_SCHED && inheritsched != PTHREAD_EXPLICIT_SCHED {
        return EINVAL;
    }
    let Some(mut attr_copy) = env.mem.try_read(attr) else { return EINVAL; };
    attr_copy._unused[0] = inheritsched as u32;
    if env.mem.try_write(attr, attr_copy).is_none() { return EINVAL; }
    0 // success
}
fn pthread_attr_getinheritsched(
    env: &mut Environment,
    attr: MutPtr<pthread_attr_t>,
    inheritsched_ptr: MutPtr<i32>,
) -> i32 {
    check_magic!(env, attr, MAGIC_ATTR);
    let Some(attr_value) = env.mem.try_read(attr) else { return EINVAL; };
    let inheritsched = attr_value._unused[0] as i32;
    if inheritsched != PTHREAD_INHERIT_SCHED && inheritsched != PTHREAD_EXPLICIT_SCHED {
        return EINVAL;
    }
    if env.mem.try_write(inheritsched_ptr, inheritsched).is_none() { return EINVAL; }
    0
}

fn pthread_attr_getschedpolicy(
    env: &mut Environment,
    attr: MutPtr<pthread_attr_t>,
    policy_ptr: MutPtr<i32>,
) -> i32 {
    check_magic!(env, attr, MAGIC_ATTR);
    let Some(attr_value) = env.mem.try_read(attr) else { return EINVAL; };
    let policy = attr_value.policy;
    if env.mem.try_write(policy_ptr, policy).is_none() { return EINVAL; }
    0 // success
}
fn pthread_attr_setschedpolicy(
    env: &mut Environment,
    attr: MutPtr<pthread_attr_t>,
    policy: i32,
) -> i32 {
    check_magic!(env, attr, MAGIC_ATTR);
    if policy != SCHED_OTHER && policy != SCHED_RR && policy != SCHED_FIFO {
        return EINVAL;
    }
    let Some(mut attr_copy) = env.mem.try_read(attr) else { return EINVAL; };
    attr_copy.policy = policy;
    if env.mem.try_write(attr, attr_copy).is_none() { return EINVAL; }
    0 // success
}
fn pthread_attr_getschedparam(
    env: &mut Environment,
    attr: MutPtr<pthread_attr_t>,
    param_ptr: MutPtr<sched_param>,
) -> i32 {
    check_magic!(env, attr, MAGIC_ATTR);
    let Some(attr_value) = env.mem.try_read(attr) else { return EINVAL; };
    let param = attr_value.schedparam;
    if env.mem.try_write(param_ptr, param).is_none() { return EINVAL; }
    0 // success
}
fn pthread_attr_setschedparam(
    env: &mut Environment,
    attr: MutPtr<pthread_attr_t>,
    param: ConstPtr<sched_param>,
) -> i32 {
    check_magic!(env, attr, MAGIC_ATTR);
    let Some(sched_param) = env.mem.try_read(param) else { return EINVAL; };
    let Some(mut attr_copy) = env.mem.try_read(attr) else { return EINVAL; };
    attr_copy.schedparam = sched_param;
    if env.mem.try_write(attr, attr_copy).is_none() { return EINVAL; }
    0 // success
}
fn pthread_attr_destroy(env: &mut Environment, attr: MutPtr<pthread_attr_t>) -> i32 {
    check_magic!(env, attr, MAGIC_ATTR);
    if env.mem.try_write(
        attr,
        pthread_attr_t {
            magic: 0,
            detachstate: 0,
            stacksize: 0,
            policy: 0,
            schedparam: Default::default(),
            _unused: Default::default(),
        },
    ).is_none() {
        return EINVAL;
    }
    0 // success
}

pub fn pthread_create(
    env: &mut Environment,
    thread: MutPtr<pthread_t>,
    attr: ConstPtr<pthread_attr_t>,
    start_routine: GuestFunction, // (*void)(void *)
    user_data: MutVoidPtr,
) -> i32 {
    if thread.is_null() || !env.mem.is_valid_guest_range(thread.cast_const().cast_void(), mem::guest_size_of::<pthread_t>()) {
        return EINVAL;
    }
    let attr = if !attr.is_null() {
        check_magic!(env, attr, MAGIC_ATTR);
        let Some(attr_value) = env.mem.try_read(attr) else { return EINVAL; };
        attr_value
    } else {
        DEFAULT_ATTR
    };
    if (attr.detachstate != PTHREAD_CREATE_JOINABLE && attr.detachstate != PTHREAD_CREATE_DETACHED)
        || attr.stacksize < PTHREAD_STACK_MIN
        || !attr.stacksize.is_multiple_of(PAGE_SIZE)
        || (attr.policy != SCHED_OTHER && attr.policy != SCHED_RR && attr.policy != SCHED_FIFO)
        || (attr._unused[0] as i32 != PTHREAD_INHERIT_SCHED
            && attr._unused[0] as i32 != PTHREAD_EXPLICIT_SCHED)
    {
        return EINVAL;
    }

    let opaque = env.mem.alloc_and_write(OpaqueThread {
        magic: MAGIC_THREAD,
        cleanup_stack: 0,
        _opaque: [0; 4088],
    });
    if opaque.is_null() {
        return EAGAIN;
    }

    let thread_id = env.new_thread(start_routine, user_data, attr.stacksize);
    if env.mem.try_write(thread, opaque).is_none() {
        env.mem.free(opaque.cast());
        return EINVAL;
    }

    assert!(!State::get(env).threads.contains_key(&opaque));
    State::get(env).threads.insert(
        opaque,
        ThreadHostObject {
            thread_id,
            joined_by: None,
            attr,
        },
    );

    log_dbg!("pthread_create({:?}, {:?}, {:?}, {:?}) => 0 (success), created new pthread_t {:?} (thread ID: {})", thread, attr, start_routine, user_data, opaque, thread_id);

    0 // success
}

fn pthread_equal(_env: &mut Environment, thread1: pthread_t, thread2: pthread_t) -> i32 {
    (thread1 == thread2) as i32
}

/// The touchHLE thread a `pthread_t` is for, if it's one this knows about.
pub fn thread_id_for_pthread(env: &mut Environment, thread: pthread_t) -> Option<ThreadId> {
    State::get(env)
        .threads
        .get(&thread)
        .map(|host_object| host_object.thread_id)
}

pub fn pthread_self(env: &mut Environment) -> pthread_t {
    let current_thread = env.current_thread;

    // The main thread is a special case since it's not created via pthreads,
    // so we need to create its object on-demand.
    if current_thread == 0 && !State::get(env).main_thread_object_created {
        State::get(env).main_thread_object_created = true;

        let opaque = env.mem.alloc_and_write(OpaqueThread {
            magic: MAGIC_THREAD,
            cleanup_stack: 0,
            _opaque: [0; 4088],
        });
        assert!(!opaque.is_null(), "failed to allocate the main pthread object");

        assert!(!State::get(env).threads.contains_key(&opaque));
        State::get(env).threads.insert(
            opaque,
            ThreadHostObject {
                thread_id: 0,
                joined_by: None,
                attr: DEFAULT_ATTR,
            },
        );
        log_dbg!(
            "pthread_self: created pthread object {:?} for main thread",
            opaque
        );
    }

    let (&ptr, _) = State::get(env)
        .threads
        .iter()
        .find(|&(_ptr, host_obj)| host_obj.thread_id == current_thread)
        .unwrap();
    ptr
}

fn pthread_exit(env: &mut Environment, value_ptr: MutVoidPtr) {
    env.exit_current_thread(value_ptr)
}

fn pthread_join(env: &mut Environment, thread: pthread_t, retval: MutPtr<MutVoidPtr>) -> i32 {
    if !retval.is_null()
        && !env.mem.is_valid_guest_range(
            retval.cast_const().cast_void(),
            mem::guest_size_of::<MutVoidPtr>(),
        )
    {
        return EINVAL;
    }

    let current_thread = env.current_thread;
    let curr_pthread_t = pthread_self(env);
    // The joinee is the thread that is being waited on.
    let Some(joinee_thread) = State::get(env).threads.get(&thread).map(|host| host.thread_id) else {
        return ESRCH;
    };

    // FIXME?: Blocking on the main thread is technically allowed, but
    // effectively useless (as the main thread exiting means the whole
    // application exits). It complicates some handling and is probably safe to
    // ignore here.
    if joinee_thread == 0 {
        return EDEADLK;
    }

    // Can't join thread with itself!
    if joinee_thread == current_thread {
        log_dbg!("Thread attempted join with self, returning EDEADLK!");
        return EDEADLK;
    }

    // Check that the current thread is not being waited on by the joinee, to
    // prevent deadlocks.
    // This only prevents 2-long cycles (matching aspen simulator), which is
    // to say:
    //       joining                joining        joining
    // [T1] --------> [T2]    [T1] --------> [T2] --------> [T3]
    //   ^              |       ^                             |
    //   |    joining   |       |           joining           |
    //   '--------------'       '-----------------------------'
    //  This is prevented,               but this is not.
    let host_obj_curr = State::get(env).threads.get(&curr_pthread_t).unwrap();
    if let Some(thread) = host_obj_curr.joined_by {
        if thread == joinee_thread {
            log_dbg!("Thread attempted deadlocking join, returning EDEADLK!");
            return EDEADLK;
        }
    }

    // Deattached threads cannot be joined with.
    let host_obj_joinee = State::get(env).threads.get_mut(&thread).unwrap();
    if host_obj_joinee.attr.detachstate == PTHREAD_CREATE_DETACHED
        || host_obj_joinee.joined_by.is_some()
    {
        log_dbg!("Thread attempted join with detached or already-joined thread, returning EINVAL!");
        return EINVAL;
    }

    host_obj_joinee.joined_by = Some(current_thread);
    // The executor will write the return value (void*) to *retval after the
    // join occurs.
    env.join_with_thread(joinee_thread, retval);

    // A successful join consumes the pthread handle. The guest opaque object
    // is no longer valid after this point.
    if State::get(env).threads.remove(&thread).is_some() {
        env.mem.free(thread.cast());
    }
    0
}

fn pthread_detach(env: &mut Environment, thread: pthread_t) -> i32 {
    let Some((thread_id, detachstate)) = State::get(env)
        .threads
        .get(&thread)
        .map(|host| (host.thread_id, host.attr.detachstate))
    else {
        log_dbg!("Thread attempted detach a thread that doesnt exist, returning ESRCH!");
        return ESRCH;
    };

    if detachstate == PTHREAD_CREATE_DETACHED {
        log_dbg!("Thread attempted detach with detached thread, returning EINVAL!");
        return EINVAL;
    }

    if !env.threads[thread_id].is_alive() {
        // Detaching an already-finished joinable thread consumes its handle.
        State::get(env).threads.remove(&thread);
        env.mem.free(thread.cast());
    } else {
        State::get(env)
            .threads
            .get_mut(&thread)
            .unwrap()
            .attr
            .detachstate = PTHREAD_CREATE_DETACHED;
    }
    log!("pthread_detach({:?})", thread);
    0
}

/// Release the guest pthread object for a detached thread as it exits.
pub fn cleanup_detached_thread(env: &mut Environment, thread_id: ThreadId) {
    let handle = State::get(env)
        .threads
        .iter()
        .find(|(_, host)| {
            host.thread_id == thread_id && host.attr.detachstate == PTHREAD_CREATE_DETACHED
        })
        .map(|(&handle, _)| handle);

    if let Some(handle) = handle {
        State::get(env).threads.remove(&handle);
        env.mem.free(handle.cast());
    }
}

fn pthread_setcanceltype(_env: &mut Environment, type_: i32, oldtype: MutPtr<i32>) -> i32 {
    log!("TODO: pthread_setcanceltype({}, {:?})", type_, oldtype);
    0
}
fn pthread_testcancel(_env: &mut Environment) {
    log!("TODO: pthread_testcancel()");
}

#[allow(non_camel_case_types)]
type mach_port_t = u32;

/// Undocumented Darwin function that returns a `mach_port_t`, which in practice
/// is used by apps as a unique thread ID.
fn pthread_mach_thread_np(env: &mut Environment, thread: pthread_t) -> mach_port_t {
    let host_object = State::get(env).threads.get(&thread).unwrap();
    // Must return thread_id + 1 to match mach_thread_self()
    // (Plus 1 is to avoid having MACH_PORT_NULL for the main thread)
    (host_object.thread_id + 1).try_into().unwrap()
}

/// Undocumented Darwin function that returns stack's "bottom" address
fn pthread_get_stackaddr_np(env: &mut Environment, thread: pthread_t) -> MutVoidPtr {
    let thread_id = State::get(env).threads.get(&thread).unwrap().thread_id;
    Ptr::from_bits(*env.threads[thread_id].stack.as_ref().unwrap().end())
}
/// Undocumented Darwin function that returns stack's size
fn pthread_get_stacksize_np(env: &mut Environment, thread: pthread_t) -> GuestUSize {
    let thread_id = State::get(env).threads.get(&thread).unwrap().thread_id;
    let start_unadjusted = env.threads[thread_id].stack.as_ref().unwrap().start();
    let start = if thread_id == 0 {
        // As tested on iPhone 3GS with iOS 4.0.1, for the main thread
        // the reported stack size is one short of a page size. Presumably,
        // the first stack page is guarded and not reported as usable.
        *start_unadjusted + PAGE_SIZE
    } else {
        *start_unadjusted
    };
    let end = env.threads[thread_id].stack.as_ref().unwrap().end();
    end.wrapping_add(1).wrapping_sub(start)
}

fn pthread_getschedparam(
    env: &mut Environment,
    thread: pthread_t,
    policy_ptr: MutPtr<i32>,
    param_ptr: MutPtr<sched_param>,
) -> i32 {
    let Some(host_object) = State::get(env).threads.get(&thread) else {
        return ESRCH;
    };
    let policy = host_object.attr.policy;
    let schedparam = host_object.attr.schedparam;

    if !policy_ptr.is_null() {
        if env.mem.try_write(policy_ptr, policy).is_none() { return EINVAL; }
    }
    if !param_ptr.is_null() {
        if env.mem.try_write(param_ptr, schedparam).is_none() { return EINVAL; }
    }
    0
}

fn pthread_setschedparam(
    env: &mut Environment,
    thread: pthread_t,
    policy: i32,
    param_ptr: ConstPtr<sched_param>,
) -> i32 {
    let Some(param) = env.mem.try_read(param_ptr) else { return EINVAL; };
    let Some(host_object) = State::get(env).threads.get_mut(&thread) else {
        return ESRCH;
    };
    host_object.attr.policy = policy;
    host_object.attr.schedparam = param;
    0
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(pthread_attr_init(_)),
    export_c_func!(pthread_attr_getdetachstate(_, _)),
    export_c_func!(pthread_attr_setdetachstate(_, _)),
    export_c_func!(pthread_attr_getstacksize(_, _)),
    export_c_func!(pthread_attr_setstacksize(_, _)),
    export_c_func!(pthread_attr_setinheritsched(_, _)),
    export_c_func!(pthread_attr_getinheritsched(_, _)),
    export_c_func!(pthread_attr_getschedpolicy(_, _)),
    export_c_func!(pthread_attr_setschedpolicy(_, _)),
    export_c_func!(pthread_attr_getschedparam(_, _)),
    export_c_func!(pthread_attr_setschedparam(_, _)),
    export_c_func!(pthread_attr_destroy(_)),
    export_c_func!(pthread_create(_, _, _, _)),
    export_c_func!(pthread_equal(_, _)),
    export_c_func!(pthread_self()),
    export_c_func!(pthread_join(_, _)),
    export_c_func!(pthread_exit(_)),
    export_c_func!(pthread_detach(_)),
    export_c_func!(pthread_setcanceltype(_, _)),
    export_c_func!(pthread_testcancel()),
    export_c_func!(pthread_mach_thread_np(_)),
    export_c_func!(pthread_get_stackaddr_np(_)),
    export_c_func!(pthread_get_stacksize_np(_)),
    export_c_func!(pthread_getschedparam(_, _, _)),
    export_c_func!(pthread_setschedparam(_, _, _)),
];

#[cfg(test)]
mod abi_tests {
    use super::*;

    #[test]
    fn pthread_abi_records_match_32bit_darwin_layout() {
        fn assert_safe_read_write<T: SafeRead + SafeWrite>() {}
        assert_safe_read_write::<pthread_attr_t>();
        assert_safe_read_write::<sched_param>();
        assert_safe_read_write::<OpaqueThread>();
        assert_eq!(std::mem::size_of::<pthread_attr_t>(), 40);
        assert_eq!(std::mem::align_of::<pthread_attr_t>(), 4);
        assert_eq!(std::mem::offset_of!(pthread_attr_t, detachstate), 4);
        assert_eq!(std::mem::offset_of!(pthread_attr_t, stacksize), 8);
        assert_eq!(std::mem::offset_of!(pthread_attr_t, policy), 12);
        assert_eq!(std::mem::offset_of!(pthread_attr_t, schedparam), 16);
        assert_eq!(std::mem::offset_of!(pthread_attr_t, _unused), 20);
        assert_eq!(std::mem::size_of::<sched_param>(), 4);
        assert_eq!(std::mem::align_of::<sched_param>(), 4);
        assert_eq!(std::mem::size_of::<OpaqueThread>(), 4096);
        assert_eq!(std::mem::align_of::<OpaqueThread>(), 4);
        assert_eq!(std::mem::offset_of!(OpaqueThread, magic), 0);
        assert_eq!(std::mem::offset_of!(OpaqueThread, cleanup_stack), 4);
        assert_eq!(std::mem::offset_of!(OpaqueThread, _opaque), 8);
    }
}
