//! CPlayerInfo (libGame.so 2.4.379): the player's record. `Process` and `MakePlayerSafe` are still recompiled.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, call_ptr, fma, sqrt};
use crate::mem::*;
use crate::pathfind::push;

// globals, as GOT slots
const PLAYERS: u64 = 0x7f9120;
const PLAYER_IN_FOCUS: u64 = 0x7f9118;
const NOW: u64 = 0x7f9208;
const BIG_MESSAGE: u64 = 0x7f91f0; // u16
const TEXT: u64 = 0x7f91e0;
const SCAN_CODE: u64 = 0x7f9e10; // u16
const SECTORS: u64 = 0x7f9838;
const MODEL_INFOS: u64 = 0x7f8fb0;

const RESET_FRENZY: u64 = 0x3be65c;
const OPERATOR_NEW: u64 = 0x2e1c9c;
const TEXT_CONSTRUCT: u64 = 0x4c3974;
const TEXT_GET: u64 = 0x4c3728;
const BIG_MESSAGE_ADD: u64 = 0x4bfc30;
const QUIT_ENTERING: u64 = 0x43f820;
const CLEAR_OBJECTIVE: u64 = 0x43709c;
const TAKE_REMOTE_CAR: u64 = 0x3d9bd8;
const CLEAR_SCAN_CODES: u64 = 0x378ef4;
const COL_MODEL: u64 = 0x469e34;
const MATRIX_TIMES_VECTOR: u64 = 0x3a5d20; // CMatrix * CVector, the result through x8
const CARRIED_BY_CRANE: u64 = 0x4ea560;
const ATAN2F: u64 = 0x7c9280; // PLT
const LIMIT_ANGLE: u64 = 0x33c914;

const TWO_PI: f32 = f32::from_bits(0x40c9_0fdb);

/// Where the player is, or their vehicle, at field `offset` (16 bytes).
unsafe fn player_vector(info: u64, offset: u64) -> u64 {
    let ped = r64(info);
    if r8(ped + 0x618) != 0 && r64(ped + 0x610) != 0 {
        r64(ped + 0x610) + offset
    } else {
        ped + offset
    }
}

unsafe fn clear(info: u64) {
    w64(info, 0);
    w64(info + 8, 0);
    let car = r64(info + 0x90);
    if car != 0 {
        w32(car + 0x2cd, r32(car + 0x2cd) & 0xff7f_ffff);
        w64(info + 0x90, 0);
    }
    w64(info + 0xfc, 0);
    w64(info + 0xe0, 0);
    let pair = r64(G + 0x232ab8);
    w64(info + 0xe8, pair);
    w8(info + 0x110, 0);
    w32(info + 0x114, 0);
    w8(info + 0x184, 0);
    w16(info + 0x16c, 0);
    wf32(info + 0x170, 1.0);
    w16(info + 0x118, 0);
    core::ptr::write_bytes((info + 0x120) as *mut u8, 0, 0x4c);
    let limits = r64(G + 0x233180);
    w8(info + 0x11a, 0);
    w8(info + 0xf8, 0);
    w32(info + 0xf4, 0);
    w64(info + 0x104, 0);
    w32(info + 0x10c, 0);
    w64(info + 0x18c, limits);
    w16(info + 0x196, 0x14);
    w8(info + 0x194, 0);
    w64(info + 0x174, 0);
    w64(info + 0x17c, 0);
    w32(info + 0x188, 0);
}

/// The parts of a save block: (offset in the block, offset in CPlayerInfo, bytes). The rest is zero.
const SAVED: &[(u64, u64, u64)] = &[
    (0x00, 0x98, 0x46),
    (0x80, 0xe0, 4),
    (0x84, 0x114, 4),
    (0x88, 0xe4, 8),
    (0x90, 0xec, 4),
    (0x94, 0x170, 4),
    (0x98, 0x196, 2),
    (0x9a, 0x16c, 2),
    (0x9c, 0x18f, 2),
    (0x9e, 0x110, 1),
    (0x9f, 0x194, 1),
    (0xa0, 0x18c, 3),
    (0xa3, 0x191, 3),
];

unsafe fn focus_info() -> u64 {
    got(PLAYERS) + r8(got(PLAYER_IN_FOCUS)) as u64 * 0x1a0
}

/// Wasted or busted: stop a frenzy, show the message, count it and drop the ped's flags.
unsafe fn end_life(c: *mut Cpu, info: u64, state: u8, key: u64, time: u64, counter: u64) {
    if r8(info + 0x110) != 0 || r16(got(BIG_MESSAGE)) != 0 {
        return;
    }
    let now = got(NOW);
    w8(info + 0x110, state);
    if state == 2 {
        w8(info + 0x194, 0);
    }
    w32(info + 0x114, r32(now));
    call(c, RESET_FRENZY, &[]);
    let mut text = r64(got(TEXT));
    if text == 0 {
        text = call(c, OPERATOR_NEW, &[0x9b8]).0;
        call(c, TEXT_CONSTRUCT, &[text]);
        w64(got(TEXT), text);
    }
    let message = call(c, TEXT_GET, &[text, G + key]).0;
    call(c, BIG_MESSAGE_ADD, &[message, time, 2]);
    w32(got(counter), r32(got(counter)).wrapping_add(1));
    let ped = r64(focus_info());
    if ped != 0 {
        let low = r32(ped + 0x1c8) as u64 | (r16(ped + 0x1cc) as u64) << 32;
        let flags = r64(ped + 0x1c0);
        w64(ped + 0x1c0, flags & !(1 << 56));
        w16(ped + 0x1cc, ((low & !(1 << 35)) >> 32) as u16);
    }
}

unsafe fn fail_mission(c: *mut Cpu, info: u64) {
    if r8(info + 0x110) == 0 {
        let now = got(NOW);
        w8(info + 0x110, 3);
        w32(info + 0x114, r32(now));
        call(c, RESET_FRENZY, &[]);
    }
}

unsafe fn cancel_entering(c: *mut Cpu, info: u64, vehicle: u64) {
    let mut ped = r64(info);
    if (vehicle == 0 || r64(ped + 0x610) == vehicle) && r32(ped + 0x3dc) | 2 == 0x3a {
        call(c, QUIT_ENTERING, &[ped]);
        ped = r64(info);
    }
    if r32(ped + 0x270).wrapping_sub(0x11) <= 1 {
        call(c, CLEAR_OBJECTIVE, &[ped]);
    }
}

unsafe fn blow_up_rc_buggy(c: *mut Cpu, info: u64, blow: u32) {
    let car = r64(info + 8);
    if car == 0 || r8(car + 0x5c) & 1 != 0 {
        return;
    }
    call(c, TAKE_REMOTE_CAR, &[(blow & 1) as u64]);
    if blow & 1 != 0 {
        let car = r64(info + 8);
        let ped = r64(focus_info());
        call_ptr(c, r64(r64(car) + 0x118), &[car, ped]);
    }
}

unsafe fn atan2(c: *mut Cpu, y: f32, x: f32) -> f32 {
    call_f(c, ATAN2F, &[], &[y, x]).1
}

/// How well a car at `ped`'s reach fits: nearer (of 10 m) and more in front scores higher.
unsafe fn score(c: *mut Cpu, car: u64, ped: u64, distance: f32) -> f32 {
    let a = atan2(c, rf32(ped + 0x24), rf32(ped + 0x20));
    let heading = if a < 0.0 { a + TWO_PI } else { a };
    let a = atan2(c, rf32(car + 0x44) - rf32(ped + 0x44), rf32(car + 0x40) - rf32(ped + 0x40));
    let bearing = if a < 0.0 { a + TWO_PI } else { a };
    let turn = call_f(c, LIMIT_ANGLE, &[], &[heading - bearing]).1;
    let turn = if turn < 0.0 { -turn } else { turn };
    (10.0 - distance) * (1.0 - turn / TWO_PI)
}

unsafe fn consider(c: *mut Cpu, car: u64, ped: u64, distance: f32, best: u64, out: u64) {
    let s = score(c, car, ped, distance);
    if s > rf32(best) {
        wf32(best, s);
        w64(out, car);
    }
}

/// A corner of the car's collision model, in the world.
unsafe fn corner(c: *mut Cpu, car: u64, sp: u64) -> (f32, f32, f32) {
    let model = r64(r64(got(MODEL_INFOS)).wrapping_add((ri16(car + 0x7c) as i64 * 8) as u64));
    let col = call(c, COL_MODEL, &[model]).0;
    w64(sp, r64(col));
    w32(sp + 8, r32(col + 8));
    call(c, MATRIX_TIMES_VECTOR, &[car + 0x10, sp, 0, 0, 0, 0, 0, 0, sp + 0x10]);
    (rf32(sp + 0x10), rf32(sp + 0x14), rf32(sp + 0x18))
}

unsafe fn closest_car(c: *mut Cpu, list: u64, ped: u64, best: u64, out: u64) {
    let mut node = r64(list);
    while node != 0 {
        let car = r64(node);
        let code = r16(got(SCAN_CODE));
        node = r64(node + 0x10);
        if r16(car + 0x78) == code {
            continue;
        }
        let flags = r64(car + 0x58);
        if flags & 0x20e != 0x204 {
            continue;
        }
        w16(car + 0x78, code);
        if ((flags as u32 >> 4) & 0x1f).wrapping_sub(5) < 2 {
            continue;
        }
        if r32(car + 0x3a8) != 5 && !(rf32(car + 0x38) > f32::from_bits(0x3e99_999a)) {
            continue;
        }
        let (sp, old) = push(c, 0x40);
        let height = rf32(ped + 0x48);
        let z = corner(c, car, sp).2;
        let dz = height - z;
        let dz = if dz < 0.0 { -dz } else { dz };
        if !(dz < 2.0) {
            (*c).x[31] = old;
            continue;
        }
        // the original evaluates the same corner once for every coordinate it needs
        let x1 = rf32(ped + 0x40);
        let dx1 = x1 - corner(c, car, sp).0;
        let x2 = rf32(ped + 0x40);
        let dx2 = x2 - corner(c, car, sp).0;
        let y1 = rf32(ped + 0x44);
        let dy1 = y1 - corner(c, car, sp).1;
        let y2 = rf32(ped + 0x44);
        let dy2 = y2 - corner(c, car, sp).1;
        (*c).x[31] = old;
        let distance = sqrt(fma(dx1, dx2, dy1 * dy2));
        if !(distance <= 10.0) {
            continue;
        }
        if call(c, CARRIED_BY_CRANE, &[car]).0 & 1 != 0 {
            continue;
        }
        consider(c, car, ped, distance, best, out);
    }
}

unsafe fn cell(v: f32) -> i32 {
    (v / 40.0 + 50.0) as i32
}

/// Is there a car the player could take? The one found is stored at +0x198.
unsafe fn vehicle_nearby(c: *mut Cpu, info: u64) -> u32 {
    let ped = r64(info);
    let slot = info + 0x198;
    w64(slot, 0);
    let (best, old) = push(c, 0x10);
    wf32(best, 0.0);
    let attached = r64(ped + 0x5d8);
    if attached != 0 && r64(attached + 0x58) & 0xe == 4 {
        w64(slot, attached);
        if r32(attached + 0x3a8) == 1 {
            (*c).x[31] = old;
            return 1;
        }
    }
    let (x, y) = (rf32(ped + 0x40), rf32(ped + 0x44));
    let max_x = cell(x + 10.0).min(99);
    let max_y = cell(y + 10.0).min(99);
    let min_y = cell(y + -10.0).max(0);
    let code = got(SCAN_CODE);
    if r16(code) == 0xffff {
        call(c, CLEAR_SCAN_CODES, &[]);
        w16(code, 1);
    } else {
        w16(code, r16(code) + 1);
    }
    if min_y <= max_y {
        let min_x = cell(x + -10.0).max(0);
        let mut row = min_y;
        loop {
            if min_x <= max_x {
                let r = if (row as u32) < 99 { row } else { 99 };
                for column in min_x..=max_x {
                    let k = if (column as u32) < 99 { column } else { 99 };
                    let sector = r64(got(SECTORS)).wrapping_add((k + r * 100) as u32 as u64 * 0x58);
                    closest_car(c, sector + 0x28, r64(info), best, slot);
                    closest_car(c, sector + 0x30, r64(info), best, slot);
                }
            }
            if row == max_y {
                break;
            }
            row += 1;
        }
    }
    (*c).x[31] = old;
    let car = r64(slot);
    if car != 0
        && (r64(car + 0x58) & 0x1f0 == 0x70 || r32(car + 0x3a8) != 1 || r64(car + 0x248) == 0)
    {
        return 1;
    }
    w64(slot, 0);
    0
}

// Clear
change!(G_352814, G_352814_orig, None, |a| [
    (a.x[0], 16),
    (a.x[0] + 0x90, 0x110),
    (if r64(a.x[0] + 0x90) != 0 { r64(a.x[0] + 0x90) + 0x2cd } else { 0 }, 4)
], |c| { clear(c.x[0]) });
// IsVehicleNearby
effect!(G_3528b8, |c, a| {
    let found = vehicle_nearby(c, a.x[0]);
    (*c).x[0] = found as u64;
});
// FindClosestCarSectorList(CPtrList &, CPed *, float, float, float, float, float *, CVehicle **)
effect!(G_352b08, |c, a| { closest_car(c, a.x[1], a.x[2], a.x[3], a.x[4]) });
// IsPlayerInRemoteMode
change!(G_3541d4, G_3541d4_orig, W0, |a| [], |c| {
    c.x[0] = (r64(c.x[0] + 8) != 0 || r8(c.x[0] + 0x118) != 0) as u64;
});
// SavePlayerInfo(u8 *, u32 *): the focused player, whatever `this` is
change!(G_3541f4, G_3541f4_orig, None, |a| [(a.x[1], 0xa8), (a.x[2], 4)], |c| {
    let (out, info) = (c.x[1], focus_info());
    w32(c.x[2], 0xa8);
    let mut block = [0u8; 0xa8];
    for &(at, from, n) in SAVED {
        core::ptr::copy_nonoverlapping((info + from) as *const u8, block.as_mut_ptr().add(at as usize), n as usize);
    }
    core::ptr::copy(block.as_ptr(), out as *mut u8, 0xa8);
});
// LoadPlayerInfo(u8 *, u32)
change!(G_35434c, G_35434c_orig, None, |a| [(focus_info() + 0x98, 0x100)], |c| {
    let (data, info) = (c.x[1], focus_info());
    for &(at, to, n) in SAVED {
        core::ptr::copy((data + at) as *const u8, (info + to) as *mut u8, n as usize);
    }
});
// EvaluateCarPosition(CEntity *, CPed *, float distance, float *best, CVehicle **)
effect!(G_354464, |c, a| { consider(c, a.x[1], a.x[2], a.s(0), a.x[3], a.x[4]) });
// GetSpeed, GetPos: a 16 byte vector returned through x8
change!(G_354528, G_354528_orig, None, |a| [(a.x[8], 16)], |c| {
    core::ptr::copy(player_vector(c.x[0], 0x90) as *const u8, c.x[8] as *mut u8, 16);
});
change!(G_354568, G_354568_orig, None, |a| [(a.x[8], 16)], |c| {
    core::ptr::copy(player_vector(c.x[0], 0x40) as *const u8, c.x[8] as *mut u8, 16);
});
// IsRestartingAfterDeath, ...Arrest, ...MissionFailed
change!(G_354844, G_354844_orig, W0, |a| [], |c| { c.x[0] = (r8(c.x[0] + 0x110) == 1) as u64 });
change!(G_354854, G_354854_orig, W0, |a| [], |c| { c.x[0] = (r8(c.x[0] + 0x110) == 2) as u64 });
change!(G_354864, G_354864_orig, W0, |a| [], |c| { c.x[0] = (r8(c.x[0] + 0x110) == 3) as u64 });
// KillPlayer, ArrestPlayer, PlayerFailedCriticalMission
effect!(G_354874, |c, a| { end_life(c, a.x[0], 1, 0x1fc166, 4000, 0x7f9ed0) });
effect!(G_354970, |c, a| { end_life(c, a.x[0], 2, 0x1f32cd, 5000, 0x7f9ed8) });
effect!(G_354a70, |c, a| { fail_mission(c, a.x[0]) });
// CancelPlayerEnteringCars(CVehicle *)
effect!(G_354a98, |c, a| { cancel_entering(c, a.x[0], a.x[1]) });
// BlowUpRCBuggy(bool)
effect!(G_354db4, |c, a| { blow_up_rc_buggy(c, a.x[0], a.w(1)) });
