//! CMatrix, CVector and CGeneral, rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! CMatrix: four rows of four f32 (right +0x00, forward +0x10, up +0x20, position +0x30), then +0x40 a pointer to an
//! attached RslMatrix (may be null) and +0x48 its ownership flag. CVector results are returned through x8 and are
//! 16 bytes (x, y, z, w).
//!
//! The order of operations and the fused multiply-adds follow the original instructions, so results match bit for bit.
//! CMatrix::Attach and the destructor stay in C: they free memory, which shadow verification would do twice.

use crate::cpu::Cpu;
use crate::guest::{call_f, fma, fmin, sqrt};
use crate::mem::*;
use crate::verify::{self, Ret};

const SINCOSF: u64 = 0x7c9270; // PLT
const ATAN2F: u64 = 0x7c9280; // PLT
const FMODF: u64 = 0x7ce540; // PLT

const PI: f32 = f32::from_bits(0x4049_0fdb);
const TWO_PI: f32 = f32::from_bits(0x40c9_0fdb);

extern "C" {
    fn G_322130_orig(c: *mut Cpu);
    fn G_33135c_orig(c: *mut Cpu);
    fn G_34a1d0_orig(c: *mut Cpu);
    fn G_351de8_orig(c: *mut Cpu);
    fn G_3a5c10_orig(c: *mut Cpu);
    fn G_3a5c54_orig(c: *mut Cpu);
    fn G_3a5c98_orig(c: *mut Cpu);
    fn G_3a5d20_orig(c: *mut Cpu);
    fn G_4083c0_orig(c: *mut Cpu);
    fn G_5079c8_orig(c: *mut Cpu);
    fn G_33c88c_orig(c: *mut Cpu);
    fn G_33c8b8_orig(c: *mut Cpu);
    fn G_33c914_orig(c: *mut Cpu);
    fn G_33c9c0_orig(c: *mut Cpu);
    fn G_33ca3c_orig(c: *mut Cpu);
}

/// The twelve floats shared with an RslMatrix (everything but the w column).
const RSL_FIELDS: [u64; 12] = [0, 4, 8, 0x10, 0x14, 0x18, 0x20, 0x24, 0x28, 0x30, 0x34, 0x38];
const RSL_LEN: usize = 0x3c;

pub(crate) unsafe fn load<const N: usize>(p: u64) -> [f32; N] {
    core::array::from_fn(|i| rf32(p + 4 * i as u64))
}

pub(crate) unsafe fn store(p: u64, v: &[f32]) {
    for (i, x) in v.iter().enumerate() {
        w32f(p + 4 * i as u64, *x);
    }
}

/// CMatrix::UpdateRSL: copy into the attached RslMatrix, if there is one.
pub(crate) unsafe fn update_rsl(m: u64) {
    if r64(m + 0x40) == 0 {
        return;
    }
    for o in RSL_FIELDS {
        let rsl = r64(m + 0x40);
        w32(rsl + o, r32(m + o));
    }
}

/// CMatrix::operator*=: this = rhs followed by this.
unsafe fn mul_assign(m: u64, rhs: u64) {
    let a: [f32; 16] = load(m);
    let b: [f32; 16] = load(rhs);
    let mut out = [0.0f32; 16];
    for row in 0..4 {
        for j in 0..4 {
            let v = fma(a[8 + j], b[row * 4 + 2], fma(a[j], b[row * 4], a[4 + j] * b[row * 4 + 1]));
            out[row * 4 + j] = if row == 3 { a[12 + j] + v } else { v };
        }
    }
    store(m, &out);
    update_rsl(m);
}

/// Invert for a rotation + translation matrix: transpose, then rotate the negated position.
unsafe fn invert(m: u64, out: u64) {
    w64(out + 0x30, 0);
    w64(out + 0x38, 0x3f80_0000_0000_0000);
    let f = |o: u64| unsafe { rf32(m + o) };
    let s = |o: u64, v: f32| unsafe { w32f(out + o, v) };
    let m00 = f(0);
    s(0, m00);
    let m10 = f(0x10);
    s(4, m10);
    let m20 = f(0x20);
    s(0xc, 0.0);
    s(8, m20);
    let m01 = f(4);
    s(0x10, m01);
    let m11 = f(0x14);
    s(0x14, m11);
    let m21 = f(0x24);
    s(0x1c, 0.0);
    s(0x18, m21);
    let m02 = f(8);
    s(0x20, m02);
    let m12 = f(0x18);
    s(0x24, m12);
    let m22 = f(0x28);
    s(0x2c, 0.0);
    s(0x28, m22);

    let mut x = fma(m00, f(0x30), 0.0);
    s(0x30, x);
    let mut y = fma(m10, f(0x30), 0.0);
    s(0x34, y);
    let mut z = fma(m20, f(0x30), 0.0);
    s(0x38, z);
    x = fma(m01, f(0x34), x);
    s(0x30, x);
    y = fma(m11, f(0x34), y);
    s(0x34, y);
    z = fma(m21, f(0x34), z);
    s(0x38, z);
    let t = f(0x38);
    s(0x30, fma(m02, t, x));
    let nx = fma(-m02, t, -x);
    let t = f(0x38);
    s(0x34, fma(m12, t, y));
    let ny = fma(-m12, t, -y);
    let t = f(0x38);
    s(0x30, nx);
    s(0x34, ny);
    w32(out + 0x3c, 0x3f80_0000);
    s(0x38, fma(-m22, t, -z));
}

pub(crate) unsafe fn cross(a: u64, b: u64, out: u64) {
    let [ax, ay, az]: [f32; 3] = load(a);
    let [bx, by, bz]: [f32; 3] = load(b);
    w32(out + 0xc, 0x3f80_0000);
    let x = fma(ay, bz, by * -az);
    let y = fma(-ax, bz, az * bx);
    let z = fma(ax, by, bx * -ay);
    store(out, &[x, y, z]);
}

/// Multiply3x3(matrix, vector): rotate a vector.
pub(crate) unsafe fn rotate_vector(m: u64, v: u64, out: u64) {
    let m: [f32; 11] = load(m);
    let [x, y, z, w]: [f32; 4] = load(v);
    let r: [f32; 3] = core::array::from_fn(|j| fma(m[8 + j], z, fma(m[j], x, m[4 + j] * y)));
    store(out, &[r[0], r[1], r[2], w]);
}

/// Multiply3x3(vector, matrix): rotate by the transpose.
unsafe fn rotate_transposed(v: u64, m: u64, out: u64) {
    let m: [f32; 11] = load(m);
    let [x, y, z, w]: [f32; 4] = load(v);
    let r: [f32; 3] = core::array::from_fn(|j| fma(m[4 * j + 2], z, fma(m[4 * j], x, m[4 * j + 1] * y)));
    store(out, &[r[0], r[1], r[2], w]);
}

/// matrix * point: rotate and translate.
pub(crate) unsafe fn transform(m: u64, v: u64, out: u64) {
    let m: [f32; 15] = load(m);
    let [x, y, z]: [f32; 3] = load(v);
    w32(out + 0xc, 0x3f80_0000);
    let r: [f32; 3] = core::array::from_fn(|j| fma(m[8 + j], z, fma(m[j], x, m[4 + j] * y)) + m[12 + j]);
    store(out, &r);
}

unsafe fn normalise(v: u64) {
    let [x, y, z]: [f32; 3] = load(v);
    let sq = fma(z, z, fma(x, x, y * y));
    if sq <= 0.0 {
        w32(v, 0x3f80_0000);
        return;
    }
    let k = 1.0 / sqrt(sq);
    store(v, &[x * k, y * k, z * k]);
}

unsafe fn sincos(c: *mut Cpu, angle: f32) -> (f32, f32) {
    let mut out = [0.0f32; 2];
    let p = core::ptr::addr_of_mut!(out) as u64;
    call_f(c, SINCOSF, &[p, p + 4], &[angle]);
    let [s, co] = core::ptr::read_volatile(&out);
    (s, co)
}

/// CMatrix::Rotate(x, y, z): apply a rotation after this one, position included.
unsafe fn rotate(c: *mut Cpu, m: u64, x: f32, y: f32, z: f32) {
    let (sx, cx) = sincos(c, x);
    let (sy, cy) = sincos(c, y);
    let (sz, cz) = sincos(c, z);
    let xx = fma(cz, cy, sy * -(sx * sz));
    let xy = cx * -sz;
    let xz = fma(cz, sy, cy * (sx * sz));
    let yx = fma(sz, cy, sy * (sx * cz));
    let yy = cx * cz;
    let yz = fma(sz, sy, cy * -(sx * cz));
    let zx = sy * -cx;
    let zy = sx;
    let zz = cx * cy;
    for row in 0..4 {
        let p = m + 0x10 * row;
        let [a, b, d]: [f32; 3] = load(p);
        let nx = fma(xz, d, fma(xx, a, xy * b));
        let ny = fma(yz, d, fma(yx, a, yy * b));
        let nz = fma(zz, d, fma(zx, a, zy * b));
        store(p, &[nx, ny, nz]);
    }
}

fn limit_angle(mut a: f32) -> f32 {
    while a >= 180.0 {
        a += -360.0;
    }
    while a < -180.0 {
        a += 360.0;
    }
    a
}

pub(crate) unsafe fn limit_radian(c: *mut Cpu, a: f32) -> f32 {
    let a = if a.is_nan() { 0.0 } else { a };
    if a >= -PI && a < PI {
        return a;
    }
    let clamped = if a < -25.0 { -25.0 } else { fmin(a, 25.0) };
    let mut r = call_f(c, FMODF, &[], &[clamped, TWO_PI]).1;
    if r < -PI {
        r += TWO_PI;
    }
    if r >= PI {
        r += -TWO_PI;
    }
    r
}

unsafe fn node_heading(c: *mut Cpu, x: f32, y: f32) -> u32 {
    let mut a = call_f(c, ATAN2F, &[], &[0.0 - x, y]).1;
    if a < 0.0 {
        a += TWO_PI;
    }
    let mut h = TWO_PI - a + f32::from_bits(0x3ec9_0fdb); // pi / 8
    if h >= TWO_PI {
        h += -TWO_PI;
    }
    ((h / TWO_PI * 8.0) as u32).min(0xffff)
}

/// Returns false when there is no real root; the outputs are then left alone.
unsafe fn solve_quadratic(a: f32, b: f32, c: f32, first: u64, second: u64) -> bool {
    let disc = fma(b, b, a * -4.0 * c);
    if !(disc < 0.0) {
        let root = sqrt(disc);
        let high = (root - b) * 0.5 / a;
        let low = (-b - root) * 0.5 / a;
        w32f(second, high);
        w32f(first, low);
    }
    !(disc < 0.0)
}

#[no_mangle]
pub unsafe extern "C" fn G_322130(c: *mut Cpu) {
    let m = (*c).x[0];
    verify::port_regions(c, G_322130_orig, Ret::X0, &[(m, 64), (r64(m + 0x40), RSL_LEN)], |c| unsafe {
        mul_assign(c.x[0], c.x[1])
    });
}

#[no_mangle]
pub unsafe extern "C" fn G_33135c(c: *mut Cpu) {
    let m = (*c).x[0];
    verify::port_regions(c, G_33135c_orig, Ret::None, &[(r64(m + 0x40), RSL_LEN)], |c| unsafe { update_rsl(c.x[0]) });
}

#[no_mangle]
pub unsafe extern "C" fn G_34a1d0(c: *mut Cpu) {
    let m = (*c).x[0];
    verify::port_regions(c, G_34a1d0_orig, Ret::X0, &[(m, 64), (r64(m + 0x40), RSL_LEN)], |c| unsafe {
        let src: [u64; 8] = core::array::from_fn(|i| r64(c.x[1] + 8 * i as u64));
        for (i, v) in src.iter().enumerate() {
            w64(c.x[0] + 8 * i as u64, *v);
        }
        update_rsl(c.x[0]);
    });
}

#[no_mangle]
pub unsafe extern "C" fn G_351de8(c: *mut Cpu) {
    let out = (*c).x[1];
    verify::port_regions(c, G_351de8_orig, Ret::X0, &[(out, 64)], |c| unsafe {
        invert(c.x[0], c.x[1]);
        c.x[0] = c.x[1];
    });
}

/// A function of x0 and x1 that writes a CVector through x8.
macro_rules! vector_result {
    ($name:ident, $orig:ident, $f:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            let out = (*c).x[8];
            verify::port_regions(c, $orig, Ret::None, &[(out, 16)], |c| unsafe { $f(c.x[0], c.x[1], c.x[8]) });
        }
    };
}
#[no_mangle]
pub unsafe extern "C" fn G_3a5c10(c: *mut Cpu) {
    let out = (*c).x[8];
    verify::port_floats::<4>(c, G_3a5c10_orig, out, |c| unsafe { cross(c.x[0], c.x[1], c.x[8]) });
}
vector_result!(G_3a5c54, G_3a5c54_orig, rotate_vector);
vector_result!(G_3a5c98, G_3a5c98_orig, rotate_transposed);
vector_result!(G_3a5d20, G_3a5d20_orig, transform);

#[no_mangle]
pub unsafe extern "C" fn G_4083c0(c: *mut Cpu) {
    let v = (*c).x[0];
    verify::port_regions(c, G_4083c0_orig, Ret::None, &[(v, 12)], |c| unsafe { normalise(c.x[0]) });
}

#[no_mangle]
pub unsafe extern "C" fn G_5079c8(c: *mut Cpu) {
    let m = (*c).x[0];
    verify::port_regions(c, G_5079c8_orig, Ret::None, &[(m, 64)], |c| unsafe {
        let (m, x, y, z) = (c.x[0], c.s(0), c.s(1), c.s(2));
        rotate(c, m, x, y, z);
    });
}

/// CGeneral::GetAngleBetweenPoints(x1, y1, x2, y2), in degrees.
#[no_mangle]
pub unsafe extern "C" fn G_33c88c(c: *mut Cpu) {
    verify::port(c, G_33c88c_orig, Ret::S0, |c| unsafe {
        let (dx, dy) = (c.s(2) - c.s(0), c.s(1) - c.s(3));
        let a = call_f(c, ATAN2F, &[], &[dx, dy]).1;
        c.set_s(0, a * f32::from_bits(0x4265_2ee0)); // 180 / pi
    });
}

#[no_mangle]
pub unsafe extern "C" fn G_33c8b8(c: *mut Cpu) {
    verify::port(c, G_33c8b8_orig, Ret::S0, |c| {
        let a = limit_angle(c.s(0));
        c.set_s(0, a);
    });
}

#[no_mangle]
pub unsafe extern "C" fn G_33c914(c: *mut Cpu) {
    verify::port(c, G_33c914_orig, Ret::S0, |c| unsafe {
        let a = c.s(0);
        let r = limit_radian(c, a);
        c.set_s(0, r);
    });
}

#[no_mangle]
pub unsafe extern "C" fn G_33c9c0(c: *mut Cpu) {
    verify::port(c, G_33c9c0_orig, Ret::W0, |c| unsafe {
        let (x, y) = (c.s(0), c.s(1));
        let h = node_heading(c, x, y);
        c.set_w(0, h);
    });
}

#[no_mangle]
pub unsafe extern "C" fn G_33ca3c(c: *mut Cpu) {
    let (first, second) = ((*c).x[0], (*c).x[1]);
    verify::port_regions(c, G_33ca3c_orig, Ret::W0, &[(first, 4), (second, 4)], |c| unsafe {
        let found = solve_quadratic(c.s(0), c.s(1), c.s(2), c.x[0], c.x[1]);
        c.set_w(0, found as u32);
    });
}
