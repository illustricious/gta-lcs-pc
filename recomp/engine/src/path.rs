//! CPathFind queries and small helpers, rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! CPathFind: +0 CPathNode array (0x14 bytes each), +0x10 u16 link table. CPathNode: +4 i16 x, +6 i16 y, +8 i16 z (1/8
//! unit), +0xc i16 first link, +0x10 u16 (low 4 bits = link count), +0xe u8 road width. A link entry holds the node
//! index in bits 0-13, bit 14 = traffic light, bit 15 = crosses a road.

use crate::cpu::Cpu;
use crate::guest::fma;
use crate::mem::*;
use crate::verify::{self, Ret};

const WIDTH_SCALE: u32 = 0x3bfd_f3b6; // about 0.00775: world units per road-width point

/// The link entry of `this` that leads from node `a` to node `b`.
unsafe fn find_link(this: u64, a: u64, b: u64) -> Option<u16> {
    let count = (r16(a + 0x10) & 0xf) as i32;
    if count == 0 {
        return None;
    }
    let (nodes, links, first) = (r64(this), r64(this + 0x10), ri16(a + 0xc) as i32);
    let mut i = 0i32;
    loop {
        let entry = r16(links.wrapping_add((i.wrapping_add(first) as i64 * 2) as u64));
        if nodes.wrapping_add((entry & 0x3fff) as u64 * 0x14) == b {
            return Some(entry);
        }
        i = (i + 1) as i16 as i32;
        if i >= count {
            return None;
        }
    }
}

unsafe fn width_offsets(t: u32, width: u32) -> (f32, f32) {
    let x = ((t & 0xf) as i32 - 7).wrapping_mul(width as i32);
    let y = ((t >> 4 & 0xf) as i32 - 7).wrapping_mul(width as i32);
    (x as f32, y as f32)
}

unsafe fn node_coord(node: u64, at: u64) -> f32 {
    ri16(node + at) as f32 * 0.125
}

unsafe fn remove_bad_start_node(pos: u64, nodes: u64, count: u64) {
    let n = ri16(count) as i32;
    if n < 2 {
        return;
    }
    let (n0, n1) = (r64(nodes), r64(nodes + 8));
    let (px, py) = (rf32(pos), rf32(pos + 4));
    let dy0 = node_coord(n0, 6) - py;
    let dy1 = node_coord(n1, 6) - py;
    let dx0 = node_coord(n0, 4) - px;
    let dx1 = node_coord(n1, 4) - px;
    if fma(dx0, dx1, dy0 * dy1) < 0.0 {
        let left = (n - 1) as i64;
        w16(count, left as u16);
        let mut i = 0u64;
        loop {
            w64(nodes + i * 8, r64(nodes + i * 8 + 8));
            i += 1;
            if i as i64 >= left {
                break;
            }
        }
    }
}

// CPathFind::TestForPedTrafficLight(node, node), TestCrossesRoad(node, node)
query!(G_3d1d08, G_3d1d08_orig, |c| find_link(c.x[0], c.x[1], c.x[2]).map_or(0, |e| (e >> 14 & 1) as u32));
query!(G_3d1ea8, G_3d1ea8_orig, |c| find_link(c.x[0], c.x[1], c.x[2]).map_or(0, |e| (e >> 15) as u32));

// CPathFind::TakeWidthIntoAccountForCoors(node, node, link, float *x, float *y)
change_at!(
    G_3d2158,
    G_3d2158_orig,
    |c: &Cpu| [(c.x[3], 4), (c.x[4], 4), (0, 0), (0, 0)],
    |c| {
        let (a, b, link) = (c.x[0], c.x[1], c.w(2));
        let (x, y) = (c.x[3], c.x[4]);
        let (wa, wb) = (r8(a + 0xe) as u32, r8(b + 0xe) as u32);
        let narrow = wa.min(wb);
        let scale = f32::from_bits(WIDTH_SCALE);
        let dx = ((link & 0xf) as i32 - 7).wrapping_mul(narrow as i32) as f32;
        w32f(x, fma(dx, scale, rf32(x)));
        let narrow = (r8(a + 0xe) as u32).min(r8(b + 0xe) as u32);
        let dy = ((link >> 4 & 0xf) as i32 - 7).wrapping_mul(narrow as i32) as f32;
        w32f(y, fma(dy, scale, rf32(y)));
    }
);

// CPathFind::TakeWidthIntoAccountForWandering(node, u16 link) -> CVector in x8
change_at!(G_3d20d4, G_3d20d4_orig, |c: &Cpu| [(c.x[8], 16), (0, 0), (0, 0), (0, 0)], |c| {
    let (node, out) = (c.x[0], c.x[8]);
    let (fx, fy) = width_offsets(c.w(1) & 0xffff, r8(node + 0xe) as u32);
    let scale = f32::from_bits(WIDTH_SCALE);
    w32f(out, fma(scale, fx, ri16(node + 4) as f32 * 0.125));
    w32f(out + 4, fma(scale, fy, ri16(node + 6) as f32 * 0.125));
    w32f(out + 8, ri16(node + 8) as f32 * 0.125);
    w32f(out + 0xc, 1.0);
});

// CPathFind::GetNodesToCheck(CVector *pos, uchar, float radius, CRect *out): the grid cells around pos (40 units each, 100 x 100)
change_at!(G_3cf754, G_3cf754_orig, |c: &Cpu| [(c.x[3], 16), (0, 0), (0, 0), (0, 0)], |c| {
    let (pos, r, out) = (c.x[1], c.s(0), c.x[3]);
    let (x, y) = (rf32(pos), rf32(pos + 4));
    let cell = |v: f32| ((v / 40.0) + 50.0) as i32;
    let (min_x, max_y, max_x, min_y) = (cell(x - r), cell(y + r), cell(x + r), cell(y - r));
    w32f(out, min_x.max(0) as f32);
    w32f(out + 4, max_y.min(99) as f32);
    w32f(out + 8, max_x.min(99) as f32);
    w32f(out + 12, min_y.max(0) as f32);
});

// CPathFind::RemoveBadStartNode(CVector *pos, CPathNode **nodes, short *count): drop the first node if it lies behind
extern "C" {
    fn G_3ce4d0_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_3ce4d0(c: *mut Cpu) {
    let (nodes, count) = ((*c).x[2], (*c).x[3]);
    let len = (ri16(count).max(0) as usize * 8).min(512);
    verify::port_regions(c, G_3ce4d0_orig, Ret::None, &[(count, 2), (nodes, len), (0, 0), (0, 0)], |c| unsafe {
        remove_bad_start_node(c.x[1], c.x[2], c.x[3]);
    });
}
