//! CSprite2d vertex setup (libGame.so 2.4.379).
//!
//! A vertex is 0x10 bytes: texture coordinates (two u16, 0..65535), colour, position (three i16, +0x08..+0x0e).

use crate::cpu::Cpu;
use crate::mem::*;

pub(crate) const VERTICES: u64 = 0x7fa1e8; // GOT
pub(crate) const DEPTH: u64 = 0x7fc590;
pub(crate) const SCALE_X: u64 = 0x7fc588;
pub(crate) const SCALE_Y: u64 = 0x7fc598;

/// Float to a saturated i16 (NaN -> 0).
pub(crate) fn short(v: f32) -> u16 {
    (v as i32).clamp(-0x8000, 0x7fff) as u16
}
/// Float to a u16 texture coordinate (NaN and negatives -> 0).
pub(crate) fn coord(v: f32) -> u16 {
    (v as u32).min(0xffff) as u16
}
pub(crate) unsafe fn depth() -> f32 {
    rf32(got(DEPTH))
}
unsafe fn vertex(i: u64, uv: u32, colour: u64, x: f32, y: f32, z: u16) {
    let at = got(VERTICES) + 0x10 * i;
    w32(at, uv);
    w32(at + 4, r32(colour));
    w16(at + 8, short(x));
    w16(at + 0xa, short(y));
    w16(at + 0xc, z);
}
/// The four corners of a rectangle; `colours` are the arguments in their order (c1..c4).
pub(crate) unsafe fn quad(corners: [(f32, f32); 4], colours: [u64; 4], z: u16) {
    const UV: [u32; 4] = [0, 0xffff, 0xffff_ffff, 0xffff_0000];
    for i in 0..4 {
        vertex(i as u64, UV[i], colours[i], corners[i].0, corners[i].1, z);
    }
}
/// Corners from a CRect {left, top, right, bottom}-like four floats, already scaled if asked.
pub(crate) unsafe fn rect(c: &Cpu, scale: Option<(f32, f32)>, z: u16) {
    let at = c.x[0];
    let (mut x0, mut y1, mut x1, mut y0) = (rf32(at), rf32(at + 4), rf32(at + 8), rf32(at + 0xc));
    if let Some((sx, sy)) = scale {
        (x0, x1, y0, y1) = (x0 * sx, x1 * sx, y0 * sy, y1 * sy);
    }
    quad([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], [c.x[3], c.x[4], c.x[2], c.x[1]], z);
}
unsafe fn list(n: u32) -> (u64, usize) {
    (got(VERTICES), (n as i32).max(0) as usize * 0x10)
}

// constructor
change!(G_4a2814, G_4a2814_orig, None, |a| [(a.x[0], 8)], |c| { w64(c.x[0], 0) });
// SetRecipNearClip: empty
change!(G_4a28b0, G_4a28b0_orig, None, |a| [], |c| {});
// SetScaleValues
change!(G_4a3220, G_4a3220_orig, None, |a| [(got(SCALE_X), 4), (got(SCALE_Y), 4), (got(0x7fc5a0), 4)], |c| {
    let narrow = r8(got(0x7fa1b8)) != 0 && r8(got(0x7f9698)) == 0;
    w32f(got(SCALE_X), 1.0);
    w32f(got(SCALE_Y), 1.0);
    w32f(got(0x7fc5a0), if narrow { 0.75 } else { 1.0 });
});
// SetScaleFactors
change!(G_4a3278, G_4a3278_orig, None, |a| [(got(SCALE_X), 4), (got(SCALE_Y), 4)], |c| {
    w32(got(SCALE_X), c.v[0][0] as u32);
    w32(got(SCALE_Y), c.v[1][0] as u32);
});
// IsVertexBufferFull
change!(G_4a36f0, G_4a36f0_orig, W0, |a| [], |c| {
    let full = ri32(got(0x7fc578)) > 0x17c || ri32(got(0x7fc580)) > 0x3fa;
    c.set_w(0, full as u32);
});
// IsVertexBufferEmpty
change!(G_4a37bc, G_4a37bc_orig, W0, |a| [], |c| { c.set_w(0, (r32(got(0x7fc578)) == 0) as u32) });
// SetVertices(CRect, four colours, scaled)
change!(G_4a3afc, G_4a3afc_orig, None, |a| [(got(VERTICES), 0x40)], |c| {
    let scale = if c.w(5) & 1 != 0 { Some((rf32(got(SCALE_X)), rf32(got(SCALE_Y)))) } else { None };
    rect(c, scale, short(depth()));
});
// SetVertices(eight floats, four colours)
change!(G_4a4858, G_4a4858_orig, None, |a| [(got(VERTICES), 0x40)], |c| {
    let p = |k: usize| (c.s(2 * k), c.s(2 * k + 1));
    quad([p(2), p(3), p(1), p(0)], [c.x[2], c.x[3], c.x[1], c.x[0]], short(depth()));
});
// SetVertices(n, positions, texture coordinates, one colour)
change!(G_4a4e58, G_4a4e58_orig, None, |a| [list(a.w(0))], |c| {
    // the tilted radar draws its map sections itself, in small pieces
    if !crate::hud::tilted_section(c) {
        let z = short(depth() + f32::from_bits(0x38d1_b717));
        let colour = r32(c.x[3]);
        for i in 0..(c.w(0) as i32).max(0) as u64 {
            let (p, t) = (c.x[1] + 8 * i, c.x[2] + 8 * i);
            textured(i, [rf32(p), rf32(p + 4)], [rf32(t), rf32(t + 4)], colour, z);
        }
    }
});
/// Vertex `i` of the shared buffer, textured.
pub(crate) unsafe fn textured(i: u64, p: [f32; 2], t: [f32; 2], colour: u32, z: u16) {
    let at = got(VERTICES) + 0x10 * i;
    w16(at + 0xc, z);
    w16(at + 8, short(p[0]));
    w16(at + 0xa, short(p[1]));
    w16(at, coord(t[0] * 65535.0));
    w16(at + 2, coord(t[1] * 65535.0));
    w32(at + 4, colour);
}
/// The depth `SetVertices` gives a textured polygon.
pub(crate) unsafe fn textured_depth() -> u16 {
    short(depth() + f32::from_bits(0x38d1_b717))
}
// SetVertices(n, positions, a colour per vertex)
change!(G_4a4f54, G_4a4f54_orig, None, |a| [list(a.w(0))], |c| {
    let z = short(depth());
    for i in 0..(c.w(0) as i32).max(0) as u64 {
        vertex(i, u32::MAX, c.x[2] + 4 * i, rf32(c.x[1] + 8 * i), rf32(c.x[1] + 8 * i + 4), z);
    }
});
// SetMaskVertices: no texture coordinates, colour zero
change!(G_4a5004, G_4a5004_orig, None, |a| [list(a.w(0))], |c| {
    let z = short(depth());
    for i in 0..(c.w(0) as i32).max(0) as u64 {
        let at = got(VERTICES) + 0x10 * i;
        w16(at + 0xc, z);
        w32(at + 4, 0);
        w16(at + 8, short(rf32(c.x[1] + 8 * i)));
        w16(at + 0xa, short(rf32(c.x[1] + 8 * i + 4)));
    }
});
// SetVerticesForSniper
change!(G_4a5ab8, G_4a5ab8_orig, None, |a| [(got(VERTICES), 0x40)], |c| {
    rect(c, None, short(depth() + f32::from_bits(0x3586_37bd)));
});
// OffsetTexCoordForBilinearFiltering(texture width, height): half a texel inwards
change!(G_4a5c28, G_4a5c28_orig, None, |a| [(got(VERTICES), 0x40)], |c| {
    let (du, dv) = (1.0 / (c.s(0) + c.s(0)), 1.0 / (c.s(1) + c.s(1)));
    for i in 0..4 {
        let at = got(VERTICES) + 0x10 * i;
        w16(at, coord((du + r16(at) as f32 / 65535.0) * 65535.0));
        w16(at + 2, coord((dv + r16(at + 2) as f32 / 65535.0) * 65535.0));
    }
});
