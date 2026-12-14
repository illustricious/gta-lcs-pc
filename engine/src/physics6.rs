//! CPhysical::ProcessCollision (0x348ff8), rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! The entity is moved by its speeds and tested against the sector lists it is linked into. A fast one is first
//! probed in sub-steps (the time step is changed for each probe and the matrix put back afterwards), then moved by
//! the full step. A hit puts the matrix back where it was.
//!
//! The collision tests apply forces and damage, so a call cannot be shadowed: game/porttest.c runs the original
//! and this port on copies of the same object with the callees replaced, and compares memory and the call trace.
//!
//! CPhysical: +0x10 matrix (64 bytes, RslMatrix pointer at +0x50), +0x58 flags, +0x100 elasticity-like factor saved
//! over the call, +0x118 sector list nodes, +0x160 distance moved, +0x182 u16 flags.

use crate::cpu::Cpu;
use crate::guest::{call, call_ptr, fma, fmax, sqrt};
use crate::math::{load, rotate_vector, store, update_rsl};
use crate::mem::*;
use crate::physics::{col_model, get_speed};

const SECTOR_LIST: u64 = 0x34a278; // CPhysical::ProcessCollisionSectorList
const SIMPLE_CAR_LIST: u64 = 0x34c0e4; // ProcessCollisionSectorList_SimpleCar
const REMOVE_AND_ADD: u64 = 0x347e48;
const CLEAR_SCAN_CODES: u64 = 0x378ef4;
const SWITCH_TO_REAL_PHYSICS: u64 = 0x3b75c8;
const IS_PLAYER: u64 = 0x41b1ac;
const VEHICLE_APPEARANCE: u64 = 0x4f71a0;
const GOT_SCAN_CODE: u64 = 0x7f9e10; // CWorld::ms_nCurrentScanCode (u16)
const GOT_TIME_STEP: u64 = 0x7f91e8;
const GOT_PED_SCALE: u64 = 0x7f9e18; // factor on +0x100 for fast peds other than the player
const GOT_CAR_SCALE: u64 = 0x7f9e20; // factor on +0x100 for a car that hit while probed

unsafe fn is_player(c: *mut Cpu, p: u64) -> bool {
    call(c, IS_PLAYER, &[p]).0 & 1 != 0
}

unsafe fn next_scan_code(c: *mut Cpu) {
    let code = got(GOT_SCAN_CODE);
    let v = r16(code);
    if v == 0xffff {
        call(c, CLEAR_SCAN_CODES, &[]);
        w16(code, 1);
    } else {
        w16(code, v + 1);
    }
}

/// ApplyMoveSpeed and ApplyTurnSpeed, through the vtable.
unsafe fn advance(c: *mut Cpu, p: u64) {
    call_ptr(c, r64(r64(p) + 0xa0), &[p]);
    call_ptr(c, r64(r64(p) + 0xa8), &[p]);
}

unsafe fn hits(c: *mut Cpu, p: u64, test: u64) -> bool {
    let mut node = r64(p + 0x118);
    while node != 0 {
        if call(c, test, &[p, r64(node + 0x10)]).0 & 1 != 0 {
            return true;
        }
        node = r64(node + 0x20);
    }
    false
}

/// ceil for finite values (no_std has none); NaN and huge values pass through.
fn ceil(x: f32) -> f32 {
    if !(x > -8388608.0 && x < 8388608.0) {
        return x;
    }
    let t = x as i32 as f32;
    if t < x {
        t + 1.0
    } else {
        t
    }
}

fn length2(v: [f32; 3]) -> f32 {
    fma(v[2], v[2], fma(v[0], v[0], v[1] * v[1]))
}

fn dot(v: [f32; 3], axis: [f32; 3]) -> f32 {
    fma(v[2], axis[2], fma(v[0], axis[0], v[1] * axis[1]))
}

/// Rebuild an orthonormal basis: up = right x forward, right = forward x up, forward = up x right.
unsafe fn orthonormalise(p: u64) {
    let r: [f32; 3] = load(p + 0x10);
    let f: [f32; 3] = load(p + 0x20);
    let uy = fma(-r[0], f[2], r[2] * f[0]);
    let ux = fma(r[1], f[2], f[1] * -r[2]);
    let uz = fma(r[0], f[1], f[0] * -r[1]);
    let inv = 1.0 / sqrt(fma(uz, uz, fma(ux, ux, uy * uy)));
    let minus_uz = -(uz * inv);
    let (ux, uz, uy) = (ux * inv, uz * inv, uy * inv);
    store(p + 0x30, &[ux, uy, uz]);

    let ry = fma(ux, f[2], f[0] * minus_uz);
    let rx = fma(-uy, f[2], f[1] * uz);
    let rz = fma(-ux, f[1], f[0] * uy);
    let inv = 1.0 / sqrt(fma(rz, rz, fma(rx, rx, ry * ry)));
    let (rx, ry, rz) = (rx * inv, ry * inv, rz * inv);
    store(p + 0x10, &[rx, ry, rz]);

    let fx = fma(uy, rz, ry * minus_uz);
    let fy = fma(-ux, rz, uz * rx);
    let fz = fma(ux, ry, rx * -uy);
    store(p + 0x20, &[fx, fy, fz]);
}

/// The matrix as it was before the call; its position z can be raised while probing.
struct Backup([u32; 16]);

impl Backup {
    unsafe fn take(p: u64) -> Backup {
        Backup(core::array::from_fn(|i| r32(p + 0x10 + 4 * i as u64)))
    }
    unsafe fn put_back(&self, p: u64) {
        for (i, w) in self.0.iter().enumerate() {
            w32(p + 0x10 + 4 * i as u64, *w);
        }
    }
    fn position(&self) -> [f32; 3] {
        [f32::from_bits(self.0[12]), f32::from_bits(self.0[13]), f32::from_bits(self.0[14])]
    }
    /// A standing ped keeps the height the probe gave it.
    unsafe fn keep_height(&mut self, p: u64) {
        if r64(p + 0x58) & 0xe == 6 && rf32(p + 0x98) == 0.0 && r64(p + 0x1c0) & 3 == 1 {
            self.0[14] = r32(p + 0x48);
        }
    }
}

/// How the entity is moved: probed in `count` - 1 sub-steps of `unit` first, or checked once with the
/// speeds restored on a hit (slow cars), or just the full step.
enum Move {
    Full,
    Probe(u32, f32),
    Careful(u32, f32),
}

fn probe(count: u32, unit: f32) -> Move {
    if count & 0xff < 2 {
        Move::Full
    } else {
        Move::Probe(count & 0xff, unit)
    }
}

unsafe fn ped_move(c: *mut Cpu, p: u64, ts: f32) -> Move {
    let travel = ts * (ts * length2(load(p + 0x90)));
    if !(travel >= 0.09) && !is_player(c, p) {
        return Move::Full;
    }
    let mut n = sqrt(travel);
    let least = if is_player(c, p) {
        n = (n + n) / 0.3;
        if r64(p + 0x5d8) != 0 {
            4.0
        } else {
            2.0
        }
    } else {
        n /= 0.3;
        2.0
    };
    let mut count = fmax(ceil(n), least) as i32 as u32;
    if is_player(c, p) {
        count <<= (r64(p + 0x58) >> 33) & 1;
    }
    let unit = ts / (count & 0xff) as f32;
    if !is_player(c, p) {
        w32f(p + 0x100, rf32(got(GOT_PED_SCALE)) * rf32(p + 0x100));
    }
    probe(count, unit)
}

/// Sub-steps for a travel (squared, per step) at most `step` long each.
fn steps(travel: f32, step: f32) -> u32 {
    let n = ceil(sqrt(travel) / step) as u32;
    if n < 255 {
        n
    } else {
        255
    }
}

unsafe fn object_move(c: *mut Cpu, p: u64, ts: f32) -> Move {
    let (enough, step) = match (r8(p + 0x201) as u32).wrapping_sub(1) {
        0 => {
            // the speeds of the two ends of the model's vertical extent
            let col = col_model(c, p);
            let top = [0.0, 0.0, rf32(col + 0x28), 1.0];
            let bottom = [0.0, 0.0, rf32(col + 0x18), 1.0];
            let fastest = [top, bottom].map(|end: [f32; 4]| {
                let mut at = [0.0f32; 4];
                let mut speed = [0.0f32; 4];
                rotate_vector(p + 0x10, end.as_ptr() as u64, at.as_mut_ptr() as u64);
                get_speed(p, at.as_ptr() as u64, speed.as_mut_ptr() as u64);
                let speed = core::ptr::read_volatile(&speed);
                length2([speed[0], speed[1], speed[2]])
            });
            let m = if fastest[0] > fastest[1] { fastest[0] } else { fastest[1] };
            let travel = ts * (ts * m);
            if travel >= 0.09 {
                let n = steps(travel, 0.3);
                return probe(n, ts / n as f32);
            }
            return Move::Full;
        }
        1 | 3 => (0.0225, 0.15),
        4 => (0.009, 0.09),
        _ => (0.09, 0.3),
    };
    let travel = ts * (ts * length2(load(p + 0x90)));
    if !(travel >= enough) {
        return Move::Full;
    }
    let n = steps(travel, step);
    probe(n, ts / n as f32)
}

unsafe fn car_move(c: *mut Cpu, p: u64, ts: f32) -> Move {
    let len = length2(load(p + 0x90));
    let step = if r64(p + 0x58) & 0x1f0 == 0 { 0.3 } else { 0.4 };
    let mut n = ceil(ts * sqrt(len) / step) as u32;
    if n > 255 {
        n = 255;
    }
    if n == 0 {
        n = 1;
    }
    let unit = ts / n as f32;
    if n < 3 {
        return probe(n, unit);
    }
    // travel along each axis of the car, as a fraction of the model's size there
    let col = col_model(c, p);
    let v: [f32; 3] = load(p + 0x90);
    let min: [f32; 3] = load(col + 0x10);
    let max: [f32; 3] = load(col + 0x20);
    let part = |axis: u64, i: usize| ts * f32::from_bits(dot(v, load(p + axis)).to_bits() & 0x7fff_ffff) / (max[i] - min[i]);
    let along = part(0x20, 1);
    let side = part(0x10, 0);
    let up = part(0x30, 2);
    let mut most = if along > side { along } else { side };
    most = if most > up { most } else { up };
    if call(c, VEHICLE_APPEARANCE, &[p]).0 as u32 == 2 {
        most *= 1.5;
    }
    if most < 1.0 {
        Move::Careful(n, unit)
    } else {
        probe(n, unit)
    }
}

/// Store the distance moved and relink the entity.
unsafe fn finish(c: *mut Cpu, p: u64, backup: &Backup, saved: u32) {
    let pos: [f32; 3] = load(p + 0x40);
    let old = backup.position();
    let d = [pos[0] - old[0], pos[1] - old[1], pos[2] - old[2]];
    w32(p + 0x100, saved);
    let f = r64(p + 0x58);
    w16(p + 0x182, r16(p + 0x182) & 0xff3f);
    w64(p + 0x58, (f & !0xc000) | 0x8000);
    w32f(p + 0x160, sqrt(length2(d)));
    call(c, REMOVE_AND_ADD, &[p]);
}

/// An entity that is not simulated: only relinked.
unsafe fn relink(c: *mut Cpu, p: u64, f: u64) {
    w64(p + 0x58, (f & !0xc000) | 0x8000);
    call(c, REMOVE_AND_ADD, &[p]);
}

/// A simple (on rails) car: switched to real physics when something is in its way.
unsafe fn wake(c: *mut Cpu, p: u64, f: u64) {
    w64(p + 0x58, f & !0x400);
    next_scan_code(c);
    if hits(c, p, SIMPLE_CAR_LIST) {
        let f = r64(p + 0x58);
        if f & 0x1f0 == 0x20 {
            w64(p + 0x58, (f & !0x1f0) | 0x30);
            if f & 0xe == 4 {
                call(c, SWITCH_TO_REAL_PHYSICS, &[p]);
            }
        }
    }
    relink(c, p, r64(p + 0x58));
}

unsafe fn process_collision(c: *mut Cpu, p: u64) {
    let flags = r16(p + 0x182);
    w32(p + 0x160, 0);
    w16(p + 0x182, flags & 0xfb7f);
    let f = r64(p + 0x58);
    if f & 0x200 == 0 || f & 0xe == 0xc {
        return relink(c, p, f);
    }
    if f & 0x1f0 == 0x20 {
        return wake(c, p, f);
    }

    let saved = r32(p + 0x100);
    let speed: [u32; 4] = core::array::from_fn(|i| r32(p + 0x90 + 4 * i as u64));
    let mut backup = Backup::take(p);
    let ts_at = got(GOT_TIME_STEP);
    let ts_bits = r32(ts_at);
    let ts = f32::from_bits(ts_bits);

    let mut how = match f & 0xe {
        6 => ped_move(c, p, ts),
        8 if r8(p + 0x1f4) != 3 => object_move(c, p, ts),
        4 => car_move(c, p, ts),
        _ => Move::Full,
    };

    if let Move::Careful(count, unit) = how {
        advance(c, p);
        let f = r64(p + 0x58);
        w16(p + 0x182, (r16(p + 0x182) & 0xf37f) | 0x800);
        w64(p + 0x58, f & !0x600);
        orthonormalise(p);
        next_scan_code(c);
        let bit9 = f & 0x200;
        if !hits(c, p, SECTOR_LIST) {
            let f = r64(p + 0x58);
            w64(p + 0x58, (f & !0x200) | bit9);
            w16(p + 0x182, r16(p + 0x182) & 0xf7ff);
            if f & 0xe == 4 {
                w16(p + 0x2d2, r16(p + 0x2d2) | 4);
            }
            return finish(c, p, &backup, saved);
        }
        w16(p + 0x182, r16(p + 0x182) & 0xf7ff);
        let f = r64(p + 0x58);
        backup.put_back(p);
        w64(p + 0x58, (f & !0x200) | bit9);
        update_rsl(p + 0x10);
        for (i, w) in speed.iter().enumerate() {
            w32(p + 0x90 + 4 * i as u64, *w);
        }
        if r64(p + 0x58) & 0xe == 4 && r8(p + 0x2cd) & 1 != 0 {
            w32f(p + 0x100, rf32(got(GOT_CAR_SCALE)) * rf32(p + 0x100));
        }
        how = probe(count, unit);
    }

    if let Move::Probe(count, unit) = how {
        for i in 1..count {
            w32f(ts_at, unit * i as f32);
            advance(c, p);
            w64(p + 0x58, r64(p + 0x58) & !0x400);
            next_scan_code(c);
            let hit = hits(c, p, SECTOR_LIST);
            backup.keep_height(p);
            backup.put_back(p);
            update_rsl(p + 0x10);
            w32(ts_at, ts_bits);
            if hit {
                w32(p + 0x100, saved);
                return;
            }
            if r64(p + 0x58) & 0xe == 4 {
                // the wheels' suspension ratios: car (+0x550) or bike (+0x620)
                let wheels = match r32(p + 0x3a8) {
                    5 => Some(p + 0x550),
                    0 => Some(p + 0x620),
                    _ => None,
                };
                if let Some(at) = wheels {
                    store(at, &[1.0; 4]);
                }
            }
        }
    }

    advance(c, p);
    w16(p + 0x182, r16(p + 0x182) & 0xfb7f);
    orthonormalise(p);
    let still: [f32; 3] = load(p + 0x90);
    let turning: [f32; 3] = load(p + 0xa0);
    let f = r64(p + 0x58);
    let moving = still.iter().chain(turning.iter()).any(|&x| !(x == 0.0));
    let collide = moving
        || f & 0x1f0 == 0
        || match f & 0xe {
            6 => is_player(c, p),
            4 => r16(p + 0x2d2) & 0x800 != 0,
            _ => false,
        };
    if collide {
        let f = r64(p + 0x58);
        if f & 0xe == 4 {
            w16(p + 0x2d2, r16(p + 0x2d2) | 4);
        }
        w64(p + 0x58, f & !0x400);
        next_scan_code(c);
        if hits(c, p, SECTOR_LIST) {
            backup.put_back(p);
            update_rsl(p + 0x10);
            w32(p + 0x100, saved);
            return;
        }
    }
    finish(c, p, &backup, saved);
}

#[no_mangle]
pub unsafe extern "C" fn G_348ff8(c: *mut Cpu) {
    process_collision(c, (*c).x[0]);
}
