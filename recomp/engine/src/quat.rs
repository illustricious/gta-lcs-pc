//! CQuaternion (x, y, z, w floats) arithmetic, rewritten from libGame.so 2.4.379 (behaviour unchanged, including the
//! order of reads and writes when the result aliases an operand, and fused multiply-adds where the original has them).

use crate::cpu::Cpu;
use crate::guest::{call_f, fma, sqrt};
use crate::mem::*;
use crate::verify::{self, Ret};

const SINF: u64 = 0x7c92a0; // PLT: sinf
const ACOSF: u64 = 0x7c9300; // PLT: acosf
const HALF_PI: f32 = f32::from_bits(0x3fc9_0fdb);
const PI: f32 = f32::from_bits(0x4049_0fdb);

#[inline]
unsafe fn q(a: u64, i: u64) -> f32 {
    rf32(a + 4 * i)
}
#[inline]
unsafe fn put(a: u64, i: u64, v: f32) {
    w32f(a + 4 * i, v)
}

/// ARM64 fminnm: a NaN operand yields the other one.
fn fminnm(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        return b;
    }
    if b.is_nan() {
        return a;
    }
    if a == b {
        return f32::from_bits(a.to_bits() | b.to_bits());
    }
    if a < b { a } else { b }
}
fn fmax(a: f32, b: f32) -> f32 {
    crate::guest::fmax(a, b)
}

unsafe fn multiply(o: u64, a: u64, b: u64) {
    let t0 = fma(q(a, 1), q(b, 2), q(a, 2) * -q(b, 1));
    put(o, 0, t0);
    let t1 = fma(q(a, 2), q(b, 0), q(a, 0) * -q(b, 2));
    put(o, 1, t1);
    let t2 = fma(q(a, 0), q(b, 1), q(a, 1) * -q(b, 0));
    put(o, 2, t2);
    let s = fma(q(a, 0), q(b, 3), q(b, 0) * q(a, 3));
    put(o, 0, t0 + s);
    let s = fma(q(a, 1), q(b, 3), q(b, 1) * q(a, 3));
    put(o, 1, t1 + s);
    let s = fma(q(a, 2), q(b, 3), q(b, 2) * q(a, 3));
    put(o, 2, t2 + s);
    let mut s = q(a, 1) * q(b, 1);
    s = fma(q(a, 0), q(b, 0), s);
    s = fma(q(a, 2), q(b, 2), s);
    put(o, 3, fma(q(a, 3), q(b, 3), -s));
}

unsafe fn length_squared(a: u64) -> f32 {
    let s = q(a, 1) * q(a, 1);
    let s = fma(q(a, 0), q(a, 0), s);
    let s = fma(q(a, 2), q(a, 2), s);
    fma(q(a, 3), q(a, 3), s)
}

pub(crate) unsafe fn dot(a: u64, b: u64) -> f32 {
    let s = q(a, 1) * q(b, 1);
    let s = fma(q(a, 0), q(b, 0), s);
    let s = fma(q(a, 2), q(b, 2), s);
    fma(q(a, 3), q(b, 3), s)
}

pub(crate) unsafe fn normalise(a: u64) {
    let len2 = length_squared(a);
    if len2 == 0.0 {
        put(a, 3, 1.0);
        return;
    }
    let inv = 1.0 / sqrt(len2);
    let (x, y, z, w) = (q(a, 0), q(a, 1), q(a, 2), q(a, 3));
    put(a, 0, x * inv);
    put(a, 1, y * inv);
    put(a, 2, z * inv);
    put(a, 3, w * inv);
}

unsafe fn sin(c: *mut Cpu, v: f32) -> f32 {
    call_f(c, SINF, &[], &[v]).1
}

/// CQuaternion::Slerp(a, b, omega, 1 / sin(omega), t): the weights are sin((1 - t) * omega) and sin(t * omega) over sin(omega).
pub(crate) unsafe fn slerp_with(c: *mut Cpu, out: u64, a: u64, b: u64, omega: f32, scale: f32, t: f32) {
    if omega == 0.0 {
        put(out, 0, q(b, 0));
        put(out, 1, q(b, 1));
        put(out, 2, q(b, 2));
        put(out, 3, q(b, 3));
        return;
    }
    let (wa, wb);
    if omega > HALF_PI {
        let o = PI - omega;
        wa = sin(c, (1.0 - t) * o);
        wb = -sin(c, o * t);
    } else {
        wa = sin(c, (1.0 - t) * omega);
        wb = sin(c, omega * t);
    }
    let (wb, wa) = (wb * scale, wa * scale);
    put(out, 0, fma(wa, q(a, 0), wb * q(b, 0)));
    put(out, 1, fma(wa, q(a, 1), wb * q(b, 1)));
    put(out, 2, fma(wa, q(a, 2), wb * q(b, 2)));
    put(out, 3, fma(wa, q(a, 3), wb * q(b, 3)));
}

/// CQuaternion InitSlerp: the angle between two quaternions and 1 / sin(angle).
pub(crate) unsafe fn init_slerp(c: *mut Cpu, a: u64, b: u64) -> (f32, f32) {
    let cos = clamped_dot(a, b);
    let angle = call_f(c, ACOSF, &[], &[fmax(cos, -1.0)]).1;
    (angle, 1.0 / sqrt(fma(-cos, cos, 1.0)))
}

unsafe fn clamped_dot(a: u64, b: u64) -> f32 {
    fminnm(dot(a, b), 1.0)
}

/// CQuaternion::Slerp(a, b, t): computes the angle itself.
unsafe fn slerp(c: *mut Cpu, out: u64, a: u64, b: u64, t: f32) {
    let cos = clamped_dot(a, b);
    let omega = call_f(c, ACOSF, &[], &[fmax(cos, -1.0)]).1;
    if omega == 0.0 {
        slerp_with(c, out, a, b, 0.0, 0.0, t);
        return;
    }
    let scale = 1.0 / sqrt(fma(-cos, cos, 1.0));
    slerp_with(c, out, a, b, omega, scale, t);
}

macro_rules! out16 {
    ($name:ident, $orig:ident, $out:expr, |$c:ident| $body:expr) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            let out = $out(&*c);
            verify::port_regions(c, $orig, Ret::None, &[(out, 16), (0, 0), (0, 0), (0, 0)], |$c| unsafe { $body });
        }
    };
}
macro_rules! scalar {
    ($name:ident, $orig:ident, |$c:ident| $body:expr) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            verify::port(c, $orig, Ret::S0, |$c| unsafe {
                let v: f32 = $body;
                $c.set_s(0, v);
            });
        }
    };
}

fn this(c: &Cpu) -> u64 {
    c.x[0]
}
fn ret_ptr(c: &Cpu) -> u64 {
    c.x[8]
}

// Multiply(a, b) into this
out16!(G_3a5584, G_3a5584_orig, this, |c| multiply(c.x[0], c.x[1], c.x[2]));
// Copy(q), operator=(q)
out16!(G_3a579c, G_3a579c_orig, this, |c| copy4(c.x[0], c.x[1]));
out16!(G_3a5a38, G_3a5a38_orig, this, |c| copy4(c.x[0], c.x[1]));
// Add(a, b), Subtract(a, b) into this
out16!(G_3a59a0, G_3a59a0_orig, this, |c| lanes(c.x[0], c.x[1], c.x[2], |a, b| a + b));
out16!(G_3a59e4, G_3a59e4_orig, this, |c| lanes(c.x[0], c.x[1], c.x[2], |a, b| a - b));
// operator+=, operator-= (this = this op other)
out16!(G_3a5aec, G_3a5aec_orig, this, |c| lanes(c.x[0], c.x[0], c.x[1], |a, b| b + a));
out16!(G_3a5b28, G_3a5b28_orig, this, |c| lanes(c.x[0], c.x[0], c.x[1], |a, b| a - b));
// Scale(f), operator*=(f), operator/=(f)
out16!(G_3a5a28, G_3a5a28_orig, this, |c| scale(c.x[0], c.x[0], c.s(0)));
out16!(G_3a5b64, G_3a5b64_orig, this, |c| scale(c.x[0], c.x[0], c.s(0)));
out16!(G_3a5b74, G_3a5b74_orig, this, |c| scale(c.x[0], c.x[0], 1.0 / c.s(0)));
// operator+(a, b), operator-(a, b), operator*(f, q): result through x8
out16!(G_3a5b8c, G_3a5b8c_orig, ret_ptr, |c| lanes(c.x[8], c.x[0], c.x[1], |a, b| a + b));
out16!(G_3a5ba0, G_3a5ba0_orig, ret_ptr, |c| lanes(c.x[8], c.x[0], c.x[1], |a, b| a - b));
out16!(G_3a5bb4, G_3a5bb4_orig, ret_ptr, |c| scale(c.x[8], c.x[0], c.s(0)));
// Invert
out16!(G_3a5a5c, G_3a5a5c_orig, this, |c| {
    for i in 0..3 {
        put(c.x[0], i, -q(c.x[0], i));
    }
});
// Normalise
out16!(G_3a5a94, G_3a5a94_orig, this, |c| normalise(c.x[0]));
// GetLengthSquared, DotProduct(a, b)
scalar!(G_3a5a78, G_3a5a78_orig, |c| length_squared(c.x[0]));
scalar!(G_3a5bc4, G_3a5bc4_orig, |c| dot(c.x[0], c.x[1]));
// InitSlerp(a, b, float *omega, float *scale)
extern "C" {
    fn G_3a592c_orig(c: *mut Cpu);
    fn G_3a5668_orig(c: *mut Cpu);
    fn G_3a57c0_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_3a592c(c: *mut Cpu) {
    let (omega, scale) = ((*c).x[2], (*c).x[3]);
    verify::port_regions(c, G_3a592c_orig, Ret::None, &[(omega, 4), (scale, 4), (0, 0), (0, 0)], |c| unsafe {
        let cos = clamped_dot(c.x[0], c.x[1]);
        let angle = call_f(c, ACOSF, &[], &[fmax(cos, -1.0)]).1;
        w32f(c.x[2], angle);
        w32f(c.x[3], 1.0 / sqrt(fma(-cos, cos, 1.0)));
    });
}
// Slerp(a, b, omega, scale, t) into this
#[no_mangle]
pub unsafe extern "C" fn G_3a5668(c: *mut Cpu) {
    let out = (*c).x[0];
    verify::port_regions(c, G_3a5668_orig, Ret::None, &[(out, 16), (0, 0), (0, 0), (0, 0)], |c| unsafe {
        let (out, a, b) = (c.x[0], c.x[1], c.x[2]);
        let (omega, scale, t) = (c.s(0), c.s(1), c.s(2));
        slerp_with(c, out, a, b, omega, scale, t);
    });
}
// Slerp(a, b, t) into this
#[no_mangle]
pub unsafe extern "C" fn G_3a57c0(c: *mut Cpu) {
    let out = (*c).x[0];
    verify::port_regions(c, G_3a57c0_orig, Ret::None, &[(out, 16), (0, 0), (0, 0), (0, 0)], |c| unsafe {
        let (out, a, b, t) = (c.x[0], c.x[1], c.x[2], c.s(0));
        slerp(c, out, a, b, t);
    });
}

/// CQuaternion::Get(RslMatrix *): the rotation matrix of the quaternion (3 x 3 floats, rows 0x10 apart).
pub(crate) unsafe fn to_matrix(quat: u64, m: u64) {
    let (x, y, z, w) = (q(quat, 0), q(quat, 1), q(quat, 2), q(quat, 3));
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let xx = x * x2;
    let xy = x * y2;
    let wz = w * z2;
    let yw = y2 * w;
    let yy = y * y2;
    let zz = z * z2;
    let xz = x * z2;
    let yz = y * z2;
    let xw = x2 * w;
    let (m10, m04, m20, m24, m08, m18) = (xy - wz, xy + wz, xz + yw, yz - xw, xz - yw, yz + xw);
    let (m00, m14, m28) = (1.0 - (yy + zz), 1.0 - (xx + zz), 1.0 - (xx + yy));
    put(m, 4, m10);
    put(m, 8, m20);
    put(m, 1, m04);
    put(m, 9, m24);
    put(m, 2, m08);
    put(m, 6, m18);
    put(m, 0, m00);
    put(m, 5, m14);
    put(m, 10, m28);
}
extern "C" {
    fn G_3a5168_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_3a5168(c: *mut Cpu) {
    let m = (*c).x[1];
    verify::port_regions(c, G_3a5168_orig, Ret::None, &[(m, 0x2c), (0, 0), (0, 0), (0, 0)], |c| unsafe { to_matrix(c.x[0], c.x[1]) });
}

unsafe fn copy4(dst: u64, src: u64) {
    for i in 0..4 {
        put(dst, i, q(src, i));
    }
}
pub(crate) unsafe fn lanes(dst: u64, a: u64, b: u64, f: impl Fn(f32, f32) -> f32) {
    for i in 0..4 {
        put(dst, i, f(q(a, i), q(b, i)));
    }
}
pub(crate) unsafe fn scale(dst: u64, a: u64, s: f32) {
    let (x, y, z, w) = (q(a, 0), q(a, 1), q(a, 2), q(a, 3));
    put(dst, 0, x * s);
    put(dst, 1, y * s);
    put(dst, 2, z * s);
    put(dst, 3, w * s);
}
