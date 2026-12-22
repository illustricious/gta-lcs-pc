//! CSprite2d drawing and textures (libGame.so 2.4.379): the functions that call into the renderer.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, fma};
use crate::mem::*;
use crate::sprite::{coord, depth, quad, rect, short, VERTICES, SCALE_X, SCALE_Y};

// renderer and texture functions
const RENDER_STATE: u64 = 0x515b50; // RslRenderStateSet(state, value)
const SHADER_SET: u64 = 0x57dd64;
const DRAW: u64 = 0x516a40; // Draw2DPrimitive(type, vertices, count)
const DRAW_INDEXED: u64 = 0x516cc8;
const SHADER_SETUP: u64 = 0x59df94;
const NEAR_CLIP: u64 = 0x51980c;
const TEXTURE_DESTROY: u64 = 0x5181f8;
const TEXTURE_READ: u64 = 0x5187f8;
const TEXTURE_CREATE: u64 = 0x518718;
const GET_TEXTURE: u64 = 0x555728;
const FORMAT_NAME: u64 = 0x4a2d50; // snprintf(dst, "%s") of a texture name
const NEW_ARRAY: u64 = 0x2e1d20;
const APPEND: u64 = 0x7d0c30; // PLT: std::string::append(const char *, size_t)

// GOT slots of the vertex list filled by AddToBuffer
const LIST: u64 = 0x7fa330;
const INDICES: u64 = 0x7fba88;
const LIST_VERTICES: u64 = 0x7fc578;
const LIST_INDICES: u64 = 0x7fc580;

unsafe fn state(c: *mut Cpu, state: u64, value: u64) {
    call(c, RENDER_STATE, &[state, value]);
}
unsafe fn states(c: *mut Cpu, list: &[(u64, u64)]) {
    for &(s, v) in list {
        state(c, s, v);
    }
}
unsafe fn shader(c: *mut Cpu) {
    let slot = if r8(got(0x7fc548)) != 0 { 0x7fc550 } else { 0x7fc558 };
    call(c, SHADER_SET, &[got(slot), 1, 1, 1]);
}
unsafe fn draw_quad(c: *mut Cpu) {
    call(c, DRAW, &[6, got(VERTICES), 4]);
}
/// Shader and the four vertices.
unsafe fn submit(c: *mut Cpu) {
    shader(c);
    draw_quad(c);
}
unsafe fn texture_of(sprite: u64) -> u64 {
    let t = r64(sprite);
    if t != 0 { r64(t + 0x68) } else { 0 }
}
unsafe fn scale() -> Option<(f32, f32)> {
    Some((rf32(got(SCALE_X)), rf32(got(SCALE_Y))))
}
unsafe fn translucent(colour: u64) -> bool {
    r8(colour + 3) != 0xff
}

/// Texture coordinates of the four corners from the eight float arguments, in the order of the vertices.
unsafe fn uvs(a: &Cpu) -> [u32; 4] {
    let pair = |k: usize| coord(a.s(k) * 65535.0) as u32 | (coord(a.s(k + 1) * 65535.0) as u32) << 16;
    [pair(0), pair(2), pair(6), pair(4)]
}
unsafe fn set_uvs(at: u64, a: &Cpu) {
    for (i, uv) in uvs(a).iter().enumerate() {
        w32(at + 0x10 * i as u64, *uv);
    }
}
/// The corners given as eight floats (x0 y0 x1 y1 x2 y2 x3 y3), in the order of the vertices, optionally scaled.
fn corners(a: &Cpu, scale: Option<(f32, f32)>) -> [(f32, f32); 4] {
    let p = |k: usize| {
        let (x, y) = (a.s(2 * k), a.s(2 * k + 1));
        match scale {
            Some((sx, sy)) => (x * sx, y * sy),
            None => (x, y),
        }
    };
    [p(2), p(3), p(1), p(0)]
}
/// A rectangle {x, y, w, h} given as four floats, turned into the engine's CRect layout.
unsafe fn rect_from_size(a: &Cpu) -> [f32; 4] {
    let (x, y, w, h) = (a.s(0), a.s(1), a.s(2), a.s(3));
    // CRect(x, y, x + w, y + h) stores {s0, s3, s2, s1}
    [x, y + h, x + w, y]
}

// SetVertices(rect, four colours, eight texture coordinates)
change!(G_4a4250, G_4a4250_orig, None, |a| [(got(VERTICES), 0x40)], |c| {
    let entry = *c;
    rect_uv(&entry, got(VERTICES), [c.x[3], c.x[4], c.x[2], c.x[1]], depth());
});
/// Positions from a CRect, colours per vertex and texture coordinates from the float arguments.
unsafe fn rect_uv(a: &Cpu, at: u64, colours: [u64; 4], z: f32) {
    let r = a.x[0];
    let (sx, sy) = (rf32(got(SCALE_X)), rf32(got(SCALE_Y)));
    let (x0, y1, x1, y0) = (rf32(r) * sx, rf32(r + 4) * sy, rf32(r + 8) * sx, rf32(r + 0xc) * sy);
    write_uv(a, at, [(x0, y0), (x1, y0), (x1, y1), (x0, y1)], colours, short(z));
}
unsafe fn write_uv(a: &Cpu, at: u64, points: [(f32, f32); 4], colours: [u64; 4], z: u16) {
    set_uvs(at, a);
    for i in 0..4 {
        let v = at + 0x10 * i as u64;
        w32(v + 4, r32(colours[i]));
        w16(v + 8, short(points[i].0));
        w16(v + 0xa, short(points[i].1));
        w16(v + 0xc, z);
    }
}
// SetVertices(vertex pointer, rect, four colours, eight texture coordinates)
change!(G_4a3540, G_4a3540_orig, None, |a| [(a.x[0], 0x40)], |c| {
    let entry = *c;
    let mut shifted = entry;
    shifted.x[0] = entry.x[1];
    rect_uv(&shifted, entry.x[0], [c.x[4], c.x[5], c.x[3], c.x[2]], depth());
});

effect!(G_4a281c, |c, a| { delete(c, a.x[0]) }); // destructor
effect!(G_4a2868, |c, a| { delete(c, a.x[0]) }); // Delete
unsafe fn delete(c: *mut Cpu, sprite: u64) {
    let texture = r64(sprite);
    if texture == 0 {
        return;
    }
    let owner = r64(texture + 0x68);
    if owner != 0 {
        let raster = r64(owner + 0xf0);
        if raster != 0 {
            w8(raster + 0x38, 1);
        }
    }
    call(c, TEXTURE_DESTROY, &[r64(sprite)]);
    w64(sprite, 0);
}
// SetTexture(name)
effect!(G_4a28b4, |c, a| {
    let (sprite, name) = (a.x[0], a.x[1]);
    delete(c, sprite);
    if name != 0 {
        w64(sprite, call(c, TEXTURE_READ, &[name, 0, 0]).0);
    }
});
// SetTexture(dictionary, name)
effect!(G_4a2918, |c, a| {
    let (sprite, dictionary, name) = (a.x[0], a.x[1], a.x[2]);
    if dictionary != 0 && name != 0 {
        w64(sprite, call(c, TEXTURE_READ, &[dictionary, name, 0]).0);
    }
});
/// A new texture that only carries a name and a lookup result.
unsafe fn create_named(c: *mut Cpu, sprite: u64, name: u64) -> u64 {
    let texture = call(c, TEXTURE_CREATE, &[0]).0;
    w64(sprite, texture);
    call(c, FORMAT_NAME, &[texture + 0x20, 0, 0, 0, name]);
    w8(r64(sprite) + 0x3f, 0);
    let texture = r64(sprite);
    core::ptr::write_bytes((texture + 0x40) as *mut u8, 0, 0x20);
    texture
}
// SetTextureNoDictionary(name): look in the four folders in turn
effect!(G_4a2950, |c, a| {
    let (sprite, name) = (a.x[0], a.x[1]);
    delete(c, sprite);
    if name == 0 {
        return;
    }
    create_named(c, sprite, name);
    for folder in [b"touch_fe/".as_slice(), b"menu/", b"hud/", b"fonts/"] {
        let mut path = [0u8; 512];
        path[..folder.len()].copy_from_slice(folder);
        let mut n = folder.len();
        while n + 1 < path.len() && r8(name + (n - folder.len()) as u64) != 0 {
            path[n] = r8(name + (n - folder.len()) as u64);
            n += 1;
        }
        let found = call(c, GET_TEXTURE, &[G + 0x1d181f, path.as_ptr() as u64, G + 0x1d182f, 0, 0]).0;
        w64(r64(sprite) + 0x68, found);
        if r64(r64(sprite) + 0x68) != 0 {
            break;
        }
    }
});
// SetTextureNoDictionary(dictionary, name, extension)
effect!(G_4a2df0, |c, a| {
    let (sprite, dictionary, name, extension) = (a.x[0], a.x[1], a.x[2], a.x[3]);
    delete(c, sprite);
    if name == 0 {
        return;
    }
    create_named(c, sprite, name);
    let found = call(c, GET_TEXTURE, &[dictionary, name, extension, 0, 0]).0;
    w64(r64(sprite) + 0x68, found);
});

// InitPerFrame: build the sprite shaders once, then reset the vertex list and the screen scale
effect!(G_4a2ea0, |c, a| {
    let done = got(0x7fc560);
    if r8(done) == 0 {
        let setup = |shader: u64, name: u64| {
            call(c, SHADER_SETUP, &[shader, G + name, G + 0x202fa6, G + 0x1fc439, 0]);
        };
        let define = |shader: u64, text: u64, length: u64| {
            call(c, APPEND, &[shader + 0x70, G + text, length]);
            call(c, APPEND, &[shader + 0x88, G + text, length]);
        };
        setup(got(0x7fc558), 0x225845); // Sprite2D
        define(got(0x7fc550), 0x1ed1ab, 0x12);
        setup(got(0x7fc550), 0x1ffa91); // Sprite2D_Textured
        define(got(0x7fc568), 0x1ed1be, 0x1f);
        setup(got(0x7fc568), 0x20938e); // Sprite2D_HUD
        define(got(0x7fc570), 0x20939b, 0x2d);
        setup(got(0x7fc570), 0x222a06); // Sprite2D_HUD_Hack
        w8(done, 1);
    }
    let camera = r64(got(0x7f9330));
    w32(got(LIST_VERTICES), 0);
    w32(got(LIST_INDICES), 0);
    let near = call(c, NEAR_CLIP, &[camera]).1;
    let recip = 1.0 / near;
    let narrow = r8(got(0x7fa1b8)) != 0 && r8(got(0x7f9698)) == 0;
    w32f(got(0x7fc590), 65530.0);
    w32f(got(SCALE_X), 1.0);
    w32f(got(SCALE_Y), 1.0);
    w32f(got(0x7fc5a0), if narrow { 0.75 } else { 1.0 });
    w32f(got(0x7fc5a8), recip);
});

/// Draw and empty the vertex list.
unsafe fn flush(c: *mut Cpu) {
    state(c, 7, 2);
    shader(c);
    call(c, DRAW_INDEXED, &[4, got(LIST), r32(got(LIST_VERTICES)) as u64, got(INDICES), r32(got(LIST_INDICES)) as u64]);
    w32(got(LIST_VERTICES), 0);
    w32(got(LIST_INDICES), 0);
}
// AddToBuffer(rect, colour, eight texture coordinates): two triangles appended to the list
effect!(G_4a3294, |c, a| {
    let first = ri32(got(LIST_VERTICES));
    let z = depth();
    let colour = a.x[1];
    rect_uv(&a, got(LIST).wrapping_add((first as i64 as u64).wrapping_mul(16)), [colour; 4], z);
    let used = ri32(got(LIST_INDICES));
    let at = got(INDICES).wrapping_add((used as i64 as u64).wrapping_mul(2));
    for (k, offset) in [0, 1, 2, 3, 0, 2].iter().enumerate() {
        w16(at + 2 * k as u64, first.wrapping_add(*offset) as u16);
    }
    let vertices = first.wrapping_add(4);
    let indices = used.wrapping_add(6);
    w32(got(LIST_INDICES), indices as u32);
    w32(got(LIST_VERTICES), vertices as u32);
    if vertices >= 1 && (vertices > 0x17c || indices > 0x3fa) {
        flush(c);
    }
});
// RenderVertexBuffer()
effect!(G_4a3720, |c, a| {
    if ri32(got(LIST_VERTICES)) >= 1 {
        flush(c);
    }
});
// RenderVertexBuffer(unused): the same from a heap copy (which the original never frees)
effect!(G_4a37d4, |c, a| {
    if ri32(got(LIST_VERTICES)) < 1 {
        return;
    }
    state(c, 7, 2);
    let vertex_bytes = r32(got(LIST_VERTICES)).wrapping_shl(4) as i32 as i64 as u64;
    let index_bytes = r32(got(LIST_INDICES)).wrapping_shl(1) as i32 as i64 as u64;
    let total = (vertex_bytes as u32).wrapping_add(index_bytes as u32) as i32 as i64 as u64;
    let copy = call(c, NEW_ARRAY, &[total]).0;
    core::ptr::copy_nonoverlapping(got(LIST) as *const u8, copy as *mut u8, vertex_bytes as usize);
    core::ptr::copy_nonoverlapping(got(INDICES) as *const u8, (copy + vertex_bytes) as *mut u8, index_bytes as usize);
    shader(c);
    call(c, DRAW_INDEXED, &[4, copy, r32(got(LIST_VERTICES)) as u64, copy + vertex_bytes, r32(got(LIST_INDICES)) as u64]);
    w32(got(LIST_VERTICES), 0);
    w32(got(LIST_INDICES), 0);
});

// SetRenderState
effect!(G_4a3c20, |c, a| { state(c, 1, texture_of(a.x[0])) });

const BEGIN: [(u64, u64); 2] = [(4, 0), (6, 0)]; // no depth write, no depth test
const END: [(u64, u64); 2] = [(4, 1), (6, 1)];

// Draw(x, y, w, h, colour)
effect!(G_4a38c4, |c, a| {
    let (sprite, colour) = (a.x[0], a.x[1]);
    states(c, &BEGIN);
    let r = rect_from_size(&a);
    let mut entry = a;
    entry.x[0] = r.as_ptr() as u64;
    entry.x[1] = colour;
    entry.x[2] = colour;
    entry.x[3] = colour;
    entry.x[4] = colour;
    rect(&entry, scale(), short(depth()));
    state(c, 1, texture_of(sprite));
    submit(c);
    states(c, &END);
});
// DrawWithBilinearOffset(rect, colour)
effect!(G_4a3e18, |c, a| {
    let (sprite, colour) = (a.x[0], a.x[2]);
    let mut entry = a;
    entry.x = a.x;
    entry.x[0] = a.x[1];
    for r in 1..5 {
        entry.x[r] = colour;
    }
    rect(&entry, scale(), short(depth()));
    state(c, 1, texture_of(sprite));
    submit(c);
});
// Draw(rect, colour, eight texture coordinates)
effect!(G_4a3fa4, |c, a| {
    let (sprite, colour) = (a.x[0], a.x[2]);
    states(c, &BEGIN);
    let mut entry = a;
    entry.x[0] = a.x[1];
    rect_uv(&entry, got(VERTICES), [colour; 4], depth());
    state(c, 1, texture_of(sprite));
    submit(c);
    states(c, &END);
});
unsafe fn draw_corners(c: *mut Cpu, a: &Cpu, colours: [u64; 4]) {
    let sprite = a.x[0];
    states(c, &BEGIN);
    quad(corners(a, scale()), colours, short(depth()));
    state(c, 1, texture_of(sprite));
    submit(c);
    states(c, &END);
}
// Draw(eight corner floats, colour)
effect!(G_4a45f4, |c, a| { draw_corners(c, &a, [a.x[1]; 4]) });
// Draw(eight corner floats, four colours)
effect!(G_4a4998, |c, a| { draw_corners(c, &a, [a.x[3], a.x[4], a.x[2], a.x[1]]) });
// Draw2DPolygon(eight corner floats, colour): untextured
effect!(G_4a4c18, |c, a| {
    let colour = a.x[0];
    quad(corners(&a, scale()), [colour; 4], short(depth()));
    states(c, &[(1, 0), (5, 1), (4, 0), (6, 0)]);
    if translucent(colour) {
        state(c, 10, 1);
    }
    submit(c);
    states(c, &[(4, 1), (6, 1), (5, 2)]);
});
// DrawRect(rect, colour, scaled)
effect!(G_4a50a0, |c, a| {
    let colour = a.x[1];
    let mut entry = a;
    for r in 1..5 {
        entry.x[r] = colour;
    }
    let s = if a.w(2) & 1 != 0 { scale() } else { None };
    rect(&entry, s, short(depth()));
    states(c, &[(1, 0), (5, 1), (4, 0), (6, 0)]);
    if translucent(colour) {
        state(c, 10, 1);
    }
    submit(c);
    states(c, &[(4, 1), (6, 1), (5, 2)]);
});
// DrawTxRect(rect, colour): the render states stay as they are
effect!(G_4a5180, |c, a| {
    let colour = a.x[1];
    let mut entry = a;
    for r in 1..5 {
        entry.x[r] = colour;
    }
    rect(&entry, scale(), short(depth()));
    submit(c);
});
// DrawRect(rect, four colours)
effect!(G_4a52f4, |c, a| {
    rect(&a, scale(), short(depth()));
    states(c, &[(1, 0), (4, 0), (6, 0)]);
    submit(c);
    states(c, &END);
});
// DrawRectXLU(rect, four colours)
effect!(G_4a54a4, |c, a| {
    rect(&a, scale(), short(depth()));
    states(c, &[(1, 0), (4, 0), (6, 0), (10, 1), (8, 5), (9, 6)]);
    submit(c);
    states(c, &END);
});
// DrawAnyRect(eight corner floats, four colours): unscaled
effect!(G_4a5678, |c, a| {
    quad(corners(&a, None), [a.x[2], a.x[3], a.x[1], a.x[0]], short(depth()));
    states(c, &[(1, 0), (5, 2), (4, 0), (6, 0)]);
    if (0..4).any(|k| translucent(a.x[k])) {
        state(c, 10, 1);
    }
    submit(c);
    states(c, &[(4, 1), (6, 1), (5, 2)]);
});
// DrawSpecialRectForSniper(rect, four colours)
effect!(G_4a58b8, |c, a| {
    rect(&a, None, short(depth() + f32::from_bits(0x3586_37bd)));
    states(c, &[(1, 0), (4, 1), (6, 0)]);
    submit(c);
    states(c, &END);
});
