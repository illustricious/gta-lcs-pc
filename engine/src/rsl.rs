//! The RenderWare-like library inside libGame.so 2.4.379 ("Rsl"): matrices, quaternion rotation and the node (frame)
//! hierarchy. Behaviour unchanged; the order of operations and the fused multiply-adds follow the original.
//!
//! RslMatrix: four rows of four f32; only x, y, z of each row are used (+0x0C.. are left alone, except by copies).
//! RslNode: +3 u8 dirty flags (1 on a root: something below changed; 2: own matrix changed), +8 parent, +0x10 list of
//! attached objects, +0x20 modelling matrix, +0x60 matrix in world space (LTM), +0xA0 first child, +0xA8 next sibling,
//! +0xB0 root of the hierarchy. Attached object: +8 node, +0x10 next and +0x18 previous link.

use crate::cpu::Cpu;
use crate::guest::{call_f, fma, sqrt};
use crate::mem::*;

const SINCOSF: u64 = 0x7c9270; // PLT

const REPLACE: u32 = 0;
const PRECONCAT: u32 = 1;
const POSTCONCAT: u32 = 2;

extern "C" {
    /// game/porttest_fx.c: a port test that replaces one of these ports with a recorder. 0 outside the tests.
    fn porttest_faked(address: u32, c: *mut Cpu) -> i32;
    fn porttest_matrix_faked(address: u32, c: *mut Cpu) -> i32;
}

#[inline]
unsafe fn at(m: u64, i: u64) -> f32 {
    rf32(m + 4 * i)
}

#[inline]
unsafe fn put(m: u64, i: u64, v: f32) {
    w32f(m + 4 * i, v)
}

unsafe fn row(m: u64, r: u64) -> [f32; 3] {
    [at(m, 4 * r), at(m, 4 * r + 1), at(m, 4 * r + 2)]
}

unsafe fn put_row(m: u64, r: u64, v: [f32; 3]) {
    for (j, x) in v.into_iter().enumerate() {
        put(m, 4 * r + j as u64, x);
    }
}

unsafe fn identity(m: u64) {
    put_row(m, 0, [1.0, 0.0, 0.0]);
    put_row(m, 1, [0.0, 1.0, 0.0]);
    put_row(m, 2, [0.0, 0.0, 1.0]);
    put_row(m, 3, [0.0, 0.0, 0.0]);
}

/// One row of a product: `v` times the 3x3 of the rows `b`.
#[inline]
fn times(v: [f32; 3], b: &[[f32; 3]; 3]) -> [f32; 3] {
    core::array::from_fn(|j| fma(v[2], b[2][j], fma(v[0], b[0][j], b[1][j] * v[1])))
}

unsafe fn scale(m: u64, v: u64, op: u32) -> u64 {
    match op {
        REPLACE => {
            identity(m);
            put(m, 0, rf32(v));
            put(m, 5, rf32(v + 4));
            put(m, 10, rf32(v + 8));
        }
        POSTCONCAT => {
            for r in 0..4 {
                for j in 0..3 {
                    put(m, 4 * r + j, at(m, 4 * r + j) * rf32(v + 4 * j));
                }
            }
        }
        PRECONCAT => {
            for r in 0..3 {
                let s = rf32(v + 4 * r);
                let [x, y, z] = row(m, r);
                put_row(m, r, [x * s, y * s, z * s]);
            }
        }
        _ => return 0,
    }
    m
}

unsafe fn translate(m: u64, v: u64, op: u32) -> u64 {
    match op {
        REPLACE => {
            identity(m);
            put_row(m, 3, [rf32(v), rf32(v + 4), rf32(v + 8)]);
        }
        POSTCONCAT => {
            for j in 0..3 {
                put(m, 12 + j, at(m, 12 + j) + rf32(v + 4 * j));
            }
        }
        PRECONCAT => {
            for j in 0..3 {
                let t = fma(rf32(v + 8), at(m, 8 + j), fma(rf32(v), at(m, j), rf32(v + 4) * at(m, 4 + j)));
                put(m, 12 + j, at(m, 12 + j) + t);
            }
        }
        _ => return 0,
    }
    m
}

/// Rotation about the unit vector at `axis`, given 1 - cos and sin of the angle.
unsafe fn rotate_omcs(m: u64, axis: u64, omc: f32, sin: f32, op: u32) -> u64 {
    let (x, y, z) = (rf32(axis), rf32(axis + 4), rf32(axis + 8));
    let (xy, xz, yz) = (x * y * omc, x * z * omc, y * z * omc);
    let (xs, ys, zs) = (x * sin, y * sin, z * sin);
    let diagonal = |a: f32| 1.0 - fma(-a, a, 1.0) * omc;
    let turn = [
        [diagonal(x), xy + zs, xz - ys],
        [xy - zs, diagonal(y), xs + yz],
        [ys + xz, yz - xs, diagonal(z)],
    ];
    match op {
        REPLACE => {
            for r in 0..3 {
                put_row(m, r, turn[r as usize]);
            }
            put_row(m, 3, [0.0; 3]);
        }
        POSTCONCAT => {
            let old = [row(m, 0), row(m, 1), row(m, 2), row(m, 3)];
            for r in 0..3 {
                put_row(m, r, times(old[r as usize], &turn));
            }
            put_row(m, 3, times(old[3], &turn).map(|v| v + 0.0));
        }
        PRECONCAT => {
            let old = [row(m, 0), row(m, 1), row(m, 2)];
            let t = row(m, 3);
            for r in 0..3 {
                put_row(m, r, times(turn[r as usize], &old));
            }
            // the original multiplies the old matrix by a zero translation and adds it
            put_row(m, 3, core::array::from_fn(|j| fma(0.0, old[2][j], fma(0.0, old[0][j], old[1][j] * 0.0)) + t[j]));
        }
        _ => return 0,
    }
    m
}

unsafe fn rotate(c: *mut Cpu, m: u64, axis: u64, degrees: f32, op: u32) -> u64 {
    let (x, y, z) = (rf32(axis), rf32(axis + 4), rf32(axis + 8));
    let mut unit = [0.0f32, 1.0, 0.0]; // a zero axis turns about y
    if x != 0.0 || y != 0.0 || z != 0.0 {
        let inv = 1.0 / sqrt(fma(z, z, fma(x, x, y * y)));
        unit = [x * inv, y * inv, z * inv];
    }
    let mut out = [0.0f32; 2]; // sin, cos
    let p = core::ptr::addr_of_mut!(out) as u64;
    call_f(c, SINCOSF, &[p, p + 4], &[degrees * f32::from_bits(0x3c8e_fa35)]);
    let [sin, cos] = core::ptr::read_volatile(&out);
    rotate_omcs(m, core::ptr::addr_of!(unit) as u64, 1.0 - cos, sin, op);
    m
}

unsafe fn transform(m: u64, t: u64, op: u32) -> u64 {
    match op {
        REPLACE => {
            let copy: [u64; 8] = core::array::from_fn(|i| r64(t + 8 * i as u64));
            for (i, v) in copy.into_iter().enumerate() {
                w64(m + 8 * i as u64, v);
            }
        }
        PRECONCAT | POSTCONCAT => {
            let a = [row(m, 0), row(m, 1), row(m, 2), row(m, 3)];
            let b = [row(t, 0), row(t, 1), row(t, 2), row(t, 3)];
            // left * right; the last row takes the right one's translation
            let (left, right) = if op == POSTCONCAT { (a, b) } else { (b, a) };
            let basis = [right[0], right[1], right[2]];
            for r in 0..4 {
                let mut out = times(left[r], &basis);
                if r == 3 {
                    out = core::array::from_fn(|j| out[j] + right[3][j]);
                }
                put_row(m, r as u64, out);
            }
        }
        _ => return 0,
    }
    m
}

/// d = a * b, one row of `a` at a time (the original stores each row before reading the next).
unsafe fn multiply(d: u64, a: u64, b: u64) {
    let basis = [row(b, 0), row(b, 1), row(b, 2)];
    for r in 0..3 {
        put_row(d, r, times(row(a, r), &basis));
    }
    let v = times(row(a, 3), &basis);
    for j in 0..3 {
        put(d, 12 + j as u64, v[j] + at(b, 12 + j as u64));
    }
}

/// Inverse of a rotation + translation.
unsafe fn invert(d: u64, s: u64) {
    w64(d + 0x30, 0);
    w64(d + 0x38, 0x3f80_0000u64 << 32);
    for r in 0..3 {
        for j in 0..3 {
            put(d, 4 * r + j, at(s, 4 * j + r));
        }
        put(d, 4 * r + 3, 0.0);
    }
    for j in 0..3 {
        put(d, 12 + j, fma(at(s, 4 * j), at(s, 12), 0.0));
    }
    for j in 0..3 {
        put(d, 12 + j, fma(at(s, 4 * j + 1), at(s, 13), at(d, 12 + j)));
    }
    let t = at(s, 14);
    for j in 0..3 {
        put(d, 12 + j, fma(-at(s, 4 * j + 2), t, -at(d, 12 + j)));
    }
    w32(d + 0x3c, 0x3f80_0000);
}

/// `n` points `stride` bytes apart, moved by the matrix.
unsafe fn transform_points(dst: u64, src: u64, n: u32, m: u64, stride: u64) {
    for i in 0..n as u64 {
        let (p, q) = (src + i * stride, dst + i * stride);
        let (x, y, z) = (rf32(p), rf32(p + 4), rf32(p + 8));
        let out: [f32; 3] =
            core::array::from_fn(|j| fma(at(m, 8 + j as u64), z, fma(at(m, j as u64), x, at(m, 4 + j as u64) * y)) + at(m, 12 + j as u64));
        for (j, v) in out.into_iter().enumerate() {
            w32f(q + 4 * j as u64, v);
        }
    }
}

/// Turn a quaternion about a unit axis: replace it, or multiply from either side.
unsafe fn quat_rotate(c: *mut Cpu, q: u64, axis: u64, degrees: f32, op: u32) -> u64 {
    let half = (degrees as f64 * f64::from_bits(0x3f81_df46_a252_9d39)) as f32;
    let mut out = [0.0f32; 2]; // sin, cos
    let o = core::ptr::addr_of_mut!(out) as u64;
    call_f(c, SINCOSF, &[o, o + 4], &[half]);
    let [sin, w] = core::ptr::read_volatile(&out);
    let (px, py, pz) = (sin * rf32(axis), sin * rf32(axis + 4), sin * rf32(axis + 8));
    let [qx, qy, qz, qw]: [f32; 4] = core::array::from_fn(|i| at(q, i as u64));
    let result = match op {
        REPLACE => [px, py, pz, w],
        PRECONCAT => {
            let d = fma(qx, px, py * qy);
            let ax = fma(qy, pz, py * -qz);
            let ay = fma(qz, px, pz * -qx);
            let az = fma(qx, py, px * -qy);
            let d = fma(qz, pz, d);
            [
                fma(qx, w, fma(px, qw, ax)),
                fma(qy, w, fma(py, qw, ay)),
                fma(qz, w, fma(pz, qw, az)),
                fma(qw, w, -d),
            ]
        }
        _ => {
            let d = fma(px, qx, py * qy);
            let ax = fma(py, qz, qy * -pz);
            let ay = fma(pz, qx, qz * -px);
            let az = fma(px, qy, qx * -py);
            let d = fma(pz, qz, d);
            [
                fma(px, qw, fma(qx, w, ax)),
                fma(py, qw, fma(qy, w, ay)),
                fma(pz, qw, fma(qz, w, az)),
                fma(w, qw, -d),
            ]
        }
    };
    for (i, v) in result.into_iter().enumerate() {
        put(q, i as u64, v);
    }
    q
}

change!(G_51b41c, G_51b41c_orig, X0, |a| [(a.x[0], 0x40)], |c| {
    c.x[0] = scale(c.x[0], c.x[1], c.w(2));
});

change!(G_51b598, G_51b598_orig, X0, |a| [(a.x[0], 0x40)], |c| {
    c.x[0] = rotate_omcs(c.x[0], c.x[1], c.s(0), c.s(1), c.w(2));
});

change!(G_51b7dc, G_51b7dc_orig, X0, |a| [(a.x[0], 0x40)], |c| {
    multiply(c.x[0], c.x[1], c.x[2]);
});

change!(G_51b8e4, G_51b8e4_orig, X0, |a| [(a.x[0], 0x40)], |c| {
    let (m, axis, degrees, op) = (c.x[0], c.x[1], c.s(0), c.w(2));
    c.x[0] = rotate(c, m, axis, degrees, op);
});

change!(G_51b9d8, G_51b9d8_orig, X0, |a| [(a.x[0], 0x40)], |c| {
    c.x[0] = translate(c.x[0], c.x[1], c.w(2));
});

change!(transform_port, G_51baf0_orig, X0, |a| [(a.x[0], 0x40)], |c| {
    c.x[0] = transform(c.x[0], c.x[1], c.w(2));
});

change!(invert_port, G_51bd40_orig, X0, |a| [(a.x[0], 0x40)], |c| {
    invert(c.x[0], c.x[1]);
});

change!(G_515d08, G_515d08_orig, None, |a| [(a.x[0], 12 * a.w(2) as usize)], |c| {
    transform_points(c.x[0], c.x[1], c.w(2), c.x[3], 12);
});

change!(points16_port, G_515eac_orig, None, |a| [(a.x[0], 16 * a.w(2) as usize)], |c| {
    transform_points(c.x[0], c.x[1], c.w(2), c.x[3], 16);
});

change!(G_51ec24, G_51ec24_orig, X0, |a| [(a.x[0], 16)], |c| {
    let (q, axis, degrees, op) = (c.x[0], c.x[1], c.s(0), c.w(2));
    c.x[0] = quat_rotate(c, q, axis, degrees, op);
});

// These three are replaced by recorders in the model info test (game/porttest_models.c).

#[no_mangle]
pub unsafe extern "C" fn G_51baf0(c: *mut Cpu) {
    if porttest_matrix_faked(0x51baf0, c) == 0 {
        transform_port(c);
    }
}

#[no_mangle]
pub unsafe extern "C" fn G_51bd40(c: *mut Cpu) {
    if porttest_matrix_faked(0x51bd40, c) == 0 {
        invert_port(c);
    }
}

#[no_mangle]
pub unsafe extern "C" fn G_515eac(c: *mut Cpu) {
    if porttest_matrix_faked(0x515eac, c) == 0 {
        points16_port(c);
    }
}

// ---- nodes ----

const MATRIX: u64 = 0x20;
const LTM: u64 = 0x60;
const CHILD: u64 = 0xa0;
const NEXT: u64 = 0xa8;
const ROOT: u64 = 0xb0;

/// Mark a node's matrix as changed, and its hierarchy.
unsafe fn dirty(node: u64) {
    let root = r64(node + ROOT);
    w8(root + 3, r8(root + 3) | 1);
    w8(node + 3, r8(node + 3) | 2);
}

/// Take a node off its parent's list of children; it becomes a root.
unsafe fn detach(node: u64, parent: u64) {
    let mut link = parent + CHILD;
    while r64(link) != node {
        link = r64(link) + NEXT;
    }
    w64(link, r64(node + NEXT));
    let flags = r8(node + 3);
    w64(node + 8, 0);
    w64(node + NEXT, 0);
    w64(node + ROOT, node);
    w8(node + 3, flags | 3);
}

/// The pointer that detaching `node` would rewrite, or 0.
unsafe fn link_to(node: u64) -> u64 {
    let parent = r64(node + 8);
    if parent == 0 {
        return 0;
    }
    let mut link = parent + CHILD;
    while r64(link) != node {
        link = r64(link) + NEXT;
    }
    link
}

// RslNodeUpdateObjects(node)
change!(G_519c2c, G_519c2c_orig, X0, |a| [(a.x[0] + 3, 1), (r64(a.x[0] + ROOT) + 3, 1)], |c| {
    dirty(c.x[0]);
});

// RslNodeAddChild(parent, child)
change!(G_519d48, G_519d48_orig, X0,
    |a| [(a.x[0], 0xb8), (a.x[1], 0xb8), (link_to(a.x[1]), 8), (r64(a.x[0] + ROOT) + 3, 1)],
    |c| {
        let (parent, child) = (c.x[0], c.x[1]);
        let old = r64(child + 8);
        if old != 0 {
            detach(child, old);
        }
        w64(child + NEXT, r64(parent + CHILD));
        w64(parent + CHILD, child);
        w64(child + 8, parent);
        w64(child + ROOT, r64(parent + ROOT));
        dirty(child);
    });

// RslNodeRemoveChild(node)
change!(G_519dc8, G_519dc8_orig, X0, |a| [(a.x[0], 0xb8), (link_to(a.x[0]), 8)], |c| {
    let node = c.x[0];
    detach(node, r64(node + 8));
});

// RslNodeTransform(node, matrix, op)
change!(G_519e14, G_519e14_orig, X0,
    |a| [(a.x[0] + MATRIX, 0x40), (a.x[0] + 3, 1), (r64(a.x[0] + ROOT) + 3, 1)],
    |c| {
        transform(c.x[0] + MATRIX, c.x[1], c.w(2));
        dirty(c.x[0]);
    });

// RslNodeTranslate(node, vector, op)
change!(G_519e58, G_519e58_orig, X0,
    |a| [(a.x[0] + MATRIX, 0x40), (a.x[0] + 3, 1), (r64(a.x[0] + ROOT) + 3, 1)],
    |c| {
        translate(c.x[0] + MATRIX, c.x[1], c.w(2));
        dirty(c.x[0]);
    });

// RslNodeRotate(node, axis, degrees, op)
change!(G_519e9c, G_519e9c_orig, X0,
    |a| [(a.x[0] + MATRIX, 0x40), (a.x[0] + 3, 1), (r64(a.x[0] + ROOT) + 3, 1)],
    |c| {
        let (node, axis, degrees, op) = (c.x[0], c.x[1], c.s(0), c.w(2));
        rotate(c, node + MATRIX, axis, degrees, op);
        dirty(node);
    });

// RslNodeScale(node, vector, op)
change!(G_519f38, G_519f38_orig, X0,
    |a| [(a.x[0] + MATRIX, 0x40), (a.x[0] + 3, 1), (r64(a.x[0] + ROOT) + 3, 1)],
    |c| {
        scale(c.x[0] + MATRIX, c.x[1], c.w(2));
        dirty(c.x[0]);
    });

// RslNodeSetIdentity(node)
change!(G_519ee0, G_519ee0_orig, X0,
    |a| [(a.x[0] + MATRIX, 0x40), (a.x[0] + 3, 1), (r64(a.x[0] + ROOT) + 3, 1)],
    |c| {
        identity(c.x[0] + MATRIX);
        dirty(c.x[0]);
    });

// RslNodeDirty(node)
change!(G_51a4f0, G_51a4f0_orig, W0, |a| [], |c| {
    c.x[0] = (r8(r64(c.x[0] + ROOT) + 3) & 1) as u64;
});

/// The regions that taking an object off its node rewrites.
unsafe fn object_links(object: u64) -> [(u64, usize); 2] {
    if r64(object + 8) == 0 {
        return [(0, 0); 2];
    }
    [(r64(object + 0x10) + 8, 8), (r64(object + 0x18), 8)]
}

unsafe fn release(object: u64) {
    if r64(object + 8) != 0 {
        let (next, previous) = (r64(object + 0x10), r64(object + 0x18));
        w64(previous, next);
        let (next, previous) = (r64(object + 0x10), r64(object + 0x18));
        w64(next + 8, previous);
    }
}

// RslObjectHasNodeSetNode(object, node)
change!(G_51a088, G_51a088_orig, None,
    |a| [(a.x[0], 0x20), object_links(a.x[0])[0], object_links(a.x[0])[1],
         (if a.x[1] != 0 { a.x[1] + 0x10 } else { 0 }, 16), (if a.x[1] != 0 { r64(a.x[1] + 0x10) + 8 } else { 0 }, 8),
         (if a.x[1] != 0 { a.x[1] + 3 } else { 0 }, 1), (if a.x[1] != 0 { r64(a.x[1] + ROOT) + 3 } else { 0 }, 1)],
    |c| {
        let (object, node) = (c.x[0], c.x[1]);
        release(object);
        w64(object + 8, node);
        if node != 0 {
            let (head, link) = (node + 0x10, object + 0x10);
            let first = r64(head);
            w64(link, first);
            w64(link + 8, head);
            w64(r64(head) + 8, link);
            let root = r64(node + ROOT);
            w64(head, link);
            w8(root + 3, r8(root + 3) | 1);
            w8(node + 3, r8(node + 3) | 2);
        }
    });

// RslObjectHasNodeReleaseNode(object)
change!(G_51a0dc, G_51a0dc_orig, None, |a| [object_links(a.x[0])[0], object_links(a.x[0])[1]], |c| {
    release(c.x[0]);
});

/// Recompute the world matrices of a list of siblings and everything below them, where they or a parent changed.
unsafe fn sync(mut node: u64, inherited: u8) {
    while node != 0 {
        let flags = r8(node + 3) | inherited;
        if flags & 2 != 0 {
            multiply(node + LTM, node + MATRIX, r64(node + 8) + LTM);
            w8(node + 3, r8(node + 3) & !2);
        }
        sync(r64(node + CHILD), flags);
        node = r64(node + NEXT);
    }
}

unsafe fn sync_root(root: u64) {
    let flags = r8(root + 3);
    if flags & 2 != 0 {
        transform(root + LTM, root + MATRIX, REPLACE);
    }
    sync(r64(root + CHILD), flags);
    w8(root + 3, flags & !3);
}

// nodeSyncTreeRecurse(node, flags)
effect!(G_51a500, |c, a| {
    sync(a.x[0], a.w(1) as u8);
});

// Rsl_NodeSyncTreeLTM(root)
effect!(G_51a574, |c, a| {
    sync_root(a.x[0]);
});

// RslNodeGetLTM(node): bring the hierarchy up to date first
effect!(G_51a5bc, |c, a| {
    if porttest_faked(0x51a5bc, c) != 0 {
        return;
    }
    let root = r64(a.x[0] + ROOT);
    if r8(root + 3) & 1 != 0 {
        sync_root(root);
    }
    (*c).x[0] = a.x[0] + LTM;
});
