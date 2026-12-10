//! CPhysical spring and multiplayer forces, rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! `ApplyTurnForceMultiplayer`, `ApplySpringCollision`, `ApplySpringCollisionAlt` and `ApplySpringDampening`
//! only touch the speeds (+0x90 move, +0xa0 turn) and the out parameters, so they are shadow-verified.
//! They build on the force helpers of physics.rs (`move_force`, `turn_force`, `torque`), which have the
//! same arithmetic, instruction for instruction.

use crate::cpu::Cpu;
use crate::guest::{fma, fmin};
use crate::mem::*;
use crate::math::{load, store};
use crate::physics::{move_force, time_step, torque, turn_force};
use crate::verify::{self, Ret};

const GOT_DAMPING_LIMIT: u64 = 0x7f9e48; // float: largest spring damping step
const GOT_DAMPING_SCALE: u64 = 0x7f9e50; // float: impulse limit per unit of |b|

extern "C" {
    fn G_348688_orig(c: *mut Cpu);
    fn G_3506fc_orig(c: *mut Cpu);
    fn G_3508d0_orig(c: *mut Cpu);
    fn G_350af0_orig(c: *mut Cpu);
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

/// [-lim, lim], NaN passes through (fmin, then fcmp / fcsel for the lower bound).
fn clamp_to(v: f32, lim: f32) -> f32 {
    if v < -lim { -lim } else { fmin(v, lim) }
}

/// ApplyTurnForceMultiplayer(force, point): the torque is first limited to +-0.1 per axis, the sum to +-1.
unsafe fn turn_force_multiplayer(p: u64, force: [f32; 3], point: [f32; 3]) {
    let t = torque(p, force, point);
    let inv = 1.0 / rf32(p + 0xf4);
    let old: [f32; 3] = load(p + 0xa0);
    let new: [f32; 3] = core::array::from_fn(|i| clamp_to(clamp_to(inv * t[i], 0.1) + old[i], 1.0));
    store(p + 0xa0, &new);
}

/// Impulse of a spring: 2 * mass * 0.008 * spring * (1 - a) * min(time step, 3), the form both spring functions share.
unsafe fn spring_step(p: u64, spring: f32, t: f32) -> f32 {
    let m = rf32(p + 0xf0) * f32::from_bits(0x3c03126f); // 0.008
    let k = (m + m) * spring;
    let step = fminnm(time_step(), 3.0);
    step * (t * k)
}

unsafe fn spring_collision(p: u64, spring: f32, dir: u64, point: u64, a: f32, b: f32, out: u64) {
    let t = 1.0 - a;
    if !(t > 0.0) {
        return;
    }
    let k = spring_step(p, spring, t);
    w32f(out, k * b);
    let f = -(k * b);
    let d: [f32; 3] = load(dir);
    let force = [d[0] * f, d[1] * f, d[2] * f];
    move_force(p, force);
    turn_force(p, force, load(point));
}

unsafe fn spring_collision_alt(p: u64, spring: f32, dir: u64, point: u64, a: f32, b: f32, normal: u64, out: u64) {
    let t = 1.0 - a;
    if !(t > 0.0) {
        return;
    }
    let d: [f32; 3] = load(dir);
    let n: [f32; 3] = load(normal);
    let dot = fma(d[2], n[2], fma(d[0], n[0], d[1] * n[1]));
    if dot > 0.0 {
        store(normal, &[-n[0], -n[1], -n[2]]);
    }
    let mut o = spring_step(p, spring, t) * b;
    w32f(out, o);
    if r16(p + 0x182) & 1 != 0 {
        o *= 0.75;
        w32f(out, o);
    }
    let n: [f32; 3] = load(normal);
    let force = [o * n[0], o * n[1], o * n[2]];
    move_force(p, force);
    turn_force(p, force, load(point));
}

unsafe fn spring_dampening(p: u64, a: f32, b: f32, dir: u64, point: u64, rel: u64) {
    let v: [f32; 3] = load(rel);
    let dr: [f32; 3] = load(dir);
    let pt: [f32; 3] = load(point);
    let dot = fma(v[2], dr[2], fma(v[0], dr[0], v[1] * dr[1]));
    // speed of the point: (turn + friction turn) x point + move speed + friction move speed
    let (t, ft): ([f32; 3], [f32; 3]) = (load(p + 0xa0), load(p + 0xc0));
    let spin = [t[0] + ft[0], t[1] + ft[1], t[2] + ft[2]];
    let c = cross(spin, pt);
    let (mv, fv): ([f32; 3], [f32; 3]) = (load(p + 0x90), load(p + 0xb0));
    let sp = [c[0] + mv[0] + fv[0], c[1] + mv[1] + fv[1], (c[2] + mv[2]) + fv[2]];
    let along = fma(sp[2], dr[2], fma(sp[0], dr[0], sp[1] * dr[1]));
    // step size, doubled when bit 0 of the flags is set, limited to +-G
    let s = fminnm(time_step(), 3.0) * a;
    let mut k = if r16(p + 0x182) & 1 == 0 { s } else { s + s };
    let g = rf32(got(GOT_DAMPING_LIMIT));
    if k > g {
        k = g;
    } else if k < -g {
        k = -g;
    }
    let mut d = k * -dot;
    let after = along + d;
    if d > 0.0 && after > 0.0 {
        d = 0.0;
        if along < 0.0 {
            d = -along;
        }
    } else if d < 0.0 && after < 0.0 {
        d = 0.0;
        if along > 0.0 {
            d = -along;
        }
    }
    // impulse: d divided by the effective mass along the contact, at most |b| * H
    let o = torque(p, dr, pt);
    let sq = fma(o[2], o[2], fma(o[0], o[0], o[1] * o[1]));
    let mass = rf32(p + 0xf0);
    let effective = 1.0 / mass + sq / rf32(p + 0xf4);
    let limit_imp = f32::from_bits(b.to_bits() & 0x7fff_ffff) * rf32(got(GOT_DAMPING_SCALE));
    let mut imp = d * (1.0 / effective);
    if imp > limit_imp {
        imp = limit_imp;
    }
    let force = [dr[0] * imp, dr[1] * imp, imp * dr[2]];
    move_force(p, force);
    turn_force(p, force, pt);
}

/// a x b through math::cross, which keeps the exact fused multiply-add order.
unsafe fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    let a = [a[0], a[1], a[2], 1.0];
    let b = [b[0], b[1], b[2], 1.0];
    let mut out = [0.0f32; 4];
    crate::math::cross(&a as *const _ as u64, &b as *const _ as u64, core::ptr::addr_of_mut!(out) as u64);
    let out = core::ptr::read_volatile(&out);
    [out[0], out[1], out[2]]
}

#[no_mangle]
pub unsafe extern "C" fn G_348688(c: *mut Cpu) {
    let p = (*c).x[0];
    verify::port_regions(c, G_348688_orig, Ret::None, &[(p + 0xa0, 12)], |c| unsafe {
        turn_force_multiplayer(c.x[0], load(c.x[1]), load(c.x[2]))
    });
}

#[no_mangle]
pub unsafe extern "C" fn G_3506fc(c: *mut Cpu) {
    let (p, out) = ((*c).x[0], (*c).x[3]);
    verify::port_regions(c, G_3506fc_orig, Ret::W0, &[(p + 0x90, 0x20), (out, 4)], |c| unsafe {
        spring_collision(c.x[0], c.s(0), c.x[1], c.x[2], c.s(1), c.s(2), c.x[3]);
        c.set_w(0, 1);
    });
}

#[no_mangle]
pub unsafe extern "C" fn G_3508d0(c: *mut Cpu) {
    let (p, normal, out) = ((*c).x[0], (*c).x[3], (*c).x[4]);
    verify::port_regions(c, G_3508d0_orig, Ret::W0, &[(p + 0x90, 0x20), (normal, 12), (out, 4)], |c| unsafe {
        spring_collision_alt(c.x[0], c.s(0), c.x[1], c.x[2], c.s(1), c.s(2), c.x[3], c.x[4]);
        c.set_w(0, 1);
    });
}

#[no_mangle]
pub unsafe extern "C" fn G_350af0(c: *mut Cpu) {
    let p = (*c).x[0];
    verify::port_regions(c, G_350af0_orig, Ret::W0, &[(p + 0x90, 0x20)], |c| unsafe {
        spring_dampening(c.x[0], c.s(0), c.s(1), c.x[1], c.x[2], c.x[3]);
        c.set_w(0, 1);
    });
}
