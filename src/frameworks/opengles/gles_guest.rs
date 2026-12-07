/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Wrapper functions exposing OpenGL ES to the guest.
//!
//! This code is intentionally somewhat lax with calculating array sizes when
//! obtainining a pointer with [Mem::ptr_at]. For large chunks of data, e.g. the
//! `pixels` parameter of `glTexImage2D`, it's worth being precise, but for
//! `glFoofv(pname, param)` where `param` is a pointer to one to four `GLfloat`s
//! depending on the value of `pname`, using the upper bound (4 in this case)
//! every time is never going to cause a problem in practice.

use touchHLE_gl_bindings::gles11::{
    ARRAY_BUFFER, ELEMENT_ARRAY_BUFFER, ELEMENT_ARRAY_BUFFER_BINDING, VERTEX_ARRAY_BUFFER_BINDING,
    WRITE_ONLY_OES,
};

use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::opengles::eagl::{ClientArrayPointerState, EAGLContextHostObject};
use crate::gles::{gles11_raw as gles11, GLES}; // constants only
use crate::mem::{ConstPtr, ConstVoidPtr, GuestISize, GuestUSize, Mem, MutPtr, MutVoidPtr, Ptr};
use crate::objc::nil;
use crate::Environment;

use std::slice::from_raw_parts;

// These types are the same size in guest code (32-bit) and host code (64-bit).
use crate::gles::gles11_raw::types::{
    GLbitfield, GLboolean, GLclampf, GLclampx, GLenum, GLfixed, GLfloat, GLint, GLsizei, GLubyte,
    GLuint, GLvoid,
};
// These types have different sizes, so some care is needed.
use crate::gles::gles11_raw::types::{GLintptr as HostGLintptr, GLsizeiptr as HostGLsizeiptr};
type GuestGLsizeiptr = GuestISize;
type GuestGLintptr = GuestISize;

/// List of compressed formats supported by our emulation.
/// Currently, it's all the PVRTC and all paletted ones.
const SUPPORTED_COMPRESSED_TEXTURE_FORMATS: &[GLenum] = &[
    // PVRTC
    gles11::COMPRESSED_RGBA_PVRTC_2BPPV1_IMG,
    gles11::COMPRESSED_RGBA_PVRTC_4BPPV1_IMG,
    gles11::COMPRESSED_RGB_PVRTC_2BPPV1_IMG,
    gles11::COMPRESSED_RGB_PVRTC_4BPPV1_IMG,
    // Paletted texture
    gles11::PALETTE4_R5_G6_B5_OES,
    gles11::PALETTE4_RGB5_A1_OES,
    gles11::PALETTE4_RGB8_OES,
    gles11::PALETTE4_RGBA4_OES,
    gles11::PALETTE4_RGBA8_OES,
    gles11::PALETTE8_R5_G6_B5_OES,
    gles11::PALETTE8_RGB5_A1_OES,
    gles11::PALETTE8_RGB8_OES,
    gles11::PALETTE8_RGBA4_OES,
    gles11::PALETTE8_RGBA8_OES,
];

/// Sync the current context and performs a function `f` within it.
///
/// In case of missing EAGL context for a current thread,
/// returns a default value.
fn with_ctx_and_mem<T, U: Default>(env: &mut Environment, f: T) -> U
where
    T: FnOnce(&mut dyn GLES, &mut Mem) -> U,
{
    if env
        .framework_state
        .opengles
        .current_ctx_for_thread(env.current_thread)
        .is_none()
    {
        log!(
            "Warning: No EAGLContext for thread {}! Ignoring OpenGL ES call, returning default value.",
            env.current_thread
        );
        return U::default();
    }

    let mut gles = super::sync_context(
        &mut env.framework_state.opengles,
        &mut env.objc,
        env.window
            .as_mut()
            .expect("OpenGL ES is not supported in headless mode"),
        env.current_thread,
    );

    //panic_on_gl_errors(&mut *gles);
    let res = f(gles.as_mut(), &mut env.mem);
    //panic_on_gl_errors(&mut *gles);
    #[allow(clippy::let_and_return)]
    res
}

/// Version of with_ctx_and_mem which panics on a missing context.
///
/// Needed because for return types such as `*mut GLvoid` we cannnot
/// return a default value in case EAGL context is missing for
/// a current thread.
fn with_ctx_and_mem_no_skip<T, U>(env: &mut Environment, f: T) -> U
where
    T: FnOnce(&mut dyn GLES, &mut Mem) -> U,
{
    let mut gles = super::sync_context(
        &mut env.framework_state.opengles,
        &mut env.objc,
        env.window
            .as_mut()
            .expect("OpenGL ES is not supported in headless mode"),
        env.current_thread,
    );

    //panic_on_gl_errors(&mut **gles);
    let res = f(gles.as_mut(), &mut env.mem);
    //panic_on_gl_errors(&mut **gles);
    #[allow(clippy::let_and_return)]
    res
}

/// Useful for debugging
#[allow(dead_code)]
fn panic_on_gl_errors(gles: &mut dyn GLES) {
    let mut did_error = false;
    loop {
        let err = unsafe { gles.GetError() };
        if err == 0 {
            break;
        }
        did_error = true;
        echo!("glGetError() => {:#x}", err);
    }
    if did_error {
        panic!();
    }
}

// Generic state manipulation
fn glGetError(env: &mut Environment) -> GLenum {
    let ignore_gl_errors = env.options.ignore_gl_errors;
    with_ctx_and_mem(env, |gles, _mem| {
        let err = unsafe { gles.GetError() };
        if err != 0 {
            if ignore_gl_errors {
                log_once!(
                    "Warning: Guest error reporting is ignored for glGetError(), returning 0."
                );
                return 0;
            }
            log!("Warning: glGetError() returned {:#x}", err);
        }
        err
    })
}
fn glEnable(env: &mut Environment, cap: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.Enable(cap) };
    });
}
fn glIsEnabled(env: &mut Environment, cap: GLenum) -> GLboolean {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.IsEnabled(cap) })
}
fn glDisable(env: &mut Environment, cap: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.Disable(cap) };
    });
}
fn glClientActiveTexture(env: &mut Environment, texture: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.ClientActiveTexture(texture)
    })
}
fn glEnableClientState(env: &mut Environment, array: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.EnableClientState(array) };
    });
}
fn glDisableClientState(env: &mut Environment, array: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.DisableClientState(array) };
    });
}
fn glGetBooleanv(env: &mut Environment, pname: GLenum, params: MutPtr<GLboolean>) {
    with_ctx_and_mem(env, |gles, mem| {
        if params.is_null() {
            unsafe { gles.GetBooleanv(pname, std::ptr::null_mut()) };
            return;
        }
        let mut values = match stage_guest_values::<GLboolean, _>(mem, params.cast(), 16) {
            Some(values) => values,
            None => { log_once!("Warning: glGetBooleanv skipped because its output could not be staged."); return; }
        };
        unsafe { gles.GetBooleanv(pname, values.as_mut_ptr()) };
        if copy_values_to_guest(mem, params.cast(), &values).is_none() {
            log_once!("Warning: glGetBooleanv output could not be copied back to guest memory.");
        }
    });
}
fn glGetFloatv(env: &mut Environment, pname: GLenum, params: MutPtr<GLfloat>) {
    assert_ne!(gles11::NUM_COMPRESSED_TEXTURE_FORMATS, pname);
    assert_ne!(gles11::COMPRESSED_TEXTURE_FORMATS, pname);
    with_ctx_and_mem(env, |gles, mem| {
        if params.is_null() {
            unsafe { gles.GetFloatv(pname, std::ptr::null_mut()) };
            return;
        }
        let mut values = match stage_guest_values::<GLfloat, _>(mem, params.cast(), 16) {
            Some(values) => values,
            None => { log_once!("Warning: glGetFloatv skipped because its output could not be staged."); return; }
        };
        unsafe { gles.GetFloatv(pname, values.as_mut_ptr()) };
        if copy_values_to_guest(mem, params.cast(), &values).is_none() {
            log_once!("Warning: glGetFloatv output could not be copied back to guest memory.");
        }
    });
}
fn glGetIntegerv(env: &mut Environment, pname: GLenum, params: MutPtr<GLint>) {
    with_ctx_and_mem(env, |gles, mem| {
        match pname {
            gles11::NUM_COMPRESSED_TEXTURE_FORMATS => {
                mem.write(params, SUPPORTED_COMPRESSED_TEXTURE_FORMATS.len() as _);
            }
            gles11::COMPRESSED_TEXTURE_FORMATS => {
                for (idx, &format) in SUPPORTED_COMPRESSED_TEXTURE_FORMATS.iter().enumerate() {
                    mem.write(params + idx as GuestUSize, format as _);
                }
            }
            // MAX_COLOR_ATTACHMENTS_EXT or MAX_COLOR_ATTACHMENTS_OES
            0x8cdf => {
                // According to [OES_framebuffer_object](https://registry.khronos.org/OpenGL/extensions/OES/OES_framebuffer_object.txt),
                // MAX_COLOR_ATTACHMENTS_OES is not supported in the extension,
                // but we return 1 to match the real device.
                mem.write(params, 1 as _);
            }
            // MAX_SAMPLES or MAX_SAMPLES_ANGLE
            0x8d57 => {
                // TODO: handle GetBooleanv and GetFloatv as well
                // 1 is an initial value
                // TODO: This is an OpenGL ES 2.0 extension, not supported yet
                mem.write(params, 1 as _);
            }
            _ => {
                if params.is_null() {
                    unsafe { gles.GetIntegerv(pname, std::ptr::null_mut()) };
                    return;
                }
                let mut values = match stage_guest_values::<GLint, _>(mem, params.cast(), 16) {
                    Some(values) => values,
                    None => { log_once!("Warning: glGetIntegerv skipped because its output could not be staged."); return; }
                };
                unsafe { gles.GetIntegerv(pname, values.as_mut_ptr()) };
                if copy_values_to_guest(mem, params.cast(), &values).is_none() {
                    log_once!("Warning: glGetIntegerv output could not be copied back to guest memory.");
                }
            }
        }
    });
}
fn glGetPointerv(env: &mut Environment, pname: GLenum, params: MutPtr<ConstVoidPtr>) {
    use crate::gles::gles1_on_gl2::{ArrayInfo, ARRAYS};
    let &ArrayInfo { name, buffer_binding, .. } =
        ARRAYS.iter().find(|info| info.pointer == pname).unwrap();
    let (fallback, texture_unit, array_buffer_binding) = with_ctx_and_mem(env, |gles, mem| {
        // params always points to just one pointer for this function.
        let mut host_pointer_or_offset = std::ptr::null();
        let mut array_buffer_binding = 0;
        let mut texture_unit = gles11::TEXTURE0 as GLint;
        unsafe {
            gles.GetPointerv(pname, &mut host_pointer_or_offset);
            gles.GetIntegerv(buffer_binding, &mut array_buffer_binding);
            gles.GetIntegerv(gles11::CLIENT_ACTIVE_TEXTURE, &mut texture_unit);
        }
        let fallback = unsafe {
            translate_pointer_or_offset_to_guest(gles, mem, host_pointer_or_offset, buffer_binding)
        };
        (fallback, texture_unit as GLenum, array_buffer_binding)
    });
    let texture_key = if name == gles11::TEXTURE_COORD_ARRAY {
        texture_unit
    } else {
        gles11::TEXTURE0
    };
    let guest_pointer = if array_buffer_binding == 0 {
        let current_ctx = env.framework_state.opengles
            .current_ctx_for_thread(env.current_thread).unwrap();
        let context = env.objc.borrow_mut::<EAGLContextHostObject>(current_ctx);
        context.client_array_pointers
            .get(&(texture_key, name))
            .map(|state| state.pointer)
            .unwrap_or(fallback)
    } else {
        fallback
    };
    env.mem.write(params, guest_pointer);
}
fn glGetTexEnviv(env: &mut Environment, target: GLenum, pname: GLenum, params: MutPtr<GLint>) {
    with_ctx_and_mem(env, |gles, mem| {
        if params.is_null() {
            unsafe { gles.GetTexEnviv(target, pname, std::ptr::null_mut()) };
            return;
        }
        let mut values = match stage_guest_values::<GLint, _>(mem, params.cast(), 16) {
            Some(values) => values,
            None => { log_once!("Warning: glGetTexEnviv skipped because its output could not be staged."); return; }
        };
        unsafe { gles.GetTexEnviv(target, pname, values.as_mut_ptr()) };
        if copy_values_to_guest(mem, params.cast(), &values).is_none() {
            log_once!("Warning: glGetTexEnviv output could not be copied back to guest memory.");
        }
    });
}
fn glGetTexEnvfv(env: &mut Environment, target: GLenum, pname: GLenum, params: MutPtr<GLfloat>) {
    with_ctx_and_mem(env, |gles, mem| {
        if params.is_null() {
            unsafe { gles.GetTexEnvfv(target, pname, std::ptr::null_mut()) };
            return;
        }
        let mut values = match stage_guest_values::<GLfloat, _>(mem, params.cast(), 16) {
            Some(values) => values,
            None => { log_once!("Warning: glGetTexEnvfv skipped because its output could not be staged."); return; }
        };
        unsafe { gles.GetTexEnvfv(target, pname, values.as_mut_ptr()) };
        if copy_values_to_guest(mem, params.cast(), &values).is_none() {
            log_once!("Warning: glGetTexEnvfv output could not be copied back to guest memory.");
        }
    });
}

fn glHint(env: &mut Environment, target: GLenum, mode: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.Hint(target, mode) })
}
fn glFinish(env: &mut Environment) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.Finish() })
}
fn glFlush(env: &mut Environment) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.Flush() })
}
fn glGetString(env: &mut Environment, name: GLenum) -> ConstPtr<GLubyte> {
    let res = if let Some(&str) = env.framework_state.opengles.strings_cache.get(&name) {
        str
    } else {
        let new_str = with_ctx_and_mem(env, |_gles, mem| {
            // Those values are extracted from the iPod touch 2nd gen, iOS 4.2.1
            let s: &[u8] = match name {
                gles11::VENDOR => {
                    b"Imagination Technologies"
                }
                gles11::RENDERER => {
                    b"PowerVR MBXLite with VGPLite"
                }
                gles11::VERSION => {
                    b"OpenGL ES-CM 1.1 (76)"
                }
                gles11::EXTENSIONS => {
                    b"GL_APPLE_framebuffer_multisample GL_APPLE_texture_max_level GL_EXT_discard_framebuffer GL_EXT_texture_filter_anisotropic GL_EXT_texture_lod_bias GL_IMG_read_format GL_IMG_texture_compression_pvrtc GL_IMG_texture_format_BGRA8888 GL_OES_blend_subtract GL_OES_compressed_paletted_texture GL_OES_depth24 GL_OES_draw_texture GL_OES_framebuffer_object GL_OES_mapbuffer GL_OES_matrix_palette GL_OES_point_size_array GL_OES_point_sprite GL_OES_read_format GL_OES_rgb8_rgba8 GL_OES_texture_mirrored_repeat GL_OES_vertex_array_object "
                }
                _ => unreachable!(),
            };
            mem.alloc_and_write_cstr(s).cast_const()
        });
        env.framework_state
            .opengles
            .strings_cache
            .insert(name, new_str);
        new_str
    };
    log_dbg!("glGetString({}) => {:?}", name, res);
    res
}

// Other state manipulation
fn glAlphaFunc(env: &mut Environment, func: GLenum, ref_: GLclampf) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.AlphaFunc(func, ref_) })
}
fn glAlphaFuncx(env: &mut Environment, func: GLenum, ref_: GLclampx) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.AlphaFuncx(func, ref_) })
}
fn glBlendFunc(env: &mut Environment, sfactor: GLenum, dfactor: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.BlendFunc(sfactor, dfactor)
    })
}
fn glBlendEquationOES(env: &mut Environment, mode: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.BlendEquationOES(mode) })
}
fn glColorMask(
    env: &mut Environment,
    red: GLboolean,
    green: GLboolean,
    blue: GLboolean,
    alpha: GLboolean,
) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.ColorMask(red, green, blue, alpha)
    })
}
fn glClipPlanef(env: &mut Environment, plane: GLenum, equation: ConstPtr<GLfloat>) {
    with_ctx_and_mem(env, |gles, mem| {
        let values = if equation.is_null() { None } else {
            match stage_guest_values::<GLfloat, _>(mem, equation.cast(), 4) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glClipPlanef skipped because guest parameters could not be staged."); return; }
            }
        };
        unsafe { gles.ClipPlanef(plane, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
    })
}
fn glClipPlanex(env: &mut Environment, plane: GLenum, equation: ConstPtr<GLfixed>) {
    with_ctx_and_mem(env, |gles, mem| {
        let values = if equation.is_null() { None } else {
            match stage_guest_values::<GLfixed, _>(mem, equation.cast(), 4) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glClipPlanex skipped because guest parameters could not be staged."); return; }
            }
        };
        unsafe { gles.ClipPlanex(plane, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
    })
}
fn glCullFace(env: &mut Environment, mode: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.CullFace(mode) })
}
fn glDepthFunc(env: &mut Environment, func: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.DepthFunc(func) })
}
fn glDepthMask(env: &mut Environment, flag: GLboolean) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.DepthMask(flag) })
}
fn glDepthRangef(env: &mut Environment, near: GLclampf, far: GLclampf) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.DepthRangef(near, far) })
}
fn glDepthRangex(env: &mut Environment, near: GLclampx, far: GLclampx) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.DepthRangex(near, far) })
}
fn glFrontFace(env: &mut Environment, mode: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.FrontFace(mode) })
}
fn glPolygonOffset(env: &mut Environment, factor: GLfloat, units: GLfloat) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.PolygonOffset(factor, units)
    })
}
fn glPolygonOffsetx(env: &mut Environment, factor: GLfixed, units: GLfixed) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.PolygonOffsetx(factor, units)
    })
}
fn glSampleCoverage(env: &mut Environment, value: GLclampf, invert: GLboolean) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.SampleCoverage(value, invert)
    })
}
fn glSampleCoveragex(env: &mut Environment, value: GLclampx, invert: GLboolean) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.SampleCoveragex(value, invert)
    })
}
fn glShadeModel(env: &mut Environment, mode: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.ShadeModel(mode) })
}
fn glScissor(env: &mut Environment, x: GLint, y: GLint, width: GLsizei, height: GLsizei) {
    // apply scale hack: assume framebuffer's size is larger than the app thinks
    // and scale scissor appropriately
    let factor = env.options.scale_hack.get() as GLsizei;
    let (x, y) = (x * factor, y * factor);
    let (width, height) = (width * factor, height * factor);
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.Scissor(x, y, width, height)
    })
}
fn glViewport(env: &mut Environment, x: GLint, y: GLint, width: GLsizei, height: GLsizei) {
    // apply scale hack: assume framebuffer's size is larger than the app thinks
    // and scale viewport appropriately
    let factor = env.options.scale_hack.get() as GLsizei;
    let (x, y) = (x * factor, y * factor);
    let (width, height) = (width * factor, height * factor);
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.Viewport(x, y, width, height)
    })
}
fn glLineWidth(env: &mut Environment, val: GLfloat) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.LineWidth(val) })
}
fn glLineWidthx(env: &mut Environment, val: GLfixed) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.LineWidthx(val) })
}
fn glStencilFunc(env: &mut Environment, func: GLenum, ref_: GLint, mask: GLuint) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.StencilFunc(func, ref_, mask)
    });
}
fn glStencilOp(env: &mut Environment, sfail: GLenum, dpfail: GLenum, dppass: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.StencilOp(sfail, dpfail, dppass)
    });
}
fn glStencilMask(env: &mut Environment, mask: GLuint) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.StencilMask(mask) });
}
fn glLogicOp(env: &mut Environment, opcode: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.LogicOp(opcode) });
}
// Points
fn glPointSize(env: &mut Environment, size: GLfloat) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.PointSize(size) })
}
fn glPointSizex(env: &mut Environment, size: GLfixed) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.PointSizex(size) })
}
fn glPointParameterf(env: &mut Environment, pname: GLenum, param: GLfloat) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.PointParameterf(pname, param)
    })
}
fn glPointParameterx(env: &mut Environment, pname: GLenum, param: GLfixed) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.PointParameterx(pname, param)
    })
}
fn glPointParameterfv(env: &mut Environment, pname: GLenum, params: ConstPtr<GLfloat>) {
    with_ctx_and_mem(env, |gles, mem| {
        let values = if params.is_null() { None } else {
            match stage_guest_values::<GLfloat, _>(mem, params.cast(), 4) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glPointParameterfv skipped because guest parameters could not be staged."); return; }
            }
        };
        unsafe { gles.PointParameterfv(pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
    })
}
fn glPointParameterxv(env: &mut Environment, pname: GLenum, params: ConstPtr<GLfixed>) {
    with_ctx_and_mem(env, |gles, mem| {
        let values = if params.is_null() { None } else {
            match stage_guest_values::<GLfixed, _>(mem, params.cast(), 4) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glPointParameterxv skipped because guest parameters could not be staged."); return; }
            }
        };
        unsafe { gles.PointParameterxv(pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
    })
}

// Lighting and materials
fn glFogf(env: &mut Environment, pname: GLenum, param: GLfloat) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.Fogf(pname, param) })
}
fn glFogx(env: &mut Environment, pname: GLenum, param: GLfixed) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.Fogx(pname, param) })
}
fn glFogfv(env: &mut Environment, pname: GLenum, params: ConstPtr<GLfloat>) {
    with_ctx_and_mem(env, |gles, mem| {
        let values = if params.is_null() { None } else {
            match stage_guest_values::<GLfloat, _>(mem, params.cast(), 4) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glFogfv skipped because guest parameters could not be staged."); return; }
            }
        };
        unsafe { gles.Fogfv(pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
    })
}
fn glFogxv(env: &mut Environment, pname: GLenum, params: ConstPtr<GLfixed>) {
    with_ctx_and_mem(env, |gles, mem| {
        let values = if params.is_null() { None } else {
            match stage_guest_values::<GLfixed, _>(mem, params.cast(), 4) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glFogxv skipped because guest parameters could not be staged."); return; }
            }
        };
        unsafe { gles.Fogxv(pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
    })
}
fn glLightf(env: &mut Environment, light: GLenum, pname: GLenum, param: GLfloat) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.Lightf(light, pname, param)
    })
}
fn glLightx(env: &mut Environment, light: GLenum, pname: GLenum, param: GLfixed) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.Lightx(light, pname, param)
    })
}
fn glLightfv(env: &mut Environment, light: GLenum, pname: GLenum, params: ConstPtr<GLfloat>) {
    with_ctx_and_mem(env, |gles, mem| {
        let values = if params.is_null() { None } else {
            match stage_guest_values::<GLfloat, _>(mem, params.cast(), 4) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glLightfv skipped because guest parameters could not be staged."); return; }
            }
        };
        unsafe { gles.Lightfv(light, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
    })
}
fn glLightxv(env: &mut Environment, light: GLenum, pname: GLenum, params: ConstPtr<GLfixed>) {
    with_ctx_and_mem(env, |gles, mem| {
        let values = if params.is_null() { None } else {
            match stage_guest_values::<GLfixed, _>(mem, params.cast(), 4) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glLightxv skipped because guest parameters could not be staged."); return; }
            }
        };
        unsafe { gles.Lightxv(light, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
    })
}
fn glLightModelf(env: &mut Environment, pname: GLenum, param: GLfloat) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.LightModelf(pname, param) })
}
fn glLightModelx(env: &mut Environment, pname: GLenum, param: GLfixed) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.LightModelx(pname, param) })
}
fn glLightModelfv(env: &mut Environment, pname: GLenum, params: ConstPtr<GLfloat>) {
    with_ctx_and_mem(env, |gles, mem| {
        let values = if params.is_null() { None } else {
            match stage_guest_values::<GLfloat, _>(mem, params.cast(), 4) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glLightModelfv skipped because guest parameters could not be staged."); return; }
            }
        };
        unsafe { gles.LightModelfv(pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
    })
}
fn glLightModelxv(env: &mut Environment, pname: GLenum, params: ConstPtr<GLfixed>) {
    with_ctx_and_mem(env, |gles, mem| {
        let values = if params.is_null() { None } else {
            match stage_guest_values::<GLfixed, _>(mem, params.cast(), 4) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glLightModelxv skipped because guest parameters could not be staged."); return; }
            }
        };
        unsafe { gles.LightModelxv(pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
    })
}
fn glMaterialf(env: &mut Environment, face: GLenum, pname: GLenum, param: GLfloat) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.Materialf(face, pname, param)
    })
}
fn glMaterialx(env: &mut Environment, face: GLenum, pname: GLenum, param: GLfixed) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.Materialx(face, pname, param)
    })
}
fn glMaterialfv(env: &mut Environment, face: GLenum, pname: GLenum, params: ConstPtr<GLfloat>) {
    with_ctx_and_mem(env, |gles, mem| {
        let values = if params.is_null() { None } else {
            match stage_guest_values::<GLfloat, _>(mem, params.cast(), 4) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glMaterialfv skipped because guest parameters could not be staged."); return; }
            }
        };
        unsafe { gles.Materialfv(face, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
    })
}
fn glMaterialxv(env: &mut Environment, face: GLenum, pname: GLenum, params: ConstPtr<GLfixed>) {
    with_ctx_and_mem(env, |gles, mem| {
        let values = if params.is_null() { None } else {
            match stage_guest_values::<GLfixed, _>(mem, params.cast(), 4) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glMaterialxv skipped because guest parameters could not be staged."); return; }
            }
        };
        unsafe { gles.Materialxv(face, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
    })
}

// Buffers
fn glIsBuffer(env: &mut Environment, buffer: GLuint) -> GLboolean {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.IsBuffer(buffer) })
}
fn glGenBuffers(env: &mut Environment, n: GLsizei, buffers: MutPtr<GLuint>) {
    with_ctx_and_mem(env, |gles, mem| {
        let count = match usize::try_from(n) {
            Ok(count) => count,
            Err(_) => {
                unsafe { gles.GenBuffers(n, std::ptr::null_mut()) };
                return;
            }
        };
        let mut values = Vec::<GLuint>::new();
        if values.try_reserve_exact(count).is_err() {
            log_once!("Warning: glGenBuffers skipped because staging allocation failed.");
            return;
        }
        values.resize(count, 0);
        unsafe { gles.GenBuffers(n, values.as_mut_ptr()) };
        if copy_values_to_guest(mem, buffers.cast(), &values).is_none() {
            log_once!("Warning: glGenBuffers results could not be copied to guest memory.");
        }
    })
}
fn glDeleteBuffers(env: &mut Environment, n: GLsizei, buffers: ConstPtr<GLuint>) {
    with_ctx_and_mem(env, |gles, mem| {
        let count = match usize::try_from(n) {
            Ok(count) => count,
            Err(_) => {
                unsafe { gles.DeleteBuffers(n, std::ptr::null()) };
                return;
            }
        };
        let values = match stage_guest_values::<GLuint, _>(mem, buffers.cast(), count) {
            Some(values) => values,
            None => {
                log_once!("Warning: glDeleteBuffers skipped because guest names could not be staged.");
                return;
            }
        };
        unsafe { gles.DeleteBuffers(n, values.as_ptr()) };
    })
}
fn glBindBuffer(env: &mut Environment, target: GLenum, buffer: GLuint) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.BindBuffer(target, buffer) })
}
fn copy_guest_bytes(mem: &Mem, source: ConstVoidPtr, size: usize) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(size).ok()?;
    bytes.resize(size, 0);
    mem.copy_from_guest(source.cast(), &mut bytes)?;
    Some(bytes)
}

fn stage_guest_values<T: Copy + Default, const MUT: bool>(
    mem: &Mem,
    source: Ptr<std::ffi::c_void, MUT>,
    count: usize,
) -> Option<Vec<T>> {
    let byte_len = count.checked_mul(std::mem::size_of::<T>())?;
    let mut values = Vec::<T>::new();
    if count == 0 {
        return Some(values);
    }
    values.try_reserve_exact(count).ok()?;
    values.resize(count, T::default());
    let bytes = unsafe {
        std::slice::from_raw_parts_mut(values.as_mut_ptr().cast::<u8>(), byte_len)
    };
    mem.copy_from_guest(source, bytes)?;
    Some(values)
}

fn copy_values_to_guest<T: Copy>(
    mem: &mut Mem,
    destination: MutVoidPtr,
    values: &[T],
) -> Option<()> {
    let byte_len = values.len().checked_mul(std::mem::size_of::<T>())?;
    if values.is_empty() {
        return Some(());
    }
    let bytes = unsafe {
        std::slice::from_raw_parts(values.as_ptr().cast::<u8>(), byte_len)
    };
    mem.copy_to_guest(destination, bytes)
}

fn glBufferData(
    env: &mut Environment,
    target: GLenum,
    size: GuestGLsizeiptr,
    data: ConstPtr<GLvoid>,
    usage: GLenum,
) {
    with_ctx_and_mem(env, |gles, mem| {
        if size < 0 {
            unsafe { gles.BufferData(target, size as HostGLsizeiptr, std::ptr::null(), usage) };
            return;
        }
        let staged = if data.is_null() {
            None
        } else {
            let size = match usize::try_from(size) {
                Ok(size) => size,
                Err(_) => return,
            };
            match copy_guest_bytes(mem, data.cast(), size) {
                Some(bytes) => Some(bytes),
                None => {
                    log_once!("Warning: glBufferData skipped because guest data could not be staged.");
                    return;
                }
            }
        };
        let host_data = staged
            .as_ref()
            .map_or(std::ptr::null(), |bytes| bytes.as_ptr().cast::<GLvoid>());
        unsafe { gles.BufferData(target, size as HostGLsizeiptr, host_data, usage) };
    })
}

fn glBufferSubData(
    env: &mut Environment,
    target: GLenum,
    offset: GuestGLintptr,
    size: GuestGLsizeiptr,
    data: ConstPtr<GLvoid>,
) {
    with_ctx_and_mem(env, |gles, mem| {
        if size < 0 || offset < 0 {
            unsafe {
                gles.BufferSubData(
                    target,
                    offset as HostGLintptr,
                    size as HostGLsizeiptr,
                    std::ptr::null(),
                )
            };
            return;
        }
        if data.is_null() {
            unsafe {
                gles.BufferSubData(
                    target,
                    offset as HostGLintptr,
                    size as HostGLsizeiptr,
                    std::ptr::null(),
                )
            };
            return;
        }
        let size = match usize::try_from(size) {
            Ok(size) => size,
            Err(_) => return,
        };
        let staged = match copy_guest_bytes(mem, data.cast(), size) {
            Some(bytes) => bytes,
            None => {
                log_once!("Warning: glBufferSubData skipped because guest data could not be staged.");
                return;
            }
        };
        unsafe {
            gles.BufferSubData(
                target,
                offset as HostGLintptr,
                size as HostGLsizeiptr,
                staged.as_ptr().cast(),
            )
        };
    })
}

// Non-pointers
fn glColor4f(env: &mut Environment, red: GLfloat, green: GLfloat, blue: GLfloat, alpha: GLfloat) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.Color4f(red, green, blue, alpha)
    })
}
fn glColor4x(env: &mut Environment, red: GLfixed, green: GLfixed, blue: GLfixed, alpha: GLfixed) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.Color4x(red, green, blue, alpha)
    })
}
fn glColor4ub(env: &mut Environment, red: GLubyte, green: GLubyte, blue: GLubyte, alpha: GLubyte) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.Color4ub(red, green, blue, alpha)
    })
}
fn glNormal3f(env: &mut Environment, nx: GLfloat, ny: GLfloat, nz: GLfloat) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.Normal3f(nx, ny, nz) })
}
fn glNormal3x(env: &mut Environment, nx: GLfixed, ny: GLfixed, nz: GLfixed) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.Normal3x(nx, ny, nz) })
}

// Pointers

/// Helper for implementing OpenGL pointer setting functions.
///
/// One of the ugliest things in OpenGL is that, depending on dynamic state
/// (`ARRAY_BUFFER_BINDING` or `ELEMENT_ARRAY_BUFFER_BINDING`), the pointer
/// parameter of certain functions is either a pointer or an offset!
///
/// See also: [translate_pointer_or_offset_to_guest]
unsafe fn translate_pointer_or_offset_to_host(
    gles: &mut dyn GLES,
    _mem: &Mem,
    pointer_or_offset: ConstVoidPtr,
    which_binding: GLenum,
) -> *const GLvoid {
    let mut buffer_binding = 0;
    gles.GetIntegerv(which_binding, &mut buffer_binding);
    if buffer_binding != 0 {
        let offset = pointer_or_offset.to_bits();
        offset as usize as *const _
    } else if pointer_or_offset.is_null() {
        std::ptr::null()
    } else {
        // Client-memory pointers are retained in EAGLContextHostObject as guest
        // addresses. Never turn them into host pointers here: the guest backing
        // may become sparse/non-contiguous. Draw wrappers install a temporary
        // host-owned staging buffer immediately before issuing the native draw.
        std::ptr::null()
    }
}

/// Helper for implementing OpenGL pointer retrieval.
///
/// Reverse of [translate_pointer_or_offset_to_host]. Depending on the value
/// of `VERTEX_ARRAY_BUFFER_BINDING`/`NORMAL_ARRAY_BUFFER_BINDING`/etc
/// (not to be confused with `ARRAY_BUFFER_BINDING`, only used when *setting*),
/// the pointer retrieved with `glGetPointerv` may actually be an offset.
///
/// See also: [translate_pointer_or_offset_to_host]
unsafe fn translate_pointer_or_offset_to_guest(
    gles: &mut dyn GLES,
    _mem: &Mem,
    pointer_or_offset: *const GLvoid,
    which_binding: GLenum,
) -> ConstVoidPtr {
    let mut buffer_binding = 0;
    gles.GetIntegerv(which_binding, &mut buffer_binding);
    if buffer_binding != 0 {
        let offset = pointer_or_offset as usize;
        let Ok(offset) = u32::try_from(offset) else {
            log!("glGetPointerv: host buffer offset exceeds the 32-bit guest address space");
            return Ptr::null();
        };
        Ptr::from_bits(offset)
    } else if pointer_or_offset.is_null() {
        Ptr::null()
    } else {
        // Client-memory pointers are recovered from the context's guest
        // shadow state in glGetPointerv. A native pointer without a matching
        // shadow entry is not a guest address and must not be reverse-mapped.
        ConstVoidPtr::null()
    }
}

fn glColorPointer(
    env: &mut Environment,
    size: GLint,
    type_: GLenum,
    stride: GLsizei,
    guest_pointer: ConstVoidPtr,
) {
    let state = with_ctx_and_mem(env, |gles, mem| unsafe {
        let host_pointer = translate_pointer_or_offset_to_host(
            gles, mem, guest_pointer, gles11::ARRAY_BUFFER_BINDING,
        );
        gles.ColorPointer(size, type_, stride, host_pointer);
        let mut binding = 0;
        gles.GetIntegerv(gles11::ARRAY_BUFFER_BINDING, &mut binding);
        ClientArrayPointerState {
            pointer: guest_pointer,
            size,
            type_,
            stride,
            array_buffer_binding: binding as GLuint,
        }
    });
    let current_ctx = env.framework_state.opengles
        .current_ctx_for_thread(env.current_thread).unwrap();
    env.objc.borrow_mut::<EAGLContextHostObject>(current_ctx)
        .client_array_pointers.insert((gles11::TEXTURE0, gles11::COLOR_ARRAY), state);
}
fn glNormalPointer(
    env: &mut Environment,
    type_: GLenum,
    stride: GLsizei,
    guest_pointer: ConstVoidPtr,
) {
    let state = with_ctx_and_mem(env, |gles, mem| unsafe {
        let host_pointer = translate_pointer_or_offset_to_host(
            gles, mem, guest_pointer, gles11::ARRAY_BUFFER_BINDING,
        );
        gles.NormalPointer(type_, stride, host_pointer);
        let mut binding = 0;
        gles.GetIntegerv(gles11::ARRAY_BUFFER_BINDING, &mut binding);
        ClientArrayPointerState {
            pointer: guest_pointer,
            size: 3,
            type_,
            stride,
            array_buffer_binding: binding as GLuint,
        }
    });
    let current_ctx = env.framework_state.opengles
        .current_ctx_for_thread(env.current_thread).unwrap();
    env.objc.borrow_mut::<EAGLContextHostObject>(current_ctx)
        .client_array_pointers.insert((gles11::TEXTURE0, gles11::NORMAL_ARRAY), state);
}
fn glTexCoordPointer(
    env: &mut Environment,
    size: GLint,
    type_: GLenum,
    stride: GLsizei,
    guest_pointer: ConstVoidPtr,
) {
    let (state, texture_unit) = with_ctx_and_mem(env, |gles, mem| unsafe {
        let host_pointer = translate_pointer_or_offset_to_host(
            gles, mem, guest_pointer, gles11::ARRAY_BUFFER_BINDING,
        );
        gles.TexCoordPointer(size, type_, stride, host_pointer);
        let mut binding = 0;
        let mut texture_unit = gles11::TEXTURE0 as GLint;
        gles.GetIntegerv(gles11::ARRAY_BUFFER_BINDING, &mut binding);
        gles.GetIntegerv(gles11::CLIENT_ACTIVE_TEXTURE, &mut texture_unit);
        (
            ClientArrayPointerState {
                pointer: guest_pointer,
                size,
                type_,
                stride,
                array_buffer_binding: binding as GLuint,
            },
            texture_unit as GLenum,
        )
    });
    let current_ctx = env.framework_state.opengles
        .current_ctx_for_thread(env.current_thread).unwrap();
    env.objc.borrow_mut::<EAGLContextHostObject>(current_ctx)
        .client_array_pointers.insert((texture_unit, gles11::TEXTURE_COORD_ARRAY), state);
}
fn glVertexPointer(
    env: &mut Environment,
    size: GLint,
    type_: GLenum,
    stride: GLsizei,
    guest_pointer: ConstVoidPtr,
) {
    let state = with_ctx_and_mem(env, |gles, mem| unsafe {
        let host_pointer = translate_pointer_or_offset_to_host(
            gles, mem, guest_pointer, gles11::ARRAY_BUFFER_BINDING,
        );
        gles.VertexPointer(size, type_, stride, host_pointer);
        let mut binding = 0;
        gles.GetIntegerv(gles11::ARRAY_BUFFER_BINDING, &mut binding);
        ClientArrayPointerState {
            pointer: guest_pointer,
            size,
            type_,
            stride,
            array_buffer_binding: binding as GLuint,
        }
    });
    let current_ctx = env.framework_state.opengles
        .current_ctx_for_thread(env.current_thread).unwrap();
    env.objc.borrow_mut::<EAGLContextHostObject>(current_ctx)
        .client_array_pointers.insert((gles11::TEXTURE0, gles11::VERTEX_ARRAY), state);
}

// An element-buffer offset cannot be inspected through guest memory. Until the
// bridge has a verified readback path for EBO contents, refuse the mixed case
// where the draw would also dereference one or more guest client arrays.
fn has_enabled_client_memory_arrays(gles: &mut dyn GLES) -> bool {
    unsafe {
        let fixed_arrays = [
            (gles11::VERTEX_ARRAY, gles11::VERTEX_ARRAY_BUFFER_BINDING),
            (gles11::NORMAL_ARRAY, gles11::NORMAL_ARRAY_BUFFER_BINDING),
            (gles11::COLOR_ARRAY, gles11::COLOR_ARRAY_BUFFER_BINDING),
        ];
        for (array, binding_pname) in fixed_arrays {
            let mut enabled = 0;
            let mut binding = 0;
            gles.GetBooleanv(array, &mut enabled);
            if enabled != 0 {
                gles.GetIntegerv(binding_pname, &mut binding);
                if binding == 0 {
                    return true;
                }
            }
        }

        let mut previous_client_texture = gles11::TEXTURE0 as GLint;
        let mut max_texture_units = 1;
        gles.GetIntegerv(gles11::CLIENT_ACTIVE_TEXTURE, &mut previous_client_texture);
        gles.GetIntegerv(gles11::MAX_TEXTURE_UNITS, &mut max_texture_units);
        let max_texture_units = max_texture_units.max(1);
        let mut has_client_texture_array = false;
        for unit in 0..max_texture_units {
            gles.ClientActiveTexture(gles11::TEXTURE0 + unit as GLenum);
            let mut enabled = 0;
            let mut binding = 0;
            gles.GetBooleanv(gles11::TEXTURE_COORD_ARRAY, &mut enabled);
            if enabled != 0 {
                gles.GetIntegerv(gles11::TEXTURE_COORD_ARRAY_BUFFER_BINDING, &mut binding);
                if binding == 0 {
                    has_client_texture_array = true;
                    break;
                }
            }
        }
        gles.ClientActiveTexture(previous_client_texture as GLenum);
        has_client_texture_array
    }
}

// Return the byte width of a GLES scalar type used by client arrays.
fn client_array_scalar_size(type_: GLenum) -> Option<usize> {
    match type_ {
        gles11::BYTE | gles11::UNSIGNED_BYTE => Some(1),
        gles11::SHORT | gles11::UNSIGNED_SHORT => Some(2),
        gles11::FIXED | gles11::FLOAT => Some(4),
        _ => None,
    }
}

// Calculate the smallest guest-memory prefix that contains every element
// referenced by glDrawArrays. The returned length is measured from the
// original client-array pointer (not from first), because GLES still
// receives first when drawing from the staged copy.
fn client_array_draw_span(
    size: GLint,
    type_: GLenum,
    stride: GLsizei,
    first: GLint,
    count: GLsizei,
) -> Option<usize> {
    if size <= 0 || first < 0 || count <= 0 || stride < 0 {
        return None;
    }
    let scalar_size = client_array_scalar_size(type_)?;
    let element_size = (size as usize).checked_mul(scalar_size)?;
    let stride = if stride == 0 {
        element_size
    } else {
        stride as usize
    };
    let last_index = (first as usize).checked_add((count - 1) as usize)?;
    last_index.checked_mul(stride)?.checked_add(element_size)
}

#[cfg(test)]
mod client_array_span_tests {
    use super::*;

    #[test]
    fn packed_arrays_include_all_elements_before_first() {
        assert_eq!(client_array_draw_span(3, gles11::FLOAT, 0, 2, 4), Some(72));
    }

    #[test]
    fn strided_arrays_include_final_element_payload() {
        assert_eq!(client_array_draw_span(4, gles11::UNSIGNED_BYTE, 8, 1, 3), Some(28));
    }

    #[test]
    fn rejects_invalid_ranges_and_types() {
        assert_eq!(client_array_draw_span(3, gles11::FLOAT, 0, -1, 1), None);
        assert_eq!(client_array_draw_span(3, gles11::FLOAT, 0, 0, 0), None);
        assert_eq!(client_array_draw_span(3, gles11::UNSIGNED_SHORT, 0, 0, 1), Some(6));
        assert_eq!(client_array_draw_span(3, 0xDEAD, 0, 0, 1), None);
    }

}

// Copy an element-buffer range while it is mapped read-only. The offset
// supplied to glDrawElements is a byte offset when an EBO is bound.
fn checked_buffer_range_end(offset: usize, length: usize, buffer_size: usize) -> Option<usize> {
    let end = offset.checked_add(length)?;
    (end <= buffer_size).then_some(end)
}

fn copy_element_buffer_range(
    gles: &mut dyn GLES,
    offset: usize,
    length: usize,
) -> Option<Vec<u8>> {
    const READ_ONLY_OES: GLenum = 0x88B8;
    unsafe {
        let mut buffer_size = 0;
        gles.GetBufferParameteriv(
            gles11::ELEMENT_ARRAY_BUFFER,
            gles11::BUFFER_SIZE,
            &mut buffer_size,
        );
        let buffer_size = usize::try_from(buffer_size).ok()?;
        checked_buffer_range_end(offset, length, buffer_size)?;

        let mapped = gles.MapBufferOES(gles11::ELEMENT_ARRAY_BUFFER, READ_ONLY_OES);
        if mapped.is_null() {
            return None;
        }

        let mut copy = Vec::new();
        if copy.try_reserve_exact(length).is_err() {
            gles.UnmapBufferOES(gles11::ELEMENT_ARRAY_BUFFER);
            return None;
        }
        let source = std::slice::from_raw_parts((mapped as *const u8).add(offset), length);
        copy.extend_from_slice(source);
        if gles.UnmapBufferOES(gles11::ELEMENT_ARRAY_BUFFER) == gles11::FALSE {
            return None;
        }
        Some(copy)
    }
}

#[cfg(test)]
mod element_buffer_range_tests {
    use super::*;

    #[test]
    fn accepts_ranges_inside_buffer() {
        assert_eq!(checked_buffer_range_end(4, 8, 12), Some(12));
        assert_eq!(checked_buffer_range_end(0, 0, 0), Some(0));
    }

    #[test]
    fn rejects_out_of_bounds_and_overflowing_ranges() {
        assert_eq!(checked_buffer_range_end(4, 9, 12), None);
        assert_eq!(checked_buffer_range_end(usize::MAX - 1, 4, usize::MAX), None);
    }
}

#[cfg(test)]
mod pixel_transfer_size_tests {
    use super::*;

    #[test]
    fn accounts_for_unpack_and_pack_row_alignment() {
        // RGB rows of width 1 occupy 3 bytes, padded to 4-byte rows.
        assert_eq!(pixel_data_size(1, 2, gles11::RGB, gles11::UNSIGNED_BYTE, 4), Some(7));
        assert_eq!(pixel_data_size(1, 2, gles11::RGB, gles11::UNSIGNED_BYTE, 1), Some(6));
    }

    #[test]
    fn handles_packed_pixels_and_empty_images() {
        assert_eq!(
            pixel_data_size(3, 2, gles11::RGBA, gles11::UNSIGNED_SHORT_4_4_4_4, 4),
            Some(14)
        );
        assert_eq!(pixel_data_size(0, 10, gles11::RGBA, gles11::UNSIGNED_BYTE, 4), Some(0));
    }

    #[test]
    fn rejects_unsupported_formats_and_alignment() {
        assert_eq!(pixel_data_size(2, 2, 0xDEAD, gles11::UNSIGNED_BYTE, 4), None);
        assert_eq!(pixel_data_size(2, 2, gles11::RGBA, gles11::UNSIGNED_BYTE, 3), None);
        assert_eq!(pixel_data_size(-1, 2, gles11::RGBA, gles11::UNSIGNED_BYTE, 4), None);
    }
}

// GLES 1.x glDrawElements accepts only unsigned byte or unsigned short
// indices. Unsigned-int indices are not part of the GLES 1.1 API.
fn client_index_size(type_: GLenum) -> Option<usize> {
    match type_ {
        gles11::UNSIGNED_BYTE => Some(1),
        gles11::UNSIGNED_SHORT => Some(2),
        _ => None,
    }
}

fn max_client_index(type_: GLenum, indices: &[u8]) -> Option<u32> {
    let width = client_index_size(type_)?;
    if indices.is_empty() || indices.len() % width != 0 {
        return None;
    }
    match width {
        1 => indices.iter().copied().map(u32::from).max(),
        2 => indices
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]) as u32)
            .max(),
        _ => None,
    }
}

#[cfg(test)]
mod client_index_tests {
    use super::*;

    #[test]
    fn finds_maximum_unsigned_byte_index() {
        assert_eq!(max_client_index(gles11::UNSIGNED_BYTE, &[2, 255, 7]), Some(255));
    }

    #[test]
    fn finds_maximum_unsigned_short_index() {
        assert_eq!(
            max_client_index(gles11::UNSIGNED_SHORT, &[3, 0, 0x34, 0x12, 8, 0]),
            Some(0x1234)
        );
    }

    #[test]
    fn rejects_invalid_index_formats_and_empty_data() {
        assert_eq!(max_client_index(gles11::UNSIGNED_SHORT, &[1]), None);
        assert_eq!(max_client_index(gles11::UNSIGNED_BYTE, &[]), None);
        assert_eq!(max_client_index(0xDEAD, &[1, 2]), None);
    }
}

// Bound temporary host allocations even when a guest supplies extreme draw
// parameters. Realistic game vertex buffers are far smaller than this limit.
const MAX_CLIENT_ARRAY_STAGING_BYTES: usize = 64 * 1024 * 1024;

// Copy enabled guest client arrays into host-owned buffers for the duration
// of a draw. The returned Vecs must remain alive until the native draw ends.
fn stage_client_arrays_for_draw(
    gles: &mut dyn GLES,
    mem: &Mem,
    states: &std::collections::HashMap<(GLenum, GLenum), ClientArrayPointerState>,
    first: GLint,
    count: GLsizei,
    max_staging_bytes: usize,
) -> Option<Vec<(GLenum, GLenum, ClientArrayPointerState, Vec<u8>)>> {
    let mut arrays = Vec::new();
    let mut total_staged_bytes = 0usize;
    unsafe {
        let mut previous_client_texture = gles11::TEXTURE0 as GLint;
        gles.GetIntegerv(gles11::CLIENT_ACTIVE_TEXTURE, &mut previous_client_texture);
        let result = (|| {
            for array in [gles11::VERTEX_ARRAY, gles11::NORMAL_ARRAY, gles11::COLOR_ARRAY] {
                let mut enabled = gles11::FALSE;
                gles.GetBooleanv(array, &mut enabled);
                if enabled == gles11::FALSE {
                    continue;
                }
                let state = *states.get(&(gles11::TEXTURE0, array))?;
                if state.array_buffer_binding != 0 {
                    continue;
                }
                let size = client_array_draw_span(state.size, state.type_, state.stride, first, count)?;
                total_staged_bytes = total_staged_bytes.checked_add(size)?;
                if total_staged_bytes > max_staging_bytes {
                    return None;
                }
                let mut data = Vec::new();
                data.try_reserve_exact(size).ok()?;
                data.resize(size, 0);
                mem.copy_from_guest(state.pointer, &mut data)?;
                arrays.push((gles11::TEXTURE0, array, state, data));
            }

            let mut max_texture_units = 1;
            gles.GetIntegerv(gles11::MAX_TEXTURE_UNITS, &mut max_texture_units);
            for unit in 0..max_texture_units.max(1) {
                let texture_unit = gles11::TEXTURE0 + unit as GLenum;
                gles.ClientActiveTexture(texture_unit);
                let mut enabled = gles11::FALSE;
                gles.GetBooleanv(gles11::TEXTURE_COORD_ARRAY, &mut enabled);
                if enabled == gles11::FALSE {
                    continue;
                }
                let state = *states.get(&(texture_unit, gles11::TEXTURE_COORD_ARRAY))?;
                if state.array_buffer_binding != 0 {
                    continue;
                }
                let size = client_array_draw_span(state.size, state.type_, state.stride, first, count)?;
                total_staged_bytes = total_staged_bytes.checked_add(size)?;
                if total_staged_bytes > max_staging_bytes {
                    return None;
                }
                let mut data = Vec::new();
                data.try_reserve_exact(size).ok()?;
                data.resize(size, 0);
                mem.copy_from_guest(state.pointer, &mut data)?;
                arrays.push((texture_unit, gles11::TEXTURE_COORD_ARRAY, state, data));
            }
            Some(arrays)
        })();
        gles.ClientActiveTexture(previous_client_texture as GLenum);
        result
    }
}

unsafe fn set_client_array_pointer(
    gles: &mut dyn GLES,
    array: GLenum,
    state: ClientArrayPointerState,
    pointer: *const GLvoid,
) {
    match array {
        gles11::VERTEX_ARRAY => gles.VertexPointer(state.size, state.type_, state.stride, pointer),
        gles11::COLOR_ARRAY => gles.ColorPointer(state.size, state.type_, state.stride, pointer),
        gles11::NORMAL_ARRAY => gles.NormalPointer(state.type_, state.stride, pointer),
        gles11::TEXTURE_COORD_ARRAY => {
            gles.TexCoordPointer(state.size, state.type_, state.stride, pointer)
        }
        _ => unreachable!("unknown GLES client array"),
    }
}

// Drawing
fn glDrawArrays(env: &mut Environment, mode: GLenum, first: GLint, count: GLsizei) {
    let states = env
        .framework_state
        .opengles
        .current_ctx_for_thread(env.current_thread)
        .map(|current_ctx| {
            env.objc
                .borrow::<EAGLContextHostObject>(current_ctx)
                .client_array_pointers
                .clone()
        })
        .unwrap_or_default();

    with_ctx_and_mem(env, |gles, mem| unsafe {
        let fog_state_backup = clamp_fog_state_values(gles);
        if count <= 0 || first < 0 {
            gles.DrawArrays(mode, first, count);
            restore_fog_state_values(gles, fog_state_backup);
            return;
        }

        let staged = match stage_client_arrays_for_draw(gles, mem, &states, first, count, MAX_CLIENT_ARRAY_STAGING_BYTES) {
            Some(staged) => staged,
            None => {
                log_once!("Warning: skipping glDrawArrays because an enabled guest client array could not be staged safely.");
                restore_fog_state_values(gles, fog_state_backup);
                return;
            }
        };

        let mut old_array_buffer = 0;
        let mut old_client_texture = gles11::TEXTURE0 as GLint;
        gles.GetIntegerv(gles11::ARRAY_BUFFER_BINDING, &mut old_array_buffer);
        gles.GetIntegerv(gles11::CLIENT_ACTIVE_TEXTURE, &mut old_client_texture);

        // Install staged pointers with ARRAY_BUFFER 0 so the host sees client
        // memory, not offsets into whichever VBO the app last bound.
        gles.BindBuffer(gles11::ARRAY_BUFFER, 0);
        for (texture_unit, array, state, data) in &staged {
            if *array == gles11::TEXTURE_COORD_ARRAY {
                gles.ClientActiveTexture(*texture_unit);
            }
            set_client_array_pointer(gles, *array, *state, data.as_ptr().cast());
        }

        gles.DrawArrays(mode, first, count);

        // Restore the guest pointers before the staging Vecs are dropped.
        for (texture_unit, array, state, _) in &staged {
            if *array == gles11::TEXTURE_COORD_ARRAY {
                gles.ClientActiveTexture(*texture_unit);
            }
            let original = translate_pointer_or_offset_to_host(
                gles,
                mem,
                state.pointer,
                gles11::ARRAY_BUFFER_BINDING,
            );
            set_client_array_pointer(gles, *array, *state, original);
        }
        gles.BindBuffer(gles11::ARRAY_BUFFER, old_array_buffer as GLuint);
        gles.ClientActiveTexture(old_client_texture as GLenum);
        restore_fog_state_values(gles, fog_state_backup);
    })
}
fn glDrawElements(
    env: &mut Environment,
    mode: GLenum,
    count: GLsizei,
    type_: GLenum,
    indices: ConstVoidPtr,
) {
    let states = env
        .framework_state
        .opengles
        .current_ctx_for_thread(env.current_thread)
        .map(|current_ctx| {
            env.objc
                .borrow::<EAGLContextHostObject>(current_ctx)
                .client_array_pointers
                .clone()
        })
        .unwrap_or_default();

    with_ctx_and_mem(env, |gles, mem| unsafe {
        let fog_state_backup = clamp_fog_state_values(gles);
        let mut element_array_buffer = 0;
        gles.GetIntegerv(gles11::ELEMENT_ARRAY_BUFFER_BINDING, &mut element_array_buffer);

        if element_array_buffer != 0 {
            let ebo_index_pointer = translate_pointer_or_offset_to_host(
                gles,
                mem,
                indices,
                gles11::ELEMENT_ARRAY_BUFFER_BINDING,
            );
            if !has_enabled_client_memory_arrays(gles) {
                gles.DrawElements(mode, count, type_, ebo_index_pointer);
                restore_fog_state_values(gles, fog_state_backup);
                return;
            }

            // EBO + client arrays: read just the index range to determine
            // which guest vertices must be staged. The actual draw continues
            // to use the original EBO and byte offset.
            if count <= 0 {
                gles.DrawElements(mode, count, type_, ebo_index_pointer);
                restore_fog_state_values(gles, fog_state_backup);
                return;
            }
            let index_width = match client_index_size(type_) {
                Some(width) => width,
                None => {
                    gles.DrawElements(mode, count, type_, ebo_index_pointer);
                    restore_fog_state_values(gles, fog_state_backup);
                    return;
                }
            };
            let index_bytes = match (count as usize).checked_mul(index_width) {
                Some(size) if size <= MAX_CLIENT_ARRAY_STAGING_BYTES => size,
                _ => {
                    log_once!("Warning: skipping EBO glDrawElements because its index range is too large.");
                    restore_fog_state_values(gles, fog_state_backup);
                    return;
                }
            };
            let index_offset = indices.to_bits() as usize;
            let staged_indices = match copy_element_buffer_range(gles, index_offset, index_bytes) {
                Some(copy) => copy,
                None => {
                    log_once!("Warning: skipping EBO glDrawElements because its index data could not be mapped and read safely.");
                    restore_fog_state_values(gles, fog_state_backup);
                    return;
                }
            };
            let max_index = match max_client_index(type_, &staged_indices) {
                Some(index) => index,
                None => {
                    restore_fog_state_values(gles, fog_state_backup);
                    return;
                }
            };
            let vertex_count = (max_index + 1) as GLsizei;
            let staged_arrays = match stage_client_arrays_for_draw(
                gles,
                mem,
                &states,
                0,
                vertex_count,
                MAX_CLIENT_ARRAY_STAGING_BYTES - index_bytes,
            ) {
                Some(staged) => staged,
                None => {
                    log_once!("Warning: skipping EBO glDrawElements because an enabled guest client array could not be staged safely.");
                    restore_fog_state_values(gles, fog_state_backup);
                    return;
                }
            };

            let mut old_array_buffer = 0;
            let mut old_client_texture = gles11::TEXTURE0 as GLint;
            gles.GetIntegerv(gles11::ARRAY_BUFFER_BINDING, &mut old_array_buffer);
            gles.GetIntegerv(gles11::CLIENT_ACTIVE_TEXTURE, &mut old_client_texture);
            gles.BindBuffer(gles11::ARRAY_BUFFER, 0);
            for (texture_unit, array, state, data) in &staged_arrays {
                if *array == gles11::TEXTURE_COORD_ARRAY {
                    gles.ClientActiveTexture(*texture_unit);
                }
                set_client_array_pointer(gles, *array, *state, data.as_ptr().cast());
            }

            // Keep the EBO bound: indices remains an offset into its store.
            gles.DrawElements(mode, count, type_, ebo_index_pointer);

            for (texture_unit, array, state, _) in &staged_arrays {
                if *array == gles11::TEXTURE_COORD_ARRAY {
                    gles.ClientActiveTexture(*texture_unit);
                }
                let original = translate_pointer_or_offset_to_host(
                    gles,
                    mem,
                    state.pointer,
                    gles11::ARRAY_BUFFER_BINDING,
                );
                set_client_array_pointer(gles, *array, *state, original);
            }
            gles.BindBuffer(gles11::ARRAY_BUFFER, old_array_buffer as GLuint);
            gles.ClientActiveTexture(old_client_texture as GLenum);
            restore_fog_state_values(gles, fog_state_backup);
            return;
        }

        if count <= 0 {
            // No index memory is accessed for an empty draw. Let GLES report
            // the usual error for a negative count, if applicable.
            gles.DrawElements(mode, count, type_, std::ptr::null());
            restore_fog_state_values(gles, fog_state_backup);
            return;
        }

        let index_width = match client_index_size(type_) {
            Some(width) => width,
            None => {
                // GLES rejects unsupported index types before dereferencing
                // the pointer. Passing null preserves the GL error path.
                gles.DrawElements(mode, count, type_, std::ptr::null());
                restore_fog_state_values(gles, fog_state_backup);
                return;
            }
        };
        let index_bytes = match (count as usize).checked_mul(index_width) {
            Some(size) if size <= MAX_CLIENT_ARRAY_STAGING_BYTES => size,
            _ => {
                log_once!("Warning: skipping glDrawElements because its guest index range is too large.");
                restore_fog_state_values(gles, fog_state_backup);
                return;
            }
        };
        let mut staged_indices = Vec::new();
        if staged_indices.try_reserve_exact(index_bytes).is_err() {
            log_once!("Warning: skipping glDrawElements because index staging allocation failed.");
            restore_fog_state_values(gles, fog_state_backup);
            return;
        }
        staged_indices.resize(index_bytes, 0);
        if mem.copy_from_guest(indices, &mut staged_indices).is_none() {
            log_once!("Warning: skipping glDrawElements because guest indices could not be read safely.");
            restore_fog_state_values(gles, fog_state_backup);
            return;
        }
        let max_index = match max_client_index(type_, &staged_indices) {
            Some(index) => index,
            None => {
                restore_fog_state_values(gles, fog_state_backup);
                return;
            }
        };
        // GLES 1.1 indices are at most 16-bit, so max_index + 1 always fits
        // in GLsizei (a signed 32-bit count).
        let vertex_count = (max_index + 1) as GLsizei;

        let staged_arrays = match stage_client_arrays_for_draw(
            gles,
            mem,
            &states,
            0,
            vertex_count,
            MAX_CLIENT_ARRAY_STAGING_BYTES - index_bytes,
        ) {
            Some(staged) => staged,
            None => {
                log_once!("Warning: skipping glDrawElements because an enabled guest client array could not be staged safely.");
                restore_fog_state_values(gles, fog_state_backup);
                return;
            }
        };

        let mut old_array_buffer = 0;
        let mut old_client_texture = gles11::TEXTURE0 as GLint;
        gles.GetIntegerv(gles11::ARRAY_BUFFER_BINDING, &mut old_array_buffer);
        gles.GetIntegerv(gles11::CLIENT_ACTIVE_TEXTURE, &mut old_client_texture);

        if !staged_arrays.is_empty() {
            gles.BindBuffer(gles11::ARRAY_BUFFER, 0);
            for (texture_unit, array, state, data) in &staged_arrays {
                if *array == gles11::TEXTURE_COORD_ARRAY {
                    gles.ClientActiveTexture(*texture_unit);
                }
                set_client_array_pointer(gles, *array, *state, data.as_ptr().cast());
            }
        }

        gles.DrawElements(mode, count, type_, staged_indices.as_ptr().cast());

        for (texture_unit, array, state, _) in &staged_arrays {
            if *array == gles11::TEXTURE_COORD_ARRAY {
                gles.ClientActiveTexture(*texture_unit);
            }
            let original = translate_pointer_or_offset_to_host(
                gles,
                mem,
                state.pointer,
                gles11::ARRAY_BUFFER_BINDING,
            );
            set_client_array_pointer(gles, *array, *state, original);
        }
        if !staged_arrays.is_empty() {
            gles.BindBuffer(gles11::ARRAY_BUFFER, old_array_buffer as GLuint);
        }
        gles.ClientActiveTexture(old_client_texture as GLenum);
        restore_fog_state_values(gles, fog_state_backup);
    })
}

// Clearing
fn glClear(env: &mut Environment, mask: GLbitfield) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.Clear(mask) });
}
fn glClearColor(
    env: &mut Environment,
    red: GLclampf,
    green: GLclampf,
    blue: GLclampf,
    alpha: GLclampf,
) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.ClearColor(red, green, blue, alpha)
    });
}
fn glClearColorx(
    env: &mut Environment,
    red: GLclampx,
    green: GLclampx,
    blue: GLclampx,
    alpha: GLclampx,
) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.ClearColorx(red, green, blue, alpha)
    });
}
fn glClearDepthf(env: &mut Environment, depth: GLclampf) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.ClearDepthf(depth) });
}
fn glClearDepthx(env: &mut Environment, depth: GLclampx) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.ClearDepthx(depth) });
}
fn glClearStencil(env: &mut Environment, s: GLint) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.ClearStencil(s) });
}

// Matrix stack operations
fn glMatrixMode(env: &mut Environment, mode: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.MatrixMode(mode) };
    });
}
fn glLoadIdentity(env: &mut Environment) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.LoadIdentity() };
    });
}
fn glLoadMatrixf(env: &mut Environment, m: ConstPtr<GLfloat>) {
    with_ctx_and_mem(env, |gles, mem| {
        if m.is_null() {
            unsafe { gles.LoadMatrixf(std::ptr::null()) };
            return;
        }
        let values = match stage_guest_values::<GLfloat, _>(mem, m.cast(), 16) {
            Some(values) => values,
            None => { log_once!("Warning: glLoadMatrixf skipped because its matrix could not be staged."); return; }
        };
        unsafe { gles.LoadMatrixf(values.as_ptr()) };
    });
}
fn glLoadMatrixx(env: &mut Environment, m: ConstPtr<GLfixed>) {
    with_ctx_and_mem(env, |gles, mem| {
        if m.is_null() {
            unsafe { gles.LoadMatrixx(std::ptr::null()) };
            return;
        }
        let values = match stage_guest_values::<GLfixed, _>(mem, m.cast(), 16) {
            Some(values) => values,
            None => { log_once!("Warning: glLoadMatrixx skipped because its matrix could not be staged."); return; }
        };
        unsafe { gles.LoadMatrixx(values.as_ptr()) };
    });
}
fn glMultMatrixf(env: &mut Environment, m: ConstPtr<GLfloat>) {
    with_ctx_and_mem(env, |gles, mem| {
        if m.is_null() {
            unsafe { gles.MultMatrixf(std::ptr::null()) };
            return;
        }
        let values = match stage_guest_values::<GLfloat, _>(mem, m.cast(), 16) {
            Some(values) => values,
            None => { log_once!("Warning: glMultMatrixf skipped because its matrix could not be staged."); return; }
        };
        unsafe { gles.MultMatrixf(values.as_ptr()) };
    });
}
fn glMultMatrixx(env: &mut Environment, m: ConstPtr<GLfixed>) {
    with_ctx_and_mem(env, |gles, mem| {
        if m.is_null() {
            unsafe { gles.MultMatrixx(std::ptr::null()) };
            return;
        }
        let values = match stage_guest_values::<GLfixed, _>(mem, m.cast(), 16) {
            Some(values) => values,
            None => { log_once!("Warning: glMultMatrixx skipped because its matrix could not be staged."); return; }
        };
        unsafe { gles.MultMatrixx(values.as_ptr()) };
    });
}
fn glPushMatrix(env: &mut Environment) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.PushMatrix() };
    });
}
fn glPopMatrix(env: &mut Environment) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.PopMatrix() };
    });
}
fn glOrthof(
    env: &mut Environment,
    left: GLfloat,
    right: GLfloat,
    bottom: GLfloat,
    top: GLfloat,
    near: GLfloat,
    far: GLfloat,
) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.Orthof(left, right, bottom, top, near, far) };
    });
}
fn glOrthox(
    env: &mut Environment,
    left: GLfixed,
    right: GLfixed,
    bottom: GLfixed,
    top: GLfixed,
    near: GLfixed,
    far: GLfixed,
) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.Orthox(left, right, bottom, top, near, far) };
    });
}
fn glFrustumf(
    env: &mut Environment,
    left: GLfloat,
    right: GLfloat,
    bottom: GLfloat,
    top: GLfloat,
    near: GLfloat,
    far: GLfloat,
) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.Frustumf(left, right, bottom, top, near, far) };
    });
}
fn glFrustumx(
    env: &mut Environment,
    left: GLfixed,
    right: GLfixed,
    bottom: GLfixed,
    top: GLfixed,
    near: GLfixed,
    far: GLfixed,
) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.Frustumx(left, right, bottom, top, near, far) };
    });
}
fn glRotatef(env: &mut Environment, angle: GLfloat, x: GLfloat, y: GLfloat, z: GLfloat) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.Rotatef(angle, x, y, z) };
    });
}
fn glRotatex(env: &mut Environment, angle: GLfixed, x: GLfixed, y: GLfixed, z: GLfixed) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.Rotatex(angle, x, y, z) };
    });
}
fn glScalef(env: &mut Environment, x: GLfloat, y: GLfloat, z: GLfloat) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.Scalef(x, y, z) };
    });
}
fn glScalex(env: &mut Environment, x: GLfixed, y: GLfixed, z: GLfixed) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.Scalex(x, y, z) };
    });
}
fn glTranslatef(env: &mut Environment, x: GLfloat, y: GLfloat, z: GLfloat) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.Translatef(x, y, z) };
    });
}
fn glTranslatex(env: &mut Environment, x: GLfixed, y: GLfixed, z: GLfixed) {
    with_ctx_and_mem(env, |gles, _mem| {
        unsafe { gles.Translatex(x, y, z) };
    });
}

// Textures
fn glPixelStorei(env: &mut Environment, pname: GLenum, param: GLint) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.PixelStorei(pname, param) })
}
fn glReadPixels(
    env: &mut Environment,
    x: GLint,
    y: GLint,
    width: GLsizei,
    height: GLsizei,
    format: GLenum,
    type_: GLenum,
    pixels: MutVoidPtr,
) {
    with_ctx_and_mem(env, |gles, mem| {
        if pixels.is_null() {
            log_once!("Warning: glReadPixels skipped because its guest output pointer is null.");
            return;
        }
        if width < 0 || height < 0 {
            unsafe { gles.ReadPixels(x, y, width, height, format, type_, std::ptr::null_mut()) };
            return;
        }
        let mut alignment = 4;
        unsafe { gles.GetIntegerv(0x0D05 /* PACK_ALIGNMENT */, &mut alignment) };
        let size = match pixel_data_size(width, height, format, type_, alignment) {
            Some(size) => size,
            None => {
                log_once!("Warning: glReadPixels skipped because its output range could not be sized safely.");
                return;
            }
        };
        let mut staged = Vec::new();
        if staged.try_reserve_exact(size).is_err() {
            log_once!("Warning: glReadPixels skipped because its staging allocation failed.");
            return;
        }
        staged.resize(size, 0);
        unsafe {
            gles.ReadPixels(x, y, width, height, format, type_, staged.as_mut_ptr().cast());
        }
        if mem.copy_to_guest(pixels.cast(), &staged).is_none() {
            log_once!("Warning: glReadPixels result discarded because the guest output range is invalid.");
        }
    })
}
fn glGenTextures(env: &mut Environment, n: GLsizei, textures: MutPtr<GLuint>) {
    with_ctx_and_mem(env, |gles, mem| {
        let count = match usize::try_from(n) {
            Ok(count) => count,
            Err(_) => {
                unsafe { gles.GenTextures(n, std::ptr::null_mut()) };
                return;
            }
        };
        let mut values = Vec::<GLuint>::new();
        if values.try_reserve_exact(count).is_err() {
            log_once!("Warning: glGenTextures skipped because staging allocation failed.");
            return;
        }
        values.resize(count, 0);
        unsafe { gles.GenTextures(n, values.as_mut_ptr()) };
        if copy_values_to_guest(mem, textures.cast(), &values).is_none() {
            log_once!("Warning: glGenTextures results could not be copied to guest memory.");
        }
    })
}
fn glDeleteTextures(env: &mut Environment, n: GLsizei, textures: ConstPtr<GLuint>) {
    with_ctx_and_mem(env, |gles, mem| {
        let count = match usize::try_from(n) {
            Ok(count) => count,
            Err(_) => {
                unsafe { gles.DeleteTextures(n, std::ptr::null()) };
                return;
            }
        };
        let values = match stage_guest_values::<GLuint, _>(mem, textures.cast(), count) {
            Some(values) => values,
            None => {
                log_once!("Warning: glDeleteTextures skipped because guest names could not be staged.");
                return;
            }
        };
        unsafe { gles.DeleteTextures(n, values.as_ptr()) };
    })
}
fn glActiveTexture(env: &mut Environment, texture: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.ActiveTexture(texture) })
}
fn glIsTexture(env: &mut Environment, texture: GLuint) -> GLboolean {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.IsTexture(texture) })
}
fn glBindTexture(env: &mut Environment, target: GLenum, texture: GLuint) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.BindTexture(target, texture)
    })
}
fn glTexParameteri(env: &mut Environment, target: GLenum, pname: GLenum, param: GLint) {
    // So long as we haven't implemented glDrawTexOES yet, we can just ignore
    // this parameter, because it doesn't do anything for normal texture use.
    if pname == gles11::TEXTURE_CROP_RECT_OES {
        return;
    }
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.TexParameteri(target, pname, param)
    })
}
fn glTexParameterf(env: &mut Environment, target: GLenum, pname: GLenum, param: GLfloat) {
    // See above.
    if pname == gles11::TEXTURE_CROP_RECT_OES {
        return;
    }
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.TexParameterf(target, pname, param)
    })
}
fn glTexParameterx(env: &mut Environment, target: GLenum, pname: GLenum, param: GLfixed) {
    // See above.
    if pname == gles11::TEXTURE_CROP_RECT_OES {
        return;
    }
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.TexParameterx(target, pname, param)
    })
}
fn glTexParameteriv(env: &mut Environment, target: GLenum, pname: GLenum, params: ConstPtr<GLint>) {
    // See above.
    if pname == gles11::TEXTURE_CROP_RECT_OES {
        return;
    }
    with_ctx_and_mem(env, |gles, mem| unsafe {
        let values = if params.is_null() { None } else {
            match stage_guest_values::<GLint, _>(mem, params.cast(), 1) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glTexParameteriv skipped because guest parameters could not be staged."); return; }
            }
        };
        gles.TexParameteriv(target, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()))
    })
}
fn glTexParameterfv(
    env: &mut Environment,
    target: GLenum,
    pname: GLenum,
    params: ConstPtr<GLfloat>,
) {
    // See above.
    if pname == gles11::TEXTURE_CROP_RECT_OES {
        return;
    }
    with_ctx_and_mem(env, |gles, mem| unsafe {
        let values = if params.is_null() { None } else {
            match stage_guest_values::<GLfloat, _>(mem, params.cast(), 1) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glTexParameterfv skipped because guest parameters could not be staged."); return; }
            }
        };
        gles.TexParameterfv(target, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()))
    })
}
fn glTexParameterxv(
    env: &mut Environment,
    target: GLenum,
    pname: GLenum,
    params: ConstPtr<GLfixed>,
) {
    // See above.
    if pname == gles11::TEXTURE_CROP_RECT_OES {
        return;
    }
    with_ctx_and_mem(env, |gles, mem| unsafe {
        let values = if params.is_null() { None } else {
            match stage_guest_values::<GLfixed, _>(mem, params.cast(), 1) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glTexParameterxv skipped because guest parameters could not be staged."); return; }
            }
        };
        gles.TexParameterxv(target, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()))
    })
}
fn pixel_data_size(
    width: GLsizei,
    height: GLsizei,
    format: GLenum,
    type_: GLenum,
    alignment: GLint,
) -> Option<usize> {
    if width < 0 || height < 0 || !matches!(alignment, 1 | 2 | 4 | 8) {
        return None;
    }
    let bytes_per_pixel = match type_ {
        gles11::UNSIGNED_BYTE => match format {
            gles11::ALPHA | gles11::LUMINANCE => 1usize,
            gles11::LUMINANCE_ALPHA => 2,
            gles11::RGB => 3,
            gles11::RGBA | gles11::BGRA_EXT => 4,
            _ => return None,
        },
        gles11::UNSIGNED_SHORT_5_6_5
        | gles11::UNSIGNED_SHORT_4_4_4_4
        | gles11::UNSIGNED_SHORT_5_5_5_1 => 2,
        _ => return None,
    };
    let row_bytes = usize::try_from(width).ok()?.checked_mul(bytes_per_pixel)?;
    let alignment = alignment as usize;
    let row_stride = row_bytes
        .checked_add(alignment.checked_sub(1)?)?
        & !(alignment - 1);
    if height == 0 || width == 0 {
        return Some(0);
    }
    row_stride
        .checked_mul(usize::try_from(height - 1).ok()?)?
        .checked_add(row_bytes)
}
fn glTexImage2D(
    env: &mut Environment,
    target: GLenum,
    level: GLint,
    internalformat: GLint,
    width: GLsizei,
    height: GLsizei,
    border: GLint,
    format: GLenum,
    type_: GLenum,
    pixels: ConstVoidPtr,
) {
    with_ctx_and_mem(env, |gles, mem| {
        if pixels.is_null() || width < 0 || height < 0 {
            unsafe {
                gles.TexImage2D(target, level, internalformat, width, height, border, format, type_, std::ptr::null())
            };
            return;
        }
        let mut alignment = 4;
        unsafe { gles.GetIntegerv(0x0CF5 /* UNPACK_ALIGNMENT */, &mut alignment) };
        let size = match pixel_data_size(width, height, format, type_, alignment) {
            Some(size) => size,
            None => {
                log_once!("Warning: glTexImage2D skipped because its input range could not be sized safely.");
                return;
            }
        };
        let staged = match copy_guest_bytes(mem, pixels, size) {
            Some(bytes) => bytes,
            None => {
                log_once!("Warning: glTexImage2D skipped because guest pixels could not be staged.");
                return;
            }
        };
        unsafe {
            gles.TexImage2D(
                target, level, internalformat, width, height, border, format, type_,
                staged.as_ptr().cast(),
            )
        };
    })
}
fn glTexSubImage2D(
    env: &mut Environment,
    target: GLenum,
    level: GLint,
    xoffset: GLint,
    yoffset: GLint,
    width: GLsizei,
    height: GLsizei,
    format: GLenum,
    type_: GLenum,
    pixels: ConstVoidPtr,
) {
    with_ctx_and_mem(env, |gles, mem| {
        if pixels.is_null() {
            log_once!("Warning: glTexSubImage2D skipped because its guest pixel pointer is null.");
            return;
        }
        if width < 0 || height < 0 {
            unsafe {
                gles.TexSubImage2D(target, level, xoffset, yoffset, width, height, format, type_, std::ptr::null())
            };
            return;
        }
        let mut alignment = 4;
        unsafe { gles.GetIntegerv(0x0CF5 /* UNPACK_ALIGNMENT */, &mut alignment) };
        let size = match pixel_data_size(width, height, format, type_, alignment) {
            Some(size) => size,
            None => {
                log_once!("Warning: glTexSubImage2D skipped because its input range could not be sized safely.");
                return;
            }
        };
        let staged = match copy_guest_bytes(mem, pixels, size) {
            Some(bytes) => bytes,
            None => {
                log_once!("Warning: glTexSubImage2D skipped because guest pixels could not be staged.");
                return;
            }
        };
        unsafe {
            gles.TexSubImage2D(
                target, level, xoffset, yoffset, width, height, format, type_, staged.as_ptr().cast(),
            )
        };
    })
}
fn glCompressedTexImage2D(
    env: &mut Environment,
    target: GLenum,
    level: GLint,
    internalformat: GLenum,
    width: GLsizei,
    height: GLsizei,
    border: GLint,
    image_size: GLsizei,
    data: ConstVoidPtr,
) {
    with_ctx_and_mem(env, |gles, mem| {
        if image_size < 0 || data.is_null() {
            unsafe {
                gles.CompressedTexImage2D(
                    target, level, internalformat, width, height, border, image_size,
                    std::ptr::null(),
                )
            };
            return;
        }
        let size = match usize::try_from(image_size) {
            Ok(size) => size,
            Err(_) => return,
        };
        let staged = match copy_guest_bytes(mem, data, size) {
            Some(bytes) => bytes,
            None => {
                log_once!("Warning: glCompressedTexImage2D skipped because guest data could not be staged.");
                return;
            }
        };
        unsafe {
            gles.CompressedTexImage2D(
                target, level, internalformat, width, height, border, image_size,
                staged.as_ptr().cast(),
            )
        };
    })
}
fn glCopyTexImage2D(
    env: &mut Environment,
    target: GLenum,
    level: GLint,
    internalformat: GLenum,
    x: GLint,
    y: GLint,
    width: GLsizei,
    height: GLsizei,
    border: GLint,
) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.CopyTexImage2D(target, level, internalformat, x, y, width, height, border)
    })
}
fn glCopyTexSubImage2D(
    env: &mut Environment,
    target: GLenum,
    level: GLint,
    xoffset: GLint,
    yoffset: GLint,
    x: GLint,
    y: GLint,
    width: GLsizei,
    height: GLsizei,
) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.CopyTexSubImage2D(target, level, xoffset, yoffset, x, y, width, height)
    })
}
fn glTexEnvf(env: &mut Environment, target: GLenum, pname: GLenum, param: GLfloat) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.TexEnvf(target, pname, param)
    })
}
fn glTexEnvx(env: &mut Environment, target: GLenum, pname: GLenum, param: GLfixed) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.TexEnvx(target, pname, param)
    })
}
fn glTexEnvi(env: &mut Environment, target: GLenum, pname: GLenum, param: GLint) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.TexEnvi(target, pname, param)
    })
}
fn glTexEnvfv(env: &mut Environment, target: GLenum, pname: GLenum, params: ConstPtr<GLfloat>) {
    assert!(
        target == gles11::TEXTURE_ENV || target == gles11::TEXTURE_FILTER_CONTROL_EXT,
        "target {target:#x}, pname {pname:#x}"
    );
    // TODO: GL_POINT_SPRITE_OES
    with_ctx_and_mem(env, |gles, mem| {
        let values = if params.is_null() { None } else {
            match stage_guest_values::<GLfloat, _>(mem, params.cast(), 4) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glTexEnvfv skipped because guest parameters could not be staged."); return; }
            }
        };
        unsafe { gles.TexEnvfv(target, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
    })
}
fn glTexEnvxv(env: &mut Environment, target: GLenum, pname: GLenum, params: ConstPtr<GLfixed>) {
    // TODO: GL_POINT_SPRITE_OES
    assert!(target == gles11::TEXTURE_ENV);
    with_ctx_and_mem(env, |gles, mem| {
        let values = if params.is_null() { None } else {
            match stage_guest_values::<GLfixed, _>(mem, params.cast(), 4) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glTexEnvxv skipped because guest parameters could not be staged."); return; }
            }
        };
        unsafe { gles.TexEnvxv(target, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
    })
}
fn glTexEnviv(env: &mut Environment, target: GLenum, pname: GLenum, params: ConstPtr<GLint>) {
    // TODO: GL_POINT_SPRITE_OES
    assert!(target == gles11::TEXTURE_ENV);
    with_ctx_and_mem(env, |gles, mem| {
        let values = if params.is_null() { None } else {
            match stage_guest_values::<GLint, _>(mem, params.cast(), 4) {
                Some(values) => Some(values),
                None => { log_once!("Warning: glTexEnviv skipped because guest parameters could not be staged."); return; }
            }
        };
        unsafe { gles.TexEnviv(target, pname, values.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) }
    })
}

fn glMultiTexCoord4f(
    env: &mut Environment,
    target: GLenum,
    s: GLfloat,
    t: GLfloat,
    r: GLfloat,
    q: GLfloat,
) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.MultiTexCoord4f(target, s, t, r, q)
    })
}
fn glMultiTexCoord4x(
    env: &mut Environment,
    target: GLenum,
    s: GLfixed,
    t: GLfixed,
    r: GLfixed,
    q: GLfixed,
) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.MultiTexCoord4x(target, s, t, r, q)
    })
}

// OES_framebuffer_object
fn glGenFramebuffersOES(env: &mut Environment, n: GLsizei, framebuffers: MutPtr<GLuint>) {
    with_ctx_and_mem(env, |gles, mem| {
        let count = match usize::try_from(n) {
            Ok(count) => count,
            Err(_) => {
                unsafe { gles.GenFramebuffersOES(n, std::ptr::null_mut()) };
                return;
            }
        };
        let mut values = Vec::<GLuint>::new();
        if values.try_reserve_exact(count).is_err() {
            log_once!("Warning: glGenFramebuffersOES skipped because staging allocation failed.");
            return;
        }
        values.resize(count, 0);
        unsafe { gles.GenFramebuffersOES(n, values.as_mut_ptr()) };
        if copy_values_to_guest(mem, framebuffers.cast(), &values).is_none() {
            log_once!("Warning: glGenFramebuffersOES results could not be copied to guest memory.");
        }
    })
}
fn glGenRenderbuffersOES(env: &mut Environment, n: GLsizei, renderbuffers: MutPtr<GLuint>) {
    with_ctx_and_mem(env, |gles, mem| {
        let count = match usize::try_from(n) {
            Ok(count) => count,
            Err(_) => {
                unsafe { gles.GenRenderbuffersOES(n, std::ptr::null_mut()) };
                return;
            }
        };
        let mut values = Vec::<GLuint>::new();
        if values.try_reserve_exact(count).is_err() {
            log_once!("Warning: glGenRenderbuffersOES skipped because staging allocation failed.");
            return;
        }
        values.resize(count, 0);
        unsafe { gles.GenRenderbuffersOES(n, values.as_mut_ptr()) };
        if copy_values_to_guest(mem, renderbuffers.cast(), &values).is_none() {
            log_once!("Warning: glGenRenderbuffersOES results could not be copied to guest memory.");
        }
    })
}
fn glIsFramebufferOES(env: &mut Environment, framebuffer: GLuint) -> GLboolean {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.IsFramebufferOES(framebuffer)
    })
}
fn glIsRenderbufferOES(env: &mut Environment, renderbuffer: GLuint) -> GLboolean {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.IsRenderbufferOES(renderbuffer)
    })
}
fn glBindFramebufferOES(env: &mut Environment, target: GLenum, framebuffer: GLuint) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.BindFramebufferOES(target, framebuffer)
    })
}
fn glBindRenderbufferOES(env: &mut Environment, target: GLenum, renderbuffer: GLuint) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.BindRenderbufferOES(target, renderbuffer)
    })
}
fn glRenderbufferStorageOES(
    env: &mut Environment,
    target: GLenum,
    internalformat: GLenum,
    width: GLsizei,
    height: GLsizei,
) {
    // apply scale hack: give the app a larger framebuffer than it asked for
    let factor = env.options.scale_hack.get() as GLsizei;
    let (width, height) = (width * factor, height * factor);
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.RenderbufferStorageOES(target, internalformat, width, height)
    })
}
/// APPLE_framebuffer_multisample is not available in the GLES 1.1
/// host context. Fall back to a regular renderbuffer so games can continue
/// rendering without multisample anti-aliasing.
fn glRenderbufferStorageMultisampleAPPLE(
    env: &mut Environment,
    target: GLenum,
    _samples: GLsizei,
    internalformat: GLenum,
    width: GLsizei,
    height: GLsizei,
) {
    log_once!("OpenGL ES: APPLE multisample renderbuffers are unavailable; using regular renderbuffer storage.");
    glRenderbufferStorageOES(env, target, internalformat, width, height);
}

fn glResolveMultisampleFramebufferAPPLE(_env: &mut Environment) {
    // The fallback renderbuffer is not multisampled, so there is nothing to
    // resolve. The normal framebuffer contents are already directly usable.
    log_once!("OpenGL ES: ignoring APPLE multisample resolve because multisampling is disabled.");
}

fn glFramebufferRenderbufferOES(
    env: &mut Environment,
    target: GLenum,
    attachment: GLenum,
    renderbuffertarget: GLenum,
    renderbuffer: GLuint,
) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.FramebufferRenderbufferOES(target, attachment, renderbuffertarget, renderbuffer)
    })
}
fn glFramebufferTexture2DOES(
    env: &mut Environment,
    target: GLenum,
    attachment: GLenum,
    textarget: GLenum,
    texture: GLuint,
    level: i32,
) {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.FramebufferTexture2DOES(target, attachment, textarget, texture, level)
    })
}
fn glGetFramebufferAttachmentParameterivOES(
    env: &mut Environment,
    target: GLenum,
    attachment: GLenum,
    pname: GLenum,
    params: MutPtr<GLint>,
) {
    with_ctx_and_mem(env, |gles, mem| {
        if params.is_null() {
            unsafe { gles.GetFramebufferAttachmentParameterivOES(target, attachment, pname, std::ptr::null_mut()) };
            return;
        }
        let mut values = match stage_guest_values::<GLint, _>(mem, params.cast(), 1) {
            Some(values) => values,
            None => { log_once!("Warning: glGetFramebufferAttachmentParameterivOES skipped because its output could not be staged."); return; }
        };
        unsafe { gles.GetFramebufferAttachmentParameterivOES(target, attachment, pname, values.as_mut_ptr()) };
        if copy_values_to_guest(mem, params.cast(), &values).is_none() {
            log_once!("Warning: glGetFramebufferAttachmentParameterivOES output could not be copied back to guest memory.");
        }
    })
}
fn glGetRenderbufferParameterivOES(
    env: &mut Environment,
    target: GLenum,
    pname: GLenum,
    params: MutPtr<GLint>,
) {
    let factor = env.options.scale_hack.get() as GLint;
    with_ctx_and_mem(env, |gles, mem| {
        if params.is_null() {
            unsafe { gles.GetRenderbufferParameterivOES(target, pname, std::ptr::null_mut()) };
            return;
        }
        let mut values = match stage_guest_values::<GLint, _>(mem, params.cast(), 1) {
            Some(values) => values,
            None => { log_once!("Warning: glGetRenderbufferParameterivOES skipped because its output could not be staged."); return; }
        };
        unsafe { gles.GetRenderbufferParameterivOES(target, pname, values.as_mut_ptr()) };
        if pname == gles11::RENDERBUFFER_WIDTH_OES || pname == gles11::RENDERBUFFER_HEIGHT_OES {
            values[0] /= factor;
        }
        if copy_values_to_guest(mem, params.cast(), &values).is_none() {
            log_once!("Warning: glGetRenderbufferParameterivOES output could not be copied back to guest memory.");
        }
    })
}
fn glCheckFramebufferStatusOES(env: &mut Environment, target: GLenum) -> GLenum {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        gles.CheckFramebufferStatusOES(target)
    })
}
fn glDeleteFramebuffersOES(env: &mut Environment, n: GLsizei, framebuffers: ConstPtr<GLuint>) {
    with_ctx_and_mem(env, |gles, mem| {
        let count = match usize::try_from(n) {
            Ok(count) => count,
            Err(_) => {
                unsafe { gles.DeleteFramebuffersOES(n, std::ptr::null()) };
                return;
            }
        };
        let values = match stage_guest_values::<GLuint, _>(mem, framebuffers.cast(), count) {
            Some(values) => values,
            None => {
                log_once!("Warning: glDeleteFramebuffersOES skipped because guest names could not be staged.");
                return;
            }
        };
        unsafe { gles.DeleteFramebuffersOES(n, values.as_ptr()) };
    })
}
fn glDeleteRenderbuffersOES(env: &mut Environment, n: GLsizei, renderbuffers: ConstPtr<GLuint>) {
    with_ctx_and_mem(env, |gles, mem| {
        let count = match usize::try_from(n) {
            Ok(count) => count,
            Err(_) => {
                unsafe { gles.DeleteRenderbuffersOES(n, std::ptr::null()) };
                return;
            }
        };
        let values = match stage_guest_values::<GLuint, _>(mem, renderbuffers.cast(), count) {
            Some(values) => values,
            None => {
                log_once!("Warning: glDeleteRenderbuffersOES skipped because guest names could not be staged.");
                return;
            }
        };
        unsafe { gles.DeleteRenderbuffersOES(n, values.as_ptr()) };
    })
}
fn glDiscardFramebufferEXT(
    _env: &mut Environment,
    target: GLenum,
    num_attachments: GLsizei,
    _attachments: ConstPtr<GLenum>,
) {
    // Only a hint that the contents are no longer needed, which an
    // implementation is allowed to ignore.
    log_dbg!(
        "glDiscardFramebufferEXT({:#x}, {})",
        target,
        num_attachments
    );
}
fn glGenerateMipmapOES(env: &mut Environment, target: GLenum) {
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.GenerateMipmapOES(target) })
}

fn glGetBufferParameteriv(
    env: &mut Environment,
    target: GLenum,
    pname: GLenum,
    params: MutPtr<GLint>,
) {
    with_ctx_and_mem(env, |gles, mem| {
        if params.is_null() {
            unsafe { gles.GetBufferParameteriv(target, pname, std::ptr::null_mut()) };
            return;
        }
        let mut values = match stage_guest_values::<GLint, _>(mem, params.cast(), 1) {
            Some(values) => values,
            None => { log_once!("Warning: glGetBufferParameteriv skipped because its output could not be staged."); return; }
        };
        unsafe { gles.GetBufferParameteriv(target, pname, values.as_mut_ptr()) };
        if copy_values_to_guest(mem, params.cast(), &values).is_none() {
            log_once!("Warning: glGetBufferParameteriv output could not be copied back to guest memory.");
        }
    })
}
fn glMapBufferOES(env: &mut Environment, target: GLenum, access: GLenum) -> MutPtr<GLvoid> {
    //  "glMapBuffer maps to the client's address space the entire data store
    //  of the buffer object currently bound to target. The data can then be
    //  directly read and/or written relative to the returned pointer,
    //  depending on the specified access policy."
    // https://docs.gl/gl2/glMapBuffer
    //
    // We have to make an address space in the guest and "forward" those
    // reads/writes to the address space in the host, which is mapped to the
    // target buffer.
    // Since the mapped buffer can't be used until it's unmapped, we defer the
    // "forwarding" of read/writes until the moment the buffer is unmapped.
    assert!(matches!(target, ARRAY_BUFFER | ELEMENT_ARRAY_BUFFER));
    assert!(access == WRITE_ONLY_OES);
    let buffer_object_name = _get_currently_bound_buffer_object_name(env, target);
    let host_buffer = with_ctx_and_mem_no_skip(env, |gles, _mem| unsafe {
        gles.MapBufferOES(target, access)
    });
    if host_buffer.is_null() {
        nil.cast()
    } else {
        let buffer_size = match usize::try_from(_get_buffer_size(env, target)) {
            Ok(size) => size,
            Err(_) => {
                with_ctx_and_mem(env, |gles, _mem| unsafe {
                    gles.UnmapBufferOES(target)
                });
                return nil.cast();
            }
        };
        let guest_buffer: MutVoidPtr = env.mem.alloc(buffer_size as GuestUSize).cast();
        // Copy the host mapping into guest-owned memory without exposing a
        // host pointer into the guest address space.
        let host_bytes = unsafe { from_raw_parts(host_buffer as *const u8, buffer_size) };
        if env.mem.copy_to_guest(guest_buffer, host_bytes).is_none() {
            env.mem.free(guest_buffer.cast());
            with_ctx_and_mem(env, |gles, _mem| unsafe {
                gles.UnmapBufferOES(target)
            });
            return nil.cast();
        }

        let current_ctx = env
            .framework_state
            .opengles
            .current_ctx_for_thread(env.current_thread);
        let current_ctx_host_object = env
            .objc
            .borrow_mut::<EAGLContextHostObject>(current_ctx.unwrap());
        assert!(current_ctx_host_object
            .mapped_buffers
            .insert(buffer_object_name, (guest_buffer, host_buffer))
            .is_none());

        guest_buffer
    }
}
fn glUnmapBufferOES(env: &mut Environment, target: GLenum) -> GLboolean {
    //  "A mapped data store must be unmapped with glUnmapBuffer before its
    //  buffer object is used. Otherwise an error will be generated by any GL
    //  command that attempts to dereference the buffer object's data store.
    //  When a data store is unmapped, the pointer to its data store becomes
    //  invalid."
    // https://docs.gl/gl2/glMapBuffer
    //
    // Since the mapped buffer can't be used until it's unmapped, we defer the
    // "forwarding" of read/writes until the moment the buffer is unmapped.
    // The guest buffer is deallocated here
    let buffer_object_name = _get_currently_bound_buffer_object_name(env, target);

    let current_ctx = env
        .framework_state
        .opengles
        .current_ctx_for_thread(env.current_thread);
    let current_ctx_host_object = env
        .objc
        .borrow_mut::<EAGLContextHostObject>(current_ctx.unwrap());

    if let Some((guest_buffer, host_buffer)) = current_ctx_host_object
        .mapped_buffers
        .remove(&buffer_object_name)
    {
        let buffer_size = match usize::try_from(_get_buffer_size(env, target)) {
            Ok(size) => size,
            Err(_) => 0,
        };
        // Stage guest edits into host-owned memory before updating the native
        // mapping. This keeps the guest allocator independent of host pointers.
        let mut staged = Vec::new();
        if staged.try_reserve_exact(buffer_size).is_ok() {
            staged.resize(buffer_size, 0);
            if env.mem.copy_from_guest(guest_buffer.cast(), &mut staged).is_some() {
                unsafe {
                    host_buffer.copy_from(staged.as_mut_ptr().cast::<GLvoid>(), buffer_size);
                }
            } else {
                log_once!("Warning: glUnmapBufferOES could not copy guest edits to the native buffer.");
            }
        } else {
            log_once!("Warning: glUnmapBufferOES could not allocate its staging buffer.");
        }
        env.mem.free(guest_buffer);
    }
    with_ctx_and_mem(env, |gles, _mem| unsafe { gles.UnmapBufferOES(target) })
}

/// If fog is enabled, check if the values for start and end distances
/// are equal. Apple platforms (even modern Mac OS) seem to handle that
/// gracefully, however, both Windows and Android have issues in those cases.
/// This workaround is required so Doom 2 RPG renders correctly.
/// It prevents divisions by zero in levels where fog is used and both
/// values are set to 10000.
unsafe fn clamp_fog_state_values(gles: &mut dyn GLES) -> Option<(f32, f32)> {
    let mut fogEnabled: GLboolean = 0;
    gles.GetBooleanv(gles11::FOG, &mut fogEnabled);
    if fogEnabled != 0 {
        let mut fogStart: GLfloat = 0.0;
        let mut fogEnd: GLfloat = 0.0;
        gles.GetFloatv(gles11::FOG_START, &mut fogStart);
        gles.GetFloatv(gles11::FOG_END, &mut fogEnd);
        if fogStart == fogEnd {
            let newFogStart = fogEnd - 0.001;
            gles.Fogf(gles11::FOG_START, newFogStart);
            return Some((fogStart, fogEnd));
        }
    }
    None
}
unsafe fn restore_fog_state_values(gles: &mut dyn GLES, from_backup: Option<(f32, f32)>) {
    if let Some((fogStart, fogEnd)) = from_backup {
        gles.Fogf(gles11::FOG_START, fogStart);
        gles.Fogf(gles11::FOG_END, fogEnd);
    }
}

pub const FUNCTIONS: FunctionExports = &[
    // Generic state manipulation
    export_c_func!(glGetError()),
    export_c_func!(glEnable(_)),
    export_c_func!(glIsEnabled(_)),
    export_c_func!(glDisable(_)),
    export_c_func!(glClientActiveTexture(_)),
    export_c_func!(glEnableClientState(_)),
    export_c_func!(glDisableClientState(_)),
    export_c_func!(glGetBooleanv(_, _)),
    export_c_func!(glGetFloatv(_, _)),
    export_c_func!(glGetIntegerv(_, _)),
    export_c_func!(glGetPointerv(_, _)),
    export_c_func!(glGetTexEnviv(_, _, _)),
    export_c_func!(glGetTexEnvfv(_, _, _)),
    export_c_func!(glHint(_, _)),
    export_c_func!(glFinish()),
    export_c_func!(glFlush()),
    export_c_func!(glGetString(_)),
    // Other state manipulation
    export_c_func!(glAlphaFunc(_, _)),
    export_c_func!(glAlphaFuncx(_, _)),
    export_c_func!(glBlendFunc(_, _)),
    export_c_func!(glBlendEquationOES(_)),
    export_c_func!(glColorMask(_, _, _, _)),
    export_c_func!(glClipPlanef(_, _)),
    export_c_func!(glClipPlanex(_, _)),
    export_c_func!(glCullFace(_)),
    export_c_func!(glDepthFunc(_)),
    export_c_func!(glDepthMask(_)),
    export_c_func!(glDepthRangef(_, _)),
    export_c_func!(glDepthRangex(_, _)),
    export_c_func!(glFrontFace(_)),
    export_c_func!(glPolygonOffset(_, _)),
    export_c_func!(glPolygonOffsetx(_, _)),
    export_c_func!(glSampleCoverage(_, _)),
    export_c_func!(glSampleCoveragex(_, _)),
    export_c_func!(glShadeModel(_)),
    export_c_func!(glScissor(_, _, _, _)),
    export_c_func!(glViewport(_, _, _, _)),
    export_c_func!(glLineWidth(_)),
    export_c_func!(glLineWidthx(_)),
    export_c_func!(glStencilFunc(_, _, _)),
    export_c_func!(glStencilOp(_, _, _)),
    export_c_func!(glStencilMask(_)),
    export_c_func!(glLogicOp(_)),
    // Points
    export_c_func!(glPointSize(_)),
    export_c_func!(glPointSizex(_)),
    export_c_func!(glPointParameterf(_, _)),
    export_c_func!(glPointParameterx(_, _)),
    export_c_func!(glPointParameterfv(_, _)),
    export_c_func!(glPointParameterxv(_, _)),
    // Lighting and materials
    export_c_func!(glFogf(_, _)),
    export_c_func!(glFogx(_, _)),
    export_c_func!(glFogfv(_, _)),
    export_c_func!(glFogxv(_, _)),
    export_c_func!(glLightf(_, _, _)),
    export_c_func!(glLightx(_, _, _)),
    export_c_func!(glLightfv(_, _, _)),
    export_c_func!(glLightxv(_, _, _)),
    export_c_func!(glLightModelf(_, _)),
    export_c_func!(glLightModelfv(_, _)),
    export_c_func!(glLightModelx(_, _)),
    export_c_func!(glLightModelxv(_, _)),
    export_c_func!(glMaterialf(_, _, _)),
    export_c_func!(glMaterialx(_, _, _)),
    export_c_func!(glMaterialfv(_, _, _)),
    export_c_func!(glMaterialxv(_, _, _)),
    // Buffers
    export_c_func!(glIsBuffer(_)),
    export_c_func!(glGenBuffers(_, _)),
    export_c_func!(glDeleteBuffers(_, _)),
    export_c_func!(glBindBuffer(_, _)),
    export_c_func!(glBufferData(_, _, _, _)),
    export_c_func!(glBufferSubData(_, _, _, _)),
    // Non-pointers
    export_c_func!(glColor4f(_, _, _, _)),
    export_c_func!(glColor4x(_, _, _, _)),
    export_c_func!(glColor4ub(_, _, _, _)),
    export_c_func!(glNormal3f(_, _, _)),
    export_c_func!(glNormal3x(_, _, _)),
    // Pointers
    export_c_func!(glColorPointer(_, _, _, _)),
    export_c_func!(glNormalPointer(_, _, _)),
    export_c_func!(glTexCoordPointer(_, _, _, _)),
    export_c_func!(glVertexPointer(_, _, _, _)),
    // Drawing
    export_c_func!(glDrawArrays(_, _, _)),
    export_c_func!(glDrawElements(_, _, _, _)),
    // Clearing
    export_c_func!(glClear(_)),
    export_c_func!(glClearColor(_, _, _, _)),
    export_c_func!(glClearColorx(_, _, _, _)),
    export_c_func!(glClearDepthf(_)),
    export_c_func!(glClearDepthx(_)),
    export_c_func!(glClearStencil(_)),
    // Matrix stack operations
    export_c_func!(glMatrixMode(_)),
    export_c_func!(glLoadIdentity()),
    export_c_func!(glLoadMatrixf(_)),
    export_c_func!(glLoadMatrixx(_)),
    export_c_func!(glMultMatrixf(_)),
    export_c_func!(glMultMatrixx(_)),
    export_c_func!(glPushMatrix()),
    export_c_func!(glPopMatrix()),
    export_c_func!(glOrthof(_, _, _, _, _, _)),
    export_c_func!(glOrthox(_, _, _, _, _, _)),
    export_c_func!(glFrustumf(_, _, _, _, _, _)),
    export_c_func!(glFrustumx(_, _, _, _, _, _)),
    export_c_func!(glRotatef(_, _, _, _)),
    export_c_func!(glRotatex(_, _, _, _)),
    export_c_func!(glScalef(_, _, _)),
    export_c_func!(glScalex(_, _, _)),
    export_c_func!(glTranslatef(_, _, _)),
    export_c_func!(glTranslatex(_, _, _)),
    // Textures
    export_c_func!(glPixelStorei(_, _)),
    export_c_func!(glReadPixels(_, _, _, _, _, _, _)),
    export_c_func!(glGenTextures(_, _)),
    export_c_func!(glDeleteTextures(_, _)),
    export_c_func!(glActiveTexture(_)),
    export_c_func!(glIsTexture(_)),
    export_c_func!(glBindTexture(_, _)),
    export_c_func!(glTexParameteri(_, _, _)),
    export_c_func!(glTexParameterf(_, _, _)),
    export_c_func!(glTexParameterx(_, _, _)),
    export_c_func!(glTexParameteriv(_, _, _)),
    export_c_func!(glTexParameterfv(_, _, _)),
    export_c_func!(glTexParameterxv(_, _, _)),
    export_c_func!(glTexImage2D(_, _, _, _, _, _, _, _, _)),
    export_c_func!(glTexSubImage2D(_, _, _, _, _, _, _, _, _)),
    export_c_func!(glCompressedTexImage2D(_, _, _, _, _, _, _, _)),
    export_c_func!(glCopyTexImage2D(_, _, _, _, _, _, _, _)),
    export_c_func!(glCopyTexSubImage2D(_, _, _, _, _, _, _, _)),
    export_c_func!(glTexEnvf(_, _, _)),
    export_c_func!(glTexEnvx(_, _, _)),
    export_c_func!(glTexEnvi(_, _, _)),
    export_c_func!(glTexEnvfv(_, _, _)),
    export_c_func!(glTexEnvxv(_, _, _)),
    export_c_func!(glTexEnviv(_, _, _)),
    export_c_func!(glMultiTexCoord4f(_, _, _, _, _)),
    export_c_func!(glMultiTexCoord4x(_, _, _, _, _)),
    // OES_framebuffer_object
    export_c_func!(glGenFramebuffersOES(_, _)),
    export_c_func!(glGenRenderbuffersOES(_, _)),
    export_c_func!(glIsFramebufferOES(_)),
    export_c_func!(glIsRenderbufferOES(_)),
    export_c_func!(glBindFramebufferOES(_, _)),
    export_c_func!(glBindRenderbufferOES(_, _)),
    export_c_func!(glRenderbufferStorageOES(_, _, _, _)),
    export_c_func!(glRenderbufferStorageMultisampleAPPLE(_, _, _, _, _, _)),
    export_c_func!(glResolveMultisampleFramebufferAPPLE()),
    export_c_func!(glFramebufferRenderbufferOES(_, _, _, _)),
    export_c_func!(glFramebufferTexture2DOES(_, _, _, _, _)),
    export_c_func!(glGetFramebufferAttachmentParameterivOES(_, _, _, _)),
    export_c_func!(glGetRenderbufferParameterivOES(_, _, _)),
    export_c_func!(glCheckFramebufferStatusOES(_)),
    export_c_func!(glDeleteFramebuffersOES(_, _)),
    export_c_func!(glDeleteRenderbuffersOES(_, _)),
    export_c_func!(glDiscardFramebufferEXT(_, _, _)),
    export_c_func!(glGenerateMipmapOES(_)),
    export_c_func!(glGetBufferParameteriv(_, _, _)),
    export_c_func!(glMapBufferOES(_, _)),
    export_c_func!(glUnmapBufferOES(_)),
];

fn _get_currently_bound_buffer_object_name(env: &mut Environment, target: GLenum) -> GLuint {
    with_ctx_and_mem(env, |gles, _mem| unsafe {
        let pname = match target {
            ARRAY_BUFFER => VERTEX_ARRAY_BUFFER_BINDING,
            ELEMENT_ARRAY_BUFFER => ELEMENT_ARRAY_BUFFER_BINDING,
            _ => panic!(),
        };
        let currently_bound_buffer_name: GLuint = 0;
        gles.GetIntegerv(pname, &mut (currently_bound_buffer_name as GLint));
        currently_bound_buffer_name
    })
}

fn _get_buffer_size(env: &mut Environment, target: GLenum) -> GLint {
    with_ctx_and_mem(env, |gles, _mem| {
        let mut buffer_size: GLint = 0;
        unsafe { gles.GetBufferParameteriv(target, gles11::BUFFER_SIZE, &mut buffer_size) }
        buffer_size
    })
}
