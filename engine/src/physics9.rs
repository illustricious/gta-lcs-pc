//! CPhysical::ApplyCollision(CPhysical*, CColPoint&, float&, float&) (0x34e4e8), rewritten from libGame.so 2.4.379
//! (behaviour unchanged). x0 = this (A), x1 = the other body (B), x2 = the contact, x3 and x4 receive the impulses.
//! Returns 0 when the bodies are not moving into each other.
//!
//! Two parts. First, a loose object that is still standing (B not turning-free and flagged 11 or 44): A hits it as if
//! it were a wall, and if the hit is strong enough it is knocked loose (glass, damage, particles, money). Then, unless
//! that ended the call, the response between two bodies: flag bit 13 marks a body that does not turn.
//!
//! The first part, and the call of B's virtual functions for flag bit 15, have effects that must happen once, so those
//! calls are not shadowed.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, call_ptr, fma};
use crate::math::{load, rotate_vector, store};
use crate::mem::*;
use crate::physics::{add_scaled, addr, get_speed, torque};
use crate::verify::{self, Ret};

const RANDOM: u64 = 0x2e0ae8;
const IS_OBJECT_GLASS: u64 = 0x33092c;
const APPLY_MOVE_FORCE: u64 = 0x34e374;
const APPLY_TURN_FORCE: u64 = 0x34e3d8;
const APPLY_FRICTION_TURN_FORCE: u64 = 0x350064;
const PTR_NODE_NEW: u64 = 0x357104;
const CREATE_SOME_MONEY: u64 = 0x3d8ef8;
const OBJECT_DAMAGE: u64 = 0x40c86c;
const ADD_PARTICLE_OBJECT: u64 = 0x410078;
const IS_PLAYER: u64 = 0x41b1ac;
const WINDOW_COLLISION: u64 = 0x47aaac;
const WINDOW_SOFT_COLLISION: u64 = 0x47ae30;

const GOT_NUM_MODELS: u64 = 0x7f8fa0;
const GOT_MODEL_INFO: u64 = 0x7f8fb0;
const GOT_PLAYER_INDEX: u64 = 0x7f9118;
const GOT_PLAYERS: u64 = 0x7f9120;
const GOT_OBJECT_MODELS: u64 = 0x7f9608;
const GOT_MOVING_LIST: u64 = 0x7f9e08;
const GOT_CHEAT: u64 = 0x7f9e28;
const GOT_MONEY_SCORE: u64 = 0x7f9e40;

/// Loose objects that are not moving yet.
const STANDING: u64 = 0x1000_0000_0800;

extern "C" {
    fn G_34e4e8_orig(c: *mut Cpu);
}

struct Args {
    a: u64,
    b: u64,
    col: u64,
    impulse_a: u64,
    impulse_b: u64,
    /// Mass factors.
    factor_a: f32,
    factor_b: f32,
    /// B is the vehicle of A (ped), or A the vehicle of B.
    a_owns_b: bool,
    b_owns_a: bool,
    /// (B+0x182 & 0xc) != 4
    b_free: bool,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    fma(a[2], b[2], fma(a[0], b[0], a[1] * b[1]))
}

fn scale(v: [f32; 3], k: f32) -> [f32; 3] {
    [v[0] * k, v[1] * k, v[2] * k]
}

unsafe fn flags(p: u64) -> u64 {
    r64(p + 0x58)
}

unsafe fn frozen(p: u64) -> bool {
    r16(p + 0x182) & 4 != 0
}

unsafe fn centre_of_mass(p: u64) -> [f32; 3] {
    let mut com = [0.0f32; 4];
    rotate_vector(p + 0x10, p + 0x108, core::ptr::addr_of_mut!(com) as u64);
    let com = core::ptr::read_volatile(&com);
    [com[0], com[1], com[2]]
}

unsafe fn relative(col: u64, p: u64) -> [f32; 3] {
    let point: [f32; 3] = load(col);
    let pos: [f32; 3] = load(p + 0x40);
    [point[0] - pos[0], point[1] - pos[1], point[2] - pos[2]]
}

/// Velocity of the contact on a turning body.
unsafe fn contact_speed(p: u64, rel: [f32; 3]) -> [f32; 3] {
    let at = [rel[0], rel[1], rel[2], 1.0];
    let mut out = [0.0f32; 4];
    get_speed(p, addr(&at), core::ptr::addr_of_mut!(out) as u64);
    let out = core::ptr::read_volatile(&out);
    [out[0], out[1], out[2]]
}

/// Inverse of the mass felt at `rel` along `n` by a turning body whose mass is scaled by `k`.
unsafe fn felt_mass(p: u64, rel: [f32; 3], com: [f32; 3], n: [f32; 3], k: f32) -> f32 {
    let inverse_mass = 1.0 / (k * rf32(p + 0xf0));
    let arm = [rel[0] - com[0], rel[1] - com[1], rel[2] - com[2], 1.0];
    let n4 = [n[0], n[1], n[2], 1.0];
    let mut lever = [0.0f32; 4];
    crate::math::cross(addr(&arm), addr(&n4), core::ptr::addr_of_mut!(lever) as u64);
    let l = core::ptr::read_volatile(&lever);
    let l = [l[0], l[1], l[2]];
    1.0 / (inverse_mass + dot(l, l) / (k * rf32(p + 0xf4)))
}

/// Speed along the normal that a body leaves the contact with.
unsafe fn outgoing(p: u64, dn: f32, common: f32, elasticity: f32) -> f32 {
    if flags(p) & (1 << 33) == 0 {
        fma(-(dn - common), elasticity, common)
    } else {
        common
    }
}

/// move += force / mass, limited.
unsafe fn push_move(p: u64, force: [f32; 3]) {
    add_scaled(p + 0x90, force, 1.0 / rf32(p + 0xf0), true);
}

/// turn += torque / turn mass, limited.
unsafe fn push_turn(p: u64, force: [f32; 3], rel: [f32; 3]) {
    let t = torque(p, force, rel);
    add_scaled(p + 0xa0, t, 1.0 / rf32(p + 0xf4), true);
}

unsafe fn call_vector(c: *mut Cpu, va: u64, this: u64, force: [f32; 3], point: Option<[f32; 3]>) {
    let f = [force[0], force[1], force[2], 1.0];
    match point {
        Some(p) => {
            let p = [p[0], p[1], p[2], 1.0];
            call(c, va, &[this, addr(&f), addr(&p)]);
        }
        None => {
            call(c, va, &[this, addr(&f)]);
        }
    }
}

// ---- the standing object ------------------------------------------------------------------------------------

unsafe fn model_info(p: u64) -> u64 {
    let model = ri16(p + 0x7c) as i32;
    if model >= 0 && ri32(got(GOT_NUM_MODELS)) > model {
        r64(r64(got(GOT_MODEL_INFO)) + 8 * model as u64)
    } else {
        0
    }
}

/// Glass-like object of info type 1.
unsafe fn is_window_object(info: u64) -> bool {
    r8(info + 0x28) | 2 == 3 && r16(info + 0x56) & 0x6000 != 0
}

unsafe fn break_window(c: *mut Cpu, x: &Args, impulse: f32) {
    let point: [f32; 4] = load(x.col);
    let speed: [f32; 4] = load(x.a + 0x90);
    call_f(c, WINDOW_COLLISION, &[x.b, addr(&speed), addr(&point), 0], &[impulse]);
}

/// Money for the player and points, when an object is knocked loose.
unsafe fn reward(c: *mut Cpu, b: u64) {
    let index = r8(got(GOT_PLAYER_INDEX)) as u64;
    let stat = got(GOT_PLAYERS) + index * 0x1a0 + 0x17c;
    let old = flags(b);
    w64(b + 0x58, old & !0x800);
    w32(stat, r32(stat).wrapping_add(2));
    let r = call(c, RANDOM, &[]).0 as u32;
    let q = (r & 0xffff).wrapping_mul(0x8889) >> 20;
    let add = r.wrapping_sub(q.wrapping_mul(30)).wrapping_add(30) & 0xffff;
    let score = got(GOT_MONEY_SCORE);
    w32(score, r32(score).wrapping_add(add));
}

unsafe fn mark_broken(b: u64) {
    w16(b + 0x1f5, r16(b + 0x1f5) | 0x40);
}

/// Effects of the particular models after a hit on a standing object.
unsafe fn model_effects(c: *mut Cpu, b: u64) {
    let info = r64(got(GOT_OBJECT_MODELS));
    let model = ri16(b + 0x7c) as i32 as u32;
    let is = |o: u64| model == unsafe { r16(info + o) } as u32;
    let broken = r16(b + 0x1f5) & 0x40 != 0;
    if is(0x76) && !broken {
        let pos: [f32; 4] = load(b + 0x40);
        let at = [pos[0], pos[1], pos[2] + -0.5, pos[3]];
        call(c, ADD_PARTICLE_OBJECT, &[5, addr(&at), 1]);
        call(c, ADD_PARTICLE_OBJECT, &[6, addr(&at), 1]);
        mark_broken(b);
        return;
    }
    if (is(0x48) || is(0x4a)) && !broken {
        let pos: [f32; 4] = load(b + 0x40);
        let r = call(c, RANDOM, &[]).0 as u32;
        let q = ((r >> 2) & 0x3fff).wrapping_mul(0x147b) >> 17;
        let money = r.wrapping_sub(q.wrapping_mul(100)) & 0xffff;
        call(c, CREATE_SOME_MONEY, &[addr(&pos), money as u64]);
        mark_broken(b);
        return;
    }
    if flags(b) & 0xe == 8 && !is(0x10c) && !is(0x148) && !is(0x14a) {
        mark_broken(b);
    }
}

/// A does not move: B loses its "standing" flag and A bounces off (or neither is touched).
unsafe fn bounce_off_standing(x: &Args, normal_speed: f32) -> u32 {
    let (a, b, col) = (x.a, x.b, x.col);
    if frozen(b) {
        w32f(x.impulse_a, rf32(a + 0xf0) * -normal_speed);
        w32(x.impulse_b, 0);
        if frozen(a) {
            return 1;
        }
        let inverse_mass = 1.0 / rf32(a + 0xf0);
        let k = rf32(a + 0x100) + 1.0;
        let n: [f32; 3] = load(col + 0x14);
        let j = rf32(x.impulse_a);
        let delta = [((n[0] * k) * j) * inverse_mass, ((n[1] * k) * j) * inverse_mass, inverse_mass * (j * (k * n[2]))];
        add_scaled(a + 0x90, delta, 1.0, false);
        return 1;
    }
    u32::MAX // go on with the list and the response
}

/// Returns None when the response between the two bodies follows.
unsafe fn standing(c: *mut Cpu, x: &Args) -> Option<u32> {
    let (a, b, col) = (x.a, x.b, x.col);
    let n: [f32; 3] = load(col + 0x14);
    if r8(a + 0x59) & 0x20 != 0 {
        let speed = dot(load(a + 0x90), n);
        if speed < 0.0 {
            if flags(b) & 0xe != 8 {
                if !frozen(b) {
                    w64(b + 0x58, flags(b) & !0x800);
                }
                if bounce_off_standing(x, speed) == 1 {
                    return Some(1);
                }
            } else {
                let j = rf32(a + 0xf0) * -speed;
                w32f(x.impulse_a, j);
                w32f(x.impulse_b, j);
                let j = rf32(x.impulse_a);
                if j > rf32(b + 0x1f0) {
                    if is_window_object(model_info(b)) {
                        break_window(c, x, j);
                    } else if !frozen(b) {
                        reward(c, b);
                    }
                    if bounce_off_standing(x, speed) == 1 {
                        return Some(1);
                    }
                } else {
                    let mut j = j;
                    if is_window_object(model_info(b)) {
                        call_f(c, WINDOW_SOFT_COLLISION, &[b], &[j]);
                        j = rf32(x.impulse_a);
                    }
                    if !frozen(a) {
                        let inverse_mass = 1.0 / rf32(a + 0xf0);
                        let k = rf32(a + 0x100) + 1.0;
                        let delta = [
                            ((n[0] * k) * j) * inverse_mass,
                            ((n[1] * k) * j) * inverse_mass,
                            inverse_mass * (j * (k * n[2])),
                        ];
                        add_scaled(a + 0x90, delta, 1.0, false);
                    }
                    return Some(1);
                }
            }
        }
    } else {
        let rel = relative(col, a);
        let speed = dot(contact_speed(a, rel), n);
        if speed < 0.0 {
            if flags(b) & 0xe == 8 {
                let com = centre_of_mass(a);
                let mass = felt_mass(a, rel, com, n, 1.0);
                let j = if r8(a + 0x5c) & 2 == 0 {
                    mass * (-(rf32(a + 0x100) + 1.0) * speed)
                } else {
                    mass * -speed
                };
                w32f(x.impulse_a, j);
                w32f(x.impulse_b, j);
                if r8(b + 0x200) != 0 && rf32(x.impulse_a) > 20.0 {
                    call_f(c, OBJECT_DAMAGE, &[b, col], &[rf32(x.impulse_a)]);
                    if r8(b + 0x59) & 2 == 0 {
                        if !frozen(a) {
                            let k = f32::from_bits(0x3e4c_cccd); // 0.2
                            let j = rf32(x.impulse_a);
                            let force = [(n[0] * k) * j, (n[1] * k) * j, (n[2] * k) * j];
                            call_vector(c, APPLY_MOVE_FORCE, a, force, None);
                            call_vector(c, APPLY_TURN_FORCE, a, force, Some(rel));
                        }
                        return Some(0);
                    }
                }
                let j = rf32(x.impulse_a);
                if (j > rf32(b + 0x1f0) || r8(a + 0x59) & 0x40 != 0) && !frozen(b) {
                    if call(c, IS_OBJECT_GLASS, &[b]).0 & 1 != 0 {
                        break_window(c, x, rf32(x.impulse_a));
                    } else {
                        w64(b + 0x58, flags(b) & !0x800);
                    }
                    model_effects(c, b);
                } else {
                    let mut j = j;
                    if is_window_object(model_info(b)) {
                        call_f(c, WINDOW_SOFT_COLLISION, &[b], &[j]);
                        j = rf32(x.impulse_a);
                    }
                    let mut force = [n[0] * j, n[1] * j, j * n[2]];
                    if flags(a) & 0xe == 4 && n[2] < f32::from_bits(0x3f33_3333) {
                        force[2] *= f32::from_bits(0x3e99_999a); // 0.3
                    }
                    if !frozen(a) {
                        call_vector(c, APPLY_MOVE_FORCE, a, force, None);
                        if !(flags(a) & 0xe == 4 && r8(got(GOT_CHEAT)) != 0) {
                            call_vector(c, APPLY_TURN_FORCE, a, force, Some(rel));
                        }
                    }
                    return Some(1);
                }
            } else {
                if !frozen(b) {
                    reward(c, b);
                }
            }
        }
    }

    // put the object that is loose now in the list of moving objects
    if flags(b) & STANDING != 0 {
        return Some(0);
    }
    if !frozen(b) && r64(b + 0x120) == 0 && flags(b) & (1 << 44) == 0 {
        let node = call(c, PTR_NODE_NEW, &[0x18]).0;
        let list = got(GOT_MOVING_LIST);
        w64(node, b);
        w64(b + 0x120, node);
        let head = r64(list);
        w64(node + 8, 0);
        w64(node + 0x10, head);
        if head != 0 {
            w64(head + 8, node);
        }
        w64(list, node);
    }
    None
}

// ---- the response between two bodies ------------------------------------------------------------------------

unsafe fn both_turn(c: *mut Cpu, x: &Args) -> u32 {
    let (a, b, col) = (x.a, x.b, x.col);
    let rel_a = relative(col, a);
    let rel_b = relative(col, b);
    let va = contact_speed(a, rel_a);
    let vb = contact_speed(b, rel_b);
    let com_a = centre_of_mass(a);
    let com_b = centre_of_mass(b);
    let n: [f32; 3] = load(col + 0x14);
    let (dn_a, dn_b) = (dot(va, n), dot(vb, n));
    let mass_a = felt_mass(a, rel_a, com_a, n, x.factor_a);
    let mass_b = felt_mass(b, rel_b, com_b, n, x.factor_b);
    let common = fma(mass_a, dn_a, dn_b * mass_b) / (mass_a + mass_b);
    if !(dn_a - common < 0.0) {
        return 0;
    }
    let elasticity = (rf32(a + 0x100) + rf32(b + 0x100)) * 0.5;
    let out_a = outgoing(a, dn_a, common, elasticity);
    let out_b = outgoing(b, dn_b, common, elasticity);
    w32f(x.impulse_a, mass_a * (out_a - dn_a));
    let back = -(out_b - dn_b);
    w32f(x.impulse_b, mass_b * back);
    let jb = -(mass_b * back) / x.factor_b;
    let n: [f32; 3] = load(col + 0x14);
    let ja = rf32(x.impulse_a) / x.factor_a;
    let mut force_a = scale(n, ja);
    let mut force_b = scale(n, jb);
    let mut arm_a = rel_a;
    let mut arm_b = rel_b;

    // cars: less lift, a lower point for the turn, and with the cheat also a friction push
    const CAR: u64 = 0x2_0000_000e;
    let lift = f32::from_bits(0x3e99_999a); // 0.3
    if flags(a) & CAR == 4 {
        if n[2] < f32::from_bits(0x3f33_3333) {
            force_a[2] *= lift;
        }
        if flags(a) & 0x1f0 == 0 {
            arm_a = scale(arm_a, f32::from_bits(0x3f4c_cccd)); // 0.8
        }
        if r8(got(GOT_CHEAT)) != 0 {
            let force = scale(force_a, f32::from_bits(0xbe99_999a)); // -0.3
            add_scaled(a + 0xb0, force, 1.0 / rf32(a + 0xf0), false);
            call_vector(c, APPLY_FRICTION_TURN_FORCE, a, force, Some(arm_a));
        }
    }
    if flags(b) & CAR == 4 {
        if n[2] > f32::from_bits(0xbf33_3333) {
            force_b[2] *= lift;
        }
        if flags(b) & 0x1f0 == 0 {
            arm_b = scale(arm_b, f32::from_bits(0x3f4c_cccd));
        }
        if r8(got(GOT_CHEAT)) != 0 {
            // the original pushes A here too
            let force = scale(force_b, f32::from_bits(0xbe99_999a));
            add_scaled(a + 0xb0, force, 1.0 / rf32(a + 0xf0), false);
            call_vector(c, APPLY_FRICTION_TURN_FORCE, a, force, Some(arm_b));
        }
    }

    if !frozen(a) {
        push_move(a, force_a);
        push_turn(a, force_a, arm_a);
    }
    if frozen(b) {
        return 1;
    }
    if r8(b + 0x59) & 0x80 != 0 {
        // flag bit 15: the object gets its own turn to react, with the speeds reversed
        flip(b);
        let table = r64(b);
        call_ptr(c, r64(table + 0xa8), &[b]);
        call_ptr(c, r64(r64(b) + 0xa0), &[b]);
        let v: [f32; 3] = load(b + 0x90);
        let t: [f32; 3] = load(b + 0xa0);
        store(b + 0xa0, &[-t[0], -t[1], -t[2]]);
        w64(b + 0x58, flags(b) & !0x8000);
        let inverse_mass = 1.0 / rf32(b + 0xf0);
        let v: [f32; 3] = core::array::from_fn(|i| crate::physics::limit(-v[i] + force_b[i] * inverse_mass));
        store(b + 0x90, &v);
    } else {
        push_move(b, force_b);
    }
    push_turn(b, force_b, arm_b);
    1
}

unsafe fn flip(p: u64) {
    for offset in [0x90, 0xa0] {
        let v: [f32; 3] = load(p + offset);
        store(p + offset, &[-v[0], -v[1], -v[2]]);
    }
}

/// A does not turn, B does.
unsafe fn a_rigid(x: &Args) -> u32 {
    let (a, b, col) = (x.a, x.b, x.col);
    let rel_b = relative(col, b);
    let vb = contact_speed(b, rel_b);
    let n: [f32; 3] = load(col + 0x14);
    let (dn_a, dn_b) = (dot(load(a + 0x90), n), dot(vb, n));
    let mass_a = x.factor_a * rf32(a + 0xf0);
    let mass_b = felt_mass(b, rel_b, centre_of_mass(b), n, x.factor_b);
    let common = if x.b_free { fma(mass_a, dn_a, dn_b * mass_b) / (mass_a + mass_b) } else { dn_b };
    if !(dn_a - common < 0.0) {
        return 0;
    }
    let elasticity = (rf32(a + 0x100) + rf32(b + 0x100)) * 0.5;
    let out_a = outgoing(a, dn_a, common, elasticity);
    let out_b = outgoing(b, dn_b, common, elasticity);
    let ridden = x.b_free && x.b_owns_a;
    w32f(x.impulse_a, mass_a * (out_a - dn_a));
    let back = -(out_b - dn_b);
    w32f(x.impulse_b, mass_b * back);
    let jb = -(mass_b * back) / x.factor_b;
    let n: [f32; 3] = load(col + 0x14);
    let ja = rf32(x.impulse_a) / x.factor_a;
    let force_b = scale(n, jb);
    let mut force_a = scale(n, ja);
    if !frozen(a) {
        if force_a[2] < 0.0 {
            force_a[2] = 0.0;
        }
        if ridden {
            force_a[0] += force_a[0];
            force_a[1] += force_a[1];
        }
        push_move(a, force_a);
    }
    if ridden || frozen(b) {
        return 1;
    }
    push_move(b, force_b);
    push_turn(b, force_b, rel_b);
    1
}

/// A turns, B does not.
unsafe fn b_rigid(x: &Args) -> u32 {
    let (a, b, col) = (x.a, x.b, x.col);
    let rel_a = relative(col, a);
    let va = contact_speed(a, rel_a);
    let n: [f32; 3] = load(col + 0x14);
    let (dn_a, dn_b) = (dot(va, n), dot(load(b + 0x90), n));
    let mass_a = felt_mass(a, rel_a, centre_of_mass(a), n, x.factor_a);
    let mass_b = x.factor_b * rf32(b + 0xf0);
    let common = fma(mass_a, dn_a, dn_b * mass_b) / (mass_a + mass_b);
    if !(dn_a - common < 0.0) {
        return 0;
    }
    let elasticity = (rf32(a + 0x100) + rf32(b + 0x100)) * 0.5;
    let out_a = outgoing(a, dn_a, common, elasticity);
    let out_b = outgoing(b, dn_b, common, elasticity);
    w32f(x.impulse_a, mass_a * (out_a - dn_a));
    let back = -(out_b - dn_b);
    w32f(x.impulse_b, mass_b * back);
    let jb = -(mass_b * back) / x.factor_b;
    let ja = rf32(x.impulse_a) / x.factor_a;
    let n: [f32; 3] = load(col + 0x14);
    let mut force_a = scale(n, ja);
    let mut force_b = scale(n, jb);
    if !(x.a_owns_b || frozen(a)) {
        if force_a[2] < 0.0 {
            force_a[2] = 0.0;
        }
        push_move(a, force_a);
        push_turn(a, force_a, rel_a);
    }
    if frozen(b) {
        return 1;
    }
    if force_b[2] < 0.0 {
        // never pushed down; a nearly still A also halves the rest
        if (dn_a.abs() as f64) < 0.01 {
            force_b[0] *= 0.5;
            force_b[1] *= 0.5;
        }
        force_b[2] = 0.0;
    }
    if x.a_owns_b {
        force_b[0] += force_b[0];
        force_b[1] += force_b[1];
    }
    push_move(b, force_b);
    1
}

/// Neither turns.
unsafe fn both_rigid(c: *mut Cpu, x: &Args) -> u32 {
    let (a, b, col) = (x.a, x.b, x.col);
    let n: [f32; 3] = load(col + 0x14);
    let (dn_a, dn_b) = (dot(load(a + 0x90), n), dot(load(b + 0x90), n));
    let (mass_a, mass_b) = (rf32(a + 0xf0), rf32(b + 0xf0));
    let bike = flags(a) & 0xe == 6 && r32(a + 0x3dc) == 0xb;
    let common = if bike {
        fma(mass_a + mass_a, dn_a, mass_b * dn_b) / fma(mass_a, 2.0, mass_b)
    } else {
        // the smaller of B's speed and zero (zero for NaN)
        if dn_b <= 0.0 { dn_b } else { 0.0 }
    };
    if !(dn_a - common < 0.0) {
        return 0;
    }
    let elasticity = (rf32(a + 0x100) + rf32(b + 0x100)) * 0.5;
    let out_a = outgoing(a, dn_a, common, elasticity);
    let ja = mass_a * (out_a - dn_a);
    w32f(x.impulse_a, ja);
    let n: [f32; 3] = load(col + 0x14);
    if !frozen(a) {
        push_move(a, scale(n, ja));
    }
    if !bike || !(dn_b - common < 0.0) {
        return 1;
    }
    let out_b = outgoing(b, dn_b, common, elasticity);
    let back = -(out_b - dn_b);
    w32f(x.impulse_b, mass_b * back);
    let n: [f32; 3] = load(col + 0x14);
    if !frozen(b) {
        call_vector(c, APPLY_MOVE_FORCE, b, scale(n, -(mass_b * back)), None);
    }
    1
}

unsafe fn respond(c: *mut Cpu, x: &Args) -> u32 {
    match (flags(x.a) & 0x2000 == 0, flags(x.b) & 0x2000 == 0) {
        (true, true) => both_turn(c, x),
        (false, true) => a_rigid(x),
        (true, false) => b_rigid(x),
        (false, false) => both_rigid(c, x),
    }
}

/// The mass factors and ownership flags.
unsafe fn arguments(c: *mut Cpu, r: [u64; 5]) -> Args {
    let [a, b, col, impulse_a, impulse_b] = r;
    let light = |p: u64| if unsafe { r16(p + 0x182) } & 1 != 0 { 2.0 } else { 1.0 };
    let b_fixed = flags(b) & 0x2000 != 0;
    let factor_a = if b_fixed { 10.0 } else { light(a) };
    let a_owns_b = b_fixed && flags(b) & 0xe == 6 && r64(b + 0x5d8) == a;
    let mut b_owns_a = false;
    let factor_b = if flags(a) & 0x2000 == 0 {
        light(b)
    } else {
        let mut k = 10.0;
        if flags(a) & 0xe == 6 && call(c, IS_PLAYER, &[a]).0 & 1 != 0 && flags(b) & 0xe == 4 {
            if flags(b) & 0x1e0 == 0x40 || r8(a + 0x5c) & 2 != 0 {
                let excess = crate::guest::fmax(rf32(b + 0xf0) + -2000.0, 0.0);
                k = 1.0 / fma(excess, f32::from_bits(0x3951_b717), 1.0);
            }
        }
        if flags(a) & 0xe == 6 {
            b_owns_a = r64(a + 0x5d8) == b;
        }
        k
    };
    let b_free = r16(b + 0x182) & 0xc != 4;
    Args { a, b, col, impulse_a, impulse_b, factor_a, factor_b, a_owns_b, b_owns_a, b_free }
}

unsafe fn apply(c: *mut Cpu, x: &Args, standing_object: bool) -> u32 {
    let (a, b) = (x.a, x.b);
    // the original computes both centres of mass first; they are pure
    let (ta, tb) = (flags(a) & 0xe, flags(b) & 0xe);
    if (ta == 4 && tb == 8 && r16(b + 0x1f5) & 0x200 != 0) || (tb == 4 && ta == 8 && r16(a + 0x1f5) & 0x200 != 0) {
        w32(x.col + 0x1c, 0);
    }
    if standing_object {
        if let Some(r) = standing(c, x) {
            return r;
        }
    }
    respond(c, x)
}

#[no_mangle]
pub unsafe extern "C" fn G_34e4e8(c: *mut Cpu) {
    let r = (*c).x;
    let x = arguments(c, [r[0], r[1], r[2], r[3], r[4]]);
    let standing_object = x.b_free && flags(x.b) & STANDING != 0;
    if standing_object || r8(x.b + 0x59) & 0x80 != 0 {
        let ret = apply(c, &x, standing_object);
        (*c).set_w(0, ret);
        return;
    }
    let regions = [(x.a + 0x90, 0x3c), (x.b + 0x90, 0x3c), (x.col + 0x1c, 4), (x.impulse_a, 4), (x.impulse_b, 4)];
    verify::port_regions(c, G_34e4e8_orig, Ret::W0, &regions, |c| unsafe {
        let ret = apply(c, &x, false);
        c.set_w(0, ret);
    });
}
