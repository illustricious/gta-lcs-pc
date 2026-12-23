//! CStateTracker (libGame.so 2.4.379): remembers GL vertex attribute and buffer bindings so that unchanged ones are not
//! set again.
//!
//! +0x00 applies (call GL or only remember), +0x04 8 x enabled {index +0, value +4, applies +5, valid +6},
//! +0x48 6 x pointer {buffer +0, index +8, size +0xc, type +0x10, normalized +0x14, stride +0x18, pointer +0x20,
//! applies +0x28, valid +0x29}, +0x168 4 x binding {target +0, buffer +8, applies +0x10, valid +0x11}.

use crate::cpu::Cpu;
use crate::guest::call;
use crate::mem::*;

const ENABLE_ARRAY: u64 = 0x5a7c30;
const DISABLE_ARRAY: u64 = 0x5a7a44;
const ATTRIB_POINTER: u64 = 0x5a97ac;
const BIND_VERTEX: u64 = 0x5a7088;
const BIND_INDEX: u64 = 0x5a6c74;
const ARRAY_BUFFER: u32 = 0x8892;
const ELEMENT_ARRAY_BUFFER: u32 = 0x8893;

fn enabled_at(s: u64, i: u64) -> u64 {
    s + 4 + 8 * i
}
fn pointer_at(s: u64, i: u64) -> u64 {
    s + 0x48 + 0x30 * i
}
fn binding_at(s: u64, i: u64) -> u64 {
    s + 0x168 + 0x18 * i
}

unsafe fn enabled_init(s: u64, index: u32, applies: u8) {
    w32(s, index);
    w8(s + 5, applies);
    w8(s + 6, 0);
}
unsafe fn enabled_gl(c: *mut Cpu, s: u64, on: bool) {
    let index = r32(s) as u64;
    call(c, if on { ENABLE_ARRAY } else { DISABLE_ARRAY }, &[index]);
}
unsafe fn enabled_set(c: *mut Cpu, s: u64, on: u32) {
    if r8(s + 5) != 0 {
        enabled_gl(c, s, on & 1 != 0);
    }
    w8(s + 4, (on & 1) as u8);
    w8(s + 6, 1);
}
unsafe fn enabled_cmpset(c: *mut Cpu, s: u64, other: u64) {
    if r8(other + 6) == 0 {
        return;
    }
    let value = r8(other + 4);
    if r8(s + 6) != 0 && r8(s + 4) == value {
        return;
    }
    if r8(s + 5) != 0 {
        enabled_gl(c, s, value != 0);
    }
    w8(s + 4, value);
    w8(s + 6, 1);
}

unsafe fn pointer_init(s: u64, index: u32, applies: u8) {
    w64(s, 0);
    w32(s + 8, index);
    w8(s + 0x28, applies);
    w32(s + 0x18, 0);
    w64(s + 0x20, 0);
    w8(s + 0x29, 0);
    w64(s + 0xc, 0);
    w8(s + 0x14, 0);
}
/// Set the pointer state; GL gets `normalized` as the caller passes it.
unsafe fn pointer_store(c: *mut Cpu, s: u64, buffer: u64, size: u32, kind: u32, normalized: u8, stride: u32, pointer: u64) {
    if r8(s + 0x28) != 0 {
        let index = r32(s + 8) as u64;
        call(c, ATTRIB_POINTER, &[index, size as u64, kind as u64, normalized as u64, stride as u64, pointer]);
    }
    w64(s, buffer);
    w32(s + 0xc, size);
    w32(s + 0x10, kind);
    w8(s + 0x14, normalized);
    w32(s + 0x18, stride);
    w64(s + 0x20, pointer);
    w8(s + 0x29, 1);
}
unsafe fn pointer_cmpset(c: *mut Cpu, s: u64, o: u64) {
    if r8(o + 0x29) == 0 {
        return;
    }
    if r8(s + 0x29) != 0
        && r64(s) == r64(o)
        && r32(s + 0xc) == r32(o + 0xc)
        && r32(s + 0x10) == r32(o + 0x10)
        && r8(s + 0x14) == r8(o + 0x14)
        && r32(s + 0x18) == r32(o + 0x18)
        && r64(s + 0x20) == r64(o + 0x20)
    {
        return;
    }
    pointer_store(c, s, r64(o), r32(o + 0xc), r32(o + 0x10), r8(o + 0x14), r32(o + 0x18), r64(o + 0x20));
}

unsafe fn binding_init(s: u64, target: u32, applies: u8) {
    w32(s, target);
    w8(s + 0x10, applies);
    w8(s + 0x11, 0);
}
unsafe fn binding_store(c: *mut Cpu, s: u64, buffer: u64) {
    if r8(s + 0x10) != 0 {
        match r32(s) {
            ELEMENT_ARRAY_BUFFER => {
                call(c, BIND_INDEX, &[buffer]);
            }
            ARRAY_BUFFER => {
                call(c, BIND_VERTEX, &[buffer]);
            }
            _ => {}
        }
    }
    w64(s + 8, buffer);
    w8(s + 0x11, 1);
}
unsafe fn binding_cmpset(c: *mut Cpu, s: u64, o: u64) {
    if r8(o + 0x11) == 0 || (r8(s + 0x11) != 0 && r64(s + 8) == r64(o + 8)) {
        return;
    }
    binding_store(c, s, r64(o + 8));
}

unsafe fn construct(s: u64, applies: u32) {
    let a = applies as u8;
    w8(s, a);
    for i in 0..8 {
        enabled_init(enabled_at(s, i), i as u32, a);
    }
    for i in 0..6 {
        pointer_init(pointer_at(s, i), i as u32, a);
    }
    for i in 0..4 {
        binding_init(binding_at(s, i), ARRAY_BUFFER + i as u32, a);
    }
}
unsafe fn invalidate(s: u64) {
    for i in 0..8 {
        w8(enabled_at(s, i) + 6, 0);
    }
    for i in 0..6 {
        w8(pointer_at(s, i) + 0x29, 0);
    }
    for i in 0..4 {
        w8(binding_at(s, i) + 0x11, 0);
    }
}
unsafe fn cmpset(c: *mut Cpu, s: u64, o: u64) {
    for i in 0..4 {
        binding_cmpset(c, binding_at(s, i), binding_at(o, i));
    }
    for i in 0..8 {
        enabled_cmpset(c, enabled_at(s, i), enabled_at(o, i));
    }
    // a pointer is only copied while its array is on in the other tracker
    for i in 0..6 {
        if r8(enabled_at(o, i) + 4) != 0 {
            pointer_cmpset(c, pointer_at(s, i), pointer_at(o, i));
        }
    }
}

// invalidate, CStateTracker(bool), cmpset
change!(G_575e3c, G_575e3c_orig, None, |a| [(a.x[0], 0x1c8)], |c| { invalidate(c.x[0]) });
change!(G_57622c, G_57622c_orig, None, |a| [(a.x[0], 0x1c8)], |c| { construct(c.x[0], c.w(1)) });
effect!(G_5763c0, |c, a| { cmpset(c, a.x[0], a.x[1]) });
// SVertexAttribEnabledState: init, set, cmpset, invalidate
change!(G_575e88, G_575e88_orig, None, |a| [(a.x[0], 8)], |c| { enabled_init(c.x[0], c.w(1), c.w(2) as u8) });
effect!(G_575e98, |c, a| { enabled_set(c, a.x[0], a.w(1)) });
effect!(G_575ee4, |c, a| { enabled_cmpset(c, a.x[0], a.x[1]) });
change!(G_575f58, G_575f58_orig, None, |a| [(a.x[0] + 6, 1)], |c| { w8(c.x[0] + 6, 0) });
// SVertexAttribPointerState: init, set, cmpset, invalidate
change!(G_575f60, G_575f60_orig, None, |a| [(a.x[0], 0x30)], |c| { pointer_init(c.x[0], c.w(1), c.w(2) as u8) });
effect!(G_575f84, |c, a| {
    pointer_store(c, a.x[0], a.x[1], a.w(2), a.w(3), (a.w(4) & 1) as u8, a.w(5), a.x[6])
});
effect!(G_576010, |c, a| { pointer_cmpset(c, a.x[0], a.x[1]) });
change!(G_576118, G_576118_orig, None, |a| [(a.x[0] + 0x29, 1)], |c| { w8(c.x[0] + 0x29, 0) });
// SBindBufferState: init, set, cmpset, invalidate
change!(G_576120, G_576120_orig, None, |a| [(a.x[0], 0x18)], |c| { binding_init(c.x[0], c.w(1), c.w(2) as u8) });
effect!(G_576130, |c, a| { binding_store(c, a.x[0], a.x[1]) });
effect!(G_576194, |c, a| { binding_cmpset(c, a.x[0], a.x[1]) });
change!(G_576224, G_576224_orig, None, |a| [(a.x[0] + 0x11, 1)], |c| { w8(c.x[0] + 0x11, 0) });
// VertexAttribEnabledState(u32), VertexAttribPointerState(u32), BindBufferState(GLenum)
change!(G_5766c8, G_5766c8_orig, X0, |a| [], |c| { c.x[0] = enabled_at(c.x[0], c.w(1) as u64) });
change!(G_5766d4, G_5766d4_orig, X0, |a| [], |c| { c.x[0] = c.x[0] + 0x48 + 0x30 * c.w(1) as u64 });
change!(G_5766e4, G_5766e4_orig, X0, |a| [], |c| {
    c.x[0] = c.x[0] + 0x168 + 0x18 * c.w(1).wrapping_sub(ARRAY_BUFFER) as u64;
});
