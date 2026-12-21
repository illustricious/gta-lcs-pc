//! CPhysical::ApplyFriction(CPhysical*, float, CColPoint&) (0x351264), rewritten from libGame.so 2.4.379 (behaviour
//! unchanged). x0 and x1 are the two bodies, x2 the CColPoint, s0 the friction coefficient; returns 1 if it acted.
//!
//! Flag bit 13 (+0x58) marks a body that does not turn: only its move speed counts, with its plain mass, and only its
//! friction move speed changes. Otherwise the speed of the contact point (turn included) and the effective mass at
//! that point are used, and the friction turn speed changes too. The direction of the friction is always the one of
//! the first body's sliding.

use crate::cpu::Cpu;
use crate::guest::fma;
use crate::math::{load, store};
use crate::mem::*;
use crate::physics::{add_scaled, addr, get_speed, time_step, torque};
use crate::physics4::tangent;
use crate::verify::{self, Ret};

extern "C" {
    fn G_351264_orig(c: *mut Cpu);
}

struct Side {
    p: u64,
    turns: bool,
    rel: [f32; 3],
    tangent: [f32; 3],
    speed: f32,
}

unsafe fn side(p: u64, col: u64) -> Side {
    let turns = r64(p + 0x58) & 0x2000 == 0;
    let point: [f32; 3] = load(col);
    let pos: [f32; 3] = load(p + 0x40);
    let rel = [point[0] - pos[0], point[1] - pos[1], point[2] - pos[2]];
    let v: [f32; 3] = if turns {
        let at = [rel[0], rel[1], rel[2], 1.0];
        let mut out = [0.0f32; 4];
        get_speed(p, addr(&at), core::ptr::addr_of_mut!(out) as u64);
        let out = core::ptr::read_volatile(&out);
        [out[0], out[1], out[2]]
    } else {
        load(p + 0x90)
    };
    let (tangent, speed) = tangent(v, load(col + 0x14));
    Side { p, turns, rel, tangent, speed }
}

/// Mass of the body as felt at the contact point, along the direction of the friction.
unsafe fn felt_mass(s: &Side, dir: [f32; 3]) -> f32 {
    if !s.turns {
        return rf32(s.p + 0xf0);
    }
    let inverse_mass = 1.0 / rf32(s.p + 0xf0);
    // the moment is taken about the entity position here, not about the centre of mass
    let arm = [s.rel[0], s.rel[1], s.rel[2], 1.0];
    let d = [dir[0], dir[1], dir[2], 1.0];
    let mut lever = [0.0f32; 4];
    crate::math::cross(addr(&arm), addr(&d), core::ptr::addr_of_mut!(lever) as u64);
    let l = core::ptr::read_volatile(&lever);
    let l2 = fma(l[2], l[2], fma(l[0], l[0], l[1] * l[1]));
    1.0 / (inverse_mass + l2 / rf32(s.p + 0xf4))
}

unsafe fn push(s: &Side, dir: [f32; 3], j: f32) {
    let force = [dir[0] * j, dir[1] * j, dir[2] * j];
    add_scaled(s.p + 0xb0, force, 1.0 / rf32(s.p + 0xf0), false);
    if s.turns {
        let t = torque(s.p, force, s.rel);
        add_scaled(s.p + 0xc0, t, 1.0 / rf32(s.p + 0xf4), false);
    }
}

unsafe fn apply(a: u64, b: u64, friction: f32, col: u64) -> u32 {
    let (a, b) = (side(a, col), side(b, col));
    // a turning vehicle gets no friction from a body that does not turn
    if a.turns != b.turns {
        let turning = if a.turns { &a } else { &b };
        if r64(turning.p + 0x58) & 0xe == 4 {
            return 0;
        }
    }
    let dir = if a.speed != 0.0 {
        let inv = 1.0 / a.speed;
        [a.tangent[0] * inv, a.tangent[1] * inv, a.tangent[2] * inv]
    } else {
        a.tangent
    };
    let (ma, mb) = (felt_mass(&a, dir), felt_mass(&b, dir));
    let common = fma(ma, a.speed, b.speed * mb) / (ma + mb);
    if !(a.speed - common > 0.0) {
        return 0;
    }
    let mut ja = ma * (common - a.speed);
    let mut jb = mb * (common - b.speed);
    let limit = time_step() * friction;
    if ja < -limit {
        ja = -limit;
    }
    // between two bodies that do not turn only the first impulse is limited
    if (a.turns || b.turns) && jb > limit {
        jb = limit;
    }
    push(&a, dir, ja);
    push(&b, dir, jb);
    1
}

#[no_mangle]
pub unsafe extern "C" fn G_351264(c: *mut Cpu) {
    let (a, b, col, friction) = ((*c).x[0], (*c).x[1], (*c).x[2], (*c).s(0));
    let regions = [(a + 0xb0, 0x1c), (b + 0xb0, 0x1c)];
    verify::port_regions(c, G_351264_orig, Ret::W0, &regions, |c| unsafe {
        let ret = apply(a, b, friction, col);
        c.set_w(0, ret);
    });
}
