/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! OpenAL.
//!
//! This is a thin layer on top of OpenAL Soft, see [crate::audio::openal].
//!
//! Resources:
//! - [OpenAL 1.1 specification](https://www.openal.org/documentation/openal-1.1-specification.pdf)
//! - Apple's [Technical Note TN2199: OpenAL FAQ for iPhone OS](https://web.archive.org/web/20090826202158/http://developer.apple.com/iPhone/library/technotes/tn2008/tn2199.html) (also available [here](https://developer.apple.com/library/archive/technotes/tn2199/_index.html))

use crate::audio::openal as al;
use crate::audio::openal::al_types::*;
use crate::audio::openal::alc_types::*;
use crate::audio::openal::{
    OpenAL, OpenALContext, ALC_DEVICE_SPECIFIER, ALC_FREQUENCY, ALC_MONO_SOURCES, ALC_REFRESH,
    ALC_STEREO_SOURCES, ALC_SYNC, AL_EXTENSIONS, AL_RENDERER, AL_VENDOR, AL_VERSION,
};
use crate::dyld::{export_c_func, FunctionExports, HostDylib};
use crate::libc::string::strcmp;
use crate::mem::{ConstPtr, ConstVoidPtr, GuestUSize, Mem, MutPtr, MutVoidPtr, Ptr, SafeRead, SafeWrite};
use crate::Environment;
use std::collections::{HashMap, HashSet};
use std::ffi::{CStr, CString};

pub const DYLIB: HostDylib = HostDylib {
    path: "/System/Library/Frameworks/OpenAL.framework/OpenAL",
    aliases: &[],
    class_exports: &[],
    constant_exports: &[],
    function_exports: &[FUNCTIONS],
};

#[derive(Default)]
pub struct State {
    devices: HashMap<MutPtr<GuestALCdevice>, *mut ALCdevice>,
    contexts: HashMap<MutPtr<GuestALCcontext>, OpenALContext>,
    strings_cache: HashMap<ALenum, ConstPtr<u8>>,
    current_ctx: MutPtr<GuestALCcontext>,
    warned_invalid_contexts: HashSet<MutPtr<GuestALCcontext>>,
    warned_invalid_devices: HashSet<MutPtr<GuestALCdevice>>,
    warned_null_device: bool,
    warned_mixer_rate: bool,
    warned_mixer_get_rate: bool,
    warned_mixer_output_rate_proc: bool,
    warned_invalid_host_devices: HashSet<*mut ALCdevice>,
}
impl State {
    fn get(env: &mut Environment) -> &mut Self {
        &mut env.framework_state.openal
    }

    fn try_make_current(env: &mut Environment) -> Option<OpenAL<'_>> {
        let state = &mut env.framework_state.openal;
        state
            .contexts
            .get_mut(&state.current_ctx)
            .map(|ctx| ctx.make_current(&mut env.openal_manager))
    }
}

/// Copy a guest array into aligned, host-owned storage before calling OpenAL.
fn read_guest_array<T: SafeRead, const MUT: bool>(
    mem: &Mem,
    ptr: Ptr<T, MUT>,
    count: GuestUSize,
) -> Vec<T> {
    let count = count as usize;
    let byte_count = count.checked_mul(std::mem::size_of::<T>()).unwrap();
    assert!(std::mem::size_of::<T>() != 0);
    let mut values = Vec::<T>::with_capacity(count);
    let output = unsafe {
        std::slice::from_raw_parts_mut(values.as_mut_ptr().cast::<u8>(), byte_count)
    };
    mem.copy_from_guest(ConstVoidPtr::from_bits(ptr.to_bits()), output).unwrap();
    unsafe { values.set_len(count) };
    values
}

/// Copy an OpenAL output array back into guest memory after the host call.
fn write_guest_array<T: SafeWrite>(
    mem: &mut Mem,
    ptr: MutPtr<T>,
    values: &[T],
) {
    let byte_count = values
        .len()
        .checked_mul(std::mem::size_of::<T>())
        .unwrap();
    assert!(std::mem::size_of::<T>() != 0);
    let input = unsafe {
        std::slice::from_raw_parts(values.as_ptr().cast::<u8>(), byte_count)
    };
    mem.copy_to_guest(ptr.cast(), input).unwrap();
}

fn listener_value_count(param: ALenum) -> GuestUSize {
    match param {
        al::AL_ORIENTATION => 6,
        al::AL_POSITION | al::AL_VELOCITY => 3,
        _ => 1,
    }
}

fn source_value_count(param: ALenum) -> GuestUSize {
    match param {
        al::AL_POSITION | al::AL_VELOCITY | al::AL_DIRECTION => 3,
        _ => 1,
    }
}

/// Opaque type in guest memory standing in for [ALCdevice] in host memory.
struct GuestALCdevice {
    _filler: u8,
}
unsafe impl SafeWrite for GuestALCdevice {}
/// Opaque type in guest memory standing in for [ALCcontext] in host memory.
struct GuestALCcontext {
    _filler: u8,
}
unsafe impl SafeWrite for GuestALCcontext {}

macro_rules! try_get_context {
    ($env: ident, $name: ident) => {
        let state = &mut $env.framework_state.openal;
        let ctx_ptr = state.current_ctx;
        let Some($name) = state
            .contexts
            .get_mut(&ctx_ptr)
            .map(|ctx| ctx.make_current(&mut $env.openal_manager))
        else {
            let state = State::get($env);
            if state.warned_invalid_contexts.insert(ctx_ptr) {
                log!(
                    "Attempted to get context but currently active context {:?} is invalid, skipping!",
                    ctx_ptr
                );
            }
            // TODO: set error
            return;
        };
    };
    ($env: ident, $name: ident, $rval: expr) => {
        let state = &mut $env.framework_state.openal;
        let ctx_ptr = state.current_ctx;
        let Some($name) = state
            .contexts
            .get_mut(&ctx_ptr)
            .map(|ctx| ctx.make_current(&mut $env.openal_manager))
        else {
            let state = State::get($env);
            if state.warned_invalid_contexts.insert(ctx_ptr) {
                log!(
                    "Attempted to get context but currently active context {:?} is invalid, skipping!",
                    ctx_ptr
                );
            }
            // TODO: set error
            return $rval;
        };
    };
}

// === alc.h ===

fn alcOpenDevice(env: &mut Environment, devicename: ConstPtr<u8>) -> MutPtr<GuestALCdevice> {
    if !devicename.is_null() {
        // If device name name is not null, we check if it's the one which was
        // obtained from a call to alcGetString(NULL, ALC_DEVICE_SPECIFIER).
        // And if not, we return NULL.

        let d_name = alcGetString(env, Ptr::null(), ALC_DEVICE_SPECIFIER);
        if strcmp(env, d_name, devicename) != 0 {
            log!(
                "Unsupported device name {:?}, supported is {:?}. Returning NULL",
                env.mem.cstr_at_utf8_owned(devicename),
                env.mem.cstr_at_utf8_owned(d_name)
            );
            env.mem.free(d_name.cast_mut().cast());
            return Ptr::null();
        }
        env.mem.free(d_name.cast_mut().cast());
    }

    let res = unsafe { al::alcOpenDevice(std::ptr::null()) };
    if res.is_null() {
        log_dbg!("alcOpenDevice(NULL) returned NULL");
        return Ptr::null();
    }

    let guest_res = env.mem.alloc_and_write(GuestALCdevice { _filler: 0 });
    let state = State::get(env);
    state.devices.insert(guest_res, res);
    state.warned_invalid_devices.remove(&guest_res);
    // Remove from host-side device warnings as host pointer is reused.
    state.warned_invalid_host_devices.remove(&res);
    log_dbg!("alcOpenDevice(NULL) => {:?} (host: {:?})", guest_res, res,);
    guest_res
}
fn alcCloseDevice(env: &mut Environment, device: MutPtr<GuestALCdevice>) -> bool {
    if device.is_null() {
        let state = State::get(env);
        if !state.warned_null_device {
            log!("alcCloseDevice() is called with NULL device, ignoring");
            state.warned_null_device = true;
        }
        return false;
    }
    let Some(host_device) = State::get(env).devices.remove(&device) else {
        if State::get(env).warned_invalid_devices.insert(device) {
            log!(
                "alcCloseDevice({:?}) called for unknown/already-closed device, ignoring",
                device
            );
        }
        return false;
    };
    env.mem.free(device.cast());
    let res = unsafe { al::alcCloseDevice(host_device) };
    log_dbg!("alcCloseDevice({:?}) => {:?}", device, res,);
    res != al::ALC_FALSE
}

fn alcGetError(env: &mut Environment, device: MutPtr<GuestALCdevice>) -> i32 {
    let Some(&host_device) = State::get(env).devices.get(&device) else {
        if State::get(env).warned_invalid_devices.insert(device) {
            log!(
                "alcGetError({:?}): unknown guest device, returning ALC_INVALID_DEVICE",
                device
            );
        }
        return al::ALC_INVALID_DEVICE;
    };

    let res = unsafe { al::alcGetError(host_device) };
    log_dbg!("alcGetError({:?}) => {:#x}", host_device, res);
    res
}

fn alcGetString(
    env: &mut Environment,
    device: MutPtr<GuestALCdevice>,
    param: ALenum,
) -> ConstPtr<u8> {
    assert!(device.is_null());

    let res = unsafe { al::alcGetString(std::ptr::null_mut(), param) };
    let s = unsafe { CStr::from_ptr(res) };
    log_dbg!("alcGetString({:?}) => {:?}", param, s);
    log!("TODO: alcGetString({}) leaks memory", param);
    env.mem.alloc_and_write_cstr(s.to_bytes()).cast_const()
}

const STANDARD_CONTEXT_ATTRIBUTES: [ALCint; 5] = [
    ALC_FREQUENCY,
    ALC_REFRESH,
    ALC_SYNC,
    ALC_MONO_SOURCES,
    ALC_STEREO_SOURCES,
];

fn alcCreateContext(
    env: &mut Environment,
    device: MutPtr<GuestALCdevice>,
    attr_list: ConstPtr<i32>,
) -> MutPtr<GuestALCcontext> {
    let mut attr_list_storage = Vec::<ALCint>::new();
    let attr_list_ptr: *const ALCint = if attr_list.is_null() {
        std::ptr::null()
    } else {
        let mut ptr: MutPtr<i32> = attr_list.cast_mut();
        // attribute list is NULL terminated
        while env.mem.read(ptr) != 0 {
            let attr = env.mem.read(ptr);
            log_dbg!(
                "alcCreateContext attribute {:#x} => {}",
                attr,
                env.mem.read(ptr + 1)
            );
            if !STANDARD_CONTEXT_ATTRIBUTES.contains(&attr) {
                // TODO: strip the attribute instead of passing through?
                log!(
                    "Warning: alcCreateContext requested non-standard attribute: {:#x} => {}",
                    attr,
                    env.mem.read(ptr + 1)
                );
            }
            ptr += 2;
        }

        // Include the terminating zero in the host-owned list.
        let list_size = Ptr::to_bits(ptr) - Ptr::to_bits(attr_list);
        let count = (list_size / std::mem::size_of::<ALCint>() as GuestUSize + 1) as usize;
        attr_list_storage.resize(count, 0);
        let copy_size = list_size as usize;
        let attr_bytes = unsafe {
            std::slice::from_raw_parts_mut(
                attr_list_storage.as_mut_ptr().cast::<u8>(),
                copy_size,
            )
        };
        env.mem.copy_from_guest(attr_list.cast(), attr_bytes).unwrap();
        attr_list_storage.as_ptr()
    };

    let state = State::get(env);
    let Some(&host_device) = state.devices.get(&device) else {
        if state.warned_invalid_devices.insert(device) {
            log!(
                "alcCreateContext({:?}, (...)): unknown guest device, returning NULL",
                device
            );
        }
        return Ptr::null();
    };

    let res = unsafe {
        OpenALContext::new_with_device_and_attrlist(
            env.openal_manager.as_mut(),
            host_device,
            attr_list_ptr,
        )
    };
    let Ok(ctx) = res else {
        log_dbg!("alcCreateContext({:?}, (...)) returned NULL", device);
        return Ptr::null();
    };

    let guest_res = env.mem.alloc_and_write(GuestALCcontext { _filler: 0 });

    log_dbg!(
        "alcCreateContext({:?}, NULL) => {:?} (host: {:?})",
        device,
        guest_res,
        ctx,
    );

    let state = State::get(env);
    state.contexts.insert(guest_res, ctx);
    state.warned_invalid_contexts.remove(&guest_res);
    guest_res
}

fn alcDestroyContext(env: &mut Environment, context: MutPtr<GuestALCcontext>) {
    if context.is_null() {
        log_dbg!("alcDestroyContext() is called with NULL context, ignoring");
        return;
    }

    let state = State::get(env);

    if state.current_ctx == context {
        state.current_ctx = Ptr::null();
    }

    let Some(_host_context) = state.contexts.remove(&context) else {
        // Don’t crash on shutdown / double-destroy.
        if state.warned_invalid_contexts.insert(context) {
            log!(
                "alcDestroyContext({:?}) called for unknown/already-destroyed context, ignoring",
                context
            );
        }

        return;
    };

    env.mem.free(context.cast());
    log!("alcDestroyContext({:?})", context);
}

fn alcProcessContext(env: &mut Environment, context: MutPtr<GuestALCcontext>) {
    if context.is_null() {
        log_dbg!("alcProcessContext() is called with NULL context, ignoring");
        return;
    }
    let state = State::get(env);
    let Some(host_context) = state.contexts.get_mut(&context) else {
        if state.warned_invalid_contexts.insert(context) {
            log!(
                "alcProcessContext({:?}): unknown guest context, ignoring",
                context
            );
        }
        return;
    };
    host_context.ProcessContext()
}
fn alcSuspendContext(env: &mut Environment, context: MutPtr<GuestALCcontext>) {
    if context.is_null() {
        log_dbg!("alcSuspendContext() is called with NULL context, ignoring");
        return;
    }
    let state = State::get(env);
    let Some(host_context) = state.contexts.get_mut(&context) else {
        if state.warned_invalid_contexts.insert(context) {
            log!(
                "alcSuspendContext({:?}): unknown guest context, ignoring",
                context
            );
        }
        return;
    };
    host_context.SuspendContext()
}

fn alcMakeContextCurrent(env: &mut Environment, context: MutPtr<GuestALCcontext>) -> bool {
    let res = if context.is_null() || State::get(env).contexts.contains_key(&context) {
        State::get(env).current_ctx = context;
        true
    } else {
        false
    };
    log_dbg!("alcMakeContextCurrent({:?}) => {}", context, res);
    res
}

fn alcGetCurrentContext(env: &mut Environment) -> MutPtr<GuestALCcontext> {
    State::get(env).current_ctx
}

fn alcGetContextsDevice(
    env: &mut Environment,
    context: MutPtr<GuestALCcontext>,
) -> MutPtr<GuestALCdevice> {
    if context.is_null() {
        log_dbg!("alcGetContextsDevice() is called with NULL context, ignoring");
        return Ptr::null();
    }

    let state = State::get(env);

    let Some(host_context) = state.contexts.get(&context) else {
        if state.warned_invalid_contexts.insert(context) {
            log!(
                "alcGetContextsDevice(): unknown guest context {:?}, returning NULL",
                context
            );
        }
        return Ptr::null();
    };

    let host_device = host_context.GetContextsDevice();

    if host_device.is_null() {
        log_dbg!("alcGetContextsDevice(): host device is NULL, ignoring");
        return Ptr::null();
    }

    let Some((&guest_device, _)) = state
        .devices
        .iter()
        .find(|(_guest, &host)| host == host_device)
    else {
        if state.warned_invalid_host_devices.insert(host_device) {
            log!(
                "alcGetContextsDevice(): host device {:?} not found in mapping (shutdown race?), returning NULL",
                host_device
            );
        }
        return Ptr::null();
    };

    guest_device
}

fn alcGetProcAddress(
    env: &mut Environment,
    _device: ConstPtr<GuestALCdevice>,
    func_name: ConstPtr<u8>,
) -> MutVoidPtr {
    let Some(func_name) = env.mem.try_cstr_at_utf8_owned(func_name) else {
        log!("Warning: alcGetProcAddress() received an invalid guest function name, returning NULL");
        return Ptr::null();
    };
    let mangled_func_name = format!("_{}", func_name);
    if !mangled_func_name.starts_with("_al") {
        log!("Warning: alcGetProcAddress() received an invalid OpenAL function name, returning NULL");
        return Ptr::null();
    }

    if let Ok(ptr) = env
        .dyld
        .create_proc_address(&mut env.mem, &mut env.cpu, &mangled_func_name)
    {
        Ptr::from_bits(ptr.addr_with_thumb_bit())
    } else {
        if mangled_func_name == "_alcMacOSMixerOutputRate" {
            let state = State::get(env);
            if !state.warned_mixer_output_rate_proc {
                log!("Tolerating nonexistent alcMacOSMixerOutputRate() func in alcGetProcAddress(), returning NULL.");
                state.warned_mixer_output_rate_proc = true;
            }
            return Ptr::null();
        }
        log!("Warning: requested OpenAL procedure {} is not implemented; returning NULL", mangled_func_name);
        Ptr::null()
    }
}

// TODO: more functions

// === al.h ===

fn alGetError(env: &mut Environment) -> i32 {
    // Super Monkey Ball and other apps try to use this function (rather than
    // alcGetError) to figure out whether opening the device succeeded. This
    // is not correct and seems to be a bug. Presumably iPhone OS doesn't mind
    // this, but OpenAL Soft returns an error in this case, and the game skips
    // the rest of its audio initialization.
    // Some other apps will try to call this on a context that is deleted
    // (typically from another thread), so we need to silently be ok with this.
    try_get_context!(env, context, al::AL_NO_ERROR);
    let res = unsafe { context.GetError() };
    log_dbg!("alGetError() => {:#x}", res);
    res
}

fn alDistanceModel(env: &mut Environment, value: ALenum) {
    try_get_context!(env, context);
    unsafe { context.DistanceModel(value) };
}

fn alGetEnumValue(env: &mut Environment, enumName: ConstPtr<u8>) -> ALenum {
    let s = env.mem.cstr_at_utf8_owned(enumName).unwrap();
    let ss = CString::new(s.as_bytes()).unwrap();

    let res = unsafe { OpenALContext::GetEnumValue(ss.as_ptr()) };
    log_dbg!("alGetEnumValue({:?}) => {:?}", s, res);
    res
}

fn alIsBuffer(env: &mut Environment, buffer: ALuint) -> ALboolean {
    try_get_context!(env, context, 0);
    unsafe { context.IsBuffer(buffer) }
}

fn alGetBufferi(env: &mut Environment, buffer: ALuint, param: ALenum, value: MutPtr<ALint>) {
    let mut host_value = 0 as ALint;
    try_get_context!(env, context);
    unsafe { context.GetBufferi(buffer, param, &mut host_value) };
    env.mem.write(value, host_value);
}

fn alIsSource(env: &mut Environment, source: ALuint) -> ALboolean {
    try_get_context!(env, context, 0);
    unsafe { context.IsSource(source) }
}

fn alIsExtensionPresent(env: &mut Environment, ext_name: ConstPtr<u8>) -> ALboolean {
    try_get_context!(env, context, 0);
    let s = env.mem.cstr_at_utf8_owned(ext_name).unwrap();
    let ss = CString::new(s.as_bytes()).unwrap();
    unsafe { context.IsExtensionPresent(ss.as_ptr()) }
}

fn alEnable(env: &mut Environment, capability: ALenum) {
    try_get_context!(env, context);
    unsafe { context.Enable(capability) };
}

fn alGetString(env: &mut Environment, param: ALenum) -> ConstPtr<u8> {
    let res = if let Some(&str) = env.framework_state.openal.strings_cache.get(&param) {
        str
    } else {
        // Those values are extracted from the iPhone 3GS, iOS 4.0.1
        // (same values were seen on the iPhone Simulator)
        let s: &[u8] = match param {
            AL_VENDOR => b"Apple Inc.",
            AL_VERSION => b"1.1",
            AL_RENDERER => b"Software",
            AL_EXTENSIONS => b"AL_EXT_OFFSET AL_EXT_LINEAR_DISTANCE AL_EXT_EXPONENT_DISTANCE AL_EXT_STATIC_BUFFER",
            _ => unreachable!()
        };
        let new_str = env.mem.alloc_and_write_cstr(s).cast_const();
        env.framework_state
            .openal
            .strings_cache
            .insert(param, new_str);
        new_str
    };
    log_dbg!(
        "alGetString({}) => '{:?}'",
        param,
        env.mem.cstr_at_utf8_owned(res)
    );
    res
}

fn alListenerf(env: &mut Environment, param: ALenum, value: ALfloat) {
    try_get_context!(env, context);
    unsafe { context.Listenerf(param, value) };
}
fn alListenerfv(env: &mut Environment, param: ALenum, values: ConstPtr<ALfloat>) {
    // Listener vectors can contain up to six values (orientation).
    let values = read_guest_array(&env.mem, values, listener_value_count(param));
    try_get_context!(env, context);
    unsafe { context.Listenerfv(param, values.as_ptr()) };
}
fn alListener3f(
    env: &mut Environment,

    param: ALenum,
    value1: ALfloat,
    value2: ALfloat,
    value3: ALfloat,
) {
    try_get_context!(env, context);
    unsafe { context.Listener3f(param, value1, value2, value3) };
}
fn alListeneri(env: &mut Environment, param: ALenum, value: ALint) {
    try_get_context!(env, context);
    unsafe { context.Listeneri(param, value) };
}
fn alListener3i(env: &mut Environment, param: ALenum, value1: ALint, value2: ALint, value3: ALint) {
    try_get_context!(env, context);
    unsafe { context.Listener3i(param, value1, value2, value3) };
}
fn alListeneriv(env: &mut Environment, param: ALenum, values: ConstPtr<ALint>) {
    let values = read_guest_array(&env.mem, values, listener_value_count(param));
    try_get_context!(env, context);
    unsafe { context.Listeneriv(param, values.as_ptr()) };
}

fn alGetListenerf(env: &mut Environment, param: ALenum, value: MutPtr<ALfloat>) {
    let mut host_value = 0 as ALfloat;
    try_get_context!(env, context);
    unsafe { context.GetListenerf(param, &mut host_value) };
    env.mem.write(value, host_value);
}
fn alGetListener3f(
    env: &mut Environment,

    param: ALenum,
    value1: MutPtr<ALfloat>,
    value2: MutPtr<ALfloat>,
    value3: MutPtr<ALfloat>,
) {
    try_get_context!(env, context);
    let mut values = [0.0; 3];
    unsafe { context.GetListener3f(param, &mut values[0], &mut values[1], &mut values[2]) };
    env.mem.write(value1, values[0]);
    env.mem.write(value2, values[1]);
    env.mem.write(value3, values[2]);
}
fn alGetListenerfv(env: &mut Environment, param: ALenum, values: MutPtr<ALfloat>) {
    let mut host_values = vec![0 as ALfloat; listener_value_count(param) as usize];
    try_get_context!(env, context);
    unsafe { context.GetListenerfv(param, host_values.as_mut_ptr()) };
    write_guest_array(&mut env.mem, values, &host_values);
}
fn alGetListeneri(env: &mut Environment, param: ALenum, value: MutPtr<ALint>) {
    let mut host_value = 0 as ALint;
    try_get_context!(env, context);
    unsafe { context.GetListeneri(param, &mut host_value) };
    env.mem.write(value, host_value);
}
fn alGetListener3i(
    env: &mut Environment,

    param: ALenum,
    value1: MutPtr<ALint>,
    value2: MutPtr<ALint>,
    value3: MutPtr<ALint>,
) {
    let mut values = [0; 3];
    try_get_context!(env, context);
    unsafe { context.GetListener3i(param, &mut values[0], &mut values[1], &mut values[2]) };
    env.mem.write(value1, values[0]);
    env.mem.write(value2, values[1]);
    env.mem.write(value3, values[2]);
}
fn alGetListeneriv(env: &mut Environment, param: ALenum, values: MutPtr<ALint>) {
    let mut host_values = vec![0 as ALint; listener_value_count(param) as usize];
    try_get_context!(env, context);
    unsafe { context.GetListeneriv(param, host_values.as_mut_ptr()) };
    write_guest_array(&mut env.mem, values, &host_values);
}

fn alGenSources(env: &mut Environment, n: ALsizei, sources: MutPtr<ALuint>) {
    let n_usize: GuestUSize = n.try_into().unwrap();
    let mut host_sources = vec![0 as ALuint; n_usize as usize];
    try_get_context!(env, context);
    unsafe { context.GenSources(n, host_sources.as_mut_ptr()) };
    write_guest_array(&mut env.mem, sources, &host_sources);
}
fn alDeleteSources(env: &mut Environment, n: ALsizei, sources: ConstPtr<ALuint>) {
    let n_usize: GuestUSize = n.try_into().unwrap();
    let host_sources = read_guest_array(&env.mem, sources, n_usize);
    try_get_context!(env, context);
    unsafe { context.DeleteSources(n, host_sources.as_ptr()) };
}

fn alSourcef(env: &mut Environment, source: ALuint, param: ALenum, value: ALfloat) {
    try_get_context!(env, context);
    unsafe { context.Sourcef(source, param, value) };
}
fn alSourcefv(env: &mut Environment, source: ALuint, param: ALenum, values: ConstPtr<ALfloat>) {
    let host_values = read_guest_array(&env.mem, values, source_value_count(param));
    try_get_context!(env, context);
    unsafe { context.Sourcefv(source, param, host_values.as_ptr()) };
}
fn alSource3f(
    env: &mut Environment,
    source: ALuint,
    param: ALenum,
    value1: ALfloat,
    value2: ALfloat,
    value3: ALfloat,
) {
    try_get_context!(env, context);
    unsafe { context.Source3f(source, param, value1, value2, value3) };
}
fn alSourcei(env: &mut Environment, source: ALuint, param: ALenum, value: ALint) {
    try_get_context!(env, context);
    unsafe { context.Sourcei(source, param, value) };
}
fn alSource3i(
    env: &mut Environment,
    source: ALuint,
    param: ALenum,
    value1: ALint,
    value2: ALint,
    value3: ALint,
) {
    try_get_context!(env, context);
    unsafe { context.Source3i(source, param, value1, value2, value3) };
}
fn alSourceiv(env: &mut Environment, source: ALuint, param: ALenum, values: ConstPtr<ALint>) {
    let host_values = read_guest_array(&env.mem, values, source_value_count(param));
    try_get_context!(env, context);
    unsafe { context.Sourceiv(source, param, host_values.as_ptr()) };
}

fn alGetSourcef(env: &mut Environment, source: ALuint, param: ALenum, value: MutPtr<ALfloat>) {
    let mut host_value = 0 as ALfloat;
    try_get_context!(env, context);
    unsafe { context.GetSourcef(source, param, &mut host_value) };
    env.mem.write(value, host_value);
}
fn alGetSource3f(
    env: &mut Environment,
    source: ALuint,
    param: ALenum,
    value1: MutPtr<ALfloat>,
    value2: MutPtr<ALfloat>,
    value3: MutPtr<ALfloat>,
) {
    let mut values = [0.0; 3];
    try_get_context!(env, context);
    unsafe {
        context.GetSource3f(
            source,
            param,
            &mut values[0],
            &mut values[1],
            &mut values[2],
        )
    };
    env.mem.write(value1, values[0]);
    env.mem.write(value2, values[1]);
    env.mem.write(value3, values[2]);
}
fn alGetSourcefv(env: &mut Environment, source: ALuint, param: ALenum, values: MutPtr<ALfloat>) {
    let mut host_values = vec![0 as ALfloat; source_value_count(param) as usize];
    try_get_context!(env, context);
    unsafe { context.GetSourcefv(source, param, host_values.as_mut_ptr()) };
    write_guest_array(&mut env.mem, values, &host_values);
}
fn alGetSourcei(env: &mut Environment, source: ALuint, param: ALenum, value: MutPtr<ALint>) {
    let mut host_value = 0 as ALint;
    try_get_context!(env, context);
    unsafe { context.GetSourcei(source, param, &mut host_value) };
    env.mem.write(value, host_value);
}
fn alGetSource3i(
    env: &mut Environment,
    source: ALuint,
    param: ALenum,
    value1: MutPtr<ALint>,
    value2: MutPtr<ALint>,
    value3: MutPtr<ALint>,
) {
    let mut values = [0; 3];
    try_get_context!(env, context);
    unsafe {
        context.GetSource3i(
            source,
            param,
            &mut values[0],
            &mut values[1],
            &mut values[2],
        )
    };
    env.mem.write(value1, values[0]);
    env.mem.write(value2, values[1]);
    env.mem.write(value3, values[2]);
}
fn alGetSourceiv(env: &mut Environment, source: ALuint, param: ALenum, values: MutPtr<ALint>) {
    let mut host_values = vec![0 as ALint; source_value_count(param) as usize];
    try_get_context!(env, context);
    unsafe { context.GetSourceiv(source, param, host_values.as_mut_ptr()) };
    write_guest_array(&mut env.mem, values, &host_values);
}

fn alSourcePlay(env: &mut Environment, source: ALuint) {
    try_get_context!(env, context);
    unsafe { context.SourcePlay(source) };
}
fn alSourcePause(env: &mut Environment, source: ALuint) {
    try_get_context!(env, context);
    unsafe { context.SourcePause(source) };
}
fn alSourceStop(env: &mut Environment, source: ALuint) {
    try_get_context!(env, context);
    unsafe { context.SourceStop(source) };
}
fn alSourceRewind(env: &mut Environment, source: ALuint) {
    try_get_context!(env, context);
    unsafe { context.SourceRewind(source) };
}

fn alSourcePlayv(env: &mut Environment, nsources: ALsizei, sources: ConstPtr<ALuint>) {
    let nsources_usize: GuestUSize = nsources.try_into().unwrap();
    let host_sources = read_guest_array(&env.mem, sources, nsources_usize);
    try_get_context!(env, context);
    unsafe { context.SourcePlayv(nsources, host_sources.as_ptr()) };
}
fn alSourcePausev(env: &mut Environment, nsources: ALsizei, sources: ConstPtr<ALuint>) {
    let nsources_usize: GuestUSize = nsources.try_into().unwrap();
    let host_sources = read_guest_array(&env.mem, sources, nsources_usize);
    try_get_context!(env, context);
    unsafe { context.SourcePausev(nsources, host_sources.as_ptr()) };
}
fn alSourceStopv(env: &mut Environment, nsources: ALsizei, sources: ConstPtr<ALuint>) {
    let nsources_usize: GuestUSize = nsources.try_into().unwrap();
    let host_sources = read_guest_array(&env.mem, sources, nsources_usize);
    try_get_context!(env, context);
    unsafe { context.SourceStopv(nsources, host_sources.as_ptr()) };
}
fn alSourceRewindv(env: &mut Environment, nsources: ALsizei, sources: ConstPtr<ALuint>) {
    let nsources_usize: GuestUSize = nsources.try_into().unwrap();
    let host_sources = read_guest_array(&env.mem, sources, nsources_usize);
    try_get_context!(env, context);
    unsafe { context.SourceRewindv(nsources, host_sources.as_ptr()) };
}

fn alSourceQueueBuffers(
    env: &mut Environment,
    source: ALuint,
    nb: ALsizei,
    buffers: ConstPtr<ALuint>,
) {
    let nb_usize: GuestUSize = nb.try_into().unwrap();
    let host_buffers = read_guest_array(&env.mem, buffers, nb_usize);
    try_get_context!(env, context);
    unsafe { context.SourceQueueBuffers(source, nb, host_buffers.as_ptr()) }
}
fn alSourceUnqueueBuffers(
    env: &mut Environment,
    source: ALuint,
    nb: ALsizei,
    buffers: MutPtr<ALuint>,
) {
    // Apple's sample code for a looping sound effect contains a function called
    // SoundEngineEffect::ClearSourceBuffers() that has the following pattern:
    //
    //    alGetSourcei(source, AL_BUFFERS_QUEUED, &n);
    //    alSourceUnqueueBuffers(source, n, &buffers);
    //
    // Unfortunately, this is incorrect code in some circumstances: unqueueing
    // buffers while they are playing is not permitted by the OpenAL spec! Maybe
    // it worked with Apple's OpenAL implementation for some reason, but OpenAL
    // Soft does not tolerate this, so many apps that used this sample code
    // (e.g. Super Monkey Ball) run into an unexpected OpenAL error.
    //
    // Limiting the number dequeued seems to be an effective workaround for the
    // apps that have been tested. That sample code isn't interested in actually
    // using the returned buffer IDs, so it's no problem that we write too few.
    try_get_context!(env, context);
    let buffers_processed = {
        let mut val = 0;
        unsafe { context.GetSourcei(source, al::AL_BUFFERS_PROCESSED, &mut val) };
        val
    };
    let nb = if buffers_processed < nb {
        log_dbg!("Applying workaround for Apple sample code bug: ignoring unqueueing of {}/{} processed buffers from source {}", nb, buffers_processed, source);
        buffers_processed
    } else {
        nb
    };

    let nb_usize: GuestUSize = nb.try_into().unwrap();
    let mut host_buffers = vec![0 as ALuint; nb_usize as usize];
    unsafe { context.SourceUnqueueBuffers(source, nb, host_buffers.as_mut_ptr()) };
    write_guest_array(&mut env.mem, buffers, &host_buffers);
}

fn alGenBuffers(env: &mut Environment, n: ALsizei, buffers: MutPtr<ALuint>) {
    let n_usize: GuestUSize = n.try_into().unwrap();
    let mut host_buffers = vec![0 as ALuint; n_usize as usize];
    try_get_context!(env, context);
    unsafe { context.GenBuffers(n, host_buffers.as_mut_ptr()) };
    write_guest_array(&mut env.mem, buffers, &host_buffers);
}
fn alDeleteBuffers(env: &mut Environment, n: ALsizei, buffers: ConstPtr<ALuint>) {
    let n_usize: GuestUSize = n.try_into().unwrap();
    let host_buffers = read_guest_array(&env.mem, buffers, n_usize);
    let ctx_ptr = State::get(env).current_ctx;
    let Some(context) = State::try_make_current(env) else {
        let state = State::get(env);
        if state.warned_invalid_contexts.insert(ctx_ptr) {
            log!(
                "Attempted alDeleteBuffers({}, {:?}) with inactive context {:?}, skipping!",
                n,
                buffers,
                ctx_ptr
            );
        }
        return;
    };
    unsafe { context.DeleteBuffers(n, host_buffers.as_ptr()) };
}

fn alBufferData(
    env: &mut Environment,
    buffer: ALuint,
    format: ALenum,
    data: ConstVoidPtr,
    size: ALsizei,
    samplerate: ALsizei,
) {
    let size_usize: GuestUSize = size.try_into().unwrap();
    let mut data_bytes = Vec::new();
    let data_ptr: *const ALvoid = if data.is_null() {
        std::ptr::null()
    } else {
        data_bytes.resize(size_usize as usize, 0);
        env.mem.copy_from_guest(data, &mut data_bytes).unwrap();
        data_bytes.as_ptr().cast()
    };
    try_get_context!(env, context);
    unsafe { context.BufferData(buffer, format, data_ptr, size, samplerate) };
}

/// This is an Apple extension that treats the data passed as a static buffer
/// rather than a temporary one, which means it never has to be copied.
/// OpenAL Soft doesn't support this, so we pass through to `alBufferData`
/// and hope the guest app doesn't rely on the static-ness (it shouldn't).
fn alBufferDataStatic(
    env: &mut Environment,
    buffer: ALuint,
    format: ALenum,
    data: ConstVoidPtr,
    size: ALsizei,
    samplerate: ALsizei,
) {
    alBufferData(env, buffer, format, data, size, samplerate);
}

// Apple-specific extension to OpenAL
fn alcMacOSXMixerOutputRate(env: &mut Environment, value: ALdouble) {
    let state = State::get(env);
    if !state.warned_mixer_rate {
        log!("App wants to set mixer output sample rate to {} Hz", value);
        state.warned_mixer_rate = true;
    }
}
fn alcMacOSXGetMixerOutputRate(env: &mut Environment) -> ALdouble {
    // Default was checked on iPhone 3GS, iOS 4.0.1
    let state = State::get(env);
    if !state.warned_mixer_get_rate {
        log!("App wants to get mixer output sample rate, returning default 0");
        state.warned_mixer_get_rate = true;
    }
    0.0
}

fn alDopplerFactor(env: &mut Environment, value: ALfloat) {
    try_get_context!(env, context);
    unsafe { context.DopplerFactor(value) };
}

fn alDopplerVelocity(env: &mut Environment, value: ALfloat) {
    // Apparently wolf3d sets doppler velocity to zero, but this results in
    // muting all of the audio with Open AL 1.1 soft implementation!
    // Check "A note for OpenAL library implementors regarding OpenAL 1.0" from
    // OpenAL 1.1 specs for more info
    let bundle_id = env.bundle.bundle_identifier();
    if bundle_id.starts_with("com.zodttd.wolf3d")
        || bundle_id.starts_with("com.idsoftware.wolf3d")
        || bundle_id.starts_with("nu.r3.wolf3d")
    {
        log_dbg!("Applying game-specific hack for Wolf3D-iOS: ignoring 0.0 doppler velocity.");
        assert_eq!(value, 0.0);
        return;
    }
    try_get_context!(env, context);
    unsafe { context.DopplerVelocity(value) };
}

fn alSpeedOfSound(env: &mut Environment, value: ALfloat) {
    try_get_context!(env, context);
    unsafe { context.SpeedOfSound(value) };
}

// TODO: more functions

// Note: For some reasons Wolf3d registers many OpenAl functions, but actually
// uses only few ones. To workaround this, we just provide stubs.

fn alcGetEnumValue(
    env: &mut Environment,
    _device: MutPtr<GuestALCdevice>,
    enum_name: ConstPtr<u8>,
) -> ALenum {
    let Some(name) = env.mem.try_cstr_at_utf8_owned(enum_name) else {
        log!("Warning: alcGetEnumValue({:?}): invalid guest string, returning 0", enum_name);
        return 0;
    };
    let Ok(name) = CString::new(name) else {
        log!("Warning: alcGetEnumValue received an embedded NUL, returning 0");
        return 0;
    };
    let result = match name.as_bytes() {
        b"ALC_FALSE" => al::ALC_FALSE as ALenum,
        b"ALC_TRUE" => al::ALC_TRUE as ALenum,
        b"ALC_MAJOR_VERSION" => 0x1000,
        b"ALC_MINOR_VERSION" => 0x1001,
        b"ALC_ATTRIBUTES_SIZE" => 0x1002,
        b"ALC_ALL_ATTRIBUTES" => 0x1003,
        b"ALC_DEFAULT_DEVICE_SPECIFIER" => al::ALC_DEFAULT_DEVICE_SPECIFIER as ALenum,
        b"ALC_DEVICE_SPECIFIER" => al::ALC_DEVICE_SPECIFIER as ALenum,
        b"ALC_EXTENSIONS" => al::ALC_EXTENSIONS as ALenum,
        b"ALC_FREQUENCY" => al::ALC_FREQUENCY as ALenum,
        b"ALC_REFRESH" => al::ALC_REFRESH as ALenum,
        b"ALC_SYNC" => al::ALC_SYNC as ALenum,
        b"ALC_MONO_SOURCES" => al::ALC_MONO_SOURCES as ALenum,
        b"ALC_STEREO_SOURCES" => al::ALC_STEREO_SOURCES as ALenum,
        b"ALC_NO_ERROR" => al::ALC_NO_ERROR as ALenum,
        b"ALC_INVALID_DEVICE" => al::ALC_INVALID_DEVICE as ALenum,
        b"ALC_INVALID_CONTEXT" => al::ALC_INVALID_CONTEXT as ALenum,
        b"ALC_INVALID_ENUM" => al::ALC_INVALID_ENUM as ALenum,
        b"ALC_INVALID_VALUE" => al::ALC_INVALID_VALUE as ALenum,
        b"ALC_OUT_OF_MEMORY" => al::ALC_OUT_OF_MEMORY as ALenum,
        b"ALC_CAPTURE_DEVICE_SPECIFIER" => 0x0310,
        b"ALC_CAPTURE_DEFAULT_DEVICE_SPECIFIER" => 0x0311,
        b"ALC_CAPTURE_SAMPLES" => 0x0312,
        _ => {
            log!("Warning: alcGetEnumValue({:?}): unknown ALC enum, returning 0", name);
            0
        }
    };
    log_dbg!("alcGetEnumValue({:?}) => {:#x}", name, result);
    result
}
fn alcGetIntegerv(
    env: &mut Environment,
    device: MutPtr<GuestALCdevice>,
    param: ALenum,
    size: ALCsizei,
    values: MutPtr<ALCint>,
) {
    // ALC queries can return one or more integers. Never write through a
    // null guest pointer or accept a non-positive element count.
    if values.is_null() || size <= 0 {
        return;
    }

    // A null guest device is valid for implementation-wide queries. Unknown
    // non-null guest handles are forwarded as a null host device, allowing
    // OpenAL Soft to report its standard invalid-device behavior.
    let host_device = State::get(env)
        .devices
        .get(&device)
        .copied()
        .unwrap_or(std::ptr::null_mut());

    let count = size as usize;
    let mut result = vec![0 as ALCint; count];
    unsafe {
        al::alcGetIntegerv(host_device, param, size, result.as_mut_ptr());
    }

    for (index, value) in result.iter().enumerate() {
        env.mem.write(values + (index as u32) * 4, *value);
    }

    log_dbg!(
        "alcGetIntegerv({:?}, {:#x}, {}) => {:?}",
        device,
        param,
        size,
        result
    );
}
fn alcIsExtensionPresent(
    _env: &mut Environment,
    _device: MutPtr<GuestALCdevice>,
    _extName: ConstPtr<u8>,
) -> ALCboolean {
    0
}
fn alGetBufferf(env: &mut Environment, _buffer: ALuint, param: ALenum, value: MutPtr<ALfloat>) {
    log!("Warning: alGetBufferf({:#x}) is a stub, returning 0.0", param);
    if !value.is_null() {
        env.mem.write(value, 0.0);
    }
}
fn alDisable(_env: &mut Environment, capability: ALenum) {
    log!("Warning: alDisable({:#x}) is a stub", capability);
}
fn alGetBoolean(_env: &mut Environment, param: ALenum) -> ALboolean {
    log!("Warning: alGetBoolean({:#x}) is a stub, returning 0", param);
    0
}
fn alGetBooleanv(env: &mut Environment, param: ALenum, values: MutPtr<ALboolean>) {
    log!("Warning: alGetBooleanv({:#x}) is a stub", param);
    if !values.is_null() {
        env.mem.write(values, 0);
    }
}
fn alGetDouble(_env: &mut Environment, param: ALenum) -> ALdouble {
    log!("Warning: alGetDouble({:#x}) is a stub, returning 0.0", param);
    0.0
}
fn alGetDoublev(env: &mut Environment, param: ALenum, values: MutPtr<ALdouble>) {
    log!("Warning: alGetDoublev({:#x}) is a stub", param);
    if !values.is_null() {
        env.mem.write(values, 0.0);
    }
}
fn alGetFloat(_env: &mut Environment, param: ALenum) -> ALfloat {
    log!("Warning: alGetFloat({:#x}) is a stub, returning 0.0", param);
    0.0
}
fn alGetFloatv(env: &mut Environment, param: ALenum, values: MutPtr<ALfloat>) {
    log!("Warning: alGetFloatv({:#x}) is a stub", param);
    if !values.is_null() {
        env.mem.write(values, 0.0);
    }
}
fn alGetInteger(_env: &mut Environment, param: ALenum) -> ALint {
    log!("Warning: alGetInteger({:#x}) is a stub, returning 0", param);
    0
}
fn alGetIntegerv(env: &mut Environment, param: ALenum, values: MutPtr<ALint>) {
    log!("Warning: alGetIntegerv({:#x}) is a stub", param);
    if !values.is_null() {
        env.mem.write(values, 0);
    }
}
fn alGetProcAddress(env: &mut Environment, funcName: ConstPtr<u8>) -> MutVoidPtr {
    alcGetProcAddress(env, Ptr::null(), funcName)
}
fn alIsEnabled(_env: &mut Environment, capability: ALenum) -> ALboolean {
    log!("Warning: alIsEnabled({:#x}) is a stub, returning 0", capability);
    0
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(alcOpenDevice(_)),
    export_c_func!(alcCloseDevice(_)),
    export_c_func!(alcGetError(_)),
    export_c_func!(alcCreateContext(_, _)),
    export_c_func!(alcDestroyContext(_)),
    export_c_func!(alcProcessContext(_)),
    export_c_func!(alcSuspendContext(_)),
    export_c_func!(alcMakeContextCurrent(_)),
    export_c_func!(alcGetProcAddress(_, _)),
    export_c_func!(alGetError()),
    export_c_func!(alDistanceModel(_)),
    export_c_func!(alListenerf(_, _)),
    export_c_func!(alListener3f(_, _, _, _)),
    export_c_func!(alListenerfv(_, _)),
    export_c_func!(alListeneri(_, _)),
    export_c_func!(alListener3i(_, _, _, _)),
    export_c_func!(alListeneriv(_, _)),
    export_c_func!(alGetListenerf(_, _)),
    export_c_func!(alGetListener3f(_, _, _, _)),
    export_c_func!(alGetListenerfv(_, _)),
    export_c_func!(alGetListeneri(_, _)),
    export_c_func!(alGetListener3i(_, _, _, _)),
    export_c_func!(alGetListeneriv(_, _)),
    export_c_func!(alGenSources(_, _)),
    export_c_func!(alDeleteSources(_, _)),
    export_c_func!(alSourcef(_, _, _)),
    export_c_func!(alSource3f(_, _, _, _, _)),
    export_c_func!(alSourcefv(_, _, _)),
    export_c_func!(alSourcei(_, _, _)),
    export_c_func!(alSource3i(_, _, _, _, _)),
    export_c_func!(alSourceiv(_, _, _)),
    export_c_func!(alGetSourcef(_, _, _)),
    export_c_func!(alGetSource3f(_, _, _, _, _)),
    export_c_func!(alGetSourcefv(_, _, _)),
    export_c_func!(alGetSourcei(_, _, _)),
    export_c_func!(alGetSource3i(_, _, _, _, _)),
    export_c_func!(alGetSourceiv(_, _, _)),
    export_c_func!(alSourcePlay(_)),
    export_c_func!(alSourcePause(_)),
    export_c_func!(alSourceStop(_)),
    export_c_func!(alSourceRewind(_)),
    export_c_func!(alSourceQueueBuffers(_, _, _)),
    export_c_func!(alSourceUnqueueBuffers(_, _, _)),
    export_c_func!(alGenBuffers(_, _)),
    export_c_func!(alDeleteBuffers(_, _)),
    export_c_func!(alBufferData(_, _, _, _, _)),
    export_c_func!(alBufferDataStatic(_, _, _, _, _)),
    export_c_func!(alcMacOSXMixerOutputRate(_)),
    export_c_func!(alcMacOSXGetMixerOutputRate()),
    export_c_func!(alcGetContextsDevice(_)),
    export_c_func!(alcGetCurrentContext()),
    export_c_func!(alcGetEnumValue(_, _)),
    export_c_func!(alcGetIntegerv(_, _, _, _)),
    export_c_func!(alcGetString(_, _)),
    export_c_func!(alcIsExtensionPresent(_, _)),
    export_c_func!(alIsBuffer(_)),
    export_c_func!(alGetBufferf(_, _, _)),
    export_c_func!(alGetBufferi(_, _, _)),
    export_c_func!(alEnable(_)),
    export_c_func!(alDisable(_)),
    export_c_func!(alDopplerFactor(_)),
    export_c_func!(alDopplerVelocity(_)),
    export_c_func!(alGetBoolean(_)),
    export_c_func!(alGetBooleanv(_, _)),
    export_c_func!(alGetDouble(_)),
    export_c_func!(alGetDoublev(_, _)),
    export_c_func!(alGetFloat(_)),
    export_c_func!(alGetFloatv(_, _)),
    export_c_func!(alGetInteger(_)),
    export_c_func!(alGetIntegerv(_, _)),
    export_c_func!(alGetEnumValue(_)),
    export_c_func!(alGetProcAddress(_)),
    export_c_func!(alGetString(_)),
    export_c_func!(alIsExtensionPresent(_)),
    export_c_func!(alIsEnabled(_)),
    export_c_func!(alIsSource(_)),
    export_c_func!(alSourcePlayv(_, _)),
    export_c_func!(alSourcePausev(_, _)),
    export_c_func!(alSourceStopv(_, _)),
    export_c_func!(alSourceRewindv(_, _)),
    export_c_func!(alSpeedOfSound(_)),
];
