//! CPhysical per-frame control and collision bookkeeping, rewritten from libGame.so 2.4.379 (behaviour unchanged):
//! `ProcessControl`, `CheckCollision`, `CheckCollision_SimpleCar`, `AddCollisionRecord`, `AddCollisionRecord_Treadable`.
//!
//! CPhysical: +0x58 u64 flags (bits 1-3: entity kind, bit 13 / 14: sleeping exemptions, bit 16: records collisions, bit 20:
//! collided this frame, bit 11: asleep), +0x8c u32 time of the last collision, +0x90 move speed, +0x98 z speed, +0xa0 turn
//! speed, +0xb0 / +0xc0 accumulated force / torque, +0xd0 / +0xe0 the averaged speeds of the last frames, +0xfc damping,
//! +0x118 first CEntryInfoNode (+0x10 its sector, +0x20 next), +0x129 u8 frames spent nearly still, +0x12a u8 number of
//! recorded collisions, +0x130 the colliding entities, +0x180 u16, +0x182 u16 flags (bit 1: gravity, bit 4), +0x244 i16.
//! The constants below were computed with a script from the immediates in the assembly.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, call_ptr, fma, sqrt};
use crate::mem::*;
use crate::verify::{self, Ret};

const GOT_TIME_STEP: u64 = 0x7f91e8; // float * (CTimer::ms_fTimeStep)
const GOT_TIME_MS: u64 = 0x7f9208; // u32 * (CTimer::m_snTimeInMilliseconds)
const GOT_SCAN_CODE: u64 = 0x7f9e10; // u16 *
const GOT_PLAYER_ON_FOOT_FLAG: u64 = 0x7f9b20; // u8 *, gates the player-vehicle path of ApplyGravity
const STOP_VECTOR: u64 = G + 0x235bc0;

const CLEAR_SCAN_CODES: u64 = 0x378ef4;
const APPLY_GRAVITY: u64 = 0x348810;
const FIND_PLAYER_VEHICLE: u64 = 0x7ca670;
const POWF: u64 = 0x7c91c0;
const PROCESS_COLLISION_SECTOR_LIST: u64 = 0x34a278;
const PROCESS_COLLISION_SECTOR_LIST_SIMPLE_CAR: u64 = 0x34c0e4;

/// The flags ProcessControl keeps: 0xfffffffdffed6fff.
const KEEP: u64 = 0xffff_fffd_ffed_6fff;
const COLLIDED_THIS_FRAME: u64 = 0x10_0000;
const ASLEEP: u64 = 0x800;

#[inline]
unsafe fn v2(at: u64) -> [f32; 2] {
    [rf32(at), rf32(at + 4)]
}
#[inline]
unsafe fn put2(at: u64, v: [f32; 2]) {
    w32f(at, v[0]);
    w32f(at + 4, v[1]);
}
#[inline]
fn add2(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}
#[inline]
fn mul2(a: [f32; 2], s: f32) -> [f32; 2] {
    [a[0] * s, a[1] * s]
}
/// x * x + y * y with the single rounding of the first product's fused add: fma(x, x, y * y).
#[inline]
fn len2(v: [f32; 2]) -> f32 {
    fma(v[0], v[0], v[1] * v[1])
}

unsafe fn copy_stop_vector(at: u64) {
    core::ptr::copy_nonoverlapping(STOP_VECTOR as *const u8, at as *mut u8, 16);
}

/// Is a body that has hardly moved for a while put to sleep? Returns true when it was (ProcessControl then ends).
unsafe fn settle(this: u64, mut flags: u64) -> bool {
    let sum = add2(v2(this + 0xd0), v2(this + 0x90));
    let avg = mul2(sum, 0.5);
    let z = (rf32(this + 0xd8) + rf32(this + 0x98)) * 0.5;
    let turn = mul2(add2(v2(this + 0xe0), v2(this + 0xa0)), 0.5);
    let turn_z = (rf32(this + 0xe8) + rf32(this + 0xa8)) * 0.5;
    let step = rf32(got(GOT_TIME_STEP)) * f32::from_bits(0x3b44_9ba6);
    let limit = step * step;
    put2(this + 0xd0, avg);
    w32f(this + 0xd8, z);
    w32(this + 0xdc, 0x3f80_0000);
    w32(this + 0xec, 0x3f80_0000);
    put2(this + 0xe0, turn);
    w32f(this + 0xe8, turn_z);
    let speed = fma(z, z, len2(avg));
    if !(speed < limit) {
        w8(this + 0x129, 0);
        return false;
    }
    let turning = fma(turn_z, turn_z, len2(turn));
    if !(turning < limit) {
        w8(this + 0x129, 0);
        return false;
    }
    let count = r8(this + 0x129).wrapping_add(1);
    w8(this + 0x129, count);
    if count < 0xb {
        return false;
    }
    flags |= ASLEEP;
    w8(this + 0x129, 10);
    w64(this + 0x58, flags);
    for at in [0x90, 0xa0, 0xb0, 0xc0] {
        copy_stop_vector(this + at);
    }
    true
}

unsafe fn process_control(c: *mut Cpu, this: u64) {
    let flags = r64(this + 0x58);
    if flags & 0xe != 6 {
        w16(this + 0x182, r16(this + 0x182) & !0x10);
    }
    w64(this + 0x58, flags & (KEEP | COLLIDED_THIS_FRAME));
    if flags & 0x1f0 == 0x20 {
        return;
    }
    let cleared = flags & KEEP;
    w8(this + 0x12a, 0);
    w16(this + 0x180, 0);
    w32(this + 0x164, 0);
    w64(this + 0x58, cleared);
    w64(this + 0x168, 0);
    let kind = flags & 0xe;
    let may_settle = flags & 0x4000 == 0 && (kind == 8 || (kind == 6 && flags & 0x2000 == 0));
    if may_settle && settle(this, cleared) {
        return;
    }
    call(c, APPLY_GRAVITY, &[this]);
    let force = add2(v2(this + 0xb0), v2(this + 0x90));
    let force_z = rf32(this + 0xb8) + rf32(this + 0x98);
    let torque = add2(v2(this + 0xc0), v2(this + 0xa0));
    let torque_z = rf32(this + 0xc8) + rf32(this + 0xa8);
    let damping = rf32(this + 0xfc);
    copy_stop_vector(this + 0xb0);
    copy_stop_vector(this + 0xc0);
    let step = rf32(got(GOT_TIME_STEP));
    let (factor, torque_factor, z_factor) = if damping > 0.1 {
        let p = call_f(c, POWF, &[], &[damping, step]).1;
        (p, p, p)
    } else {
        let speed = sqrt(fma(force_z, force_z, len2(force)));
        let p = call_f(c, POWF, &[], &[1.0 - speed * damping, step]).1;
        (p, f32::from_bits(0x3f7d_70a4), f32::from_bits(0x3f7d_70a4))
    };
    put2(this + 0x90, mul2(force, factor));
    w32f(this + 0x98, force_z * factor);
    put2(this + 0xa0, mul2(torque, torque_factor));
    w32f(this + 0xa8, z_factor * torque_z);
}

/// ProcessControl can only be shadow-verified when ApplyGravity takes its plain path (no probe of the ground under the
/// player's vehicle, which marks entities with the scan code).
unsafe fn plain_gravity(c: *mut Cpu, this: u64) -> bool {
    if r16(this + 0x182) & 2 == 0 || r8(got(GOT_PLAYER_ON_FOOT_FLAG)) == 0 {
        return true;
    }
    call(c, FIND_PLAYER_VEHICLE, &[]).0 != this
}

// CPhysical::ProcessControl()
extern "C" {
    fn G_348d74_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_348d74(c: *mut Cpu) {
    let this = (*c).x[0];
    if !verify::enabled() || !plain_gravity(c, this) {
        process_control(c, this);
        return;
    }
    let regions = [
        (this + 0x58, 8),
        (this + 0x90, 0x60),
        (this + 0x129, 2),
        (this + 0x164, 4),
        (this + 0x168, 8),
        (this + 0x180, 4),
    ];
    verify::port_regions(c, G_348d74_orig, Ret::None, &regions, |c| unsafe { process_control(c, this) });
}

/// Shared tail of both CheckCollision variants: forget that anything was visited, walk the sectors the object is in and
/// stop at the first one `process` reports a collision for.
unsafe fn check_collision(c: *mut Cpu, this: u64, process: u64) -> u32 {
    let scan_var = got(GOT_SCAN_CODE);
    let scan = r16(scan_var);
    w64(this + 0x58, r64(this + 0x58) & !0x400);
    let next = if scan == 0xffff {
        call(c, CLEAR_SCAN_CODES, &[]);
        1
    } else {
        scan.wrapping_add(1)
    };
    let mut entry = r64(this + 0x118);
    w16(scan_var, next);
    while entry != 0 {
        if call(c, process, &[this, r64(entry + 0x10)]).0 & 1 != 0 {
            return 1;
        }
        entry = r64(entry + 0x20);
    }
    0
}

// CPhysical::CheckCollision(), CheckCollision_SimpleCar()
#[no_mangle]
pub unsafe extern "C" fn G_34a148(c: *mut Cpu) {
    let r = check_collision(c, (*c).x[0], PROCESS_COLLISION_SECTOR_LIST);
    (*c).set_w(0, r);
}
#[no_mangle]
pub unsafe extern "C" fn G_349ff0(c: *mut Cpu) {
    let r = check_collision(c, (*c).x[0], PROCESS_COLLISION_SECTOR_LIST_SIMPLE_CAR);
    (*c).set_w(0, r);
}

const VIRTUAL_COLLISION_NOTICE: u64 = 0xa0;

// CPhysical::AddCollisionRecord_Treadable(CEntity *other): a kind-2 entity is told about it, nothing else changes
#[no_mangle]
pub unsafe extern "C" fn G_34dd20(c: *mut Cpu) {
    let other = (*c).x[1];
    if r64(other + 0x58) & 0xe == 2 {
        call_ptr(c, r64(r64(other) + VIRTUAL_COLLISION_NOTICE), &[other]);
    }
}

unsafe fn add_collision_record(c: *mut Cpu, this: u64, other: u64) {
    if r64(other + 0x58) & 0xe == 2 {
        call_ptr(c, r64(r64(other) + VIRTUAL_COLLISION_NOTICE), &[other]);
    }
    w64(this + 0x58, r64(this + 0x58) | COLLIDED_THIS_FRAME);
    w64(other + 0x58, r64(other + 0x58) | COLLIDED_THIS_FRAME);
    w32(this + 0x8c, r32(got(GOT_TIME_MS)));
    let flags = r64(this + 0x58);
    let mut records = flags & 0x1_0000 != 0;
    if flags & 0xe == 4 && r64(other + 0x58) & 0xe == 4 {
        if ri16(this + 0x244) == -1 {
            w16(this + 0x244, 0x3a98);
        }
        if ri16(other + 0x244) == -1 {
            w16(other + 0x244, 0x3a98);
            records = r64(this + 0x58) & 0x1_0000 != 0;
        }
    }
    if !records {
        return;
    }
    let count = r8(this + 0x12a) as u64;
    for i in 0..count {
        if r64(this + 0x130 + 8 * i) == other {
            return;
        }
    }
    if count > 5 {
        return;
    }
    w64(this + 0x130 + 8 * count, other);
    w8(this + 0x12a, (count + 1) as u8);
}

// CPhysical::AddCollisionRecord(CEntity *other)
extern "C" {
    fn G_34dd44_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_34dd44(c: *mut Cpu) {
    let (this, other) = ((*c).x[0], (*c).x[1]);
    // the virtual notice of a kind-2 entity would run twice in a shadow run
    if !verify::enabled() || r64(other + 0x58) & 0xe == 2 {
        add_collision_record(c, this, other);
        return;
    }
    let regions = [(this + 0x58, 8), (this + 0x8c, 4), (this + 0x12a, 0x36), (this + 0x244, 2), (other + 0x58, 8), (other + 0x244, 2)];
    verify::port_regions(c, G_34dd44_orig, Ret::None, &regions, |c| unsafe { add_collision_record(c, this, other) });
}
