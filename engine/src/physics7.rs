//! CPhysical::ApplyCollisionAlt (0x350148), rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! The collision response against something that does not move: x1 is the other entity, x2 the CColPoint, x3 receives
//! the impulse, x4 and x5 are CVectors that collect the change of the move and turn speed. Returns 0 when the contact
//! point is not moving into the surface.

use crate::cpu::Cpu;
use crate::guest::{call, fma};
use crate::math::{load, rotate_vector, store};
use crate::mem::*;
use crate::physics::{add_scaled, addr, time_step, torque};
use crate::verify::{self, Ret};

const FIND_PLAYER_PED: u64 = 0x354150;
const GOT_PROTECTED_MODEL: u64 = 0x7f9608; // the model at +0x1b8 keeps +0x203 set only against the player

extern "C" {
    fn G_350148_orig(c: *mut Cpu);
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    fma(a[2], b[2], fma(a[0], b[0], a[1] * b[1]))
}

/// Coefficient of the soft landing of an object that is nearly at rest, if this vehicle takes one.
unsafe fn resting(p: u64) -> Option<f32> {
    let flags = r64(p + 0x58);
    if flags & 0xe != 4 || r16(p + 0x182) & 0x10 != 0 {
        return None;
    }
    let threshold = time_step() * f32::from_bits(0x3c03_126f); // 0.008
    let vehicle = r32(p + 0x3a8);
    let (factor, coefficient) = if vehicle == 1 || (vehicle == 5 && flags & 0x1e0 == 0x40) {
        let factor = if vehicle == 1 { 0x3f99_999a } else { 0x3fa6_6666 }; // 1.2, 1.3
        (factor, 0xbf4c_cccd) // -0.8
    } else {
        if !(rf32(p + 0x38) < f32::from_bits(0xbe99_999a)) {
            return None;
        }
        (0x3f8c_cccd, 0xbf6b_851f) // 1.1, -0.92
    };
    let limit = threshold * f32::from_bits(factor);
    let v: [f32; 3] = load(p + 0x90);
    let still = v[0].abs() < limit && v[1].abs() < limit && v[2].abs() < limit + limit;
    still.then_some(f32::from_bits(coefficient))
}

/// The response for an entity with infinite mass: only its speed along the normal is taken away.
unsafe fn plain(p: u64, col: u64, impulse: u64) -> u32 {
    let v: [f32; 3] = load(p + 0x90);
    let n: [f32; 3] = load(col + 0x14);
    let d = dot(v, n);
    if !(d < 0.0) {
        return 0;
    }
    let j = rf32(p + 0xf0) * -d;
    w32f(impulse, j);
    add_scaled(p + 0x90, [n[0] * j, n[1] * j, n[2] * j], 1.0 / rf32(p + 0xf0), false);
    1
}

unsafe fn apply(c: *mut Cpu, p: u64, other: u64, col: u64, impulse: u64, move_sum: u64, turn_sum: u64) -> u32 {
    if ri16(p + 0x7c) as u32 == r16(r64(got(GOT_PROTECTED_MODEL)) + 0x1b8) as u32 && call(c, FIND_PLAYER_PED, &[]).0 != other {
        w8(p + 0x203, 0);
    }
    if r8(p + 0x59) & 0x20 != 0 {
        return plain(p, col, impulse);
    }
    let pos: [f32; 3] = load(p + 0x40);
    let point: [f32; 3] = load(col);
    let rel = [point[0] - pos[0], point[1] - pos[1], point[2] - pos[2]];
    let turn: [f32; 3] = load(p + 0xa0);
    let friction_turn: [f32; 3] = load(p + 0xc0);
    let spin = [turn[0] + friction_turn[0], turn[1] + friction_turn[1], turn[2] + friction_turn[2], 1.0];
    let rel4 = [rel[0], rel[1], rel[2], 1.0];
    let mut at = [0.0f32; 4];
    crate::math::cross(addr(&spin), addr(&rel4), core::ptr::addr_of_mut!(at) as u64);
    let at = core::ptr::read_volatile(&at);
    let v: [f32; 3] = load(p + 0x90);
    let friction_move: [f32; 3] = load(p + 0xb0);
    let contact: [f32; 3] = core::array::from_fn(|i| (at[i] + v[i]) + friction_move[i]);
    let n: [f32; 3] = load(col + 0x14);
    let speed = dot(contact, n);
    if !(speed < 0.0) {
        return 0;
    }

    // effective mass at the contact point
    let mut com = [0.0f32; 4];
    rotate_vector(p + 0x10, p + 0x108, core::ptr::addr_of_mut!(com) as u64);
    let com = core::ptr::read_volatile(&com);
    let inverse_mass = 1.0 / rf32(p + 0xf0);
    let arm = [rel[0] - com[0], rel[1] - com[1], rel[2] - com[2], 1.0];
    let n4 = [n[0], n[1], n[2], 1.0];
    let mut lever = [0.0f32; 4];
    crate::math::cross(addr(&arm), addr(&n4), core::ptr::addr_of_mut!(lever) as u64);
    let lever = core::ptr::read_volatile(&lever);
    let lever2 = dot([lever[0], lever[1], lever[2]], [lever[0], lever[1], lever[2]]);
    let mass = 1.0 / (inverse_mass + lever2 / rf32(p + 0xf4));

    let j = if let Some(coefficient) = resting(p) {
        (speed * coefficient) * mass
    } else {
        let flags = r64(p + 0x58);
        // a car landing on its wheels (or on surface 0x16) bounces less softly
        let car = flags & 0xe == 4 && r32(p + 0x3a8) == 1 && (r8(col + 0x26) == 0x16 || n[2] < 0.5);
        let elasticity = rf32(p + 0x100);
        let k = if car { fma(-elasticity, 2.0, -1.0) } else { -(elasticity + 1.0) };
        mass * (speed * k)
    };
    w32f(impulse, j);

    let inverse_mass = 1.0 / rf32(p + 0xf0);
    let mut force = [n[0] * j, n[1] * j, j * n[2]];
    let flags = r64(p + 0x58);
    if flags & 0xe != 4 {
        add_scaled(move_sum, force, inverse_mass, false);
    } else {
        let mut delta = [force[0] * inverse_mass, force[1] * inverse_mass, force[2] * inverse_mass];
        let extra = flags & (1 << 33) == 0 || {
            let v: [f32; 3] = load(p + 0x90);
            !(dot(v, v) > f32::from_bits(0x3dcc_cccd)) // 0.1
                && (r64(other + 0x58) & 0xe == 2 || r16(other + 0x182) & 4 != 0)
        };
        if extra {
            let k = f32::from_bits(0x3f99_999a); // 1.2
            delta = [delta[0] * k, delta[1] * k, delta[2] * k];
        }
        add_scaled(move_sum, delta, 1.0, false);
        let k = f32::from_bits(0x3f4c_cccd); // 0.8
        force = [force[0] * k, force[1] * k, force[2] * k];
    }
    let t = torque(p, force, rel);
    add_scaled(turn_sum, t, 1.0 / rf32(p + 0xf4), false);
    1
}

#[no_mangle]
pub unsafe extern "C" fn G_350148(c: *mut Cpu) {
    let x = (*c).x;
    let (p, other, col, impulse, move_sum, turn_sum) = (x[0], x[1], x[2], x[3], x[4], x[5]);
    let regions = [(p + 0x90, 12), (p + 0x203, 1), (impulse, 4), (move_sum, 12), (turn_sum, 12)];
    verify::port_regions(c, G_350148_orig, Ret::W0, &regions, |c| unsafe {
        let ret = apply(c, p, other, col, impulse, move_sum, turn_sum);
        c.set_w(0, ret);
    });
}
