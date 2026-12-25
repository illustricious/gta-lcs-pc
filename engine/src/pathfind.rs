//! CPathFind (the functions path.rs does not have yet), rewritten from libGame.so 2.4.379 (behaviour unchanged).
//! Not ported: PreparePathDataForType (very large) and Write (needs a chunk writer).
//!
//! CPathFind: +0 CPathNode array, +8 12-byte bridge records, +0x10 u16 link table, +0x18 u8 link lengths, +0x28 number of
//! nodes, +0x2c number of car nodes (cars come first), +0x30 ped nodes, +0x34 u16 map objects, +0x3c bridge records,
//! +0x44 flood fill group counts, +0x46 512 list heads (node sized, indices 0..0x1ff), +0x2848 grid of 100 x 100 cells of
//! 24 bytes: two u16 index lists (cars, peds) at +0 and their counts at +0x10.
//! CPathNode (0x14): +0 i16 previous and +2 i16 next in a search list, +4/+6/+8 i16 position in 1/8 units, +0xa i16
//! distance (0x7ffe unvisited), +0xc i16 first link, +0xe u8 width, +0xf u8 flood fill group, +0x10 u16 flags (bits 0-3
//! link count, 5 switched off, 6 between levels, 8 crossing kind, 10 excluded from a search).

use crate::cpu::Cpu;
use crate::guest::{call, call_f, fma, sqrt};
use crate::mem::*;
use crate::verify::Ret;

const NODE: u64 = 0x14;
const GOT_PATHS: u64 = 0x7f9338; // CPathFind **gpThePaths
const GOT_MAP_OBJECTS: u64 = 0x7fb100;
const GOT_TEMP_EXTERNAL: u64 = 0x7fb0f8; // NumTempExternalNodes
const GOT_INFO_CARS: u64 = 0x7f99a8;
const GOT_INFO_PEDS: u64 = 0x7f99b0;
const GOT_DETACHED_CARS: u64 = 0x7fb108;
const GOT_DETACHED_PEDS: u64 = 0x7fb110;
const GOT_EXTERNAL_NODES: u64 = 0x7fb118;
const GOT_NUM_DETACHED_CARS: u64 = 0x7fb120;
const GOT_NUM_DETACHED_PEDS: u64 = 0x7fb128;
const GOT_FRAME: u64 = 0x7f96c0;
const GOT_CAMERA: u64 = 0x7f9190;
const TEMP_NODES: u64 = 0x87d398; // nodes touched by the running search
const DUMMY_RESULT: u64 = 0x89050c;
const DUMMY_RESULT2: u64 = 0x89050e;
const NODE_LIST: u64 = 0x890510;
const CAR_LAST_FRAME: u64 = 0x8146b8;
const CAR_CANDIDATES: u64 = 0x890128;
const CAR_COUNT: u64 = 0x89031c;
const CAR_CURSOR: u64 = 0x890320;
const PED_CANDIDATES: u64 = 0x890324;
const PED_COUNT: u64 = 0x890504;
const PED_CURSOR: u64 = 0x890508;

const NEW_ARRAY: u64 = 0x2e1d20;
const NEW: u64 = 0x2e1c9c;
const DELETE_ARRAY: u64 = 0x2e1e24;
const RANDOM: u64 = 0x2e0ae8;
const SINF: u64 = 0x7c92a0;
const COSF: u64 = 0x7c92c0;
const ATAN2F: u64 = 0x7c9280;
const MATRIX_TIMES_VECTOR: u64 = 0x3a5d20;
const LINE_OF_SIGHT_CLEAR: u64 = 0x373668;
const GROUND_Z: u64 = 0x37ba70;
const SPHERE_VISIBLE: u64 = 0x32e4c4;
const SPHERE_VISIBLE_MATRIX: u64 = 0x32e54c;
const POPULATION_RADIUS: u64 = 0x462450;
const SWAP_CONNECTIONS: u64 = 0x3cb768;
const PREPARE_FOR_TYPE: u64 = 0x3cbd6c;

#[inline]
pub(crate) unsafe fn coord(node: u64, at: u64) -> f32 {
    ri16(node + at) as f32 * 0.125
}

/// fneg + fcsel on "mi": only an ordered negative value is negated.
#[inline]
fn abs_mi(v: f32) -> f32 {
    if v < 0.0 { -v } else { v }
}

#[inline]
unsafe fn flags(node: u64) -> u16 {
    r16(node + 0x10)
}

pub(crate) unsafe fn paths() -> u64 {
    r64(got(GOT_PATHS))
}

/// A list index (>= 0) as a node address: below 0x200 one of the list heads, above it a node.
unsafe fn from_index(g: u64, n: i64) -> u64 {
    if n <= 0x1ff {
        g.wrapping_add((n * 0x14 + 0x46) as u64)
    } else {
        r64(g).wrapping_add((n - 0x200) as u64 * NODE)
    }
}

unsafe fn to_index(g: u64, p: u64) -> u16 {
    let lo = g.wrapping_add(0x46);
    let hi = g.wrapping_add(0x2846);
    if lo <= p && p < hi {
        ((p.wrapping_sub(lo) >> 2) as u32).wrapping_mul(0xcccc_cccd) as u16
    } else {
        ((p as u32).wrapping_sub(r32(g)) >> 2).wrapping_mul(0xffff_cccd).wrapping_add(0x200) as u16
    }
}

unsafe fn index_or_none(g: u64, p: u64) -> u16 {
    if p == 0 { 0xffff } else { to_index(g, p) }
}

unsafe fn add_node(this: u64, node: u64, dist: i32) {
    let head = this + (dist as u32 & 0x1ff) as u64 * NODE + 0x46;
    let g = paths();
    let next = ri16(head + 2) as i64;
    let v = if next < 0 { 0xffff } else { index_or_none(g, from_index(g, next)) };
    w16(node + 2, v);
    w16(node, to_index(paths(), head));
    let next = ri16(head + 2) as i64;
    if next >= 0 {
        let g = paths();
        let q = from_index(g, next);
        if q != 0 {
            w16(q, index_or_none(g, node));
        }
    }
    let v = if node == 0 { 0xffff } else { to_index(paths(), node) };
    w16(head + 2, v);
    w16(node + 0xa, dist as u16);
}

unsafe fn remove_node(node: u64) {
    let prev = ri16(node) as i64;
    let p = if prev < 0 { 0 } else { from_index(paths(), prev) };
    let next = ri16(node + 2) as i64;
    let v = if next < 0 {
        0xffff
    } else {
        let g = paths();
        index_or_none(g, from_index(g, next))
    };
    w16(p.wrapping_add(2), v);
    let next = ri16(node + 2) as i64;
    if next < 0 {
        return;
    }
    let g = paths();
    let q = from_index(g, next);
    if q == 0 {
        return;
    }
    let prev = ri16(node) as i64;
    let v = if prev < 0 { 0xffff } else { index_or_none(g, from_index(g, prev)) };
    w16(q, v);
}

/// The grid cells that a circle of radius r around (x, y) touches, as floats: min x, max y, max x, min y.
fn grid_rect(x: f32, y: f32, r: f32) -> (f32, f32, f32, f32) {
    let cell = |v: f32| ((v / 40.0) + 50.0) as i32;
    let min_y = cell(y - r).max(0);
    let max_x = cell(x + r).min(99);
    let max_y = cell(y + r).min(99);
    let min_x = cell(x - r).max(0);
    (min_x as f32, max_y as f32, max_x as f32, min_y as f32)
}

/// Visit the cells of `rect` row by row; `f` gets the address of a cell and returns true to stop.
unsafe fn for_cells(this: u64, rect: (f32, f32, f32, f32), mut f: impl FnMut(u64) -> bool) {
    let (min_x, max_y, max_x, min_y) = rect;
    if !(max_y >= min_y) {
        return;
    }
    let first_x = min_x as i32;
    let min_x = first_x as f32;
    let mut y = min_y as i32;
    loop {
        if max_x >= min_x {
            let mut x = first_x;
            loop {
                let cell = this.wrapping_add((x as i64 * 0x960 + y as i64 * 0x18) as u64);
                if f(cell) {
                    return;
                }
                x = x.wrapping_add(1);
                if !(max_x >= x as f32) {
                    break;
                }
            }
        }
        y = y.wrapping_add(1);
        if !(max_y >= y as f32) {
            break;
        }
    }
}

#[inline]
unsafe fn cell_list(cell: u64, ty: u32) -> (u64, u64) {
    let ty = (ty & 0xff) as u64;
    (r64(cell + ty * 8 + 0x2848), cell + ty * 2 + 0x2858)
}

/// Which nodes a search accepts.
#[derive(Clone, Copy)]
struct Filter {
    skip_off: bool,
    skip_level: bool,
    skip_marked: bool,
    crossing: bool,
}

impl Filter {
    fn from_bits(a: u32, b: u32, c: u32, d: u32) -> Filter {
        Filter { skip_off: a & 1 != 0, skip_level: b & 1 != 0, skip_marked: c & 1 != 0, crossing: d & 1 != 0 }
    }
    unsafe fn accepts(&self, nodes_of: u64, idx: u16) -> bool {
        let node = || unsafe { r64(nodes_of) + idx as u64 * NODE };
        if self.skip_off && flags(node()) & 0x20 != 0 {
            return false;
        }
        if self.skip_level && flags(node()) & 0x40 != 0 {
            return false;
        }
        let f = flags(node());
        if self.skip_marked && f & 0x400 != 0 {
            return false;
        }
        (f & 0x100 != 0) == self.crossing
    }
}

// ---------------------------------------------------------------- node searches

/// CPathFind::FindNodeClosestToCoors: distance is |dx| + |dy| + 3 |dz|, compared with the square of the radius.
unsafe fn find_closest(this: u64, pos: u64, ty: u32, max: f32, filter: Filter) -> i32 {
    let mut found: i32 = -1;
    if max > 100.0 {
        let r = find_closest(this, pos, ty, 100.0, filter);
        if (r as u32) < 0x25b2 {
            return r;
        }
        found = r;
    }
    let (x, y) = (rf32(pos), rf32(pos + 4));
    let mut best = max * max;
    for_cells(this, grid_rect(x, y, max), |cell| unsafe {
        let (list, count_at) = cell_list(cell, ty);
        if list == 0 {
            return false;
        }
        let count = r16(count_at) as u64;
        for i in 0..count {
            let idx = r16(list + 2 * i);
            if !filter.accepts(this, idx) {
                continue;
            }
            let node = r64(this) + idx as u64 * NODE;
            let z = rf32(pos + 8);
            let dx = coord(node, 4) - x;
            let dy = coord(node, 6) - y;
            let dz = coord(node, 8) - z;
            let d = fma(abs_mi(dz), 3.0, abs_mi(dx) + abs_mi(dy));
            if !(d < best) {
                continue;
            }
            if d < f32::from_bits(0x3c23_d70b) && (found as u32) < 0x25b2 {
                found = idx as i32;
                return true;
            }
            best = d;
            found = idx as i32;
        }
        false
    });
    found
}

// FindNodeClosestToCoors (a port test of a caller replaces it with a recorder)
#[no_mangle]
pub unsafe extern "C" fn G_3cddc8(c: *mut Cpu) {
    if porttest_faked(0x3cddc8, c) != 0 {
        return;
    }
    find_node_checked(c);
}
change!(find_node_checked, G_3cddc8_orig, W0, |a| [], |c| {
    let filter = Filter::from_bits(c.w(3), c.w(4), c.w(5), c.w(6));
    let r = find_closest(c.x[0], c.x[1], c.w(2), c.s(0), filter);
    c.set_w(0, r as u32);
});

/// Forget which nodes were already returned (bit 10) for the car (0) or ped (1) range.
unsafe fn unmark(this: u64, ty: u32) {
    let (start, end) = match ty & 0xff {
        0 => (0, ri32(this + 0x2c)),
        1 => (ri32(this + 0x2c), ri32(this + 0x28)),
        _ => return,
    };
    let mut i = start as i64;
    while i < end as i64 {
        let at = r64(this).wrapping_add((i * 0x14 + 0x10) as u64);
        w16(at, r16(at) & !0x400);
        i += 1;
    }
}

// FindNthNodeClosestToCoors(CVector, type, radius, bool, bool, int n, bool)
effect!(G_3cf7dc, |c, a| {
    let (this, pos, ty, r) = (a.x[0], a.x[1], a.w(2), a.s(0));
    let filter = Filter::from_bits(a.w(3), a.w(4), 1, a.w(6));
    let n = a.w(5) as i32;
    unmark(this, ty);
    let mut left = n.wrapping_add(1);
    if n >= 1 {
        loop {
            let i = find_closest(this, pos, ty, r, filter);
            if i < 0 {
                (*c).set_w(0, u32::MAX);
                return;
            }
            let at = r64(this) + i as u32 as u64 * NODE + 0x10;
            w16(at, r16(at) | 0x400);
            left -= 1;
            if left <= 1 {
                break;
            }
        }
    }
    let i = find_closest(this, pos, ty, r, filter);
    (*c).set_w(0, i as u32);
});

// RecordNodesClosestToCoors(CVector, type, int n, CPathNode **out, radius, bool, bool, bool)
effect!(G_3cf950, |c, a| {
    let (this, pos, ty, r) = (a.x[0], a.x[1], a.w(2), a.s(0));
    let filter = Filter::from_bits(a.w(5), a.w(6), 1, a.w(7));
    let n = a.w(3) as i32;
    let mut out = a.x[4];
    unmark(this, ty);
    if n >= 1 {
        let mut left = n as i64 + 1;
        loop {
            let i = find_closest(this, pos, ty, r, filter);
            if i < 0 {
                break;
            }
            let at = r64(this) + i as u32 as u64 * NODE + 0x10;
            w16(at, r16(at) | 0x400);
            left -= 1;
            w64(out, r64(this) + i as u32 as u64 * NODE);
            out += 8;
            if left <= 1 {
                break;
            }
        }
    }
});

/// The shared body of RecordNodeIndexesInCircle and RecordNodesInCircle: walk the cells, keep what `keep` accepts
/// (it stores the result at the given position) until `max` are stored.
unsafe fn record_in_circle(
    this: u64,
    x: f32,
    y: f32,
    r: f32,
    ty: u32,
    max: i32,
    filter: Filter,
    mut keep: impl FnMut(u16, i32) -> bool,
) -> i32 {
    let mut n = 0i32;
    let mut full = false;
    for_cells(this, grid_rect(x, y, r), |cell| unsafe {
        let (list, count_at) = cell_list(cell, ty);
        if list == 0 {
            return false;
        }
        let mut count = r16(count_at);
        if count == 0 {
            return false;
        }
        let mut i = 0u64;
        loop {
            let ty = (ty & 0xff) as u64;
            let list = r64(cell + ty * 8 + 0x2848);
            let idx = r16(list + 2 * i);
            if filter.accepts(this, idx) {
                if keep(idx, n) {
                    n = n.wrapping_add(1);
                }
                if n == max {
                    full = true;
                    return true;
                }
                count = r16(count_at);
            }
            i += 1;
            if i >= count as u64 {
                break;
            }
        }
        false
    });
    if full { max } else { n }
}

unsafe fn record_indexes(this: u64, pos: u64, r: f32, ty: u32, max: i32, out: u64, filter: Filter) -> i32 {
    let (x, y) = (rf32(pos), rf32(pos + 4));
    record_in_circle(this, x, y, r, ty, max, filter, |idx, n| unsafe {
        let node = r64(this) + idx as u64 * NODE;
        if !(abs_mi(rf32(pos) - coord(node, 4)) < r) {
            return false;
        }
        if !(abs_mi(rf32(pos + 4) - coord(node, 6)) < r) {
            return false;
        }
        w16(out.wrapping_add((n as i64 * 2) as u64), idx);
        true
    })
}

fn list_bytes(max: u32, size: usize) -> usize {
    if max as i32 >= 1 && max <= 4096 { max as usize * size } else { size }
}

// RecordNodeIndexesInCircle(CVector const&, radius, type, max, u16 *out, bool, bool, bool, bool)
change!(G_3cee48, G_3cee48_orig, W0, |a| [(a.x[4], list_bytes(a.w(3), 2))], |c| {
    let filter = Filter::from_bits(c.w(5), c.w(6), c.w(7), r8(c.x[31]) as u32);
    let n = record_indexes(c.x[0], c.x[1], c.s(0), c.w(2), c.w(3) as i32, c.x[4], filter);
    c.set_w(0, n as u32);
});

// RecordNodesInCircle(CVector const&, radius, type, max, CPathNode **out, bool, bool, bool, bool)
change!(G_3cfaa8, G_3cfaa8_orig, W0, |a| [(a.x[4], list_bytes(a.w(3), 8))], |c| {
    let filter = Filter::from_bits(c.w(5), c.w(6), c.w(7), r8(c.x[31]) as u32);
    let (this, pos, r, out) = (c.x[0], c.x[1], c.s(0), c.x[4]);
    let (x, y) = (rf32(pos), rf32(pos + 4));
    let r2 = r * r;
    let n = record_in_circle(this, x, y, r, c.w(2), c.w(3) as i32, filter, |idx, n| unsafe {
        let node = r64(this) + idx as u64 * NODE;
        let dy = rf32(pos + 4) - coord(node, 6);
        let dx = rf32(pos) - coord(node, 4);
        let dz = rf32(pos + 8) - coord(node, 8);
        let d = fma(dz, dz, fma(dx, dx, dy * dy));
        if !(d < r2) {
            return false;
        }
        w64(out.wrapping_add((n as i64 * 8) as u64), node);
        true
    });
    c.set_w(0, n as u32);
});

// FindNodeClosestToCoorsFavourDirection(CVector, type, float dir_x, float dir_y)
change!(G_3cfd78, G_3cfd78_orig, W0, |a| [], |c| {
    let (this, pos, ty) = (c.x[0], c.x[1], c.w(2));
    let (dir_x, dir_y) = (c.s(0), c.s(1));
    let (x, y) = (rf32(pos), rf32(pos + 4));
    let mut radius = 100.0f32;
    let mut best = 10000.0f32;
    let mut found: i32 = -1;
    for _pass in 0..2 {
        let rect = grid_rect(x, y, radius);
        if rect.1 >= rect.3 {
            found = -1;
            for_cells(this, rect, |cell| unsafe {
                let (list, count_at) = cell_list(cell, ty);
                if list == 0 {
                    return false;
                }
                let count = r16(count_at) as u64;
                if count == 0 {
                    return false;
                }
                let nodes = r64(this);
                let z = rf32(pos + 8);
                for i in 0..count {
                    let idx = r16(list + 2 * i);
                    let node = nodes + idx as u64 * NODE;
                    let dx = coord(node, 4) - x;
                    let dy = coord(node, 6) - y;
                    let dz = coord(node, 8) - z;
                    let d = fma(abs_mi(dz), 3.0, abs_mi(dx) + abs_mi(dy));
                    if !(d < best) {
                        continue;
                    }
                    let len = sqrt(fma(dx, dx, dy * dy));
                    let (nx, ny) = if len == 0.0 { (1.0, dy) } else { (dx / len, dy / len) };
                    let dot = fma(nx, dir_x, ny * dir_y) + -1.0;
                    let score = fma(dot, -20.0, d);
                    if score < best {
                        best = score;
                        found = idx as i32;
                    }
                }
                false
            });
            if found != -1 {
                break;
            }
        }
        radius = f32::from_bits(0x47c3_4f80);
    }
    c.set_w(0, found as u32);
});

/// The heading of (dx, dy) in half turns as the node orientation functions compute it: atan2(-x, y) * 180 / pi.
unsafe fn heading(c: *mut Cpu, dx: f32, dy: f32) -> f32 {
    let len2 = fma(dx, dx, dy * dy) + 0.0;
    let (mut x, mut y) = (1.0f32, dy);
    if !(len2 <= 0.0) {
        let inv = 1.0 / sqrt(len2);
        x = dx * inv;
        y = dy * inv;
    }
    let mut angle = 0.0f32;
    if x != 0.0 || !(y == 0.0) {
        angle = call_f(c, ATAN2F, &[], &[-x, y]).1 * 180.0;
    }
    angle / f32::from_bits(0x4049_0fdb)
}

// FindNodePairClosestToCoors(CVector, type, int *a, int *b, float *heading, min_length, radius, bool, bool, bool)
change!(G_3d002c, G_3d002c_orig, None, |a| [(a.x[3], 4), (a.x[4], 4), (a.x[5], 4)], |c| {
    let (this, pos, ty) = (c.x[0], c.x[1], c.w(2));
    let (out_a, out_b, out_angle) = (c.x[3], c.x[4], c.x[5]);
    let (min_len, radius) = (c.s(0), c.s(1));
    let (skip_off, skip_level) = (c.w(6) & 1 != 0, c.w(7) & 1 != 0);
    let crossing = r8(c.x[31]) & 1 != 0;
    let (x, y) = (rf32(pos), rf32(pos + 4));
    let mut best = f32::from_bits(0x4cbe_bc20);
    let (mut first, mut second) = (0u32, 0u32);
    for_cells(this, grid_rect(x, y, radius), |cell| unsafe {
        let (list, count_at) = cell_list(cell, ty);
        if list == 0 {
            return false;
        }
        let count = r16(count_at) as u64;
        for i in 0..count {
            let idx = r16(list + 2 * i);
            if skip_off && flags(r64(this) + idx as u64 * NODE) & 0x20 != 0 {
                continue;
            }
            let nodes = r64(this);
            let node = nodes + idx as u64 * NODE;
            let f = flags(node);
            if skip_level && f & 0x40 != 0 {
                continue;
            }
            if (f & 0x100 != 0) != crossing {
                continue;
            }
            let (px, py, pz) = (coord(node, 4), coord(node, 6), coord(node, 8));
            let dz = pz - rf32(pos + 8);
            let d = fma(abs_mi(dz), 3.0, abs_mi(px - x) + abs_mi(py - y));
            if !(d < best) || f & 0xf == 0 {
                continue;
            }
            let link = r64(this + 0x10).wrapping_add((ri16(node + 0xc) as i64 * 2) as u64);
            for k in 0..(f & 0xf) as u64 {
                let nb = (r16(link + 2 * k) & 0x3fff) as u64;
                let other = nodes + nb * NODE;
                if skip_off && flags(other) & 0x20 != 0 {
                    continue;
                }
                if skip_level && flags(other) & 0x40 != 0 {
                    continue;
                }
                let ey = py - coord(other, 6);
                let ex = px - coord(other, 4);
                let ez = pz - coord(other, 8);
                let len = sqrt(fma(ez, ez, fma(ex, ex, ey * ey)));
                if !(len > min_len) {
                    continue;
                }
                best = d;
                second = nb as u32;
                first = idx as u32;
            }
        }
        false
    });
    let angle = if !(best < radius * radius) {
        w32(out_a, u32::MAX);
        w32(out_b, u32::MAX);
        0.0
    } else {
        w32(out_a, first);
        w32(out_b, second);
        let nodes = r64(this);
        let p = nodes + first as u64 * NODE;
        let q = nodes + second as u64 * NODE;
        heading(c, coord(p, 4) - coord(q, 4), coord(p, 6) - coord(q, 6))
    };
    w32f(out_angle, angle);
});

// FindNodeOrientationForCarPlacement(node)
change!(G_3d04a4, G_3d04a4_orig, S0, |a| [], |c| {
    let this = c.x[0];
    let nodes = r64(this);
    let node = nodes + c.w(1) as u64 * NODE;
    let mut angle = 0.0f32;
    if flags(node) & 0xf != 0 {
        let link = r64(this + 0x10).wrapping_add((ri16(node + 0xc) as i64 * 2) as u64);
        let other = nodes + (r16(link) & 0x3fff) as u64 * NODE;
        angle = heading(c, coord(other, 4) - coord(node, 4), coord(other, 6) - coord(node, 6));
    }
    c.set_s(0, angle);
});

// FindNodeOrientationForCarPlacementFacingDestination(node, x, y, bool towards)
change!(G_3d05a8, G_3d05a8_orig, S0, |a| [], |c| {
    let (this, towards) = (c.x[0], c.w(2) & 1 != 0);
    let nodes = r64(this);
    let node = nodes + c.w(1) as u64 * NODE;
    let (ny, nx) = (coord(node, 6), coord(node, 4));
    let (mut dy, dx) = (c.s(1) - ny, c.s(0) - nx);
    let len2 = fma(dx, dx, dy * dy) + 0.0;
    let mut ux = 1.0f32;
    if !(len2 <= 0.0) {
        let inv = 1.0 / sqrt(len2);
        ux = dx * inv;
        dy = dy * inv;
    }
    let mut angle = 0.0f32;
    let count = flags(node) & 0xf;
    if count != 0 {
        let link = r64(this + 0x10).wrapping_add((ri16(node + 0xc) as i64 * 2) as u64);
        let mut limit: i32 = if towards { -2 } else { 2 };
        let mut chosen = (r16(link) & 0x3fff) as u64;
        for k in 0..count as u64 {
            let nb = (r16(link + 2 * k) & 0x3fff) as u64;
            let other = nodes + nb * NODE;
            let mut ey = coord(other, 6) - ny;
            let ex = coord(other, 4) - nx;
            let l2 = fma(ex, ex, ey * ey) + 0.0;
            let mut vx = 1.0f32;
            if !(l2 <= 0.0) {
                let inv = 1.0 / sqrt(l2);
                vx = ex * inv;
                ey = ey * inv;
            }
            let dot = fma(ux, vx, dy * ey);
            let bound = limit as f32;
            if if towards { dot > bound } else { dot < bound } {
                limit = dot as i32;
                chosen = nb;
            }
        }
        let other = nodes + chosen * NODE;
        angle = heading(c, coord(other, 4) - nx, coord(other, 6) - ny);
    }
    c.set_s(0, angle);
});

// FindNodeCoorsForScript(int) -> CVector: beside the node, away from the road it belongs to
change!(G_3d1f9c, G_3d1f9c_orig, None, |a| [(a.x[8], 16)], |c| {
    let (this, i, out) = (c.x[0], c.w(1) as i32, c.x[8]);
    let (mut x, mut y, mut z) = (0.0f32, 0.0f32, 0.0f32);
    if i >= 0 && ri32(this + 0x28) >= i {
        let nodes = r64(this);
        let node = nodes + i as u64 * NODE;
        x = coord(node, 4);
        y = coord(node, 6);
        z = coord(node, 8);
        let width = r8(node + 0xe) as u32;
        if width != 0 && flags(node) & 0xf != 0 {
            let link = r64(this + 0x10).wrapping_add((ri16(node + 0xc) as i64 * 2) as u64);
            let other = nodes + (r16(link) & 0x3fff) as u64 * NODE;
            let mut ey = coord(other, 6) - y;
            let ex = coord(other, 4) - x;
            let len2 = fma(ex, ex, ey * ey);
            let mut side = 1.0f32;
            if !(len2 <= 0.0) {
                let inv = 1.0 / sqrt(len2);
                side = ex * inv;
                ey = ey * inv;
                if side < 0.0 {
                    side = -side;
                    ey = -ey;
                }
            }
            let off = width as f32 * 0.0625 + 2.5;
            x = x - off * ey;
            y = y + side * off;
            z = z + 0.0 * off;
        }
    }
    w32f(out, x);
    w32f(out + 4, y);
    w32f(out + 8, z);
    w32f(out + 0xc, 1.0);
});

// ---------------------------------------------------------------- lists and path search

// AddNodeToList(node, distance), RemoveNodeFromList(node)
unsafe fn add_regions(c: &Cpu) -> [(u64, usize); 3] {
    let head = c.x[0] + (c.w(2) & 0x1ff) as u64 * NODE + 0x46;
    let next = ri16(head + 2) as i64;
    let q = if next < 0 { 0 } else { from_index(paths(), next) };
    [(c.x[1], 0xc), (head, 4), (q, 2)]
}
extern "C" {
    fn G_3ce0f8_orig(c: *mut Cpu);
    fn G_3ce304_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_3ce0f8(c: *mut Cpu) {
    let regions = add_regions(&*c);
    crate::verify::port_regions(c, G_3ce0f8_orig, Ret::None, &regions, |c| unsafe {
        add_node(c.x[0], c.x[1], c.w(2) as i32);
    });
}
#[no_mangle]
pub unsafe extern "C" fn G_3ce304(c: *mut Cpu) {
    let node = (*c).x[1];
    let g = paths();
    let at = |n: i64| if n < 0 { 0 } else { unsafe { from_index(g, n) } };
    let p = at(ri16(node) as i64);
    let q = at(ri16(node + 2) as i64);
    let regions = [(if p == 0 { 0 } else { p + 2 }, 2), (q, 2)];
    crate::verify::port_regions(c, G_3ce304_orig, Ret::None, &regions, |c| unsafe { remove_node(c.x[1]) });
}

/// CPathFind::DoPathSearch: a bucket queue (512 buckets by distance) run from the target until the start is reached,
/// then the path is read back from the start.
pub(crate) unsafe fn path_search(
    this: u64,
    ty: u32,
    start_pos: u64,
    mut start: i32,
    target_pos: u64,
    list: u64,
    count: u64,
    max: i16,
    dist_out: u64,
    radius: f32,
    mut target: i32,
) {
    let plain = Filter { skip_off: false, skip_level: false, skip_marked: false, crossing: false };
    let fail = || unsafe {
        w16(count, 0);
        if dist_out != 0 {
            w32f(dist_out, 100000.0);
        }
    };
    if target < 0 {
        target = find_closest(this, target_pos, ty, radius, plain);
        if target < 0 {
            return fail();
        }
    }
    if start < 0 {
        start = find_closest(this, start_pos, ty, radius, plain);
        if start < 0 {
            return fail();
        }
    }
    if start == target {
        w16(count, 0);
        if dist_out != 0 {
            w32f(dist_out, 0.0);
        }
        return;
    }
    let target_off = target as u32 as u64 * NODE;
    let start_off = start as u32 as u64 * NODE;
    let nodes = r64(this);
    if r8(nodes + target_off + 0xf) != r8(nodes + start_off + 0xf) {
        return fail();
    }
    for k in 0..0x200u64 {
        w16(this + 0x48 + k * NODE, 0xffff);
    }
    add_node(this, r64(this) + target_off, 0);
    let temp = G + TEMP_NODES;
    w64(temp, r64(this) + target_off);
    let mut touched: i32 = 1;
    let mut bucket = 0u64;
    loop {
        let mut head = ri16(this + bucket * NODE + 0x48);
        while head < 0 {
            bucket = (bucket + 1) & 0x1ff;
            head = ri16(this + bucket * NODE + 0x48);
        }
        let mut node = from_index(paths(), head as i64);
        let mut reached = false;
        while node != 0 {
            let mut f = flags(node);
            let is_start = node == r64(this) + start_off;
            if f & 0xf != 0 {
                let mut j: i16 = 0;
                loop {
                    let nodes = r64(this);
                    let i = ri16(node + 0xc) as i64 + j as i64;
                    let nb = (r16(r64(this + 0x10).wrapping_add((i * 2) as u64)) & 0x3fff) as u64;
                    let other = nodes + nb * NODE;
                    let cost = r8(r64(this + 0x18).wrapping_add(i as u64)) as i32 + ri16(node + 0xa) as i32;
                    let old = ri16(other + 0xa) as i32;
                    if cost < old {
                        if old as u16 != 0x7ffe {
                            remove_node(other);
                        }
                        let other = r64(this) + nb * NODE;
                        if r16(other + 0xa) == 0x7ffe {
                            w64(temp.wrapping_add((touched as i64 * 8) as u64), other);
                            touched = touched.wrapping_add(1);
                        }
                        add_node(this, other, cost);
                        f = flags(node);
                    }
                    j = j.wrapping_add(1);
                    if j as i32 >= (f & 0xf) as i32 {
                        break;
                    }
                }
            }
            reached |= is_start;
            remove_node(node);
            let next = ri16(node + 2) as i64;
            if next < 0 {
                break;
            }
            node = from_index(paths(), next);
        }
        if reached {
            break;
        }
        bucket = (bucket + 1) & 0x1ff;
    }

    let mut cur = r64(this) + start_off;
    w16(count, 0);
    let mut n = 0u16;
    if dist_out != 0 {
        w32f(dist_out, ri16(r64(this) + start_off + 0xa) as f32);
        n = r16(count);
    }
    w16(count, n.wrapping_add(1));
    w64(list.wrapping_add((n as i16 as i64 * 8) as u64), cur);
    if ri16(count) < max {
        loop {
            let nodes = r64(this);
            if cur == nodes + target_off {
                break;
            }
            if flags(cur) & 0xf != 0 {
                let mut j: i16 = 0;
                loop {
                    let nodes = r64(this);
                    let i = ri16(cur + 0xc) as i64 + j as i64;
                    let nb = (r16(r64(this + 0x10).wrapping_add((i * 2) as u64)) & 0x3fff) as u64;
                    let len = r8(r64(this + 0x18).wrapping_add(i as u64)) as i32;
                    let other = nodes + nb * NODE;
                    if ri16(cur + 0xa) as i32 - len == ri16(other + 0xa) as i32 {
                        let at = ri16(count) as i64;
                        cur = other;
                        w16(count, (at + 1) as u16);
                        w64(list.wrapping_add((at * 8) as u64), cur);
                        j = 0x7167;
                    } else {
                        j = j.wrapping_add(1);
                    }
                    if j as i32 >= (flags(cur) & 0xf) as i32 {
                        break;
                    }
                }
            }
            if ri16(count) >= max {
                break;
            }
        }
    }
    let mut i = 0i64;
    while i < touched as i64 {
        w16(r64(temp + i as u64 * 8) + 0xa, 0x7ffe);
        i += 1;
    }
}

// DoPathSearch(type, CVector start, int, CVector target, CPathNode **, short *, short, CVehicle *, float *, float, int)
effect!(G_3cd8d8, |c, a| {
    let dist_out = r64(a.x[31] + 8);
    let target = r32(a.x[31] + 0x10) as i32;
    path_search(a.x[0], a.w(1), a.x[2], a.w(3) as i32, a.x[4], a.x[5], a.x[6], a.w(7) as i16, dist_out, a.s(0), target);
});

// TestCoorsCloseness(CVector a, type, CVector b): is the road distance from b to a short?
effect!(G_3cf644, |c, a| {
    let (this, pos_a, ty, pos_b) = (a.x[0], a.x[1], a.w(2), a.x[3]);
    let mut dist = 0.0f32;
    let dist_at = core::ptr::addr_of_mut!(dist) as u64;
    let limit;
    if ty & 0xff != 0 {
        path_search(this, ty, pos_b, -1, pos_a, 0, G + DUMMY_RESULT2, 0, dist_at, 50.0, -1);
        limit = 100.0;
    } else {
        path_search(this, 0, pos_b, -1, pos_a, G + NODE_LIST, G + DUMMY_RESULT, 0x20, dist_at, 170.0, -1);
        limit = 180.0;
    }
    (*c).set_w(0, (core::ptr::read_volatile(dist_at as *const f32) < limit) as u32);
});

// ---------------------------------------------------------------- wandering and spawning

/// Scratch memory on the guest stack: `n` bytes starting at the new stack pointer.
pub(crate) unsafe fn push(c: *mut Cpu, n: u64) -> (u64, u64) {
    let old = (*c).x[31];
    let new = (old - n) & !0xf;
    (*c).x[31] = new;
    core::ptr::write_bytes(new as *mut u8, 0, n as usize);
    (new, old)
}

// FindNextNodeWandering(type, CVector pos, CPathNode **last, CPathNode **next, u8 direction, u8 *next_direction)
effect!(G_3ce578, |c, a| {
    let (this, ty, pos, last) = (a.x[0], a.w(1), a.x[2], a.x[3]);
    let (out, dir, out_dir) = (a.x[4], a.w(5) & 0xff, a.x[6]);
    let mut node = 0u64;
    let mut near = false;
    if last != 0 {
        node = r64(last);
        if node != 0 {
            let dy = rf32(pos + 4) - coord(node, 6);
            let dx = rf32(pos) - coord(node, 4);
            let dz = rf32(pos + 8) - coord(node, 8);
            near = !(fma(dz, dz, fma(dx, dx, dy * dy)) > 49.0);
        }
    }
    if !near {
        let plain = Filter { skip_off: false, skip_level: false, skip_marked: false, crossing: false };
        let i = find_closest(this, pos, ty, 100.0, plain);
        if i == -1 {
            w8(out_dir, 0);
            w64(out, 0);
            return;
        }
        node = r64(this).wrapping_add((i as i64 * 0x14) as u64);
    }
    let angle = dir as f32 * f32::from_bits(0x3f49_0fdb);
    let sin = call_f(c, SINF, &[], &[angle]).1;
    let cos = call_f(c, COSF, &[], &[angle]).1;
    w64(out, 0);
    let mut f = flags(node);
    if f & 0xf == 0 {
        w8(out_dir, 0);
        w64(out, node);
        return;
    }
    let mut best = f32::from_bits(0xc974_23f0);
    let mut k: i16 = 0;
    loop {
        let nodes = r64(this);
        let skip = if f & 0x20 == 0 {
            let i = ri16(node + 0xc) as i32 + k as i32;
            let nb = r16(r64(this + 0x10).wrapping_add((i as i64 * 2) as u64)) & 0x3fff;
            flags(nodes + nb as u64 * NODE) & 0x20 != 0
        } else {
            false
        };
        if !skip {
            let (sp, old) = push(c, 0x60);
            let (from, to) = (sp + 0x20, sp + 0x30);
            w32f(from + 8, rf32(pos + 8) + 1.0);
            w32f(from + 0xc, rf32(pos + 0xc));
            w64(from, r64(pos));
            let i = ri16(node + 0xc) as i32 + k as i32;
            let nb = r16(r64(this + 0x10).wrapping_add((i as i64 * 2) as u64)) & 0x3fff;
            let other = nodes + nb as u64 * NODE;
            w32f(to, coord(other, 4));
            w32f(to + 4, coord(other, 6));
            w32f(to + 8, coord(other, 8) + 1.0);
            w32f(to + 0xc, 1.0);
            let clear = call(c, LINE_OF_SIGHT_CLEAR, &[from, to, 1, 0, 0, 0, 0, 0]).0;
            (*c).x[31] = old;
            if clear & 1 != 0 {
                let i = ri16(node + 0xc) as i32 + k as i32;
                let nb = (r16(r64(this + 0x10).wrapping_add((i as i64 * 2) as u64)) & 0x3fff) as u64;
                let nodes = r64(this);
                let other = nodes + nb * NODE;
                let ey = coord(other, 6) - coord(node, 6);
                let ex = coord(other, 4) - coord(node, 4);
                let len = sqrt(fma(ex, ex, ey * ey));
                let uy = ey / len;
                let ux = ex / len;
                let dot = fma(ux, sin, cos * uy);
                if dot >= best {
                    w64(out, nodes + nb * NODE);
                    // eight compass directions, 0 = +y, clockwise
                    let ay = if uy < 0.0 { -uy } else { uy };
                    let code: u8 = if !(ux >= 0.0) {
                        if ay + ay < -ux {
                            6
                        } else {
                            let mut w = if uy > 0.0 { 7 } else { 5 };
                            if uy < ux + ux {
                                w = 4;
                            }
                            if uy > ux * -2.0 {
                                w = 0;
                            }
                            w
                        }
                    } else if ux > ay + ay {
                        2
                    } else {
                        let mut w = if !(uy > 0.0) { 3 } else { 1 };
                        if uy < ux * -2.0 {
                            w = 4;
                        }
                        if uy > ux + ux {
                            w = 0;
                        }
                        w
                    };
                    best = dot;
                    w8(out_dir, code);
                }
            }
        }
        f = flags(node);
        k = k.wrapping_add(1);
        if k as i32 >= (f & 0xf) as i32 {
            break;
        }
    }
    if r64(out) == 0 {
        w8(out_dir, 0);
        w64(out, node);
    }
});

/// Fisher-Yates with base::Random() over the u16 candidate list, as the two spawn functions do it.
unsafe fn shuffle(c: *mut Cpu, list: u64, count: u32) {
    let last = list + count as u64 * 2 - 2;
    let mut at = list;
    let mut left = count as i32;
    let mut high = (count as u64) << 32;
    while at < last {
        let rem = left as i64 as u64;
        let r = call(c, RANDOM, &[]).0 as u32 as u64;
        let pick = (((high as i64) >> 32) as u64).wrapping_mul(r) >> 31;
        if pick as u32 != 0 {
            let i = (rem.wrapping_mul(r) >> 31) & 0xffff_ffff;
            let head = r16(at);
            let v = r16(at + i * 2);
            w16(at, v);
            w16(at + i * 2, head);
        }
        at += 2;
        left = (rem as u32).wrapping_sub(1) as i32;
        high = high.wrapping_sub(1 << 32);
    }
}

// GenerateCarCreationCoors(x, y, dir_x, dir_y, distance, min_dot, bool forward, CVector *, int *, int *, float *, bool)
effect!(G_3ce944, |c, a| {
    let this = a.x[0];
    let (x, y, dir_x, dir_y, dist, min_dot) = (a.s(0), a.s(1), a.s(2), a.s(3), a.s(4), a.s(5));
    let forward = a.w(1) & 1 != 0;
    let (out, out_a, out_b, out_t) = (a.x[2], a.x[3], a.x[4], a.x[5]);
    let any = a.w(6);
    (*c).set_w(0, 0);
    if r32(this + 0x2c) == 0 {
        return;
    }
    let far = dist + 70.0;
    let scaled = dist * f32::from_bits(0x3fd9_999a);
    let outer = if far > scaled { far } else { scaled };
    let frame = r32(got(GOT_FRAME));
    if !frame & 0x1f == 0 && frame != r32(G + CAR_LAST_FRAME) {
        w32(G + CAR_LAST_FRAME, frame);
        let centre = [x, y, 0.0f32, 1.0];
        let filter = Filter::from_bits(any, 0, 1, 0);
        let count = record_indexes(this, centre.as_ptr() as u64, 340.0, 0, 250, G + CAR_CANDIDATES, filter) as u32;
        w32(G + CAR_COUNT, count);
        if count >= 2 {
            shuffle(c, G + CAR_CANDIDATES, count);
        }
        w32(G + CAR_CURSOR, 0);
        return;
    }
    let count = r32(G + CAR_COUNT);
    if count == 0 {
        return;
    }
    let outer2 = outer * outer;
    let dist2 = dist * dist;
    let neg2 = -(dist * dist);
    let tries = if count < 100 { count } else { 100 };
    for _ in 0..tries {
        let cursor = r32(G + CAR_CURSOR).wrapping_add(1);
        w32(G + CAR_CURSOR, cursor);
        let r = call(c, RANDOM, &[]).0 as u32;
        let third = (r & 0xffff).wrapping_mul(0xaaab) >> 17;
        let step = r.wrapping_sub(third.wrapping_add(third << 1)) & 0xffff;
        let mut at = r32(G + CAR_CURSOR).wrapping_add(step);
        if at >= r32(G + CAR_COUNT) {
            at = 0;
        }
        let nodes = r64(this);
        let n = r16((G + CAR_CANDIDATES).wrapping_add(at as u64 * 2)) as u64;
        w32(G + CAR_CURSOR, at);
        let node = nodes + n * NODE;
        let mut f = flags(node);
        if f & 0x20 != 0 && any & 1 == 0 {
            continue;
        }
        let py = coord(node, 6) - y;
        let px = coord(node, 4) - x;
        let mut d0 = fma(px, px, py * py);
        if !(d0 < outer2) || f & 0xf == 0 {
            continue;
        }
        let mut j = 0u32;
        loop {
            'link: {
                let nodes = r64(this);
                let i = j.wrapping_add(ri16(nodes + n * NODE + 0xc) as i32 as u32) as i32;
                let m = (r16(r64(this + 0x10).wrapping_add((i as i64 * 2) as u64)) & 0x3fff) as u64;
                if n == m {
                    break 'link;
                }
                let other = nodes + m * NODE;
                if flags(other) & 0x20 != 0 && any & 1 == 0 {
                    break 'link;
                }
                let qy = coord(other, 6) - y;
                let qx = coord(other, 4) - x;
                let d1 = fma(qx, qx, qy * qy);
                let (mut s1, mut s2);
                if f & 0x100 == 0 {
                    if !((d0 - dist2) * (d1 - dist2) < 0.0) {
                        break 'link;
                    }
                    d0 = sqrt(d0);
                    s1 = d0 - dist;
                    s2 = sqrt(d1) - dist;
                } else {
                    let u = fma(neg2, 1.5, d0);
                    let v = fma(neg2, 1.5, d1);
                    if !(u * v < 0.0) {
                        break 'link;
                    }
                    d0 = sqrt(d0);
                    s1 = fma(-dist, 1.5, d0);
                    s2 = fma(-dist, 1.5, sqrt(d1));
                }
                s1 = abs_mi(s1);
                s2 = abs_mi(s2);
                let t = s1 / (s1 + s2);
                w32f(out_t, t);
                let nodes = r64(this);
                let p = nodes + n * NODE;
                let q = nodes + m * NODE;
                let u = 1.0 - t;
                let at_y = u * coord(p, 6) + t * coord(q, 6);
                let at_x = coord(p, 4) * u + t * coord(q, 4);
                let ry = at_y - y;
                let rx = at_x - x;
                let len = sqrt(fma(rx, rx, ry * ry));
                let dot = fma(rx / len, dir_x, (ry / len) * dir_y);
                let ok = if forward { dot > min_dot } else { dot <= min_dot };
                if !ok {
                    break 'link;
                }
                let za = coord(p, 8);
                let zb = coord(q, 8);
                w32(out_a, n as u32);
                w32(out_b, m as u32);
                w32f(out, at_x);
                w32f(out + 4, at_y);
                w32(out + 0xc, 1.0f32.to_bits());
                w32f(out + 8, u * za + t * zb);
                (*c).set_w(0, 1);
                return;
            }
            j += 1;
            f = flags(r64(this) + n * NODE);
            if j >= (f & 0xf) as u32 {
                break;
            }
        }
    }
});

// GeneratePedCreationCoors(x, y, min, max, min_hidden, max_hidden, CVector *, int *, int *, float *, CMatrix *)
effect!(G_3cf10c, |c, a| {
    let this = a.x[0];
    let (x, y, min, max, min_hidden, max_hidden) = (a.s(0), a.s(1), a.s(2), a.s(3), a.s(4), a.s(5));
    let (out, out_a, out_b, out_t, matrix) = (a.x[1], a.x[2], a.x[3], a.x[4], a.x[5]);
    (*c).set_w(0, 0);
    if r32(this + 0x30) == 0 {
        return;
    }
    if !r32(got(GOT_FRAME)) & 0x3f == 0 {
        let centre = [x, y, 0.0f32, 1.0];
        let radius = call(c, POPULATION_RADIUS, &[]).1 + 120.0;
        let filter = Filter::from_bits(1, 0, 0, 0);
        let count = record_indexes(this, centre.as_ptr() as u64, radius, 1, 0xf0, G + PED_CANDIDATES, filter) as u32;
        w32(G + PED_COUNT, count);
        if count >= 2 {
            shuffle(c, G + PED_CANDIDATES, count);
        }
        w32(G + PED_CURSOR, 0);
        return;
    }
    let count = r32(G + PED_COUNT);
    if count == 0 {
        return;
    }
    let limit = if count < 150 { count } else { 150 };
    // the next candidate node, None when it is out of range
    let advance = || unsafe {
        let cur = r32(G + PED_CURSOR);
        let next = if cur.wrapping_add(1) >= r32(G + PED_COUNT) { 0 } else { cur.wrapping_add(1) };
        let n = r16((G + PED_CANDIDATES).wrapping_add(next as u64 * 2)) as u64;
        w32(G + PED_CURSOR, next);
        if n <= 0x25b1 { Some(n) } else { None }
    };
    let Some(mut n) = advance() else { return };
    let reach = max + 30.0;
    let mut tried = 0u32;
    loop {
        'candidate: {
            let nodes = r64(this);
            let node = nodes + n * NODE;
            let py = coord(node, 6) - y;
            let px = coord(node, 4) - x;
            let d = sqrt(fma(px, px, py * py));
            if !(d < reach) {
                break 'candidate;
            }
            let links = flags(node) & 0xf;
            if links == 0 {
                break 'candidate;
            }
            for j in 0..links as i32 {
                let nodes = r64(this);
                let node = nodes + n * NODE;
                let i = j.wrapping_add(ri16(node + 0xc) as i32);
                let entry = ri16(r64(this + 0x10).wrapping_add((i as i64 * 2) as u64)) as i32;
                if entry < 0 {
                    continue;
                }
                let m = (entry as u32 & 0x3fff) as u64;
                if m > 0x25b1 {
                    return;
                }
                if flags(node) & 0x20 != 0 || flags(nodes + m * NODE) & 0x20 != 0 {
                    continue;
                }
                let other = nodes + m * NODE;
                let qy = coord(other, 6) - y;
                let qx = coord(other, 4) - x;
                let e = sqrt(fma(qx, qx, qy * qy));
                if !(d < max) && !(e < max) {
                    continue;
                }
                if !(d > min_hidden) && !(e > min_hidden) {
                    continue;
                }
                for _try in 0..5 {
                    let r = call(c, RANDOM, &[]).0 as u32;
                    let t = (r & 0xff) as f32 * 0.00390625;
                    w32f(out_t, t);
                    let u = 1.0 - t;
                    let nodes = r64(this);
                    let q = nodes + m * NODE;
                    let p = nodes + n * NODE;
                    let px = t * coord(q, 4) + coord(p, 4) * u;
                    let py = coord(p, 6) * u + coord(q, 6) * t;
                    let pz = coord(p, 8) * u + coord(q, 8) * t;
                    let (sp, old) = push(c, 0x40);
                    w32f(sp, px);
                    w32f(sp + 4, py);
                    w32f(sp + 8, pz);
                    w32f(sp + 0xc, 1.0);
                    let camera = got(GOT_CAMERA);
                    let visible = if matrix != 0 {
                        call_f(c, SPHERE_VISIBLE_MATRIX, &[camera, sp, matrix], &[2.0]).0
                    } else {
                        call_f(c, SPHERE_VISIBLE, &[camera, sp], &[2.0]).0
                    };
                    let dx = px - x;
                    let dy = py - y;
                    let away = sqrt(fma(dx, dx, dy * dy));
                    let ok = if visible & 1 != 0 {
                        away > min && away < max
                    } else {
                        away > min_hidden && away < max_hidden
                    };
                    if !ok {
                        (*c).x[31] = old;
                        continue;
                    }
                    w32(out_a, n as u32);
                    w32(out_b, m as u32);
                    w32f(out, rf32(sp));
                    w32f(out + 4, rf32(sp + 4));
                    w64(out + 8, r64(sp + 8));
                    let z = rf32(sp + 8);
                    let found_at = sp + 0x20;
                    let (ox, oy) = (rf32(sp), rf32(sp + 4));
                    let ground = call_f(c, GROUND_Z, &[found_at], &[ox, oy, z + 2.0]).1;
                    let found = r8(found_at) != 0;
                    let z = rf32(sp + 8);
                    (*c).x[31] = old;
                    if !found {
                        continue;
                    }
                    let mut gap = ground - z;
                    gap = abs_mi(gap);
                    if !(gap > 3.0) {
                        w32f(out + 8, ground);
                        (*c).set_w(0, 1);
                    }
                    return;
                }
            }
        }
        tried += 1;
        if tried == limit {
            return;
        }
        match advance() {
            Some(next) => n = next,
            None => return,
        }
    }
});

// ---------------------------------------------------------------- switching roads

/// The node array, for the shadow comparison of the ports that write node flags.
unsafe fn all_nodes(this: u64) -> (u64, usize) {
    (r64(this), ri32(this + 0x28).clamp(0, 0x8000) as usize * 0x14)
}

unsafe fn link_of(this: u64, node: u64, k: u32) -> u64 {
    let i = k.wrapping_add(ri16(node + 0xc) as i32 as u32) as i32;
    (r16(r64(this + 0x10).wrapping_add((i as i64 * 2) as u64)) & 0x3fff) as u64
}

unsafe fn switch_off_node(this: u64, i: i32, off: u32) {
    let at = (i as i64 * 0x14) as u64;
    let node = r64(this).wrapping_add(at);
    let bit = if off & 1 != 0 { 0x20 } else { 0 };
    w16(node + 0x10, (flags(node) & !0x20) | bit);
    let n = flags(r64(this).wrapping_add(at)) & 0xf;
    if n == 0 || n > 2 {
        return;
    }
    let mut k = 0u32;
    loop {
        let nodes = r64(this);
        let nb = link_of(this, nodes.wrapping_add(at), k);
        let f = flags(nodes + nb * NODE);
        if (off & 1) as u16 != (f & 0x20) >> 5 && f & 0xf <= 2 {
            switch_off_node(this, nb as i32, off & 1);
        }
        k += 1;
        if k >= (flags(r64(this).wrapping_add(at)) & 0xf) as u32 {
            break;
        }
    }
}

unsafe fn mark_level_node(this: u64, i: i32) {
    let at = (i as i64 * 0x14) as u64;
    let node = r64(this).wrapping_add(at);
    w16(node + 0x10, flags(node) | 0x40);
    let n = flags(r64(this).wrapping_add(at)) & 0xf;
    if n == 0 || n > 2 {
        return;
    }
    let mut k = 0u32;
    loop {
        let nodes = r64(this);
        let nb = link_of(this, nodes.wrapping_add(at), k);
        let f = flags(nodes + nb * NODE);
        if f & 0x40 == 0 && f & 0xf <= 2 {
            mark_level_node(this, nb as i32);
        }
        k += 1;
        if k >= (flags(r64(this).wrapping_add(at)) & 0xf) as u32 {
            break;
        }
    }
}

/// Is a node inside the box given as x1, x2, y1, y2, z1, z2 (all limits included)?
unsafe fn in_box(node: u64, b: &[f32; 6]) -> bool {
    let (x, y, z) = (coord(node, 4), coord(node, 6), coord(node, 8));
    x >= b[0] && x <= b[1] && y >= b[2] && y <= b[3] && z >= b[4] && z <= b[5]
}

unsafe fn box_args(c: &Cpu) -> [f32; 6] {
    [c.s(0), c.s(1), c.s(2), c.s(3), c.s(4), c.s(5)]
}

/// Call `f` for every node of the car range (peds = false) or ped range inside the box.
unsafe fn for_box(this: u64, peds: bool, b: &[f32; 6], mut f: impl FnMut(i32, u64)) {
    let end_at = if peds { this + 0x28 } else { this + 0x2c };
    let mut i: i64 = if peds { ri32(this + 0x2c) as i64 } else { 0 };
    while i < ri32(end_at) as i64 {
        let node = r64(this).wrapping_add((i * 0x14) as u64);
        if in_box(node, b) {
            f(i as i32, node);
        }
        i += 1;
    }
}

// SwitchOffNodeAndNeighbours(int, bool)
change!(G_3d15d8, G_3d15d8_orig, None, |a| [all_nodes(a.x[0])], |c| {
    switch_off_node(c.x[0], c.w(1) as i32, c.w(2));
});

// SwitchRoadsOffInArea, SwitchPedRoadsOffInArea(x1, x2, y1, y2, z1, z2, bool off)
unsafe fn switch_area(c: &Cpu, peds: bool) {
    let (this, off) = (c.x[0], c.w(1));
    for_box(this, peds, &box_args(c), |i, node| unsafe {
        if (flags(node) & 0x20 == 0) == (off & 1 != 0) {
            switch_off_node(this, i, off & 1);
        }
    });
}
change!(G_3d14cc, G_3d14cc_orig, None, |a| [all_nodes(a.x[0])], |c| {
    switch_area(c, false);
});
change!(G_3d16c0, G_3d16c0_orig, None, |a| [all_nodes(a.x[0])], |c| {
    switch_area(c, true);
});

// SwitchRoadsInAngledArea(x1, y1, z1, x2, y2, z2, width, uchar cars, uchar on)
change!(G_3d17d0, G_3d17d0_orig, None, |a| [all_nodes(a.x[0])], |c| {
    let (this, cars, on) = (c.x[0], c.w(1) & 0xff, c.w(2) & 0xff);
    let (x1, y1, z1, x2, y2, z2, width) = (c.s(0), c.s(1), c.s(2), c.s(3), c.s(4), c.s(5), c.s(6));
    let (mut i, end_at) = if cars != 0 { (0, this + 0x2c) } else { (ri32(this + 0x2c), this + 0x28) };
    let mut dx = x2 - x1;
    let across = y1 - y2;
    let top = if z1 > z2 { z1 } else { z2 };
    let bottom = if z1 > z2 { z2 } else { z1 };
    let end = ri32(end_at);
    let two_pi = f32::from_bits(0x40c9_0fdb);
    let mut angle = call_f(c, ATAN2F, &[], &[dx, across]).1 + f32::from_bits(0x3fc9_0fdb);
    if angle < 0.0 {
        loop {
            angle += two_pi;
            if !(angle < 0.0) {
                break;
            }
        }
    }
    if angle > two_pi {
        loop {
            angle += f32::from_bits(0xc0c9_0fdb);
            if !(angle > two_pi) {
                break;
            }
        }
    }
    let sin = call_f(c, SINF, &[], &[angle]).1;
    let cos = call_f(c, COSF, &[], &[angle]).1;
    let mut dy = y2 - y1;
    let len2 = fma(dx, dx, dy * dy);
    let len = sqrt(len2);
    let side_y = fma(-width, cos, y1);
    let side_x = fma(width, sin, x1);
    let mut wy = side_y - y1;
    let ex = side_x - x1;
    let w2 = fma(ex, ex, wy * wy);
    let mut ux = 1.0f32;
    if !(len2 <= 0.0) {
        let inv = 1.0 / len;
        ux = dx * inv;
        dy = dy * inv;
    }
    dx = ux;
    let mut wx = 1.0f32;
    if !(w2 <= 0.0) {
        let inv = 1.0 / sqrt(w2);
        wx = ex * inv;
        wy = wy * inv;
    }
    if i >= end {
        return;
    }
    loop {
        let node = r64(this).wrapping_add((i as i64 * 0x14) as u64);
        let z = coord(node, 8);
        if z >= bottom && z <= top {
            let ry = coord(node, 6) - y1;
            let rx = coord(node, 4) - x1;
            let along = fma(rx, dx, dy * ry);
            if along >= 0.0 && along <= len {
                let aside = fma(rx, wx, wy * ry);
                if aside >= 0.0 && aside <= width {
                    let node = r64(this).wrapping_add((i as i64 * 0x14) as u64);
                    if (on == 0) == (flags(node) & 0x20 == 0) {
                        switch_off_node(this, i, (on == 0) as u32);
                    }
                }
            }
        }
        i = i.wrapping_add(1);
        if i == end {
            break;
        }
    }
});

// MarkRoadsBetweenLevelsNodeAndNeighbours(int)
change!(G_3d1b48, G_3d1b48_orig, None, |a| [all_nodes(a.x[0])], |c| {
    mark_level_node(c.x[0], c.w(1) as i32);
});

// MarkRoadsBetweenLevelsInArea, PedMarkRoadsBetweenLevelsInArea(x1, x2, y1, y2, z1, z2)
unsafe fn mark_area(c: &Cpu, peds: bool) {
    let this = c.x[0];
    for_box(this, peds, &box_args(c), |i, node| unsafe {
        if flags(node) & 0x40 == 0 {
            mark_level_node(this, i);
        }
    });
}
change!(G_3d1a50, G_3d1a50_orig, None, |a| [all_nodes(a.x[0])], |c| {
    mark_area(c, false);
});
change!(G_3d1c0c, G_3d1c0c_orig, None, |a| [all_nodes(a.x[0])], |c| {
    mark_area(c, true);
});

// SetLinksBridgeLights(x1, x2, y1, y2, bool)
unsafe fn bridge_records(this: u64) -> (u64, usize) {
    (r64(this + 8), ri32(this + 0x3c).clamp(0, 3500) as usize * 0xc)
}
change!(G_3d1f08, G_3d1f08_orig, None, |a| [bridge_records(a.x[0])], |c| {
    let this = c.x[0];
    let bit: u8 = if c.w(1) & 1 != 0 { 4 } else { 0 };
    let mut i = 0i64;
    while i < ri32(this + 0x3c) as i64 {
        let rec = r64(this + 8).wrapping_add((i * 0xc) as u64);
        let x = coord(rec, 0);
        if x > c.s(0) && x < c.s(1) {
            let y = coord(rec, 2);
            if y > c.s(2) && y < c.s(3) {
                w8(rec + 9, (r8(rec + 9) & !4) | bit);
            }
        }
        i += 1;
    }
});

// ---------------------------------------------------------------- building the data

// RegisterMarker(CVector *) does nothing, CalcRoadDensity(x, y) is always 1
change!(G_3d14c8, G_3d14c8_orig, None, |a| [], |c| {});
change!(G_3cf74c, G_3cf74c_orig, S0, |a| [], |c| {
    c.set_s(0, 1.0);
});

// RegisterMapObject(CTreadable *)
unsafe fn map_slot(this: u64) -> u64 {
    got(GOT_MAP_OBJECTS).wrapping_add((ri16(this + 0x34) as i64 * 8) as u64)
}
change!(G_3cb690, G_3cb690_orig, None, |a| [(map_slot(a.x[0]), 8), (a.x[0] + 0x34, 2)], |c| {
    let this = c.x[0];
    w64(map_slot(this), c.x[1]);
    w16(this + 0x34, r16(this + 0x34).wrapping_add(1));
});

// CalcNodeCoors(x, y, z, int map object, CVector *out): the point transformed by the map object's matrix
effect!(G_3cb6b0, |c, a| {
    let obj = r64(got(GOT_MAP_OBJECTS).wrapping_add((a.w(1) as i32 as i64 * 8) as u64));
    let (sp, old) = push(c, 0x80);
    let (result, vector, matrix) = (sp, sp + 0x10, sp + 0x20);
    w32f(vector, a.s(0));
    w32f(vector + 4, a.s(1));
    w32f(vector + 8, a.s(2));
    w32f(vector + 0xc, 1.0);
    core::ptr::copy_nonoverlapping((obj + 0x10) as *const u8, matrix as *mut u8, 0x40);
    call(c, MATRIX_TIMES_VECTOR, &[matrix, vector, 0, 0, 0, 0, 0, 0, result]);
    w64(a.x[2], r64(result));
    w64(a.x[2] + 8, r64(result + 8));
    (*c).x[31] = old;
});

/// The empty state of a node or list head.
unsafe fn reset_node(node: u64) {
    let f = r16(node + 0x10);
    w32(node, u32::MAX);
    let g = r8(node + 0x12);
    w64(node + 4, 0);
    w32(node + 0xc, 0);
    w16(node + 0x10, f & 0xe000);
    w8(node + 0x12, g & 0xf0);
}

// CPathFind::Init()
effect!(G_3cb514, |c, a| {
    let var = got(GOT_PATHS);
    let mut this = a.x[0];
    if r64(var) == 0 {
        this = call(c, NEW, &[0x3d1c8]).0;
        for k in 0..0x200u64 {
            reset_node(this + 0x46 + k * NODE);
        }
        w64(var, this);
    }
    w32(this + 0x28, 0);
    w32(this + 0x34, 0);
    w16(this + 0x38, 0);
    w32(this + 0x3c, 0);
    w32(this + 0x40, 0);
    w32(got(GOT_TEMP_EXTERNAL), 0);
    let nodes = call(c, NEW_ARRAY, &[0x2f1e8]).0;
    let total = 0x2f1e8u64 / NODE;
    for k in 0..total {
        reset_node(nodes + k * NODE);
    }
    w64(this, nodes);
    for (at, size) in [(8u64, 0xa410u64), (0x10, 0x9f60), (0x18, 0x4fb0), (0x20, 0x9f60)] {
        let p = call(c, NEW_ARRAY, &[size]).0;
        w64(this + at, p);
    }
    core::ptr::write_bytes((this + 0x2848) as *mut u8, 0, 0x3a980);
    w16(nodes + 0xa, 0x7ffe);
    for k in 1..total {
        w16(r64(this) + k * NODE + 0xa, 0x7ffe);
    }
});

/// Append node index `i` to the list of the grid cell that holds it, growing the list by one.
unsafe fn add_to_grid(c: *mut Cpu, this: u64, i: u32, ty: u64) {
    let node = r64(this) + (i & 0xffff) as u64 * NODE;
    let cell = |v: f32| (v / 40.0 + 50.0) as i32;
    let x = cell(coord(node, 4)) as i64;
    let y = cell(coord(node, 6)) as i64;
    let cell = this.wrapping_add((y * 0x18 + x * 0x960) as u64);
    let slot = cell.wrapping_add(0x2848 + ty * 8);
    let count_at = cell.wrapping_add(0x2858 + ty * 2);
    let old = r64(slot);
    let list;
    if old != 0 {
        let bytes = r16(count_at) as u64 * 2;
        list = call(c, NEW_ARRAY, &[bytes + 2]).0;
        core::ptr::copy_nonoverlapping(old as *const u8, list as *mut u8, bytes as usize);
        call(c, DELETE_ARRAY, &[old]);
        w64(slot, list);
    } else {
        list = call(c, NEW_ARRAY, &[2]).0;
        w64(slot, list);
    }
    let n = r16(count_at);
    w16(list + n as u64 * 2, i as u16);
    w16(count_at, n.wrapping_add(1));
}

unsafe fn build_grid(c: *mut Cpu, this: u64) {
    core::ptr::write_bytes((this + 0x2848) as *mut u8, 0, 0x3a980);
    let mut cars = ri32(this + 0x2c);
    let mut i = 0u32;
    if cars >= 1 {
        loop {
            add_to_grid(c, this, i, 0);
            cars = ri32(this + 0x2c);
            i += 1;
            if cars <= (i & 0xffff) as i32 {
                break;
            }
        }
    }
    let mut i = cars as u32;
    while ri32(this + 0x28) > (i & 0xffff) as i32 {
        add_to_grid(c, this, i, 1);
        i = i.wrapping_add(1);
    }
}

// BuildPathGrid()
effect!(G_3cb938, |c, a| {
    build_grid(c, a.x[0]);
});

/// Flood fill the car (0) or ped (1) nodes: every connected part gets its own number in node +0xf.
unsafe fn flood_fill(this: u64, ty: u32) {
    let (start, end) = if ty & 0xff == 1 { (ri32(this + 0x2c), ri32(this + 0x28)) } else { (0, ri32(this + 0x2c)) };
    let mut i = start as i64;
    while i < end as i64 {
        w8(r64(this).wrapping_add((i * 0x14 + 0xf) as u64), 0);
        i += 1;
    }
    let start = start as i64;
    let end = end as i64;
    let mut group = 0u32;
    loop {
        group += 1;
        let nodes = r64(this);
        let mut i = start;
        loop {
            let f = r8(nodes.wrapping_add((i * 0x14 + 0xf) as u64));
            let more = f != 0 && i < end;
            i += 1;
            if !more {
                break;
            }
        }
        if (end as u32).wrapping_add(1) == i as u32 {
            break;
        }
        let found = nodes.wrapping_add(((i - 1) * 0x14) as u64);
        w16(found + 2, 0xffff);
        w8(r64(this).wrapping_add(((i - 1) * 0x14 + 0xf) as u64), group as u8);
        let mut node = found;
        while node != 0 {
            let next = ri16(node + 2) as i64;
            let mut top = if next < 0 { 0 } else { from_index(paths(), next) };
            let mut f = flags(node);
            if f & 0xf != 0 {
                let mut j: i16 = 0;
                loop {
                    let nodes = r64(this);
                    let k = j as i32 + ri16(node + 0xc) as i32;
                    let nb = (r16(r64(this + 0x10).wrapping_add((k as i64 * 2) as u64)) & 0x3fff) as u64;
                    let at = nodes + nb * NODE + 0xf;
                    if r8(at) == 0 {
                        w8(at, group as u8);
                        let mut nodes = r64(this);
                        let at = nodes + nb * NODE + 0xf;
                        if r8(at) == 0 {
                            w8(at, 0x80);
                            nodes = r64(this);
                        }
                        let v = if top == 0 { 0xffff } else { to_index(paths(), top) };
                        w16(nodes + nb * NODE + 2, v);
                        f = flags(node);
                        top = r64(this) + nb * NODE;
                    }
                    j = j.wrapping_add(1);
                    if j as i32 >= (f & 0xf) as i32 {
                        break;
                    }
                }
            }
            node = top;
        }
    }
    w8(this + 0x44 + (ty & 0xff) as u64, (group - 1) as u8);
}

// CountFloodFillGroups(uchar type)
extern "C" {
    fn G_3cd69c_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_3cd69c(c: *mut Cpu) {
    let (this, ty) = ((*c).x[0], (*c).w(1) & 0xff);
    if ty > 1 {
        G_3cd69c_orig(c); // the range would come from whatever is in the registers
        return;
    }
    let regions = [all_nodes(this), (this + 0x44, 2)];
    crate::verify::port_regions(c, G_3cd69c_orig, Ret::None, &regions, |c| unsafe { flood_fill(c.x[0], c.w(1)) });
}

// PreparePathData(): turn the collected tile information into nodes, then free it
effect!(G_3cbbbc, |c, a| {
    let this = a.x[0];
    let (cars_var, peds_var) = (got(GOT_INFO_CARS), got(GOT_INFO_PEDS));
    let (dcars_var, dpeds_var) = (got(GOT_DETACHED_CARS), got(GOT_DETACHED_PEDS));
    let external_var = got(GOT_EXTERNAL_NODES);
    let cars = r64(cars_var);
    if cars == 0 || r64(peds_var) == 0 {
        return;
    }
    let dcars = r64(dcars_var);
    if dcars == 0 || r64(dpeds_var) == 0 || r64(external_var) == 0 {
        return;
    }
    let temp = call(c, NEW_ARRAY, &[0x222e0]).0;
    let mut at = 0u64;
    while at < 0x222e0 {
        for off in [at, at + 0x1c] {
            w64(temp + off, 0);
            w64(temp + off + 8, 0x3f80_0000_0000_0000);
        }
        at += 0x38;
    }
    let num = got(GOT_NUM_DETACHED_CARS);
    w16(this + 0x36, 0);
    w32(this + 0x28, 0);
    call_f(c, PREPARE_FOR_TYPE, &[this, 0, temp, cars, dcars, r32(num) as u64], &[1.0]);
    let num = got(GOT_NUM_DETACHED_PEDS);
    w32(this + 0x2c, r32(this + 0x28));
    let (peds, dpeds) = (r64(peds_var), r64(dpeds_var));
    call_f(c, PREPARE_FOR_TYPE, &[this, 1, temp, peds, dpeds, r32(num) as u64], &[1.0]);
    w32(this + 0x30, r32(this + 0x28).wrapping_sub(r32(this + 0x2c)));
    if temp != 0 {
        call(c, DELETE_ARRAY, &[temp]);
    }
    build_grid(c, this);
    flood_fill(this, 0);
    flood_fill(this, 1);
    for var in [cars_var, peds_var, dcars_var, dpeds_var, external_var] {
        let p = r64(var);
        if p != 0 {
            call(c, DELETE_ARRAY, &[p]);
        }
        w64(var, 0);
    }
});

// AllocatePathFindInfoMem(short)
effect!(G_3d07a0, |c, a| {
    let free = |var: u64| unsafe {
        let p = r64(var);
        if p != 0 {
            call(c, DELETE_ARRAY, &[p]);
            w64(var, 0);
        }
    };
    let alloc = |var: u64, size: u64| unsafe {
        let p = call(c, NEW_ARRAY, &[size]).0;
        w64(var, p);
        core::ptr::write_bytes(p as *mut u8, 0, size as usize);
    };
    let (cars, peds) = (got(GOT_INFO_CARS), got(GOT_INFO_PEDS));
    free(cars);
    free(peds);
    alloc(cars, 0x11f1c0);
    alloc(peds, 0x11f1c0);
    let (dcars, dpeds) = (got(GOT_DETACHED_CARS), got(GOT_DETACHED_PEDS));
    free(dcars);
    free(dpeds);
    alloc(dcars, 0x3c000);
    alloc(dpeds, 0x47220);
    let external = got(GOT_EXTERNAL_NODES);
    free(external);
    alloc(external, 0x1af40);
});

// Tile information: groups of 12 records of 0x14 bytes. +0/4/8 position, +0xc type, +0xd next, +0xe/+0xf lanes,
// +0x10 speed, +0x11 width * 8, +0x12 flags, +0x13 low nibble.

#[inline]
unsafe fn and_or(at: u64, keep: u8, set: u8) {
    w8(at, (r8(at) & keep) | set);
}

/// minNum(width, limit) * 8, truncated and clamped to a byte.
fn width_byte(width: f32, limit: f32) -> u8 {
    let v = if width.is_nan() { limit } else { crate::guest::fmin(width, limit) };
    let v = crate::guest::fcvtzu(v * 8.0);
    if v < 0xff { v as u8 } else { 0xff }
}

fn nibble(v: u32) -> u8 {
    if (v & 0xff) < 15 { v as u8 } else { 15 }
}

/// StoreNodeInfoCar / StoreNodeInfoPed: record (tile, slot) of the per tile information.
unsafe fn store_tile(c: *mut Cpu, a: &Cpu, car: bool) {
    let var = got(if car { GOT_INFO_CARS } else { GOT_INFO_PEDS });
    let tile = a.w(1) as i16 as i64;
    let slot = a.w(2) as i16 as i64;
    let off = (tile * 0xf0).wrapping_add(slot * 0x14) as u64;
    let rec = || unsafe { r64(var).wrapping_add(off) };
    let sp = a.x[31];
    w8(rec() + 0xc, a.w(3) as u8);
    w8(rec() + 0xd, a.w(4) as u8);
    w32f(rec(), a.w(5) as i16 as f32 * 0.0625);
    w32f(rec() + 4, a.w(6) as i16 as f32 * 0.0625);
    w32f(rec() + 8, a.w(7) as i16 as f32 * 0.0625);
    w8(rec() + 0x11, width_byte(a.s(0), 15.0));
    let low;
    if car {
        let (e, f, bit) = (r8(sp), r8(sp + 8), r8(sp + 0x28));
        low = r8(sp + 0x38) as u32;
        w8(rec() + 0xe, e);
        w8(rec() + 0xf, f);
        and_or(rec() + 0x12, 0xfe, 0);
        w8(rec() + 0x10, 0);
        and_or(rec() + 0x12, !4, if bit & 1 != 0 { 4 } else { 0 });
    } else {
        let bit = r8(sp);
        low = r8(sp + 8) as u32;
        w8(rec() + 0xe, 0);
        w8(rec() + 0xf, 0);
        and_or(rec() + 0x12, 0xfe, bit);
        w8(rec() + 0x10, 0);
        and_or(rec() + 0x12, !4, 0);
    }
    for keep in [!8u8, !0x10, !2, !0x20] {
        and_or(rec() + 0x12, keep, 0);
    }
    and_or(rec() + 0x13, 0xf0, nibble(low));
    if a.w(2) & 0xffff == 0xb {
        call(c, SWAP_CONNECTIONS, &[r64(var).wrapping_add((tile * 0xf0) as u64)]);
    }
}

// StoreNodeInfoCar(...), StoreNodeInfoPed(...)
effect!(G_3d08f0, |c, a| {
    store_tile(c, &a, true);
});
effect!(G_3d0ad8, |c, a| {
    store_tile(c, &a, false);
});

/// StoreDetachedNodeInfoCar / Ped: record `slot` of the next detached group.
unsafe fn store_detached(c: *mut Cpu, a: &Cpu, car: bool) {
    let num = got(if car { GOT_NUM_DETACHED_CARS } else { GOT_NUM_DETACHED_PEDS });
    if ri32(num) > if car { 0x3ff } else { 0x4bd } {
        return;
    }
    let var = got(if car { GOT_DETACHED_CARS } else { GOT_DETACHED_PEDS });
    let slot = a.w(1) as i32;
    let rec = || unsafe { r64(var).wrapping_add((ri32(num) as i64 * 0xf0 + slot as i64 * 0x14) as u64) };
    w8(rec() + 0xc, a.w(2) as u8);
    w8(rec() + 0xd, a.w(3) as u8);
    w32f(rec(), a.s(0) * 0.0625);
    w32f(rec() + 4, a.s(1) * 0.0625);
    w32f(rec() + 8, a.s(2) * 0.0625);
    w8(rec() + 0x11, width_byte(a.s(3), if car { 15.0 } else { 31.0 }));
    let bit = |v: u32, set: u8| if v & 1 != 0 { set } else { 0 };
    let low;
    if car {
        let sp = a.x[31];
        w8(rec() + 0xe, a.w(4) as u8);
        w8(rec() + 0xf, a.w(5) as u8);
        and_or(rec() + 0x12, 0xfe, 0);
        w8(rec() + 0x10, r8(sp));
        and_or(rec() + 0x12, !4, bit(r8(sp + 8) as u32, 4));
        and_or(rec() + 0x12, !8, bit(a.w(6), 8));
        and_or(rec() + 0x12, !0x10, bit(r8(sp + 0x10) as u32, 0x10));
        and_or(rec() + 0x12, !2, bit(r8(sp + 0x20) as u32, 2));
        and_or(rec() + 0x12, !0x20, bit(a.w(7), 0x20));
        low = r8(sp + 0x18) as u32;
    } else {
        w8(rec() + 0xe, 0);
        w8(rec() + 0xf, 0);
        and_or(rec() + 0x12, 0xfe, (a.w(4) & 1) as u8);
        w8(rec() + 0x10, 0);
        and_or(rec() + 0x12, !4, 0);
        and_or(rec() + 0x12, !8, bit(a.w(5), 8));
        and_or(rec() + 0x12, !0x10, 0);
        and_or(rec() + 0x12, !2, 0);
        and_or(rec() + 0x12, !0x20, bit(a.w(6), 0x20));
        low = a.w(7);
    }
    and_or(rec() + 0x13, 0xf0, nibble(low));
    if slot == 0xb {
        call(c, SWAP_CONNECTIONS, &[r64(var).wrapping_add((ri32(num) as i64 * 0xf0) as u64)]);
        w32(num, r32(num).wrapping_add(1));
    }
}

// StoreDetachedNodeInfoCar(...), StoreDetachedNodeInfoPed(...)
effect!(G_3d0f24, |c, a| {
    store_detached(c, &a, true);
});
effect!(G_3d0cac, |c, a| {
    store_detached(c, &a, false);
});

/// Sort each group of 12 records (type 2 first, then type 1) and renumber the links. `sp` is the stack pointer the
/// original is entered with: its copy of the group and, right after it, the old-to-new table are kept at the same guest
/// addresses, because a link of -1 reads the last bytes of the copy and entries never set are read as they are.
unsafe fn arrange(info: u64, n: i16, sp: u64) {
    if n < 1 {
        return;
    }
    let old = sp - 0x130;
    let map = old + 0xf0;
    for i in 0..n as u16 as u64 {
        let group = info + i * 0xf0;
        core::ptr::copy(group as *const u8, old as *mut u8, 0xf0);
        let mut next = 0u16;
        for ty in [2u8, 1] {
            for k in 0..12u64 {
                let src = old + k * 0x14;
                if r8(src + 0xc) != ty {
                    continue;
                }
                w16(map + 2 * k, next);
                let dst = group.wrapping_add((next as i16 as i64 * 0x14) as u64);
                core::ptr::copy(src as *const u8, dst as *mut u8, 0x14);
                next = next.wrapping_add(1);
            }
        }
        for k in 0..12u64 {
            if r8(old + k * 0x14 + 0xc) != 0 {
                let at = group + k * 0x14 + 0xd;
                let v = r16(map.wrapping_add((ri8(at) as i64 * 2) as u64));
                w8(at, v as u8);
            }
        }
    }
}

fn group_bytes(n: u32) -> usize {
    (n as i16).clamp(0, 256) as usize * 0xf0
}

// ArrangeOneNodeList(CPathInfoForObject *, short)
change!(G_3d11f0, G_3d11f0_orig, None, |a| [(a.x[1], group_bytes(a.w(2)))], |c| {
    arrange(c.x[1], c.w(2) as i16, c.x[31]);
});

// ArrangeNodes(short)
effect!(G_3d1474, |c, a| {
    let peds = r64(got(GOT_INFO_PEDS));
    if peds != 0 {
        let n = a.w(1) as i16;
        arrange(peds, n, a.x[31] - 0x20);
        arrange(r64(got(GOT_INFO_CARS)), n, a.x[31] - 0x20);
    }
});

extern "C" {
    fn porttest_faked(address: u32, c: *mut Cpu) -> i32;
}
