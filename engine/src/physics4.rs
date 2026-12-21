//! CPhysical::ApplyFriction(float, CColPoint&) (0x350e70), rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! CColPoint: +0 point, +0x14 normal, +0x24 surface A (u8), +0x26 surface B (u8).
//! CPhysical: +0x59 bit 5 selects the plain form (only the move friction on x and y), otherwise the friction also
//! turns the object (+0xc0 friction turn speed) and may spawn four sparks (particle 1) for fast sliding on some surfaces.
//!
//! The speeds are computed first (`plan`, no writes), then written, then the sparks are spawned. With
//! verification on, a call that plans sparks is not shadowed: the original would spawn them too.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, fma, sqrt};
use crate::math::{load, store};
use crate::mem::*;
use crate::physics::{time_step, torque};
use crate::verify::{self, Ret};

const SURFACE_IS_SPARKY: u64 = 0x36a450; // CSurfaceTable query, returns 1 for surfaces that throw sparks
const ADD_PARTICLE: u64 = 0x48bcc8;

extern "C" {
    fn G_350e70_orig(c: *mut Cpu);
}

struct Plan {
    ret: u32,
    friction_move: Option<[f32; 3]>,
    friction_turn: Option<[f32; 3]>,
    spark: Option<([f32; 4], u64)>, // direction, CColPoint
}

const NOTHING: Plan = Plan { ret: 1, friction_move: None, friction_turn: None, spark: None };

unsafe fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    let a = [a[0], a[1], a[2], 1.0];
    let b = [b[0], b[1], b[2], 1.0];
    let mut out = [0.0f32; 4];
    crate::math::cross(&a as *const _ as u64, &b as *const _ as u64, core::ptr::addr_of_mut!(out) as u64);
    let out = core::ptr::read_volatile(&out);
    [out[0], out[1], out[2]]
}

/// Part of the velocity of the contact that lies in the plane of the normal, and its length.
pub(crate) fn tangent(v: [f32; 3], n: [f32; 3]) -> ([f32; 3], f32) {
    let vn = fma(v[2], n[2], fma(n[0], v[0], v[1] * n[1]));
    let t = [v[0] - n[0] * vn, v[1] - n[1] * vn, v[2] - n[2] * vn];
    (t, sqrt(fma(t[2], t[2], fma(t[0], t[0], t[1] * t[1]))))
}

unsafe fn plan(c: *mut Cpu, p: u64, a: f32, col: u64) -> Plan {
    let n: [f32; 3] = load(col + 0x14);
    let (v, fv): ([f32; 3], [f32; 3]) = (load(p + 0x90), load(p + 0xb0));
    if r8(p + 0x59) & 0x20 != 0 {
        let (t, mag) = tangent(v, n);
        if !(mag > 0.0) {
            return Plan { ret: 0, ..NOTHING };
        }
        let inv = 1.0 / mag;
        let step = ((-time_step()) / rf32(p + 0xf0)) * a;
        let s = if step > -mag { step } else { -mag };
        let new = [fv[0] + (t[0] * inv) * s, fv[1] + (t[1] * inv) * s, fv[2] + 0.0];
        return Plan { friction_move: Some(new), ..NOTHING };
    }
    let (pos, point): ([f32; 3], [f32; 3]) = (load(p + 0x40), load(col));
    let rel = [point[0] - pos[0], point[1] - pos[1], point[2] - pos[2]];
    let (turn, ft): ([f32; 3], [f32; 3]) = (load(p + 0xa0), load(p + 0xc0));
    let spin = [turn[0] + ft[0], turn[1] + ft[1], turn[2] + ft[2]];
    let at = cross(spin, rel);
    let vt = [(at[0] + v[0]) + fv[0], (at[1] + v[1]) + fv[1], (at[2] + v[2]) + fv[2]];
    let (t, mag) = tangent(vt, n);
    if !(mag > 0.0) {
        return Plan { ret: 0, ..NOTHING };
    }
    let inv = 1.0 / mag;
    let unit = [t[0] * inv, t[1] * inv, t[2] * inv];
    let mass = rf32(p + 0xf0);
    let floor = ((time_step() as f64) * -1.5 * (a as f64)) as f32;
    let m = mass * -mag;
    let s = if m < floor { floor } else { m };
    let f = [unit[0] * s, unit[1] * s, unit[2] * s];
    let inv_mass = 1.0 / mass;
    let new_move: [f32; 3] = core::array::from_fn(|i| f[i] * inv_mass + fv[i]);
    let q = torque(p, f, rel);
    let inv_turn = 1.0 / rf32(p + 0xf4);
    let new_turn: [f32; 3] = core::array::from_fn(|i| q[i] * inv_turn + ft[i]);
    let mut plan = Plan { friction_move: Some(new_move), friction_turn: Some(new_turn), ..NOTHING };
    if mag > f32::from_bits(0x3dcc_cccd) {
        let b = r8(col + 0x26);
        if b != 2 && b != 4 && call(c, SURFACE_IS_SPARKY, &[r8(col + 0x24) as u64]).0 as u32 == 1 {
            let dir = [(unit[0] * 0.25) * mag, (unit[1] * 0.25) * mag, mag * (unit[2] * 0.25), 1.0];
            plan.spark = Some((dir, col));
        }
    }
    plan
}

unsafe fn apply(c: *mut Cpu, p: u64, plan: &Plan) {
    if let Some(v) = &plan.friction_move {
        store(p + 0xb0, v);
    }
    if let Some(v) = &plan.friction_turn {
        store(p + 0xc0, v);
    }
    if let Some((dir, col)) = &plan.spark {
        for _ in 0..4 {
            call_f(c, ADD_PARTICLE, &[1, *col, dir.as_ptr() as u64, 0, 0, 0, 0, 0], &[0.0]);
        }
    }
    (*c).set_w(0, plan.ret);
}

#[no_mangle]
pub unsafe extern "C" fn G_350e70(c: *mut Cpu) {
    let (p, a, col) = ((*c).x[0], (*c).s(0), (*c).x[1]);
    let plan = plan(c, p, a, col);
    if plan.spark.is_some() {
        apply(c, p, &plan);
        return;
    }
    verify::port_regions(c, G_350e70_orig, Ret::W0, &[(p + 0xb0, 0x1c)], |c| unsafe { apply(c, p, &plan) });
}
