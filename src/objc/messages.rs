/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Handling of Objective-C messaging (`objc_msgSend` and friends).
//!
//! Resources:
//! - Apple's [Objective-C Runtime Programming Guide](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/ObjCRuntimeGuide/Articles/ocrtHowMessagingWorks.html)
//! - [Apple's documentation of `objc_msgSend`](https://developer.apple.com/documentation/objectivec/1456712-objc_msgsend)
//! - Mike Ash's [objc_msgSend's New Prototype](https://www.mikeash.com/pyblog/objc_msgsends-new-prototype.html)
//! - Peter Steinberger's [Calling Super at Runtime in Swift](https://steipete.com/posts/calling-super-at-runtime/) explains `objc_msgSendSuper2`

use super::{id, nil, Class, ObjC, IMP, SEL};
use crate::abi::{CallFromHost, GuestRet};
use crate::environment::ThreadId;
use crate::libc::pthread::cond::{
    pthread_cond_broadcast, pthread_cond_destroy, pthread_cond_init, pthread_cond_t,
    pthread_cond_wait,
};
use crate::libc::pthread::mutex::{
    pthread_mutex_destroy, pthread_mutex_init, pthread_mutex_lock, pthread_mutex_t,
    pthread_mutex_unlock,
};
use crate::mem::{guest_size_of, ConstPtr, MutPtr, MutVoidPtr, SafeRead};
use crate::objc::classes::InitializationStatus;
use crate::objc::methods::Method;
use crate::Environment;
use std::any::TypeId;

pub(super) struct ThreadInitializer {
    mutex: MutPtr<pthread_mutex_t>,
    cond: MutPtr<pthread_cond_t>,
    tid: ThreadId,
    waiters: u32,
}

pub fn maybe_initialize_class(env: &mut Environment, receiver: id) {
    let Some(class_host_object) = env.objc.get_host_object(receiver) else {
        return;
    };
    let Some(class_info) = class_host_object
        .as_any()
        .downcast_ref::<super::ClassHostObject>()
    else {
        // Instances and fake/unimplemented classes do not need +initialize
        // here. Real instances have already initialized their class on alloc.
        return;
    };
    let (superclass, is_metaclass, mut is_initialized) = (
        class_info.superclass,
        class_info.is_metaclass,
        class_info.is_initialized,
    );

    if is_metaclass || is_initialized == InitializationStatus::Initialized {
        return;
    }

    // Initialize superclasses first. Re-read this class's state afterwards,
    // since initialization can re-enter the runtime.
    if !superclass.is_null() {
        maybe_initialize_class(env, superclass);
    }
    let Some(class_host_object) = env.objc.get_host_object(receiver) else {
        return;
    };
    let Some(class_info) = class_host_object
        .as_any()
        .downcast_ref::<super::ClassHostObject>()
    else {
        return;
    };
    is_initialized = class_info.is_initialized;

    if is_initialized == InitializationStatus::Initialized {
        return;
    }

    if is_initialized == InitializationStatus::Initializing {
        let Some(initializer) = env.objc.initializer_threads.get_mut(&receiver) else {
            log!("Missing initializer state for class {:?}", receiver);
            return;
        };

        // The initializing thread may recursively send messages to the class.
        // It must not be counted as a waiter.
        if initializer.tid == env.current_thread {
            return;
        }

        initializer.waiters = initializer.waiters.saturating_add(1);
        let (mutex, cond) = (initializer.mutex, initializer.cond);
        if pthread_mutex_lock(env, mutex) != 0 {
            if let Some(initializer) = env.objc.initializer_threads.get_mut(&receiver) {
                initializer.waiters = initializer.waiters.saturating_sub(1);
            }
            return;
        }

        let mut wait_succeeded = true;
        loop {
            let initialized = env
                .objc
                .get_host_object(receiver)
                .and_then(|object| object.as_any().downcast_ref::<super::ClassHostObject>())
                .map(|class| class.is_initialized == InitializationStatus::Initialized)
                .unwrap_or(false);
            if initialized {
                break;
            }
            if pthread_cond_wait(env, cond, mutex) != 0 {
                wait_succeeded = false;
                break;
            }
        }
        let _ = pthread_mutex_unlock(env, mutex);

        let mut should_cleanup = false;
        if let Some(initializer) = env.objc.initializer_threads.get_mut(&receiver) {
            initializer.waiters = initializer.waiters.saturating_sub(1);
            // On a wait error, leave cleanup to the initializing thread. It
            // owns the state and will remove it after +initialize completes.
            should_cleanup = wait_succeeded && initializer.waiters == 0;
        }
        if should_cleanup {
            pthread_cond_destroy(env, cond);
            pthread_mutex_destroy(env, mutex);
            env.objc.initializer_threads.remove(&receiver);
        }
    } else {
        log_dbg!(
            "Initializing {:?} on thread {}",
            env.objc.try_get_class_name(receiver),
            env.current_thread
        );

        // Reserve the bookkeeping entry before allocating guest synchronization
        // objects so a host allocation failure cannot leave the class marked
        // as initializing without a corresponding state record.
        if env.objc.initializer_threads.try_reserve(1).is_err() {
            log!("Could not reserve class initializer state for {:?}", receiver);
            return;
        }

        let mutex = env.mem.alloc(guest_size_of::<pthread_mutex_t>()).cast();
        if mutex.is_null() {
            return;
        }
        let cond = env.mem.alloc(guest_size_of::<pthread_cond_t>()).cast();
        if cond.is_null() {
            env.mem.free(mutex.cast());
            return;
        }

        if pthread_mutex_init(env, mutex, ConstPtr::null()) != 0 {
            env.mem.free(cond.cast());
            env.mem.free(mutex.cast());
            return;
        }
        if pthread_cond_init(env, cond, ConstPtr::null()) != 0 {
            pthread_mutex_destroy(env, mutex);
            env.mem.free(cond.cast());
            env.mem.free(mutex.cast());
            return;
        }

        let regs = *env.cpu.regs();
        env.objc.initializer_threads.insert(
            receiver,
            ThreadInitializer {
                mutex,
                cond,
                tid: env.current_thread,
                waiters: 0,
            },
        );

        let super::ClassHostObject { is_initialized, .. } = env.objc.borrow_mut(receiver);
        *is_initialized = InitializationStatus::Initializing;
        () = msg![env; receiver initialize];
        let super::ClassHostObject { is_initialized, .. } = env.objc.borrow_mut(receiver);
        *is_initialized = InitializationStatus::Initialized;
        env.cpu.regs_mut().copy_from_slice(&regs);
        log_dbg!(
            "Done initializing {:?} on thread {}",
            env.objc.try_get_class_name(receiver),
            env.current_thread
        );

        let waiter_count = env
            .objc
            .initializer_threads
            .get(&receiver)
            .map(|initializer| initializer.waiters)
            .unwrap_or(0);
        if waiter_count == 0 {
            pthread_cond_destroy(env, cond);
            pthread_mutex_destroy(env, mutex);
            env.objc.initializer_threads.remove(&receiver);
        } else if pthread_mutex_lock(env, mutex) == 0 {
            pthread_cond_broadcast(env, cond);
            pthread_mutex_unlock(env, mutex);
        }
    }
}

/// Lookup the implementation of a method for a given class.
/// This does not (and cannot) perform type checking!
/// The is_super arg skips the first class if set.
/// The receiver arg is purely for logging and can be set to nil if the lookup
/// did not originate from a message.
pub fn lookup_imp_for_class(
    env: &mut Environment,
    orig_class: Class,
    selector: SEL,
    receiver: id,
    is_super: bool,
) -> Option<IMP> {
    let mut class = orig_class;
    loop {
        if class == nil {
            if class == orig_class {
                panic!(
                    "Objective-C lookup started with nil class for selector {:?} (receiver {:?}).",
                    selector, receiver
                );
            }

            let class_host_object = env
                .objc
                .get_host_object(orig_class)
                .unwrap_or_else(|| panic!(
                    "Objective-C lookup ended for selector {:?}; original class {:?} has no registered host object.",
                    selector, orig_class
                ));
            let Some(class_info) = class_host_object
                .as_any()
                .downcast_ref::<super::ClassHostObject>()
            else {
                panic!(
                    "Objective-C lookup ended for selector {:?}; original class {:?} is not a registered class object.",
                    selector, orig_class
                );
            };
            let name = &class_info.name;
            let is_metaclass = class_info.is_metaclass;

            if receiver != nil {
                panic!(
                    "{} {:?} ({}class \"{}\", {:?}){} does not respond to selector \"{}\"!",
                    if is_metaclass { "Class" } else { "Object" },
                    receiver,
                    if is_metaclass { "meta" } else { "" },
                    name,
                    orig_class,
                    if is_super { "'s superclass" } else { "" },
                    selector.as_str(&env.mem),
                );
            } else {
                panic!(
                    "Instances of {}class \"{}\" ({:?}){} does not respond to selector \"{}\"!",
                    if is_metaclass { "meta" } else { "" },
                    name,
                    orig_class,
                    if is_super { "'s superclass" } else { "" },
                    selector.as_str(&env.mem),
                );
            }
        }

        let host_object = env
            .objc
            .get_host_object(class)
            .unwrap_or_else(|| panic!(
                "Objective-C lookup for selector {:?} encountered unregistered class {:?}                  in the superclass chain of {:?}.",
                selector, class, orig_class
            ));

        if let Some(class_info) = host_object.as_any().downcast_ref::<super::ClassHostObject>() {
            let superclass = class_info.superclass;
            let name = &class_info.name;

            // Skip method lookup on first iteration if this is the super-call
            // variant of objc_msgSend (look up the superclass first).
            if is_super && class == orig_class {
                class = superclass;
                continue;
            }

            if let Some(Method { imp, .. }) = class_info.methods.get(&selector) {
                log_dbg!("Found method on: {}", name);
                return Some(imp.clone());
            } else {
                class = superclass;
            }
        } else if let Some(unimplemented) =
            host_object.as_any().downcast_ref::<super::UnimplementedClass>()
        {
            panic!(
                "Class \"{}\" ({:?}) is unimplemented. Lookup to {} method \"{}\".",
                unimplemented.name,
                class,
                if unimplemented.is_metaclass { "class" } else { "instance" },
                selector.as_str(&env.mem),
            );
        } else if let Some(fake) = host_object.as_any().downcast_ref::<super::FakeClass>() {
            log!(
                "Lookup for faked class \"{}\" ({:?}) {} method \"{}\". Behaving as if message was sent to nil.",
                fake.name,
                class,
                if fake.is_metaclass { "class" } else { "instance" },
                selector.as_str(&env.mem),
            );
            return None;
        } else {
            panic!(
                "Objective-C lookup for selector {:?} encountered an unsupported host-object                  type at {:?} in the superclass chain of {:?} (receiver {:?}).",
                selector, class, orig_class, receiver
            );
        }
    }
}

/// The core implementation of `objc_msgSend`, the main function of Objective-C.
///
/// Note that while only two parameters (usually receiver and selector) are
/// defined by the wrappers over this function, a call to an `objc_msgSend`
/// variant may have additional arguments to be forwarded (or rather, left
/// untouched) by `objc_msgSend` when it tail-calls the method implementation it
/// looks up. This is invisible to the Rust type system; we're relying on
/// [crate::abi::CallFromGuest] here.
///
/// Similarly, the return value of `objc_msgSend` is whatever value is returned
/// by the method implementation. We are relying on CallFromGuest not
/// overwriting it.
#[allow(non_snake_case)]
fn objc_msgSend_inner(
    env: &mut Environment,
    receiver: id,
    selector: SEL,
    super2: Option<Class>,
    tolerate_type_mismatch: bool,
    skip_initialize: bool,
) {
    log_dbg!(
        "Dispatching {} for {:?}",
        selector.as_str(&env.mem),
        receiver
    );
    let message_type_info = env.objc.message_type_info.take();

    if receiver == nil {
        // https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/ObjectiveC/Chapters/ocObjectsClasses.html#//apple_ref/doc/uid/TP30001163-CH11-SW7
        log_dbg!("[nil {}]", selector.as_str(&env.mem));
        env.cpu.regs_mut()[0..2].fill(0);
        return;
    }

    let orig_class = super2.unwrap_or_else(|| ObjC::read_isa(receiver, &env.mem));
    assert!(orig_class != nil);
    if !skip_initialize {
        maybe_initialize_class(env, receiver);
    }

    // Traverse the chain of superclasses to find the method implementation.
    let Some(imp) = lookup_imp_for_class(env, orig_class, selector, receiver, super2.is_some())
    else {
        // This is a faked method, return nil.
        env.cpu.regs_mut()[0..2].fill(0);
        return;
    };

    match imp {
        IMP::Host(host_imp) => {
            // TODO: do type checks when calling GuestIMPs too.
            // That requires using Objective-C type strings,
            // rather than Rust types, and should probably
            // warn rather than panicking,
            // because apps might rely on type punning.
            if let Some((sent_type_id, sent_type_desc)) = message_type_info {
                let (expected_type_id, expected_type_desc) = host_imp.type_info();
                if sent_type_id != expected_type_id {
                    let msg = format!(
                        "\
Type mismatch when sending message {} to {:?}!
- Message has type: {:?} / {}
- Method expects type: {:?} / {}",
                        selector.as_str(&env.mem),
                        receiver,
                        sent_type_id,
                        sent_type_desc,
                        expected_type_id,
                        expected_type_desc
                    );
                    if tolerate_type_mismatch {
                        log!("Warning: {}", msg);
                    } else {
                        panic!("{}", msg);
                    }
                }
            }
            host_imp.call_from_guest(env)
        }
        // We can't create a new stack frame, because that would
        // interfere with pass-through of stack arguments.
        IMP::Guest(guest_imp) => guest_imp.call_without_pushing_stack_frame(env),
    }
}

/// Standard variant of `objc_msgSend`. See [objc_msgSend_inner].
#[allow(non_snake_case)]
pub(crate) fn objc_msgSend(env: &mut Environment, receiver: id, selector: SEL) {
    objc_msgSend_inner(
        env, receiver, selector, /* super2: */ None, /* tolerate_type_mismatch: */ false,
        /* skip_initialize: */ false,
    )
}

#[allow(non_snake_case)]
pub(crate) fn _touchHLE_objc_msgSend_tolerant(env: &mut Environment, receiver: id, selector: SEL) {
    objc_msgSend_inner(
        env, receiver, selector, /* super2: */ None, /* tolerate_type_mismatch: */ true,
        /* skip_initialize: */ false,
    )
}

/// Variant of `objc_msgSend` that does not trigger `+initialize`.
#[allow(non_snake_case)]
pub(crate) fn _touchHLE_objc_msgSend_no_initialize(
    env: &mut Environment,
    receiver: id,
    selector: SEL,
) {
    objc_msgSend_inner(
        env, receiver, selector, /* super2: */ None, /* tolerate_type_mismatch: */ false,
        /* skip_initialize: */ true,
    )
}

/// Variant of `objc_msgSend` for methods that return a struct via a pointer.
/// See [objc_msgSend_inner].
///
/// The first parameter here is the pointer for the struct return. This is an
/// ABI detail that is usually hidden and handled behind-the-scenes by
/// [crate::abi], but `objc_msgSend` is a special case because of the
/// pass-through behaviour. Of course, the pass-through only works if the [IMP]
/// also has the pointer parameter. The caller therefore has to pick the
/// appropriate `objc_msgSend` variant depending on the method it wants to call.
pub(super) fn objc_msgSend_stret(
    env: &mut Environment,
    _stret: MutVoidPtr,
    receiver: id,
    selector: SEL,
) {
    objc_msgSend_inner(
        env, receiver, selector, /* super2: */ None, /* tolerate_type_mismatch: */ false,
        /* skip_initialize: */ false,
    )
}

#[allow(non_snake_case)]
pub(crate) fn _touchHLE_objc_msgSend_stret_tolerant(
    env: &mut Environment,
    _stret: MutVoidPtr,
    receiver: id,
    selector: SEL,
) {
    objc_msgSend_inner(
        env, receiver, selector, /* super2: */ None, /* tolerate_type_mismatch: */ true,
        /* skip_initialize: */ false,
    )
}

#[repr(C, packed)]
/// A pointer to this struct replaces the normal receiver parameter for
/// `objc_msgSendSuper2` and [msg_send_super2].
pub struct objc_super {
    pub receiver: id,
    /// If this is used with `objc_msgSendSuper` (not implemented here, TODO),
    /// this is a pointer to the superclass to look up the method on.
    /// If this is used with `objc_msgSendSuper2`, this is a pointer to a class
    /// and the superclass will be looked up from it.
    pub class: Class,
}
unsafe impl SafeRead for objc_super {}
unsafe impl crate::mem::SafeWrite for objc_super {}

/// Variant of `objc_msgSend` for supercalls. See [objc_msgSend_inner].
///
/// This variant has a weird ABI because it needs to receive an additional piece
/// of information (a class pointer), but it can't actually take this as an
/// extra parameter, because that would take one of the argument slots reserved
/// for arguments passed onto the method implementation. Hence the [objc_super]
/// pointer in place of the normal [id].
#[allow(non_snake_case)]
pub(super) fn objc_msgSendSuper2(
    env: &mut Environment,
    super_ptr: ConstPtr<objc_super>,
    selector: SEL,
) {
    let Some(objc_super { receiver, class }) = env.mem.try_read(super_ptr) else {
        log!(
            "objc_msgSendSuper2: invalid objc_super pointer {:?}; skipping dispatch",
            super_ptr
        );
        env.cpu.regs_mut()[0..2].fill(0);
        return;
    };

    // Rewrite first argument to match the normal non-stret ABI.
    crate::abi::write_next_arg(&mut 0, env.cpu.regs_mut(), &mut env.mem, receiver);

    objc_msgSend_inner(
        env,
        receiver,
        selector,
        /* super2: */ Some(class),
        /* tolerate_type_mismatch: */ false,
        /* skip_initialize: */ false,
    )
}

/// Structure-return variant of objc_msgSendSuper2. The hidden result pointer
/// occupies r0, so the receiver must replace the super pointer in r1 while
/// preserving the result pointer for the guest IMP.
#[allow(non_snake_case)]
pub(super) fn objc_msgSendSuper2_stret(
    env: &mut Environment,
    _stret: MutVoidPtr,
    super_ptr: ConstPtr<objc_super>,
    selector: SEL,
) {
    let Some(objc_super { receiver, class }) = env.mem.try_read(super_ptr) else {
        log!(
            "objc_msgSendSuper2_stret: invalid objc_super pointer {:?}; skipping dispatch",
            super_ptr
        );
        return;
    };

    // Preserve r0 (the structure-result pointer); rewrite the super pointer
    // in r1 to the receiver expected by the method implementation.
    let mut reg_offset = 1;
    crate::abi::write_next_arg(
        &mut reg_offset,
        env.cpu.regs_mut(),
        &mut env.mem,
        receiver,
    );

    objc_msgSend_inner(
        env,
        receiver,
        selector,
        /* super2: */ Some(class),
        /* tolerate_type_mismatch: */ false,
        /* skip_initialize: */ false,
    )
}

/// Trait that assists with type-checking of [msg_send]'s arguments.
///
/// - Statically constrains the types of [msg_send]'s arguments so that the
///   first two are always [id] and [SEL].
/// - Provides the type ID to enable dynamic type checking of subsequent
///   arguments and the return type.
///
/// See `impl_HostIMP` for implementations. See also [MsgSendSuperSignature].
pub trait MsgSendSignature: 'static {
    /// Get the [TypeId] and a human-readable description for this signature.
    fn type_info() -> (TypeId, &'static str) {
        #[cfg(debug_assertions)]
        let type_name = std::any::type_name::<Self>();
        // Avoid wasting space on type names in release builds. At the time of
        // writing this saves about 36KB.
        #[cfg(not(debug_assertions))]
        let type_name = "[description unavailable in release builds]";
        (TypeId::of::<Self>(), type_name)
    }
}

/// Wrapper around [objc_msgSend] which, together with [msg], makes it easy to
/// send messages in host code. Warning: all types are inferred from the
/// call-site and they may not be checked, so be very sure you get them correct!
pub fn msg_send<R, P>(env: &mut Environment, args: P) -> R
where
    fn(&mut Environment, id, SEL): CallFromHost<R, P>,
    fn(&mut Environment, MutVoidPtr, id, SEL): CallFromHost<R, P>,
    (R, P): MsgSendSignature,
    R: GuestRet,
{
    // Provide type info for dynamic type checking.
    env.objc.message_type_info = Some(<(R, P) as MsgSendSignature>::type_info());
    if R::SIZE_IN_MEM.is_some() {
        (objc_msgSend_stret as fn(&mut Environment, MutVoidPtr, id, SEL)).call_from_host(env, args)
    } else {
        (objc_msgSend as fn(&mut Environment, id, SEL)).call_from_host(env, args)
    }
}

pub fn msg_send_no_type_checking<R, P>(env: &mut Environment, args: P) -> R
where
    fn(&mut Environment, id, SEL): CallFromHost<R, P>,
    fn(&mut Environment, MutVoidPtr, id, SEL): CallFromHost<R, P>,
    (R, P): MsgSendSignature,
    R: GuestRet,
{
    if R::SIZE_IN_MEM.is_some() {
        (_touchHLE_objc_msgSend_stret_tolerant as fn(&mut Environment, MutVoidPtr, id, SEL))
            .call_from_host(env, args)
    } else {
        (_touchHLE_objc_msgSend_tolerant as fn(&mut Environment, id, SEL)).call_from_host(env, args)
    }
}

/// Variant of [msg_send] which does not trigger `+initialize` on the receiver.
///
/// This is meant for sending `+load`: the Objective-C runtime guarantees that
/// `+load` runs before `+initialize`, so it must not go through the normal
/// [msg_send] path (which would call `maybe_initialize_class` first).
pub fn msg_send_no_initialize<R, P>(env: &mut Environment, args: P) -> R
where
    fn(&mut Environment, id, SEL): CallFromHost<R, P>,
    (R, P): MsgSendSignature,
    R: GuestRet,
{
    assert!(
        R::SIZE_IN_MEM.is_none(),
        "msg_send_no_initialize does not support struct returns"
    );
    // Provide type info for dynamic type checking.
    env.objc.message_type_info = Some(<(R, P) as MsgSendSignature>::type_info());
    (_touchHLE_objc_msgSend_no_initialize as fn(&mut Environment, id, SEL))
        .call_from_host(env, args)
}

/// Counterpart of [MsgSendSignature] for [msg_send_super2].
pub trait MsgSendSuperSignature: 'static {
    /// Signature with the [objc_super] pointer replaced by [id].
    type WithoutSuper: MsgSendSignature;
}

/// [msg_send] but for super-calls (calls [objc_msgSendSuper2]). You probably
/// want to use [msg_super] rather than calling this directly.
pub fn msg_send_super2<R, P>(env: &mut Environment, args: P) -> R
where
    fn(&mut Environment, ConstPtr<objc_super>, SEL): CallFromHost<R, P>,
    fn(&mut Environment, MutVoidPtr, ConstPtr<objc_super>, SEL): CallFromHost<R, P>,
    (R, P): MsgSendSuperSignature,
    R: GuestRet,
{
    // Provide type info for dynamic type checking.
    env.objc.message_type_info = Some(<(R, P) as MsgSendSuperSignature>::WithoutSuper::type_info());
    if R::SIZE_IN_MEM.is_some() {
        (objc_msgSendSuper2_stret
            as fn(&mut Environment, MutVoidPtr, ConstPtr<objc_super>, SEL))
            .call_from_host(env, args)
    } else {
        (objc_msgSendSuper2 as fn(&mut Environment, ConstPtr<objc_super>, SEL))
            .call_from_host(env, args)
    }
}

/// Macro for sending a message which imitates the Objective-C messaging syntax.
/// See [msg_send] for the underlying implementation. Warning: all types are
/// inferred from the call-site and they may not be checked, so be very sure you
/// get them correct!
///
/// ```ignore
/// msg![env; foo setBar:bar withQux:qux];
/// ```
///
/// desugars to:
///
/// ```ignore
/// {
///     let sel = env.objc.lookup_selector("setFoo:withBar").unwrap();
///     msg_send(env, (foo, sel, bar, qux))
/// }
/// ```
///
/// Note that argument values that aren't a bare single identifier like `foo`
/// need to be bracketed.
///
/// See also [msg_class], if you want to send a message to a class.
#[macro_export]
macro_rules! msg {
    [$env:expr; $receiver:tt $name:ident $(: $arg1:tt $($($namen:ident)?: $argn:tt)*)?] => {
        {
            let sel = $crate::objc::selector!($($arg1;)? $name $($(, $($namen)?)*)?);
            let sel = $env.objc.lookup_selector(sel)
                .expect("Unknown selector");
            let args = ($receiver, sel, $($arg1, $($argn),*)?);
            $crate::objc::msg_send($env, args)
        }
    }
}
pub use crate::msg; // #[macro_export] is weird...

/// Variant of [msg] for super-calls.
///
/// Unlike the other variants, this macro can only be used within
/// [crate::objc::objc_classes], because it relies on that macro defining a
/// constant containing the name of the current class.
///
/// ```ignore
/// msg_super![env; this init]
/// ```
///
/// desugars to something like this, if the current class is `SomeClass`:
///
/// ```ignore
/// {
///     let super_arg_ptr = push_to_stack(env, objc_super {
///         receiver: this,
///         class: env.objc.get_known_class("SomeClass", &mut env.mem),
///     });
///     let sel = env.objc.lookup_selector("init").unwrap();
///     let res = msg_send_super2(env, (super_arg_ptr, sel));
///     pop_from_stack::<objc_super>(env);
///     res
/// }
/// ```
#[macro_export]
macro_rules! msg_super {
    [$env:expr; $receiver:tt $name:ident $(: $arg1:tt $($($namen:ident)?: $argn:tt)*)?] => {
        {
            let class = $env.objc.get_known_class(
                _OBJC_CURRENT_CLASS,
                &mut $env.mem
            );
            let sel = $crate::objc::selector!($($arg1;)? $name $($(, $($namen)?)*)?);
            let sel = $env.objc.lookup_selector(sel)
                .expect("Unknown selector");

            let sp = &mut $env.cpu.regs_mut()[$crate::cpu::Cpu::SP];
            let old_sp = *sp;
            *sp -= $crate::mem::guest_size_of::<$crate::objc::objc_super>();
            let super_ptr = $crate::mem::Ptr::from_bits(*sp);
            $env.mem.write(super_ptr, $crate::objc::objc_super {
                receiver: $receiver,
                class,
            });

            let args = (super_ptr.cast_const(), sel, $($arg1, $($argn),*)?);
            let res = $crate::objc::msg_send_super2($env, args);

            $env.cpu.regs_mut()[$crate::cpu::Cpu::SP] = old_sp;

            res
        }
    }
}
pub use crate::msg_super; // #[macro_export] is weird...

/// Variant of [msg] for sending a message to a named class. Useful for calling
/// class methods, especially `new`.
///
/// ```ignore
/// msg_class![env; SomeClass alloc]
/// ```
///
/// desugars to:
///
/// ```ignore
/// msg![env; (env.objc.get_known_class("SomeClass", &mut env.mem)) alloc]
/// ```
#[macro_export]
macro_rules! msg_class {
    [$env:expr; $receiver_class:ident $name:ident $(: $arg1:tt $($($namen:ident)?: $argn:tt)*)?] => {
        {
            let class = $env.objc.get_known_class(
                stringify!($receiver_class),
                &mut $env.mem
            );
            $crate::objc::msg![$env; class $name $(: $arg1 $($($namen)?: $argn)*)?]
        }
    }
}
pub use crate::msg_class; // #[macro_export] is weird...

/// Shorthand for `let _: id = msg![env; object retain];`
pub fn retain(env: &mut Environment, object: id) -> id {
    if object == nil {
        // fast path
        return nil;
    }
    msg![env; object retain]
}

/// Shorthand for `() = msg![env; object release];`
pub fn release(env: &mut Environment, object: id) {
    if object == nil {
        // fast path
        return;
    }
    msg![env; object release]
}

/// Shorthand for `let _: id = msg![env; object autorelease];`
pub fn autorelease(env: &mut Environment, object: id) -> id {
    if object == nil {
        // fast path
        return nil;
    }
    msg![env; object autorelease]
}
