//! The GLES2 subset the game uses, on Metal.
//!
//! The host loads this dylib instead of ANGLE, calls `mtlgl_init` with its window's CAMetalLayer, resolves the GL
//! entry points by name with dlsym and calls `mtlgl_swap` where it would swap a GL window.
//! All calls come from the main thread; calls from any other thread are ignored.

pub mod glsl;
pub mod pixels;
mod gl;

use gl::{warn_once, Attach, Gl, Kind, Linked, ProgramObj, Shader, Vao, ATTRIBS};
use objc2::rc::Retained;
use objc2_quartz_core::CAMetalLayer;
use std::cell::RefCell;
use std::ffi::{c_char, c_void, CStr};

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {}

extern "C" {
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}

thread_local! {
    static STATE: RefCell<Option<Gl>> = const { RefCell::new(None) };
}

fn with<R: Default>(f: impl FnOnce(&mut Gl) -> R) -> R {
    STATE.with(|s| match s.borrow_mut().as_mut() {
        Some(g) => f(g),
        None => R::default(),
    })
}

/// # Safety
/// `layer` must be a CAMetalLayer. `present` = 0 renders off screen only (hidden windows).
#[no_mangle]
pub unsafe extern "C" fn mtlgl_init(layer: *mut c_void, present: i32) -> i32 {
    let Some(layer) = Retained::retain(layer.cast::<CAMetalLayer>()) else { return 0 };
    let Some(state) = Gl::new(layer, present != 0) else { return 0 };
    STATE.with(|s| *s.borrow_mut() = Some(state));
    1
}

#[no_mangle]
pub extern "C" fn mtlgl_swap() {
    thread_local!(static POOL: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
    with(|g| g.swap());
    // Metal hands out autoreleased objects and the game loop has no pool of its own: keep one per frame
    POOL.with(|p| unsafe {
        if p.get() != 0 { objc_autoreleasePoolPop(p.get() as *mut c_void); }
        p.set(objc_autoreleasePoolPush() as usize);
    });
}

#[no_mangle]
pub extern "C" fn mtlgl_set_vsync(on: i32) { with(|g| g.set_vsync(on != 0)) }

macro_rules! gl {
    ($($name:ident($($a:ident: $t:ty),*) |$g:ident| $body:block)*) => {$(
        #[no_mangle]
        #[allow(non_snake_case, clippy::too_many_arguments, clippy::not_unsafe_ptr_arg_deref)]
        pub extern "C" fn $name($($a: $t),*) { with(|$g| $body) }
    )*};
}

unsafe fn ids(n: i32, p: *const u32) -> &'static [u32] {
    if n <= 0 || p.is_null() { &[] } else { std::slice::from_raw_parts(p, n as usize) }
}

unsafe fn put<T: Copy>(p: *mut T, v: T) {
    if !p.is_null() { p.write_unaligned(v) }
}

unsafe fn put_str(s: &str, size: i32, length: *mut i32, out: *mut c_char) {
    let n = if size > 0 && !out.is_null() { s.len().min(size as usize - 1) } else { 0 };
    if size > 0 && !out.is_null() {
        std::ptr::copy_nonoverlapping(s.as_ptr(), out.cast::<u8>(), n);
        *out.add(n) = 0;
    }
    put(length, n as i32);
}

fn gen(g: &mut Gl, kind: Kind, n: i32, out: *mut u32) {
    for i in 0..n.max(0) as usize {
        let id = g.id(kind);
        unsafe { put(out.add(i), id) };
    }
}

gl! {
    // ---- simple state ----
    glEnable(cap: u32) |g| { g.caps.insert(cap); }
    glDisable(cap: u32) |g| { g.caps.remove(&cap); }
    glViewport(x: i32, y: i32, w: i32, h: i32) |g| { g.viewport = [x, y, w, h]; }
    glScissor(x: i32, y: i32, w: i32, h: i32) |g| { g.scissor = [x, y, w, h]; }
    glClearColor(r: f32, gr: f32, b: f32, a: f32) |g| { g.clear_color = [r, gr, b, a]; }
    glClearDepthf(d: f32) |g| { g.clear_depth = d; }
    glClearStencil(s: u32) |g| { g.clear_stencil = s; }
    glClear(bits: u32) |g| { g.clear(bits); }
    glColorMask(r: u32, gr: u32, b: u32, a: u32) |g| {
        g.color_mask = (r & 0xff != 0) as u8 | ((gr & 0xff != 0) as u8) << 1 | ((b & 0xff != 0) as u8) << 2 | ((a & 0xff != 0) as u8) << 3;
    }
    glDepthMask(on: u32) |g| { g.depth_mask = on & 0xff != 0; }
    glDepthFunc(f: u32) |g| { g.depth_func = f; }
    glDepthRangef(n: f32, f: f32) |g| { g.depth_range = [n.clamp(0.0, 1.0), f.clamp(0.0, 1.0)]; }
    glBlendFunc(s: u32, d: u32) |g| { g.blend[..4].copy_from_slice(&[s, d, s, d]); }
    glBlendFuncSeparate(s: u32, d: u32, sa: u32, da: u32) |g| { g.blend[..4].copy_from_slice(&[s, d, sa, da]); }
    glBlendEquation(e: u32) |g| { g.blend[4] = e; g.blend[5] = e; }
    glBlendEquationSeparate(e: u32, a: u32) |g| { g.blend[4] = e; g.blend[5] = a; }
    glBlendColor(r: f32, gr: f32, b: f32, a: f32) |g| { g.blend_color = [r, gr, b, a]; }
    glCullFace(m: u32) |g| { g.cull_face = m; }
    glFrontFace(m: u32) |g| { g.front_face = m; }
    glPolygonOffset(factor: f32, units: f32) |g| { g.offset = [factor, units]; }
    glStencilFunc(f: u32, r: u32, mask: u32) |g| { g.stencil_func = f; g.stencil_ref = r; g.stencil_read = mask; }
    glStencilMask(mask: u32) |g| { g.stencil_write = mask; }
    glStencilOp(fail: u32, zfail: u32, pass: u32) |g| { g.stencil_ops = [fail, zfail, pass]; }
    glPixelStorei(name: u32, v: i32) |g| {
        match name { 0x0CF5 => g.unpack_align = v.max(1) as usize, 0x0D05 => g.pack_align = v.max(1) as usize, _ => {} }
    }
    glLineWidth(_w: f32) |_g| {} // Metal lines are one pixel wide
    glHint(_t: u32, _m: u32) |_g| {}
    glFlush() |g| { g.flush(); }
    glFinish() |g| { g.finish(); }

    // ---- buffers and vertex arrays ----
    glGenBuffers(n: i32, out: *mut u32) |g| { gen(g, Kind::Buffer, n, out); }
    glDeleteBuffers(n: i32, p: *const u32) |g| {
        for &id in unsafe { ids(n, p) } {
            g.buffers.remove(&id);
            if g.array_buffer == id { g.array_buffer = 0; }
        }
    }
    glBindBuffer(target: u32, id: u32) |g| {
        if id != 0 { g.buffers.entry(id).or_default(); }
        if target == 0x8892 { g.array_buffer = id; } else if let Some(v) = g.vaos.get_mut(&g.vao) { v.elements = id; }
    }
    glBufferData(target: u32, size: usize, data: *const u8, _usage: u32) |g| {
        let id = bound_buffer(g, target);
        if let Some(b) = g.buffers.get_mut(&id) {
            b.data.clear();
            if data.is_null() { b.data.resize(size, 0); } else { b.data.extend_from_slice(unsafe { std::slice::from_raw_parts(data, size) }); }
            b.changed();
        }
    }
    glBufferSubData(target: u32, offset: usize, size: usize, data: *const u8) |g| {
        let id = bound_buffer(g, target);
        if let Some(b) = g.buffers.get_mut(&id) {
            if !data.is_null() && offset.checked_add(size).is_some_and(|end| end <= b.data.len()) {
                b.data[offset..offset + size].copy_from_slice(unsafe { std::slice::from_raw_parts(data, size) });
                b.changed();
            }
        }
    }
    glFlushMappedBufferRange(target: u32, _offset: usize, _length: usize) |g| {
        let id = bound_buffer(g, target);
        if let Some(b) = g.buffers.get_mut(&id) { b.changed(); }
    }
    glGenVertexArrays(n: i32, out: *mut u32) |g| { gen(g, Kind::VertexArray, n, out); }
    glDeleteVertexArrays(n: i32, p: *const u32) |g| {
        for &id in unsafe { ids(n, p) } {
            if id != 0 { g.vaos.remove(&id); }
            if g.vao == id { g.vao = 0; }
        }
    }
    glBindVertexArray(id: u32) |g| { g.vaos.entry(id).or_insert_with(Vao::default); g.vao = id; }
    glEnableVertexAttribArray(i: u32) |g| { attrib(g, i, |a| a.enabled = true); }
    glDisableVertexAttribArray(i: u32) |g| { attrib(g, i, |a| a.enabled = false); }
    glVertexAttribPointer(i: u32, size: u32, kind: u32, normalized: u32, stride: u32, pointer: usize) |g| {
        let buffer = g.array_buffer;
        attrib(g, i, |a| {
            a.size = size; a.kind = kind; a.normalized = normalized & 0xff != 0; a.stride = stride; a.pointer = pointer; a.buffer = buffer;
        });
    }
    glVertexAttrib1f(i: u32, x: f32) |g| { generic(g, i, [x, 0.0, 0.0, 1.0]); }
    glVertexAttrib2f(i: u32, x: f32, y: f32) |g| { generic(g, i, [x, y, 0.0, 1.0]); }
    glVertexAttrib3f(i: u32, x: f32, y: f32, z: f32) |g| { generic(g, i, [x, y, z, 1.0]); }
    glVertexAttrib4f(i: u32, x: f32, y: f32, z: f32, w: f32) |g| { generic(g, i, [x, y, z, w]); }
    glVertexAttrib1fv(i: u32, p: *const f32) |g| { unsafe { generic(g, i, [*p, 0.0, 0.0, 1.0]) } }
    glVertexAttrib2fv(i: u32, p: *const f32) |g| { unsafe { generic(g, i, [*p, *p.add(1), 0.0, 1.0]) } }
    glVertexAttrib3fv(i: u32, p: *const f32) |g| { unsafe { generic(g, i, [*p, *p.add(1), *p.add(2), 1.0]) } }
    glVertexAttrib4fv(i: u32, p: *const f32) |g| { unsafe { generic(g, i, [*p, *p.add(1), *p.add(2), *p.add(3)]) } }
    glDrawArrays(mode: u32, first: i32, count: i32) |g| { g.draw(mode, first.max(0) as usize, count.max(0) as usize, None); }
    glDrawElements(mode: u32, count: i32, kind: u32, indices: usize) |g| { g.draw(mode, 0, count.max(0) as usize, Some((kind, indices))); }

    // ---- textures ----
    glGenTextures(n: i32, out: *mut u32) |g| { gen(g, Kind::Texture, n, out); }
    glDeleteTextures(n: i32, p: *const u32) |g| {
        for &id in unsafe { ids(n, p) } {
            g.textures.remove(&id);
            for u in g.units.iter_mut() { if *u == id { *u = 0; } }
        }
    }
    glActiveTexture(unit: u32) |g| { g.active_unit = (unit.wrapping_sub(0x84C0) as usize).min(31); }
    glBindTexture(target: u32, id: u32) |g| {
        if target != 0x0DE1 { warn_once(format!("texture target {target:#x}")); return; }
        if id != 0 { g.textures.entry(id).or_default(); }
        g.units[g.active_unit] = id;
    }
    glTexParameteri(_target: u32, name: u32, v: u32) |g| { tex_parameter(g, name, v); }
    glTexParameterf(_target: u32, name: u32, v: f32) |g| { tex_parameter(g, name, v as u32); }
    glTexImage2D(target: u32, level: i32, _internal: u32, w: i32, h: i32, _border: i32, format: u32, kind: u32, data: *const u8) |g| {
        if target != 0x0DE1 || level < 0 { return; }
        let (w, h) = (w.max(0) as usize, h.max(0) as usize);
        let depth = format == 0x1902 || format == 0x84F9;
        let rgba = if depth { None } else { g.pixels_to_rgba(data, w, h, format, kind) };
        g.tex_image(level as usize, w, h, depth, rgba.as_deref());
    }
    glTexSubImage2D(target: u32, level: i32, x: i32, y: i32, w: i32, h: i32, format: u32, kind: u32, data: *const u8) |g| {
        if target != 0x0DE1 || level < 0 || x < 0 || y < 0 { return; }
        let (w, h) = (w.max(0) as usize, h.max(0) as usize);
        if let Some(rgba) = g.pixels_to_rgba(data, w, h, format, kind) {
            g.tex_write(level as usize, x as usize, y as usize, w, h, &rgba);
        }
    }
    glCompressedTexImage2D(target: u32, level: i32, format: u32, w: i32, h: i32, _border: i32, size: i32, data: *const u8) |g| {
        if target != 0x0DE1 || level < 0 { return; }
        if format != pixels::ETC1_RGB8 { warn_once(format!("compressed format {format:#x}")); return; }
        let (w, h) = (w.max(0) as usize, h.max(0) as usize);
        let rgba = (!data.is_null() && size > 0)
            .then(|| pixels::etc1_to_rgba8(unsafe { std::slice::from_raw_parts(data, size as usize) }, w, h));
        g.tex_image(level as usize, w, h, false, rgba.as_deref());
    }
    glCompressedTexSubImage2D(target: u32, level: i32, x: i32, y: i32, w: i32, h: i32, format: u32, size: i32, data: *const u8) |g| {
        if target != 0x0DE1 || level < 0 || x < 0 || y < 0 || format != pixels::ETC1_RGB8 || data.is_null() || size <= 0 { return; }
        let (w, h) = (w.max(0) as usize, h.max(0) as usize);
        let rgba = pixels::etc1_to_rgba8(unsafe { std::slice::from_raw_parts(data, size as usize) }, w, h);
        g.tex_write(level as usize, x as usize, y as usize, w, h, &rgba);
    }
    glCopyTexSubImage2D(_target: u32, level: i32, xo: i32, yo: i32, x: i32, y: i32, w: i32, h: i32) |g| {
        if level < 0 || xo < 0 || yo < 0 || x < 0 || y < 0 || w <= 0 || h <= 0 { return; }
        g.copy_to_texture(level as usize, (xo as usize, yo as usize), (x as usize, y as usize), (w as usize, h as usize));
    }
    glGenerateMipmap(_target: u32) |g| { g.generate_mipmap(); }
    glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, kind: u32, out: *mut u8) |g| {
        if format != pixels::RGBA || kind != pixels::UNSIGNED_BYTE || out.is_null() || x < 0 || y < 0 {
            warn_once(format!("glReadPixels format {format:#x} type {kind:#x}"));
            return;
        }
        g.read_pixels(x as usize, y as usize, w.max(0) as usize, h.max(0) as usize, out);
    }

    // ---- framebuffers ----
    glGenFramebuffers(n: i32, out: *mut u32) |g| { gen(g, Kind::Framebuffer, n, out); }
    glGenRenderbuffers(n: i32, out: *mut u32) |g| { gen(g, Kind::Renderbuffer, n, out); }
    glDeleteFramebuffers(n: i32, p: *const u32) |g| {
        g.end_pass();
        for &id in unsafe { ids(n, p) } {
            g.fbos.remove(&id);
            if g.framebuffer == id { g.framebuffer = 0; }
        }
    }
    glDeleteRenderbuffers(n: i32, p: *const u32) |g| { for &id in unsafe { ids(n, p) } { g.renderbuffers.remove(&id); } }
    glBindFramebuffer(_target: u32, id: u32) |g| {
        if g.framebuffer != id { g.end_pass(); g.framebuffer = id; }
        if id != 0 { g.fbos.entry(id).or_default(); }
    }
    glBindRenderbuffer(_target: u32, id: u32) |g| { g.renderbuffer = id; }
    glRenderbufferStorage(_target: u32, format: u32, w: i32, h: i32) |g| {
        g.renderbuffer_storage(format, w.max(0) as usize, h.max(0) as usize);
    }
    glFramebufferTexture2D(_target: u32, point: u32, _textarget: u32, id: u32, _level: i32) |g| {
        attach(g, point, if id == 0 { Attach::None } else { Attach::Texture(id) });
    }
    glFramebufferRenderbuffer(_target: u32, point: u32, _rbtarget: u32, id: u32) |g| {
        attach(g, point, if id == 0 { Attach::None } else { Attach::Renderbuffer(id) });
    }

    // ---- shaders and programs ----
    glDeleteShader(_id: u32) |_g| {} // sources stay until the program is linked, which is all they cost
    glCompileShader(_id: u32) |_g| {} // translated and compiled when the program is linked
    glReleaseShaderCompiler() |_g| {}
    glValidateProgram(_id: u32) |_g| {}
    glShaderSource(id: u32, count: i32, strings: *const *const u8, lengths: *const i32) |g| {
        let mut source = Vec::new();
        for i in 0..count.max(0) as usize {
            unsafe {
                let s = *strings.add(i);
                let n = if lengths.is_null() || *lengths.add(i) < 0 { CStr::from_ptr(s.cast()).to_bytes().len() } else { *lengths.add(i) as usize };
                source.extend_from_slice(std::slice::from_raw_parts(s, n));
            }
        }
        if let Some(s) = g.shaders.get_mut(&id) { s.source = String::from_utf8_lossy(&source).into_owned(); }
    }
    glAttachShader(program: u32, shader: u32) |g| {
        if let Some(p) = g.programs.get_mut(&program) { p.shaders.push(shader); }
    }
    glDetachShader(program: u32, shader: u32) |g| {
        if let Some(p) = g.programs.get_mut(&program) { p.shaders.retain(|&s| s != shader); }
    }
    glBindAttribLocation(program: u32, index: u32, name: *const c_char) |g| {
        let name = unsafe { CStr::from_ptr(name) }.to_string_lossy().into_owned();
        if let Some(p) = g.programs.get_mut(&program) { p.bound.insert(name, index as usize); }
    }
    glLinkProgram(id: u32) |g| { g.link(id); }
    glUseProgram(id: u32) |g| { g.program = id; }
    glDeleteProgram(id: u32) |g| { g.programs.remove(&id); }

    // ---- uniforms ----
    glUniform1f(l: i32, a: f32) |g| { set(g, l, &[a.to_bits()], true); }
    glUniform2f(l: i32, a: f32, b: f32) |g| { set(g, l, &[a.to_bits(), b.to_bits()], true); }
    glUniform3f(l: i32, a: f32, b: f32, c: f32) |g| { set(g, l, &[a.to_bits(), b.to_bits(), c.to_bits()], true); }
    glUniform4f(l: i32, a: f32, b: f32, c: f32, d: f32) |g| { set(g, l, &[a.to_bits(), b.to_bits(), c.to_bits(), d.to_bits()], true); }
    glUniform1i(l: i32, a: u32) |g| { set(g, l, &[a], false); }
    glUniform2i(l: i32, a: u32, b: u32) |g| { set(g, l, &[a, b], false); }
    glUniform3i(l: i32, a: u32, b: u32, c: u32) |g| { set(g, l, &[a, b, c], false); }
    glUniform4i(l: i32, a: u32, b: u32, c: u32, d: u32) |g| { set(g, l, &[a, b, c, d], false); }
    glUniform1fv(l: i32, n: i32, p: *const u32) |g| { unsafe { g.uniform(l, n.max(0) as usize, 1, 1, p, true) } }
    glUniform2fv(l: i32, n: i32, p: *const u32) |g| { unsafe { g.uniform(l, n.max(0) as usize, 1, 2, p, true) } }
    glUniform3fv(l: i32, n: i32, p: *const u32) |g| { unsafe { g.uniform(l, n.max(0) as usize, 1, 3, p, true) } }
    glUniform4fv(l: i32, n: i32, p: *const u32) |g| { unsafe { g.uniform(l, n.max(0) as usize, 1, 4, p, true) } }
    glUniform1iv(l: i32, n: i32, p: *const u32) |g| { unsafe { g.uniform(l, n.max(0) as usize, 1, 1, p, false) } }
    glUniform2iv(l: i32, n: i32, p: *const u32) |g| { unsafe { g.uniform(l, n.max(0) as usize, 1, 2, p, false) } }
    glUniform3iv(l: i32, n: i32, p: *const u32) |g| { unsafe { g.uniform(l, n.max(0) as usize, 1, 3, p, false) } }
    glUniform4iv(l: i32, n: i32, p: *const u32) |g| { unsafe { g.uniform(l, n.max(0) as usize, 1, 4, p, false) } }
    glUniformMatrix2fv(l: i32, n: i32, _transpose: u32, p: *const u32) |g| { unsafe { g.uniform(l, n.max(0) as usize, 2, 2, p, true) } }
    glUniformMatrix3fv(l: i32, n: i32, _transpose: u32, p: *const u32) |g| { unsafe { g.uniform(l, n.max(0) as usize, 3, 3, p, true) } }
    glUniformMatrix4fv(l: i32, n: i32, _transpose: u32, p: *const u32) |g| { unsafe { g.uniform(l, n.max(0) as usize, 4, 4, p, true) } }

    // ---- queries ----
    glGetIntegerv(name: u32, out: *mut i32) |g| {
        let v: i32 = match name {
            0x0BA2 => { for i in 0..4 { unsafe { put(out.add(i), g.viewport[i]) } } return; }
            0x0C10 => { for i in 0..4 { unsafe { put(out.add(i), g.scissor[i]) } } return; }
            0x84E0 => 0x84C0 + g.active_unit as i32,
            0x8069 => g.bound_texture() as i32,
            0x8B8D => g.program as i32,
            0x8894 => g.array_buffer as i32,
            0x8895 => g.vaos.get(&g.vao).map_or(0, |v| v.elements as i32),
            0x8CA6 => g.framebuffer as i32,
            0x8CA7 => g.renderbuffer as i32,
            0x85B5 => g.vao as i32,
            0x0D33 | 0x84E8 => 16384,
            0x8869 => ATTRIBS as i32,
            0x8DFB => 1024,
            0x8DFD => 256,
            0x8DFC => 16,
            0x8872 | 0x8B4C => 16,
            0x8B4D => 32,
            _ => { warn_once(format!("glGetIntegerv({name:#x})")); 0 }
        };
        unsafe { put(out, v) }
    }
    glGetFloatv(name: u32, out: *mut f32) |_g| {
        if name == 0x84FF { unsafe { put(out, 16.0) } } else { warn_once(format!("glGetFloatv({name:#x})")); }
    }
    glGetBooleanv(name: u32, out: *mut u8) |g| {
        match name {
            0x0C23 => for i in 0..4 { unsafe { put(out.add(i), g.color_mask >> i & 1) } },
            0x0B72 => unsafe { put(out, g.depth_mask as u8) },
            _ => warn_once(format!("glGetBooleanv({name:#x})")),
        }
    }
    glGetVertexAttribiv(i: u32, name: u32, out: *mut i32) |g| {
        let a = g.vaos.get(&g.vao).and_then(|v| v.attribs.get(i as usize)).copied().unwrap_or_default();
        let v = match name {
            0x8622 => a.enabled as i32,
            0x8623 => a.size.max(1) as i32,
            0x8624 => a.stride as i32,
            0x8625 => if a.kind == 0 { 0x1406 } else { a.kind as i32 },
            0x886A => a.normalized as i32,
            0x889F => a.buffer as i32,
            _ => 0,
        };
        unsafe { put(out, v) }
    }
    glGetVertexAttribPointerv(i: u32, _name: u32, out: *mut usize) |g| {
        let p = g.vaos.get(&g.vao).and_then(|v| v.attribs.get(i as usize)).map_or(0, |a| a.pointer);
        unsafe { put(out, p) }
    }
    glGetTexParameteriv(_target: u32, name: u32, out: *mut i32) |g| {
        let s = g.textures.get(&g.bound_texture()).map_or(gl::TexObj::default().sampler, |t| t.sampler);
        let v = match name { 0x2801 => s.min, 0x2800 => s.mag, 0x2802 => s.wrap_s, 0x2803 => s.wrap_t, 0x84FE => s.aniso, _ => 0 };
        unsafe { put(out, v as i32) }
    }
    glGetShaderiv(id: u32, name: u32, out: *mut i32) |g| {
        let s = g.shaders.get(&id);
        let v = match name { 0x8B81 => 1, 0x8B4F => s.map_or(0, |s| s.kind as i32), _ => 0 };
        unsafe { put(out, v) }
    }
    glGetShaderInfoLog(_id: u32, size: i32, length: *mut i32, out: *mut c_char) |_g| { unsafe { put_str("", size, length, out) } }
    glGetProgramiv(id: u32, name: u32, out: *mut i32) |g| {
        let p = g.programs.get(&id);
        let l = p.and_then(|p| p.linked.as_ref());
        let longest = |names: Vec<&str>| names.iter().map(|n| n.len() + 4).max().unwrap_or(0) as i32;
        let v = match name {
            0x8B82 | 0x8B83 => l.is_some() as i32,
            0x8B84 => p.map_or(0, |p| p.log.len() as i32 + 1),
            0x8B85 => p.map_or(0, |p| p.shaders.len() as i32),
            0x8B86 => l.map_or(0, |l| l.program.uniforms.len() as i32),
            0x8B87 => l.map_or(0, |l| longest(l.program.uniforms.iter().map(|u| u.name.as_str()).collect())),
            0x8B89 => l.map_or(0, |l| l.program.attributes.len() as i32),
            0x8B8A => l.map_or(0, |l| longest(l.program.attributes.iter().map(|a| a.name.as_str()).collect())),
            _ => 0,
        };
        unsafe { put(out, v) }
    }
    glGetProgramInfoLog(id: u32, size: i32, length: *mut i32, out: *mut c_char) |g| {
        let log = g.programs.get(&id).map_or("", |p| p.log.as_str());
        unsafe { put_str(log, size, length, out) }
    }
    glGetActiveUniform(id: u32, index: u32, size: i32, length: *mut i32, count: *mut i32, kind: *mut u32, name: *mut c_char) |g| {
        let Some(u) = linked(g, id).and_then(|l| l.program.uniforms.get(index as usize)) else { return };
        let full = if u.array { format!("{}[0]", u.name) } else { u.name.clone() };
        unsafe {
            put(count, u.count as i32);
            put(kind, u.ty.gl_enum());
            put_str(&full, size, length, name);
        }
    }
    glGetActiveAttrib(id: u32, index: u32, size: i32, length: *mut i32, count: *mut i32, kind: *mut u32, name: *mut c_char) |g| {
        let Some(a) = linked(g, id).and_then(|l| l.program.attributes.get(index as usize)) else { return };
        unsafe {
            put(count, 1);
            put(kind, a.ty.gl_enum());
            put_str(&a.name, size, length, name);
        }
    }
}

fn linked(g: &Gl, id: u32) -> Option<&Linked> { g.programs.get(&id)?.linked.as_ref() }

fn bound_buffer(g: &Gl, target: u32) -> u32 {
    if target == 0x8892 { g.array_buffer } else { g.vaos.get(&g.vao).map_or(0, |v| v.elements) }
}

fn attrib(g: &mut Gl, i: u32, f: impl FnOnce(&mut gl::Attrib)) {
    if let Some(a) = g.vaos.get_mut(&g.vao).and_then(|v| v.attribs.get_mut(i as usize)) { f(a) }
}

fn generic(g: &mut Gl, i: u32, v: [f32; 4]) {
    if let Some(a) = g.generic.get_mut(i as usize) { *a = v }
}

fn set(g: &mut Gl, location: i32, v: &[u32], float: bool) {
    unsafe { g.uniform(location, 1, 1, v.len(), v.as_ptr(), float) }
}

fn tex_parameter(g: &mut Gl, name: u32, v: u32) {
    let id = g.bound_texture();
    let Some(t) = g.textures.get_mut(&id) else { return };
    match name {
        0x2801 => t.sampler.min = v,
        0x2800 => t.sampler.mag = v,
        0x2802 => t.sampler.wrap_s = v,
        0x2803 => t.sampler.wrap_t = v,
        0x84FE => t.sampler.aniso = v,
        _ => {}
    }
}

fn attach(g: &mut Gl, point: u32, a: Attach) {
    g.end_pass();
    let Some(f) = g.fbos.get_mut(&g.framebuffer) else { return };
    match point {
        0x8CE0 => f.color = a,
        0x8D00 => f.depth = a,
        0x8D20 => f.stencil = a,
        0x821A => { f.depth = a; f.stencil = a; }
        _ => {}
    }
}

// ---- entry points that return a value ----

#[no_mangle]
pub extern "C" fn glGetError() -> u32 { 0 }

#[no_mangle]
pub extern "C" fn glCheckFramebufferStatus(_target: u32) -> u32 { 0x8CD5 }

#[no_mangle]
pub extern "C" fn glIsEnabled(cap: u32) -> u32 { with(|g| g.caps.contains(&cap) as u32) }

#[no_mangle]
pub extern "C" fn glCreateShader(kind: u32) -> u32 {
    with(|g| {
        let id = g.id(Kind::ShaderOrProgram);
        g.shaders.insert(id, Shader { kind, source: String::new() });
        id
    })
}

#[no_mangle]
pub extern "C" fn glCreateProgram() -> u32 {
    with(|g| {
        let id = g.id(Kind::ShaderOrProgram);
        g.programs.insert(id, ProgramObj::default());
        id
    })
}

/// # Safety
/// `name` must be a C string.
#[no_mangle]
pub unsafe extern "C" fn glGetUniformLocation(program: u32, name: *const c_char) -> i32 {
    let name = CStr::from_ptr(name).to_string_lossy();
    STATE.with(|s| s.borrow().as_ref().map_or(-1, |g| g.location(program, &name)))
}

/// # Safety
/// `name` must be a C string.
#[no_mangle]
pub unsafe extern "C" fn glGetAttribLocation(program: u32, name: *const c_char) -> i32 {
    let name = CStr::from_ptr(name).to_string_lossy();
    STATE.with(|s| {
        s.borrow().as_ref()
            .and_then(|g| linked(g, program)?.program.attributes.iter().find(|a| a.name == name).map(|a| a.location as i32))
            .unwrap_or(-1)
    })
}

#[no_mangle]
pub extern "C" fn glGetString(name: u32) -> *const u8 {
    let s: &'static [u8] = match name {
        0x1F00 => b"Apple\0",
        0x1F01 => b"LCS Metal\0",
        0x1F02 => b"OpenGL ES 2.0 (LCS Metal)\0",
        0x8B8C => b"OpenGL ES GLSL ES 1.00\0",
        0x1F03 => b"GL_OES_compressed_ETC1_RGB8_texture GL_OES_vertex_array_object GL_OES_mapbuffer GL_EXT_map_buffer_range \
GL_OES_depth_texture GL_OES_packed_depth_stencil GL_OES_depth24 GL_OES_texture_npot GL_OES_element_index_uint \
GL_EXT_texture_filter_anisotropic\0",
        _ => b"\0",
    };
    s.as_ptr()
}

#[no_mangle]
pub extern "C" fn glMapBufferRange(target: u32, offset: usize, length: usize, _access: u32) -> *mut u8 {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let Some(g) = s.as_mut() else { return std::ptr::null_mut() };
        let id = bound_buffer(g, target);
        match g.buffers.get_mut(&id) {
            Some(b) if offset.checked_add(length).is_some_and(|end| end <= b.data.len()) => unsafe { b.data.as_mut_ptr().add(offset) },
            _ => std::ptr::null_mut(),
        }
    })
}

#[no_mangle]
pub extern "C" fn glMapBuffer(target: u32, _access: u32) -> *mut u8 {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let Some(g) = s.as_mut() else { return std::ptr::null_mut() };
        let id = bound_buffer(g, target);
        g.buffers.get_mut(&id).map_or(std::ptr::null_mut(), |b| b.data.as_mut_ptr())
    })
}

#[no_mangle]
pub extern "C" fn glUnmapBuffer(target: u32) -> u32 {
    with(|g| {
        let id = bound_buffer(g, target);
        if let Some(b) = g.buffers.get_mut(&id) { b.changed(); }
        1
    })
}
