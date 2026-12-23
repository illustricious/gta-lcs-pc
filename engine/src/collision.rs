//! CCollision (libGame.so 2.4.379).
//!
//! CColLine: start +0x00, end +0x10 (both x, y, z, w). CColBox / CBox: min +0x00, max +0x10 (box: surface +0x20,
//! stride 0x24). CColSphere: centre +0x00, radius +0x0c, surface (u16) +0x10, stride 0x20. CColPoint: point +0x00,
//! depth +0x10, normal +0x14, surfaces +0x24 / +0x26. CColTriangle: three u16 byte offsets into the vertex array
//! (CompressedVector, 1/128 units), surface +6, stride 8. CColTrianglePlane: normal (1/4096), distance (1/128),
//! dominant axis +8, stride 10. CStoredCollPoly: three vertices at +0, +0x10, +0x20, valid flag +0x30.
//! CColModel: bounding sphere +0x00, box +0x10/+0x20, sphere count +0x30, box count +0x32, triangle count +0x34,
//! line count +0x36, triangle group count +0x37, spheres +0x40, lines +0x48, boxes +0x50, groups +0x58 (box, then
//! first and last triangle at +0x20 / +0x22), vertices +0x60, triangles +0x68, planes +0x70.
//!
//! Every float operation is written in the order of the original, fused where it uses fmadd and friends.

use crate::cpu::Cpu;
use crate::guest::{call, fma, fmax, sqrt};
use crate::mem::*;

type V = [f32; 3];

const CALC_PLANES: u64 = 0x3aadac; // CCollision::CalculateTrianglePlanes
const GET_LINK_PTR: u64 = 0x3a7230;
const SET_LINK_PTR: u64 = 0x3a720c;
const MODEL_CALC_PLANES: u64 = 0x3a7154;
const MODEL_REMOVE_PLANES: u64 = 0x3a69ac;
const REGISTER_POINTER: u64 = 0x4b0c50;
const UNREGISTER_POINTER: u64 = 0x4b0c58;
const OPERATOR_MUL_ASSIGN: u64 = 0x322130; // CMatrix::operator*=
const GOT_CACHE: u64 = 0x7fada0; // CCollision::ms_colModelCache
const GOT_EARLY_OUT: u64 = 0x7fae28; // gEarlyOutPolyBoxTest

extern "C" {
    fn imp___cxa_guard_acquire(c: *mut Cpu);
    fn imp___cxa_guard_release(c: *mut Cpu);
}

#[inline]
unsafe fn v3(p: u64) -> V {
    [rf32(p), rf32(p + 4), rf32(p + 8)]
}
#[inline]
unsafe fn put(p: u64, v: &[f32]) {
    for (i, x) in v.iter().enumerate() {
        w32f(p + 4 * i as u64, *x);
    }
}
#[inline]
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
/// CrossProduct.
#[inline]
fn cross(a: V, b: V) -> V {
    let [ax, ay, az] = a;
    let [bx, by, bz] = b;
    [fma(ay, bz, by * -az), fma(-ax, bz, az * bx), fma(ax, by, bx * -ay)]
}
/// The dot product as the original adds it up: y first, then x and z fused.
#[inline]
fn dot(a: V, b: V) -> f32 {
    fma(a[2], b[2], fma(a[0], b[0], a[1] * b[1]))
}
/// operator*(CMatrix, CVector): rotate and translate.
unsafe fn transform(m: u64, v: V) -> V {
    let f = |k: u64| unsafe { rf32(m + 4 * k) };
    core::array::from_fn(|j| {
        let j = j as u64;
        fma(f(8 + j), v[2], fma(f(j), v[0], f(4 + j) * v[1])) + f(12 + j)
    })
}
/// Multiply3x3(CMatrix, CVector): rotate only.
unsafe fn rotate(m: u64, v: V) -> V {
    let f = |k: u64| unsafe { rf32(m + 4 * k) };
    core::array::from_fn(|j| {
        let j = j as u64;
        fma(f(8 + j), v[2], fma(f(j), v[0], f(4 + j) * v[1]))
    })
}
/// The inverse of a rotation and translation matrix: transpose, then rotate the negated position.
unsafe fn invert(m: u64) -> [f32; 16] {
    let f = |o: u64| unsafe { rf32(m + o) };
    let mut out = [0.0f32; 16];
    for row in 0..3u64 {
        for j in 0..3u64 {
            out[(row * 4 + j) as usize] = f(16 * j + 4 * row);
        }
    }
    for j in 0..3u64 {
        // column j of the output's translation comes from row j of the input
        let a = fma(f(16 * j), f(0x30), 0.0);
        let b = fma(f(16 * j + 4), f(0x34), a);
        out[12 + j as usize] = fma(-f(16 * j + 8), f(0x38), -b);
    }
    out[15] = 1.0;
    out
}

/// The initialisation of a function-local static, as the compiler emits it.
unsafe fn once(c: *mut Cpu, guard: u64, init: impl FnOnce()) {
    if r8(guard) & 1 != 0 {
        return;
    }
    let mut cpu: Cpu = *c;
    cpu.x[0] = guard;
    imp___cxa_guard_acquire(&mut cpu);
    if cpu.x[0] as u32 != 0 {
        init();
        cpu = *c;
        cpu.x[0] = guard;
        imp___cxa_guard_release(&mut cpu);
    }
}
/// A static CMatrix: no RslMatrix attached and nothing to destroy (the registered destructor does nothing with that).
unsafe fn static_matrix(c: *mut Cpu, matrix: u64, guard: u64) {
    once(c, guard, || unsafe {
        let flags = r64(matrix + 0x48);
        w64(matrix + 0x40, 0);
        w64(matrix + 0x48, flags & !1);
    });
}

// ---- geometry ------------------------------------------------------------------------------------------------------

/// A triangle's plane: unit normal and distance.
#[inline]
unsafe fn plane_of(plane: u64) -> (V, f32) {
    let k = 1.0 / 4096.0;
    (
        [ri16(plane) as f32 * k, ri16(plane + 2) as f32 * k, ri16(plane + 4) as f32 * k],
        ri16(plane + 6) as f32 * (1.0 / 128.0),
    )
}
#[inline]
unsafe fn vertex(verts: u64, offset: u64) -> V {
    let p = verts + offset;
    let k = 1.0 / 128.0;
    [ri16(p) as f32 * k, ri16(p + 2) as f32 * k, ri16(p + 4) as f32 * k]
}
#[inline]
unsafe fn corners(verts: u64, tri: u64) -> [V; 3] {
    [vertex(verts, r16(tri) as u64), vertex(verts, r16(tri + 2) as u64), vertex(verts, r16(tri + 4) as u64)]
}
/// The two axes a triangle is projected on and the winding of its corners, from the plane's dominant direction.
#[inline]
fn axes(direction: u8) -> (usize, usize, usize, usize) {
    match direction {
        1 => (1, 2, 1, 2),
        2 => (2, 0, 2, 1),
        3 => (2, 0, 1, 2),
        4 => (0, 1, 2, 1),
        5 => (0, 1, 1, 2),
        _ => (1, 2, 2, 1),
    }
}
/// Is the point inside the triangle, seen along the dominant axis?
fn in_triangle(point: V, t: &[V; 3], direction: u8) -> bool {
    let (u, w, i, j) = axes(direction);
    let (pu, pw) = (point[u], point[w]);
    let (au, aw) = (t[0][u], t[0][w]);
    let (bu, bw) = (t[i][u], t[i][w]);
    let (cu, cw) = (t[j][u], t[j][w]);
    if fma(bu - au, pw - aw, (pu - au) * -(bw - aw)) < 0.0 {
        return false;
    }
    if fma(cu - au, pw - aw, (pu - au) * -(cw - aw)) > 0.0 {
        return false;
    }
    !(fma(cu - bu, pw - bw, (pu - bu) * -(cw - bw)) < 0.0)
}

pub(crate) unsafe fn test_sphere_triangle(sphere: u64, verts: u64, tri: u64, plane: u64) -> bool {
    let (n, d) = plane_of(plane);
    let s = v3(sphere);
    let radius = rf32(sphere + 0xc);
    let mut distance = fma(s[2], n[2], fma(n[0], s[0], n[1] * s[1])) - d;
    if distance < 0.0 {
        distance = -distance;
    }
    let [a, b, cc] = corners(verts, tri);
    if distance > radius {
        return false;
    }
    let mut count = 0;
    let mut near = a;
    // is the centre on the same side of each edge as the opposite corner?
    if dot(cross(sub(cc, b), sub(s, b)), cross(sub(cc, b), sub(a, b))) >= 0.0 {
        count = 1;
    }
    if dot(cross(sub(cc, a), sub(s, a)), cross(sub(cc, a), sub(b, a))) >= 0.0 {
        if count == 0 {
            near = b;
        }
        count += 1;
    }
    if dot(cross(sub(b, a), sub(s, a)), cross(sub(b, a), sub(cc, a))) >= 0.0 {
        if count == 0 {
            near = cc;
        }
        count += 1;
    }
    match count {
        0 => false,
        1 => {
            let (dx, dy, dz) = (s[0] - near[0], s[1] - near[1], s[2] - near[2]);
            fma(dz, dz, fma(dx, dx, dy * dy)) <= radius * radius
        }
        _ => true,
    }
}

pub(crate) unsafe fn process_sphere_sphere(a: u64, b: u64, col: u64, dist: u64) -> bool {
    let (pa, pb) = (v3(a), v3(b));
    let (dx, dy, dz) = (pa[0] - pb[0], pa[1] - pb[1], pa[2] - pb[2]);
    if dx == 0.0 && dy == 0.0 && dz == 0.0 {
        return false;
    }
    let best = rf32(dist);
    let ra = rf32(a + 0xc);
    let len2 = fma(dz, dz, fma(dx, dx, dy * dy));
    let len = sqrt(len2);
    let gap = len - rf32(b + 0xc);
    let t = fmax(gap, 0.0);
    let t2 = t * t;
    if !(t2 < best && t < ra) {
        return false;
    }
    let depth = ra - gap;
    let (mut nx, mut ny, mut nz) = (1.0, dy, dz);
    if !(len2 <= 0.0) {
        let inv = 1.0 / len;
        nx = dx * inv;
        ny = dy * inv;
        nz = dz * inv;
    }
    w32f(col + 0x14, nx);
    put(col + 0x18, &[ny, nz]);
    w32f(col + 0xc, 1.0);
    w32f(col + 0x20, 1.0);
    w32f(col, pa[0] - t * nx);
    put(col + 4, &[pa[1] - ny * t, pa[2] - nz * t]);
    w16(col + 0x24, r16(a + 0x10));
    let surface = r16(b + 0x10);
    w32f(col + 0x10, depth);
    w16(col + 0x26, surface);
    w32f(dist, t2);
    true
}

unsafe fn box_point(sphere: u64, bx: u64, col: u64, depth: f32, normal: V, point: V) {
    put(col, &point);
    put(col + 0x14, &normal);
    w32f(col + 0xc, 1.0);
    w32f(col + 0x20, 1.0);
    w32f(col + 0x10, depth);
    w16(col + 0x24, r16(sphere + 0x10));
    w16(col + 0x26, r16(bx + 0x20));
}

pub(crate) unsafe fn process_sphere_box(sphere: u64, bx: u64, col: u64, dist: u64) -> bool {
    let s = v3(sphere);
    let r = rf32(sphere + 0xc);
    let min = v3(bx);
    let max = v3(bx + 0x10);
    for k in 0..3 {
        if s[k] + r < min[k] || s[k] - r > max[k] {
            return false;
        }
    }
    let below: [bool; 3] = core::array::from_fn(|k| s[k] < min[k]);
    let above: [bool; 3] = core::array::from_fn(|k| !below[k] && s[k] > max[k]);
    if below.iter().chain(above.iter()).any(|&b| b) {
        // the centre is outside: the closest point of the box
        let p: V = core::array::from_fn(|k| if below[k] { min[k] } else if above[k] { max[k] } else { s[k] });
        let (dx, dy, dz) = (s[0] - p[0], s[1] - p[1], s[2] - p[2]);
        let best = rf32(dist);
        let d2 = fma(dz, dz, fma(dx, dx, dy * dy));
        if !(d2 < best) {
            return false;
        }
        let len = sqrt(d2);
        put(col, &p);
        w32f(col + 0xc, 1.0);
        w32f(col + 0x20, 1.0);
        let inv = 1.0 / len;
        put(col + 0x14, &[dx * inv, dy * inv, dz * inv]);
        w16(col + 0x24, r16(sphere + 0x10));
        w16(col + 0x26, r16(bx + 0x20));
        w32f(col + 0x10, rf32(sphere + 0xc) - len);
        w32f(dist, d2);
        return true;
    }
    // the centre is inside: push out through the nearest face (the distance is not updated)
    let from_mid: V = core::array::from_fn(|k| s[k] - (max[k] + min[k]) * 0.5);
    let d: V = core::array::from_fn(|k| if from_mid[k] > 0.0 { max[k] - s[k] } else { s[k] - min[k] });
    let axis = if d[0] < d[1] && d[0] < d[2] {
        0
    } else if d[1] < d[0] && d[1] < d[2] {
        1
    } else {
        2
    };
    if !(d[axis] * d[axis] > rf32(dist)) {
        return false;
    }
    let mut point = s;
    let mut normal = [0.0f32; 3];
    if !(from_mid[axis] > 0.0) {
        for k in 0..3 {
            point[k] = if k == axis { s[k] + r } else { s[k] + 0.0 };
        }
        normal[axis] = -1.0;
    } else {
        point[axis] = s[axis] - r;
        normal[axis] = 1.0;
    }
    box_point(sphere, bx, col, d[axis], normal, point);
    true
}

pub(crate) unsafe fn process_sphere_triangle(sphere: u64, verts: u64, tri: u64, plane: u64, col: u64, dist: u64) -> bool {
    let (n, _) = plane_of(plane);
    let s = v3(sphere);
    let signed = fma(s[2], n[2], fma(s[0], n[0], n[1] * s[1])) + ri16(plane + 6) as f32 * (-1.0 / 128.0);
    let flat = if signed < 0.0 { -signed } else { signed };
    if flat > rf32(sphere + 0xc) {
        return false;
    }
    let signed2 = signed * signed;
    if signed2 > rf32(dist) {
        return false;
    }
    let [a, b, cc] = corners(verts, tri);
    // the triangle in its own plane: u along AB, v across
    let ab = sub(b, a);
    let len = sqrt(fma(ab[2], ab[2], fma(ab[0], ab[0], ab[1] * ab[1])));
    let inv = 1.0 / len;
    let u: V = [ab[0] * inv, ab[1] * inv, ab[2] * inv];
    let v = cross(u, n);
    let ac = sub(cc, a);
    let ap = sub(s, a);
    let along_u = fma(u[0], ac[0], ac[1] * u[1]);
    let p_u = fma(u[0], ap[0], u[1] * ap[1]);
    let p_v = fma(v[0], ap[0], v[1] * ap[1]);
    let c_v = fma(v[0], ac[0], ac[1] * v[1]);
    let neg_cx = fma(-u[2], ac[2], -along_u);
    let cx = fma(u[2], ac[2], along_u);
    let px = fma(u[2], ap[2], p_u);
    let py = fma(v[2], ap[2], p_v);
    let cy = fma(v[2], ac[2], c_v);
    let neg_cy = fma(-v[2], ac[2], -c_v);
    let edge_ab = fma(len, py, px * -0.0);
    let edge_ac = fma(cy, px, py * neg_cx);
    let edge_bc = fma(cx - len, py, (px - len) * neg_cy);
    let inside = (edge_ab >= 0.0) as u32 + (edge_ac >= 0.0) as u32 + (edge_bc >= 0.0) as u32;
    let distance_to = |p: V| {
        let (x, y, z) = (s[0] - p[0], s[1] - p[1], s[2] - p[2]);
        sqrt(fma(z, z, fma(x, x, y * y)))
    };
    let (q, best): (V, f32) = match inside {
        3 => ([s[0] - signed * n[0], s[1] - signed * n[1], s[2] - signed * n[2]], flat),
        1 => {
            // two edges are behind: the corner they share
            let q = if edge_ab >= 0.0 {
                cc
            } else if edge_ac >= 0.0 {
                b
            } else {
                a
            };
            (q, distance_to(q))
        }
        2 => {
            // one edge is behind: the closest point of that edge
            let (from, to, along, len2, height, corner_from, corner_to): (V, V, f32, f32, f32, V, V);
            if !(edge_ab >= 0.0) {
                let s16 = py * 0.0;
                len2 = fma(len, len, 0.0);
                along = fma(px, len, s16);
                height = edge_ab;
                from = a;
                to = sub(b, a);
                corner_from = a;
                corner_to = b;
            } else if !(edge_ac >= 0.0) {
                let cy2 = cy * cy;
                len2 = fma(cx, cx, cy2);
                along = fma(px, cx, py * cy);
                height = fma(py, cx, cy * -px);
                from = a;
                to = sub(cc, a);
                corner_from = a;
                corner_to = cc;
            } else {
                let cy2 = cy * cy;
                len2 = fma(cx - len, cx - len, cy2);
                along = fma(px - len, cx - len, cy * py);
                height = edge_bc;
                from = b;
                to = sub(cc, b);
                corner_from = b;
                corner_to = cc;
            }
            let t = along / len2;
            if t <= 0.0 {
                (corner_from, distance_to(corner_from))
            } else if t >= 1.0 {
                (corner_to, distance_to(corner_to))
            } else {
                let h = height / sqrt(len2);
                let best = sqrt(fma(h, h, signed2));
                ([from[0] + to[0] * t, from[1] + to[1] * t, from[2] + to[2] * t], best)
            }
        }
        _ => return false,
    };
    if !(best < rf32(sphere + 0xc)) {
        return false;
    }
    let best2 = best * best;
    if !(best2 < rf32(dist)) {
        return false;
    }
    let (dx, dy, dz) = (s[0] - q[0], s[1] - q[1], s[2] - q[2]);
    let len2 = fma(dz, dz, fma(dx, dx, dy * dy));
    let mut normal = [1.0, dy, dz];
    if !(len2 <= 0.0) {
        let inv = 1.0 / sqrt(len2);
        normal = [dx * inv, dy * inv, dz * inv];
    }
    put(col, &q);
    put(col + 0x14, &normal[..2]);
    w32f(col + 0xc, 1.0);
    w32f(col + 0x1c, normal[2]);
    w32f(col + 0x20, 1.0);
    w16(col + 0x24, r16(sphere + 0x10));
    let surface = r8(tri + 6);
    w8(col + 0x27, 0);
    w8(col + 0x26, surface);
    w32f(col + 0x10, rf32(sphere + 0xc) - best);
    w32f(dist, best2);
    true
}

unsafe fn test_line_box(line: u64, bx: u64) -> bool {
    let s = v3(line);
    let e = v3(line + 0x10);
    let min = v3(bx);
    let max = v3(bx + 0x10);
    let within = |p: V, k: usize| p[k] > min[k] && p[k] < max[k];
    if (0..3).all(|k| within(s, k)) || (0..3).all(|k| within(e, k)) {
        return true;
    }
    // does the segment cross one of the six faces?
    for k in 0..3 {
        for high in [false, true] {
            let (a, b) = if high {
                (s[k] - max[k], e[k] - max[k])
            } else {
                (min[k] - s[k], min[k] - e[k])
            };
            if a * b < 0.0 {
                let t = a / (a - b);
                let p: V = core::array::from_fn(|j| fma(e[j] - s[j], t, s[j]));
                if (0..3).all(|j| j == k || within(p, j)) {
                    return true;
                }
            }
        }
    }
    false
}

fn test_line_sphere(s: V, e: V, centre: V, radius: f32) -> bool {
    let (dx, dy, dz) = (e[0] - s[0], e[1] - s[1], e[2] - s[2]);
    let s2 = fma(s[2], s[2], fma(s[0], s[0], s[1] * s[1]));
    let c2 = fma(centre[2], centre[2], fma(centre[0], centre[0], centre[1] * centre[1]));
    let sc = fma(centre[2], s[2], fma(centre[0], s[0], s[1] * centre[1]));
    let dot = fma(centre[2] - s[2], dz, fma(centre[0] - s[0], dx, dy * (centre[1] - s[1])));
    let len = sqrt(fma(dz, dz, fma(dx, dx, dy * dy)));
    let a = len * len;
    let b = dot * -2.0;
    let cc = fma(sc, -2.0, s2 + c2) - radius * radius;
    let disc = fma(a * -4.0, cc, b * b);
    if disc < 0.0 {
        return false;
    }
    let t = (-b - sqrt(disc)) / (a + a);
    !(t < 0.0) && !(t > 1.0)
}

unsafe fn dist_to_line(start: u64, end: u64, point: u64) -> f32 {
    let (s, e, p) = (v3(start), v3(end), v3(point));
    let (dx, dy, dz) = (e[0] - s[0], e[1] - s[1], e[2] - s[2]);
    let (px, py, pz) = (p[0] - s[0], p[1] - s[1], p[2] - s[2]);
    let dot = fma(pz, dz, fma(px, dx, dy * py));
    if dot <= 0.0 {
        return sqrt(fma(pz, pz, fma(px, px, py * py)));
    }
    let len2 = fma(dz, dz, fma(dx, dx, dy * dy));
    if dot >= len2 {
        let (x, y, z) = (p[0] - e[0], p[1] - e[1], p[2] - e[2]);
        return sqrt(fma(z, z, fma(x, x, y * y)));
    }
    let across = fma(pz, pz, fma(px, px, py * py)) - dot * dot / len2;
    if across <= 0.0 {
        0.0
    } else {
        sqrt(across)
    }
}

pub(crate) unsafe fn process_line_sphere(line: u64, sphere: u64, col: u64, dist: u64) -> bool {
    let c = v3(sphere);
    let r = rf32(sphere + 0xc);
    let s = v3(line);
    let e = v3(line + 0x10);
    let (dx, dy, dz) = (e[0] - s[0], e[1] - s[1], e[2] - s[2]);
    let (cx, cy, cz) = (c[0] - s[0], c[1] - s[1], c[2] - s[2]);
    let dot = fma(cz, dz, fma(cx, dx, dy * cy));
    let c2 = fma(cz, cz, fma(cx, cx, cy * cy));
    let a = fma(dz, dz, fma(dx, dx, dy * dy));
    let disc = fma(-a, c2 - r * r, dot * dot);
    if disc < 0.0 {
        return false;
    }
    let root = sqrt(disc);
    let best = rf32(dist);
    let t = (dot - root) / a;
    if !(!(t < 0.0) && !(t > 1.0) && t < best) {
        return false;
    }
    let p: V = [s[0] + dx * t, s[1] + dy * t, s[2] + dz * t];
    let mut n: V = [1.0, p[1] - c[1], p[2] - c[2]];
    let nx = p[0] - c[0];
    let len2 = fma(n[2], n[2], fma(nx, nx, n[1] * n[1]));
    if !(len2 <= 0.0) {
        let inv = 1.0 / sqrt(len2);
        n = [nx * inv, n[1] * inv, n[2] * inv];
    }
    put(col, &p);
    put(col + 0x14, &n[..2]);
    w32f(col + 0xc, 1.0);
    w32f(col + 0x1c, n[2]);
    w32f(col + 0x20, 1.0);
    let surface = r16(sphere + 0x10);
    w16(col + 0x24, 0);
    w16(col + 0x26, surface);
    w32f(dist, t);
    true
}

/// TestVerticalLineBox, with the line's two ends already read.
fn vertical_line_box(x: f32, y: f32, z0: f32, z1: f32, min: V, max: V) -> bool {
    if !(x > min[0] && y > min[1] && x < max[0] && y < max[1]) {
        return false;
    }
    let (low, high) = if z0 < z1 { (z0, z1) } else { (z1, z0) };
    !(low > max[2]) && !(high < min[2])
}

pub(crate) unsafe fn process_line_box(line: u64, bx: u64, col: u64, dist: u64) -> bool {
    let s = v3(line);
    let e = v3(line + 0x10);
    let min = v3(bx);
    let max = v3(bx + 0x10);
    let mut best = 1.0f32;
    let mut point = [0.0f32; 3];
    let mut normal = [0.0f32; 3];
    let within = |p: V, k: usize| p[k] > min[k] && p[k] < max[k];
    for k in 0..3 {
        for high in [false, true] {
            let (a, b) = if high {
                (s[k] - max[k], e[k] - max[k])
            } else {
                (min[k] - s[k], min[k] - e[k])
            };
            if a * b < 0.0 {
                let t = a / (a - b);
                let mut p: V = core::array::from_fn(|j| fma(e[j] - s[j], t, s[j]));
                if (0..3).all(|j| j == k || within(p, j)) && t < best {
                    p[k] = if high { max[k] } else { min[k] };
                    point = p;
                    best = t;
                    normal = [0.0; 3];
                    normal[k] = if high { 1.0 } else { -1.0 };
                }
            }
        }
    }
    let old = rf32(dist);
    if best < old {
        put(col, &point);
        put(col + 0x14, &normal[..2]);
        w32f(col + 0xc, 1.0);
        w32f(col + 0x1c, normal[2]);
        w32f(col + 0x20, 1.0);
        let surface = r16(bx + 0x20);
        w16(col + 0x24, 0);
        w16(col + 0x26, surface);
        w32f(dist, best);
    }
    best < old
}

/// Where the segment meets a triangle's plane, if its ends are on opposite sides: the parameter and the point.
unsafe fn cross_plane(line: u64, plane: u64) -> Option<(f32, V, V)> {
    let (n, d) = plane_of(plane);
    let s = v3(line);
    let e = v3(line + 0x10);
    let from = fma(s[2], n[2], fma(s[0], n[0], n[1] * s[1])) - d;
    let to = fma(e[2], n[2], fma(e[0], n[0], n[1] * e[1])) - d;
    if !(from * to < 0.0) {
        return None;
    }
    let (dx, dy, dz) = (e[0] - s[0], e[1] - s[1], e[2] - s[2]);
    let num = fma(-n[2], s[2], fma(-n[1], s[1], fma(-n[0], s[0], d)));
    let den = fma(n[2], dz, fma(n[0], dx, n[1] * dy));
    let t = num / den;
    Some((t, [s[0] + dx * t, s[1] + dy * t, s[2] + dz * t], n))
}

pub(crate) unsafe fn test_line_triangle(line: u64, verts: u64, tri: u64, plane: u64) -> bool {
    match cross_plane(line, plane) {
        Some((_, p, _)) => in_triangle(p, &corners(verts, tri), r8(plane + 8)),
        None => false,
    }
}

unsafe fn triangle_point(col: u64, tri: u64, point: V, n: V) {
    put(col, &point);
    w32f(col + 0xc, 1.0);
    put(col + 0x14, &n);
    w32f(col + 0x20, 1.0);
    let surface = r8(tri + 6);
    w8(col + 0x27, 0);
    w16(col + 0x24, 0);
    w8(col + 0x26, surface);
}

pub(crate) unsafe fn process_line_triangle(line: u64, verts: u64, tri: u64, plane: u64, col: u64, dist: u64) -> bool {
    let Some((t, p, n)) = cross_plane(line, plane) else {
        return false;
    };
    if !in_triangle(p, &corners(verts, tri), r8(plane + 8)) || !(t < rf32(dist)) {
        return false;
    }
    triangle_point(col, tri, p, n);
    w32f(dist, t);
    true
}

pub(crate) unsafe fn process_vertical_line_triangle(
    line: u64, verts: u64, tri: u64, plane: u64, col: u64, dist: u64, poly: u64,
) -> bool {
    let t = corners(verts, tri);
    let s = v3(line);
    // all three corners to one side in x or in y
    for k in 0..2 {
        if s[k] < t[0][k] {
            if s[k] < t[1][k] && s[k] < t[2][k] {
                return false;
            }
        } else if s[k] > t[1][k] && s[k] > t[2][k] {
            return false;
        }
    }
    let (n, d) = plane_of(plane);
    let e = v3(line + 0x10);
    let from = fma(s[2], n[2], fma(s[0], n[0], n[1] * s[1])) - d;
    let to = fma(e[2], n[2], fma(e[0], n[0], n[1] * e[1])) - d;
    if !(from * to <= 0.0) {
        return false;
    }
    let dz = e[2] - s[2];
    let num = fma(-n[2], s[2], fma(-n[1], s[1], fma(-n[0], s[0], d)));
    let at = num / (n[2] * dz);
    let z = fma(dz, at, s[2]);
    if !in_triangle([s[0], s[1], z], &t, r8(plane + 8)) || !(at < rf32(dist)) {
        return false;
    }
    put(col + 0x14, &n);
    w32f(col + 0xc, 1.0);
    w32f(col + 0x20, 1.0);
    let (x, y) = (s[0] + (e[0] - s[0]) * at, s[1] + (e[1] - s[1]) * at);
    w32f(col + 8, s[2] + dz * at);
    put(col, &[x, y]);
    let surface = r8(tri + 6);
    w8(col + 0x27, 0);
    w16(col + 0x24, 0);
    w8(col + 0x26, surface);
    if poly != 0 {
        for (i, v) in t.iter().enumerate() {
            put(poly + 0x10 * i as u64, &[v[0], v[1], v[2], 1.0]);
        }
        w8(poly + 0x30, 1);
    }
    w32f(dist, at);
    true
}

unsafe fn stored_poly_still_valid(pos: u64, z_end: f32, col: u64, poly: u64) -> bool {
    if r8(poly + 0x30) == 0 {
        return false;
    }
    let t = [v3(poly), v3(poly + 0x10), v3(poly + 0x20)];
    let p = v3(pos);
    let raw = cross(sub(t[2], t[0]), sub(t[1], t[0]));
    let mut n: V = [1.0, raw[1], raw[2]];
    let len2 = fma(raw[2], raw[2], fma(raw[0], raw[0], raw[1] * raw[1]));
    if !(len2 <= 0.0) {
        let inv = 1.0 / sqrt(len2);
        n = [raw[0] * inv, raw[1] * inv, raw[2] * inv];
    }
    let abs = |v: f32| if v < 0.0 { -v } else { v };
    let (ax, ay, az) = (abs(n[0]), abs(n[1]), abs(n[2]));
    let d = fma(n[2], t[0][2], fma(n[0], t[0][0], n[1] * t[0][1]));
    // the dominant axis and its sign, numbered like CColTrianglePlane's (0 stands for the sixth)
    let direction: u8 = if ax > ay && ax > az {
        if !(n[0] > 0.0) { 1 } else { 0 }
    } else if ay > az {
        if n[1] > 0.0 { 2 } else { 3 }
    } else if n[2] > 0.0 {
        4
    } else {
        5
    };
    let along = fma(p[2], n[2], fma(p[0], n[0], p[1] * n[1])) - d;
    let along_end = fma(z_end, n[2], fma(p[0], n[0], p[1] * n[1])) - d;
    if !(along_end * along <= 0.0) {
        w8(poly + 0x30, 0);
        return false;
    }
    let zy = p[1] - p[1];
    let zx = p[0] - p[0];
    let num = fma(-n[2], p[2], fma(-n[1], p[1], fma(-n[0], p[0], d)));
    let dz = z_end - p[2];
    let den = fma(n[2], dz, fma(n[0], zx, zy * n[1]));
    let k = num / den;
    let q: V = [p[0] + zx * k, p[1] + zy * k, p[2] + dz * k];
    if !in_triangle(q, &t, direction) {
        w8(poly + 0x30, 0);
        return false;
    }
    put(col, &q);
    w32f(col + 0xc, 1.0);
    true
}

// ---- pure ports ----------------------------------------------------------------------------------------------------

// Update, LoadCollisionWhenINeedIt: empty
change!(G_3a66d8, G_3a66d8_orig, None, |a| [], |c| {});
change!(G_3a688c, G_3a688c_orig, None, |a| [], |c| {});

// TestSphereTriangle
change!(G_3aa970, G_3aa970_orig, W0, |a| [], |c| {
    let hit = test_sphere_triangle(c.x[0], c.x[1], c.x[2], c.x[3]);
    c.set_w(0, hit as u32);
});
// ProcessSphereSphere
change!(G_3aafc4, G_3aafc4_orig, W0, |a| [(a.x[2], 0x28), (a.x[3], 4)], |c| {
    let hit = process_sphere_sphere(c.x[0], c.x[1], c.x[2], c.x[3]);
    c.set_w(0, hit as u32);
});
// ProcessSphereBox
change!(G_3ab0b0, G_3ab0b0_orig, W0, |a| [(a.x[2], 0x28), (a.x[3], 4)], |c| {
    let hit = process_sphere_box(c.x[0], c.x[1], c.x[2], c.x[3]);
    c.set_w(0, hit as u32);
});
// TestPillWithSpheresInColModel(line, radius, matrix, model)
change!(G_3ab5ac, G_3ab5ac_orig, W0, |a| [], |c| {
    let (line, matrix, model, radius) = (c.x[0], c.x[1], c.x[2], c.s(0));
    let inverse = invert(matrix);
    let m = inverse.as_ptr() as u64;
    let s = transform(m, v3(line));
    let e = transform(m, v3(line + 0x10));
    let local = [s[0], s[1], s[2], 1.0, e[0], e[1], e[2], 1.0];
    let min = v3(model + 0x10);
    let max = v3(model + 0x20);
    let bx = [
        min[0] - radius, min[1] - radius, min[2] - radius, 0.0,
        max[0] + radius, max[1] + radius, max[2] + radius, 0.0,
    ];
    let mut hit = false;
    if test_line_box(local.as_ptr() as u64, bx.as_ptr() as u64) {
        let count = ri16(model + 0x30);
        if count >= 1 {
            let spheres = r64(model + 0x40);
            hit = (0..count as u64).any(|i| {
                let sphere = spheres + 0x20 * i;
                test_line_sphere(s, e, v3(sphere), rf32(sphere + 0xc) + radius)
            });
        }
    }
    c.set_w(0, hit as u32);
});
// TestLineBox
change!(G_3ab838, G_3ab838_orig, W0, |a| [], |c| {
    let hit = test_line_box(c.x[0], c.x[1]);
    c.set_w(0, hit as u32);
});
// TestLineSphere
change!(G_3abaf4, G_3abaf4_orig, W0, |a| [], |c| {
    let (line, sphere) = (c.x[0], c.x[1]);
    let hit = test_line_sphere(v3(line), v3(line + 0x10), v3(sphere), rf32(sphere + 0xc));
    c.set_w(0, hit as u32);
});
// ProcessSphereTriangle
change!(G_3abbd0, G_3abbd0_orig, W0, |a| [(a.x[4], 0x28), (a.x[5], 4)], |c| {
    let hit = process_sphere_triangle(c.x[0], c.x[1], c.x[2], c.x[3], c.x[4], c.x[5]);
    c.set_w(0, hit as u32);
});
// DistToLine
change!(G_3ac12c, G_3ac12c_orig, S0, |a| [], |c| {
    let d = dist_to_line(c.x[0], c.x[1], c.x[2]);
    c.set_s(0, d);
});
// ProcessLineSphere
change!(G_3ac1e0, G_3ac1e0_orig, W0, |a| [(a.x[2], 0x28), (a.x[3], 4)], |c| {
    let hit = process_line_sphere(c.x[0], c.x[1], c.x[2], c.x[3]);
    c.set_w(0, hit as u32);
});
// TestVerticalLineBox
change!(G_3ac304, G_3ac304_orig, W0, |a| [], |c| {
    let (line, bx) = (c.x[0], c.x[1]);
    let s = v3(line);
    let hit = vertical_line_box(s[0], s[1], s[2], rf32(line + 0x18), v3(bx), v3(bx + 0x10));
    c.set_w(0, hit as u32);
});
// ProcessLineBox
change!(G_3ac380, G_3ac380_orig, W0, |a| [(a.x[2], 0x28), (a.x[3], 4)], |c| {
    let hit = process_line_box(c.x[0], c.x[1], c.x[2], c.x[3]);
    c.set_w(0, hit as u32);
});
// TestLineTriangle
change!(G_3ac690, G_3ac690_orig, W0, |a| [], |c| {
    let hit = test_line_triangle(c.x[0], c.x[1], c.x[2], c.x[3]);
    c.set_w(0, hit as u32);
});
// ProcessLineTriangle
change!(G_3ac968, G_3ac968_orig, W0, |a| [(a.x[4], 0x28), (a.x[5], 4)], |c| {
    let hit = process_line_triangle(c.x[0], c.x[1], c.x[2], c.x[3], c.x[4], c.x[5]);
    c.set_w(0, hit as u32);
});
// ProcessVerticalLineTriangle
change!(G_3ad758, G_3ad758_orig, W0, |a| [(a.x[4], 0x28), (a.x[5], 4), (a.x[6], 0x31)], |c| {
    let hit = process_vertical_line_triangle(c.x[0], c.x[1], c.x[2], c.x[3], c.x[4], c.x[5], c.x[6]);
    c.set_w(0, hit as u32);
});
// IsStoredPolyStillValidVerticalLine(pos, z, colpoint, poly)
change!(G_3ae090, G_3ae090_orig, W0, |a| [(a.x[1], 0x10), (a.x[2] + 0x30, 1)], |c| {
    let hit = stored_poly_still_valid(c.x[0], c.s(0), c.x[1], c.x[2]);
    c.set_w(0, hit as u32);
});

// ---- the triangle plane cache --------------------------------------------------------------------------------------
// ms_colModelCache is a CLinkList: used head +0x00, used tail +0x18, free head +0x30, free tail +0x48.
// A CLink is {item, prev +8, next +0x10}.

unsafe fn unlink(link: u64) {
    w64(r64(link + 0x10) + 8, r64(link + 8));
    w64(r64(link + 8) + 0x10, r64(link + 0x10));
}
unsafe fn link_after(link: u64, head: u64) {
    w64(link + 0x10, r64(head + 0x10));
    w64(r64(head + 0x10) + 8, link);
    w64(link + 8, head);
    w64(head + 0x10, link);
}

// CalculateTrianglePlanes(model): move the model's cache entry to the front, or take one (the least recently used one
// if none is free) and compute the planes
effect!(G_3aadac, |c, a| {
    let model = a.x[0];
    if r16(model + 0x34) == 0 {
        return;
    }
    let cache = got(GOT_CACHE);
    if r64(model + 0x70) != 0 {
        let link = call(c, GET_LINK_PTR, &[model]).0;
        unlink(link);
        link_after(link, cache);
        return;
    }
    let tail = cache + 0x48;
    let mut link = r64(cache + 0x40);
    if link != tail {
        let (next, prev) = (r64(link + 8), r64(link + 0x10));
        w64(link, model);
        w64(prev + 8, next);
        let (p, n) = (r64(link + 8), r64(link + 0x10));
        w64(p + 0x10, n);
        link_after(link, cache);
    }
    if link == tail || link == 0 {
        link = r64(cache + 0x20);
        call(c, MODEL_REMOVE_PLANES, &[r64(link)]);
        call(c, UNREGISTER_POINTER, &[link, 0]);
        unlink(link);
        link_after(link, cache + 0x30);
        if link == tail {
            link = 0;
        } else {
            let (next, prev) = (r64(link + 8), r64(link + 0x10));
            w64(link, model);
            w64(prev + 8, next);
            let (p, n) = (r64(link + 8), r64(link + 0x10));
            w64(p + 0x10, n);
            link_after(link, cache);
        }
    }
    call(c, REGISTER_POINTER, &[link, 0, 1]);
    call(c, MODEL_CALC_PLANES, &[model]);
    call(c, SET_LINK_PTR, &[model, link]);
});
// RemoveTrianglePlanes(model)
effect!(G_3aaf10, |c, a| {
    let model = a.x[0];
    if r64(model + 0x70) == 0 {
        return;
    }
    let link = call(c, GET_LINK_PTR, &[model]).0;
    call(c, UNREGISTER_POINTER, &[link, 0]);
    unlink(link);
    let cache = got(GOT_CACHE);
    link_after(link, cache + 0x30);
    call(c, MODEL_REMOVE_PLANES, &[model]);
});

// ---- lines against a model -----------------------------------------------------------------------------------------

/// Surfaces a line of sight goes through, for the two flags.
fn ignored(surface: u8, see_through: bool, shoot_through: bool) -> bool {
    let bit = if surface <= 31 { 1u32 << surface } else { 0 };
    (see_through && bit & 0x8001_1180 != 0) || (shoot_through && bit & 0x8001_1100 != 0)
}

/// Call `f` for the triangles a line may touch: those of the groups whose box it crosses, or all of them.
/// Stops when `f` returns true.
unsafe fn line_triangles(line: u64, model: u64, mut f: impl FnMut(u64, u64) -> bool) -> bool {
    let count = ri16(model + 0x34);
    if count == 0 {
        return false;
    }
    let groups = r8(model + 0x37) as u64;
    if groups > 1 {
        for g in 0..groups {
            let group = r64(model + 0x58) + 0x24 * g;
            if !test_line_box(line, group) {
                continue;
            }
            let mut i = ri16(group + 0x20) as i64;
            if i > ri16(group + 0x22) as i64 {
                continue;
            }
            loop {
                if f((i * 8) as u64, (i * 10) as u64) {
                    return true;
                }
                if i >= ri16(group + 0x22) as i64 {
                    break;
                }
                i += 1;
            }
        }
    } else if count >= 1 {
        let mut i = 0i64;
        loop {
            if f(i as u64 * 8, i as u64 * 10) {
                return true;
            }
            i += 1;
            if i >= ri16(model + 0x34) as i64 {
                break;
            }
        }
    }
    false
}

/// The line in the model's space, in the function's static matrix.
unsafe fn model_space_line(c: *mut Cpu, line: u64, mat: u64, matrix: u64, guard: u64) -> [f32; 8] {
    static_matrix(c, matrix, guard);
    put(matrix, &invert(mat));
    let s = transform(matrix, v3(line));
    let e = transform(matrix, v3(line + 0x10));
    [s[0], s[1], s[2], 1.0, e[0], e[1], e[2], 1.0]
}

// TestLineOfSight(line, matrix, model, ignoreSeeThrough, ignoreShootThrough)
effect!(G_3acc94, |c, a| {
    let (line, mat, model) = (a.x[0], a.x[1], a.x[2]);
    let (see, shoot) = (a.w(3) & 1 != 0, a.w(4) & 1 != 0);
    let local = model_space_line(c, line, mat, G + 0x877520, G + 0x877580);
    let l = local.as_ptr() as u64;
    (*c).set_w(0, 0);
    if !test_line_box(l, model + 0x10) {
        return;
    }
    let spheres = ri16(model + 0x30);
    if spheres >= 1 {
        let (s, e) = (v3(l), v3(l + 0x10));
        for i in 0..spheres as u64 {
            let sphere = r64(model + 0x40) + 0x20 * i;
            if ignored(r8(sphere + 0x10), see, shoot) {
                continue;
            }
            if test_line_sphere(s, e, v3(sphere), rf32(sphere + 0xc)) {
                (*c).set_w(0, 1);
                return;
            }
        }
    }
    let boxes = ri16(model + 0x32);
    if boxes >= 1 {
        for i in 0..boxes as u64 {
            let bx = r64(model + 0x50) + 0x24 * i;
            if !ignored(r8(bx + 0x20), see, shoot) && test_line_box(l, bx) {
                (*c).set_w(0, 1);
                return;
            }
        }
    }
    call(c, CALC_PLANES, &[model]);
    let hit = line_triangles(l, model, |tri, plane| unsafe {
        let t = r64(model + 0x68).wrapping_add(tri);
        !ignored(r8(t + 6), see, shoot) && test_line_triangle(l, r64(model + 0x60), t, r64(model + 0x70).wrapping_add(plane))
    });
    (*c).set_w(0, hit as u32);
});

/// Bring a colpoint from the model's space back to the world.
unsafe fn to_world(mat: u64, col: u64) {
    let p = transform(mat, v3(col));
    put(col, &[p[0], p[1], p[2], 1.0]);
    let w = rf32(col + 0x20);
    let n = rotate(mat, v3(col + 0x14));
    put(col + 0x14, &[n[0], n[1], n[2], w]);
}

// ProcessLineOfSight(line, matrix, model, colpoint, dist, ignoreSeeThrough, ignoreShootThrough)
effect!(G_3ad210, |c, a| {
    let (line, mat, model, col, dist) = (a.x[0], a.x[1], a.x[2], a.x[3], a.x[4]);
    let (see, shoot) = (a.w(5) & 1 != 0, a.w(6) & 1 != 0);
    let local = model_space_line(c, line, mat, G + 0x877590, G + 0x8775f0);
    let l = local.as_ptr() as u64;
    (*c).set_w(0, 0);
    if !test_line_box(l, model + 0x10) {
        return;
    }
    let spheres = ri16(model + 0x30);
    let mut best = rf32(dist);
    let best_at = core::ptr::addr_of_mut!(best) as u64;
    if spheres >= 1 {
        for i in 0..spheres as u64 {
            let sphere = r64(model + 0x40) + 0x20 * i;
            if !ignored(r8(sphere + 0x10), see, shoot) {
                process_line_sphere(l, sphere, col, best_at);
            }
        }
    }
    let boxes = ri16(model + 0x32);
    if boxes >= 1 {
        for i in 0..boxes as u64 {
            let bx = r64(model + 0x50) + 0x24 * i;
            if !ignored(r8(bx + 0x20), see, shoot) {
                process_line_box(l, bx, col, best_at);
            }
        }
    }
    call(c, CALC_PLANES, &[model]);
    line_triangles(l, model, |tri, plane| unsafe {
        let t = r64(model + 0x68).wrapping_add(tri);
        if !ignored(r8(t + 6), see, shoot) {
            process_line_triangle(l, r64(model + 0x60), t, r64(model + 0x70).wrapping_add(plane), col, best_at);
        }
        false
    });
    let best = core::ptr::read_volatile(&best);
    if best < rf32(dist) {
        to_world(mat, col);
        w32f(dist, best);
        (*c).set_w(0, 1);
    }
});

const VERTICAL_POLY: u64 = G + 0x877600; // the function's static CStoredCollPoly
const VERTICAL_GUARD: u64 = G + 0x877638;

// ProcessVerticalLine(line, matrix, model, colpoint, dist, ignoreSurfaces7and8, unused, storedPoly)
effect!(G_3adb20, |c, a| {
    let (line, mat, model, col, dist, stored) = (a.x[0], a.x[1], a.x[2], a.x[3], a.x[4], a.x[7]);
    let skip = a.w(5) & 1 != 0;
    once(c, VERTICAL_GUARD, || unsafe {
        for i in 0..3 {
            put(VERTICAL_POLY + 0x10 * i, &[0.0, 0.0, 0.0, 1.0]);
        }
    });
    // the line in model space: the transposed rotation of the offset from the model
    let pos = v3(mat + 0x30);
    let into = |p: V| -> V {
        let d = sub(p, pos);
        core::array::from_fn(|j| unsafe {
            let row = mat + 0x10 * j as u64;
            fma(d[2], rf32(row + 8), fma(d[0], rf32(row), d[1] * rf32(row + 4)))
        })
    };
    let s = into(v3(line));
    let e = into(v3(line + 0x10));
    let local = [s[0], s[1], s[2], 1.0, e[0], e[1], e[2], 1.0];
    let l = local.as_ptr() as u64;
    (*c).set_w(0, 0);
    if !vertical_line_box(s[0], s[1], s[2], e[2], v3(model + 0x10), v3(model + 0x20)) {
        return;
    }
    let (low, high) = if s[2] < e[2] { (s[2], e[2]) } else { (e[2], s[2]) };
    let spheres = ri16(model + 0x30);
    let mut best = rf32(dist);
    let best_at = core::ptr::addr_of_mut!(best) as u64;
    if spheres >= 1 {
        for i in 0..spheres as u64 {
            let sphere = r64(model + 0x40) + 0x20 * i;
            if !(skip && r8(sphere + 0x10).wrapping_sub(7) < 2) {
                process_line_sphere(l, sphere, col, best_at);
            }
        }
    }
    let boxes = ri16(model + 0x32);
    if boxes >= 1 {
        for i in 0..boxes as u64 {
            let bx = r64(model + 0x50) + 0x24 * i;
            if !(skip && r8(bx + 0x20).wrapping_sub(7) < 2) {
                process_line_box(l, bx, col, best_at);
            }
        }
    }
    call(c, CALC_PLANES, &[model]);
    let count = ri16(model + 0x34);
    w8(VERTICAL_POLY + 0x30, 0);
    let triangle = |tri: i64| unsafe {
        let t = r64(model + 0x68).wrapping_add((tri * 8) as u64);
        if !(skip && r8(t + 6).wrapping_sub(7) < 2) {
            let plane = r64(model + 0x70).wrapping_add((tri * 10) as u64);
            process_vertical_line_triangle(l, r64(model + 0x60), t, plane, col, best_at, VERTICAL_POLY);
        }
    };
    if count != 0 {
        let groups = r8(model + 0x37) as u64;
        if groups > 1 {
            for g in 0..groups {
                let group = r64(model + 0x58) + 0x24 * g;
                let (min, max) = (v3(group), v3(group + 0x10));
                let over = s[0] > min[0] && s[1] > min[1] && s[0] < max[0] && s[1] < max[1];
                if !over || low > max[2] || high < min[2] {
                    continue;
                }
                let mut i = ri16(group + 0x20) as i64;
                if i > ri16(group + 0x22) as i64 {
                    continue;
                }
                loop {
                    triangle(i);
                    if i >= ri16(group + 0x22) as i64 {
                        break;
                    }
                    i += 1;
                }
            }
        } else if count >= 1 {
            let mut i = 0i64;
            loop {
                triangle(i);
                i += 1;
                if i >= ri16(model + 0x34) as i64 {
                    break;
                }
            }
        }
    }
    let best = core::ptr::read_volatile(&best);
    if !(best < rf32(dist)) {
        return;
    }
    to_world(mat, col);
    if stored != 0 && r8(VERTICAL_POLY + 0x30) != 0 {
        for i in 0..12 {
            w32(stored + 4 * i, r32(VERTICAL_POLY + 4 * i));
        }
        w8(stored + 0x30, r8(VERTICAL_POLY + 0x30));
        for i in 0..3 {
            let v = stored + 0x10 * i;
            let p = transform(mat, v3(v));
            put(v, &[p[0], p[1], p[2], 1.0]);
        }
    }
    w32f(dist, best);
    (*c).set_w(0, 1);
});

// ---- model against model -------------------------------------------------------------------------------------------

const A_SPHERES: u64 = G + 0x877650; // model A's spheres in B's space, 0x20 each
const A_LINES: u64 = G + 0x878650; // model A's lines in B's space
const A_LINES_GUARD: u64 = G + 0x878850;
const HIT_A_SPHERES: u64 = G + 0x878858; // indices (int) of what can touch at all
const HIT_A_LINES: u64 = G + 0x878a58;
const HIT_B_SPHERES: u64 = G + 0x878a98;
const HIT_B_BOXES: u64 = G + 0x878c98;
const HIT_B_TRIANGLES: u64 = G + 0x878d18;
const LINE_HIT: u64 = G + 0x879678; // one byte per line of A
const A_TO_B: u64 = G + 0x879690;
const A_TO_B_GUARD: u64 = G + 0x8796f0;
const B_TO_A: u64 = G + 0x879700;
const B_TO_A_GUARD: u64 = G + 0x879760;

#[inline]
unsafe fn index(list: u64, i: u64) -> u64 {
    ri32(list + 4 * i) as i64 as u64
}
/// Does the box [min, max] around a sphere miss the box at `bx`?
fn apart(lo: V, hi: V, min: V, max: V) -> bool {
    (0..3).any(|k| hi[k] < min[k] || lo[k] > max[k])
}
unsafe fn bounds(centre: V, radius: f32) -> (V, V) {
    (
        [centre[0] - radius, centre[1] - radius, centre[2] - radius],
        [centre[0] + radius, centre[1] + radius, centre[2] + radius],
    )
}

// ProcessColModels(matA, modelA, matB, modelB, sphere colpoints[32], line colpoints, line distances) -> sphere points
effect!(G_3ae3cc, |c, a| {
    let (mat_a, model_a, mat_b, model_b) = (a.x[0], a.x[1], a.x[2], a.x[3]);
    let (col_a, col_lines, line_dist) = (a.x[4], a.x[5], a.x[6]);
    (*c).set_w(0, 0);
    once(c, A_LINES_GUARD, || unsafe {
        for i in 0..32 {
            put(A_LINES + 0x10 * i, &[0.0, 0.0, 0.0, 1.0]);
        }
    });
    static_matrix(c, A_TO_B, A_TO_B_GUARD);
    static_matrix(c, B_TO_A, B_TO_A_GUARD);
    put(A_TO_B, &invert(mat_b));
    crate::math::update_rsl(A_TO_B);
    call(c, OPERATOR_MUL_ASSIGN, &[A_TO_B, mat_a]);

    let radius = rf32(model_a + 0xc);
    let centre = transform(A_TO_B, v3(model_a));
    let bounding = [centre[0], centre[1], centre[2], radius];
    let (lo, hi) = bounds(centre, radius);
    if apart(lo, hi, v3(model_b + 0x10), v3(model_b + 0x20)) {
        return;
    }
    put(B_TO_A, &invert(mat_a));
    crate::math::update_rsl(B_TO_A);
    call(c, OPERATOR_MUL_ASSIGN, &[B_TO_A, mat_b]);

    // A's spheres and lines in B's space
    let mut i = 0i64;
    while i < ri16(model_a + 0x30) as i64 {
        let at = 0x20 * i as u64;
        let stat = A_SPHERES + at;
        w32(stat + 0xc, r32(r64(model_a + 0x40) + at + 0xc));
        let p = transform(A_TO_B, v3(r64(model_a + 0x40) + at));
        put(stat, &p);
        w16(stat + 0x10, r16(r64(model_a + 0x40) + at + 0x10));
        i += 1;
    }
    let mut i = 0i64;
    while i < ri8(model_a + 0x36) as i64 {
        let at = 0x20 * i as u64;
        for end in [0, 0x10] {
            let p = transform(A_TO_B, v3(r64(model_a + 0x48) + at + end));
            put(A_LINES + at + end, &[p[0], p[1], p[2], 1.0]);
        }
        i += 1;
    }
    let lines = ri8(model_a + 0x36).max(0) as u64;

    // which spheres of A reach B's box
    let mut a_spheres = 0u64;
    let count = ri16(model_a + 0x30);
    if count >= 1 {
        let (min, max) = (v3(model_b + 0x10), v3(model_b + 0x20));
        for i in 0..count as u64 {
            let stat = A_SPHERES + 0x20 * i;
            let (l, h) = bounds(v3(stat), rf32(stat + 0xc));
            if !apart(l, h, min, max) {
                w32(HIT_A_SPHERES + 4 * a_spheres, i as u32);
                a_spheres += 1;
            }
        }
    }
    for i in 0..lines {
        w32(HIT_A_LINES + 4 * i, i as u32);
    }
    if a_spheres == 0 && lines == 0 {
        return;
    }

    // what of B reaches A
    let mut b_spheres = 0u64;
    let mut i = 0i64;
    while i < ri16(model_b + 0x30) as i64 {
        let sphere = r64(model_b + 0x40) + 0x20 * i as u64;
        let r = rf32(sphere + 0xc);
        let p = transform(B_TO_A, v3(sphere));
        let (l, h) = bounds(p, r);
        if !apart(l, h, v3(model_a + 0x10), v3(model_a + 0x20)) {
            w32(HIT_B_SPHERES + 4 * b_spheres, i as u32);
            b_spheres += 1;
        }
        i += 1;
    }
    let mut b_boxes = 0u64;
    let count = ri16(model_b + 0x32);
    if count >= 1 {
        let boxes = r64(model_b + 0x50);
        for i in 0..count as u64 {
            let bx = boxes + 0x24 * i;
            if !apart(lo, hi, v3(bx), v3(bx + 0x10)) {
                w32(HIT_B_BOXES + 4 * b_boxes, i as u32);
                b_boxes += 1;
            }
        }
    }
    call(c, CALC_PLANES, &[model_b]);
    let mut b_triangles = 0u64;
    let bounding_at = bounding.as_ptr() as u64;
    let mut try_triangle = |i: i64| unsafe {
        let tri = r64(model_b + 0x68).wrapping_add((i * 8) as u64);
        let plane = r64(model_b + 0x70).wrapping_add((i * 10) as u64);
        if test_sphere_triangle(bounding_at, r64(model_b + 0x60), tri, plane) {
            w32(HIT_B_TRIANGLES + 4 * b_triangles, i as u32);
            b_triangles += 1;
        }
    };
    let count = ri16(model_b + 0x34);
    if count != 0 {
        let groups = r8(model_b + 0x37) as u64;
        if groups > 1 {
            for g in 0..groups {
                let group = r64(model_b + 0x58) + 0x24 * g;
                let (min, max) = (v3(group), v3(group + 0x10));
                if apart(lo, hi, min, max) {
                    continue;
                }
                if r8(got(GOT_EARLY_OUT)) != 0 {
                    // only look at the group if one of A's spheres or lines reaches its box
                    let sphere_reaches = (0..a_spheres).any(|k| unsafe {
                        let stat = A_SPHERES.wrapping_add(index(HIT_A_SPHERES, k) << 5);
                        let (l, h) = bounds(v3(stat), rf32(stat + 0xc));
                        !apart(l, h, min, max)
                    });
                    if !sphere_reaches {
                        let line_reaches = (0..lines)
                            .any(|k| unsafe { test_line_box(A_LINES.wrapping_add(index(HIT_A_LINES, k) << 5), group) });
                        if !line_reaches {
                            continue;
                        }
                    }
                }
                let mut i = ri16(group + 0x20) as i64;
                if i > ri16(group + 0x22) as i64 {
                    continue;
                }
                loop {
                    try_triangle(i);
                    if i >= ri16(group + 0x22) as i64 {
                        break;
                    }
                    i += 1;
                }
            }
        } else if count >= 1 {
            let mut i = 0i64;
            loop {
                try_triangle(i);
                i += 1;
                if i >= ri16(model_b + 0x34) as i64 {
                    break;
                }
            }
        }
    }
    if b_spheres == 0 && b_boxes == 0 && b_triangles == 0 {
        return;
    }

    // the sphere contacts, at most 32
    let mut points = 0u64;
    for n in 0..a_spheres {
        let col = col_a.wrapping_add(points * 0x30);
        let mut best = f32::from_bits(0x6753_c21c); // 1e24
        let best_at = core::ptr::addr_of_mut!(best) as u64;
        let sphere = |n: u64| unsafe { A_SPHERES.wrapping_add(index(HIT_A_SPHERES, n) << 5) };
        let mut hit = false;
        for k in 0..b_spheres {
            let other = r64(model_b + 0x40).wrapping_add(index(HIT_B_SPHERES, k) << 5);
            hit |= process_sphere_sphere(sphere(n), other, col, best_at);
        }
        for k in 0..b_boxes {
            let other = r64(model_b + 0x50).wrapping_add(index(HIT_B_BOXES, k).wrapping_mul(0x24));
            hit |= process_sphere_box(sphere(n), other, col, best_at);
        }
        for k in 0..b_triangles {
            let t = index(HIT_B_TRIANGLES, k);
            let tri = r64(model_b + 0x68).wrapping_add(t << 3);
            let plane = r64(model_b + 0x70).wrapping_add(t.wrapping_mul(10));
            hit |= process_sphere_triangle(sphere(n), r64(model_b + 0x60), tri, plane, col, best_at);
        }
        if hit {
            points += 1;
            if points >= 32 {
                break;
            }
        }
    }
    for j in 0..points {
        let col = col_a + j * 0x30;
        let p = transform(mat_b, v3(col));
        put(col + 4, &p[1..]);
        w32f(col, p[0]);
        w32f(col + 0xc, 1.0);
        to_world_normal(mat_b, col);
    }

    // the line contacts
    for n in 0..lines {
        w8(LINE_HIT + n, 0);
        for k in 0..b_spheres {
            let other = r64(model_b + 0x40).wrapping_add(index(HIT_B_SPHERES, k) << 5);
            let l = index(HIT_A_LINES, n);
            let col = col_lines.wrapping_add(l.wrapping_mul(0x30));
            if process_line_sphere(A_LINES.wrapping_add(l << 5), other, col, line_dist.wrapping_add(l << 2)) {
                w8(LINE_HIT + n, 1);
            }
        }
        for k in 0..b_boxes {
            let other = r64(model_b + 0x50).wrapping_add(index(HIT_B_BOXES, k).wrapping_mul(0x24));
            let l = index(HIT_A_LINES, n);
            let col = col_lines.wrapping_add(l.wrapping_mul(0x30));
            if process_line_box(A_LINES.wrapping_add(l << 5), other, col, line_dist.wrapping_add(l << 2)) {
                w8(LINE_HIT + n, 1);
            }
        }
        for k in 0..b_triangles {
            let t = index(HIT_B_TRIANGLES, k);
            let l = index(HIT_A_LINES, n);
            let tri = r64(model_b + 0x68).wrapping_add(t << 3);
            let plane = r64(model_b + 0x70).wrapping_add(t.wrapping_mul(10));
            let col = col_lines.wrapping_add(l.wrapping_mul(0x30));
            let line = A_LINES.wrapping_add(l << 5);
            if process_line_triangle(line, r64(model_b + 0x60), tri, plane, col, line_dist.wrapping_add(l << 2)) {
                w8(LINE_HIT + n, 1);
            }
        }
    }
    for n in 0..lines {
        if r8(LINE_HIT + n) == 0 {
            continue;
        }
        let col = col_lines.wrapping_add(index(HIT_A_LINES, n).wrapping_mul(0x30));
        let p = transform(mat_b, v3(col));
        put(col, &[p[0], p[1], p[2], 1.0]);
        let col = col_lines.wrapping_add(index(HIT_A_LINES, n).wrapping_mul(0x30));
        to_world_normal(mat_b, col);
    }
    (*c).set_w(0, points as u32);
});

/// Rotate a colpoint's normal (its fourth float is carried over).
unsafe fn to_world_normal(mat: u64, col: u64) {
    let w = rf32(col + 0x20);
    let n = rotate(mat, v3(col + 0x14));
    put(col + 0x14, &[n[0], n[1], n[2], w]);
}
