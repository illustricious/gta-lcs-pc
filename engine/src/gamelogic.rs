//! CGameLogic (libGame.so 2.4.379): the clock, the taxi short cut after death or arrest and its save block.
//! `Update`, `UpdateShortCut` and the two `RestorePlayerStuffDuringResurrection` functions are still recompiled.

use crate::cpu::Cpu;
use crate::guest::{call, fma, sqrt};
use crate::mem::*;
use crate::pathfind::push;

// globals, as GOT slots
const ACTIVE_PLAYERS: u64 = 0x7fafc0;
const STATE: u64 = 0x7fafc8; // u8
const TAXI: u64 = 0x7f9ec0; // CVehicle *
const POINT_COUNT: u64 = 0x7fafd0;
const DROP_OFF_READY: u64 = 0x7fafe8; // u8
const START: u64 = 0x7fb010;
const START_HEADING: u64 = 0x7fb008;
const DESTINATION: u64 = 0x7fb020;
const DESTINATION_HEADING: u64 = 0x7fb028;
const POINTS: u64 = 0x7fb038; // 16 x (x, y, z, w)
const HEADINGS: u64 = 0x7fb040;
const DROP_OFF: u64 = 0x7fb048;
const DROP_OFF_HEADING: u64 = 0x7fb050;
const HOURS: u64 = 0x7f9770; // u8
const MINUTES: u64 = 0x7f9788; // u8
const DAYS_PASSED: u64 = 0x7f97b0;
const MISSION_CARS: u64 = 0x7faea8;
const RANDOM_CARS: u64 = 0x7f9ef8;
const VEHICLE_POOL: u64 = 0x7f9720;
const PLAYERS: u64 = 0x7f9120;
const PLAYER_IN_FOCUS: u64 = 0x7f9118;

const SET_CLOCK: u64 = 0x32e93c;
const PICKUPS_PASS_TIME: u64 = 0x3d9734;
const TIMER_STOP: u64 = 0x370d54;
const TIMER_UPDATE: u64 = 0x370b30;
const FLUSH_REQUESTS: u64 = 0x4a695c;
const DELETE_AFTER_DEATH: u64 = 0x4a7df8;
const CLEAR_BLIP: u64 = 0x35b898;
const REQUEST_MODEL: u64 = 0x4aa318;
const LOAD_MODELS: u64 = 0x4aacc0;
const PLAYER_COORS: u64 = 0x354174; // returns the vector through x8
const PLAYER_PED: u64 = 0x354150;
const CANCEL_ENTERING: u64 = 0x354a98;
const JOIN_ROAD: u64 = 0x3bc890;
const GET_PAD: u64 = 0x343870;

unsafe fn pass_time(c: *mut Cpu, minutes: u32) {
    let mut m = (r8(got(MINUTES)) as u32).wrapping_add(minutes) as i32;
    let mut h = r8(got(HOURS)) as u32;
    if m >= 60 {
        let low = if m < 0x77 { m } else { 0x77 };
        let q = (((m - low + 0x3b) as u32 as u64 * 0x8888_8889) >> 37) as u32;
        h = q.wrapping_add(h).wrapping_add(1);
        m = (q.wrapping_mul(-60i32 as u32).wrapping_add(m as u32) as i32) - 60;
    }
    if h >= 24 {
        let low = if (h as i32) < 0x2f { h } else { 0x2f };
        let q = ((h.wrapping_sub(low).wrapping_add(0x17) as u64 * 0xaaaa_aaab) >> 36) as u32;
        let days = got(DAYS_PASSED);
        w32(days, r32(days).wrapping_add(q).wrapping_add(1));
        h = q.wrapping_mul(-24i32 as u32).wrapping_add(h).wrapping_sub(24);
    }
    call(c, SET_CLOCK, &[h as u64, m as u32 as u64]);
    call(c, PICKUPS_PASS_TIME, &[minutes.wrapping_mul(1000) as u64]);
}

unsafe fn rewind_time(c: *mut Cpu, t: u32) {
    let minutes = r8(got(MINUTES)) as u32;
    let mut h = r8(got(HOURS)) as u32;
    let mut m = minutes.wrapping_sub(t) as i32;
    if m < 0 {
        let low = if m > -60 { m } else { -60 };
        let v = (low as u32).wrapping_add(t);
        let carry = (v != minutes) as u32;
        let mut q = ((v.wrapping_sub(minutes.wrapping_add(carry)) as u64 * 0x8888_8889) >> 37) as u32;
        q = q.wrapping_add(carry);
        m = (q.wrapping_mul(60).wrapping_add(minutes).wrapping_sub(t) as i32) + 60;
        h = (!q).wrapping_add(h);
        if (h as i32) < 0 {
            let low = if h as i32 > -24 { h as i32 } else { -24 };
            let diff = (low as u32).wrapping_sub(h);
            let carry = (diff != 0) as u32;
            let mut days_back = ((diff.wrapping_sub(carry) as u64 * 0xaaaa_aaab) >> 36) as u32;
            days_back = days_back.wrapping_add(carry);
            h = days_back.wrapping_mul(24).wrapping_add(h).wrapping_add(24);
            let days = got(DAYS_PASSED);
            w32(days, r32(days).wrapping_add(!days_back));
        }
    }
    call(c, SET_CLOCK, &[h as u64, m as u32 as u64]);
}

/// Give the short cut taxi back to the traffic.
unsafe fn release_taxi(c: *mut Cpu) {
    let slot = got(TAXI);
    let taxi = r64(slot);
    if r8(taxi + 0x2cc) == 2 {
        w8(taxi + 0x2cc, 1);
        let (mission, random) = (got(MISSION_CARS), got(RANDOM_CARS));
        let (m, r) = (r32(mission), r32(random));
        w32(mission, m.wrapping_sub(1));
        w32(random, r.wrapping_add(1));
    }
    let pool = r64(got(VEHICLE_POOL));
    let index = (((taxi.wrapping_sub(r64(pool)) as i64) >> 4) as u64).wrapping_mul(0x2fde_b2fd_eb2f_deb3) as u32;
    let handle = if r32(pool + 0x10) > index {
        r8(r64(pool + 8) + index as u64) as u32 | (index << 8)
    } else {
        u32::MAX
    };
    call(c, CLEAR_BLIP, &[1, handle as u64]);
    w64(slot, 0);
}

unsafe fn clear_short_cut(c: *mut Cpu) {
    if r64(got(TAXI)) != 0 {
        release_taxi(c);
    }
    w8(got(STATE), 0);
}

unsafe fn copy16(to: u64, from: u64) {
    core::ptr::copy(from as *const u8, to as *mut u8, 16);
}

unsafe fn set_up_short_cut(c: *mut Cpu, start: u64, destination: u64, heading: f32, end_heading: f32) {
    if r64(got(TAXI)) != 0 {
        release_taxi(c);
    }
    copy16(got(START), start);
    w8(got(STATE), 1);
    let (at, dest) = (got(DESTINATION), got(DESTINATION_HEADING));
    wf32(got(START_HEADING), heading);
    copy16(at, destination);
    wf32(dest, end_heading);
    call(c, REQUEST_MODEL, &[0xa6, 8]);
    call(c, LOAD_MODELS, &[1]);
}

unsafe fn player_coors(c: *mut Cpu, out: u64) {
    call(c, PLAYER_COORS, &[0, 0, 0, 0, 0, 0, 0, 0, out]);
}

/// sqrt(dx^2 + dy^2 + dz^2), fused as the original does it.
unsafe fn distance(dx: f32, dy: f32, dz: f32) -> f32 {
    sqrt(fma(dz, dz, fma(dx, dx, dy * dy)))
}

/// Start the taxi short cut from the closest restart point of a mission, if one is near enough.
unsafe fn short_cut_after_death(c: *mut Cpu) {
    let ready = got(DROP_OFF_READY);
    if r8(ready) == 0 {
        return;
    }
    let count = got(POINT_COUNT);
    if r32(count) as i32 >= 1 {
        let points = got(POINTS);
        let (sp, old) = push(c, 0x40);
        let mut best = f32::from_bits(0x47c3_4ff3);
        let mut index = u32::MAX;
        let mut i = 0i64;
        loop {
            player_coors(c, sp);
            let p = points + i as u64 * 16;
            let d = distance(rf32(p) - rf32(sp), rf32(p + 4) - rf32(sp + 4), rf32(p + 8) - rf32(sp + 8));
            if d < best {
                best = d;
                index = i as u32;
            }
            i += 1;
            if i >= r32(count) as i32 as i64 {
                break;
            }
        }
        if best < 100.0 {
            let at = index as i32 as i64 as u64;
            let (start, destination) = (sp + 0x10, sp + 0x20);
            let heading = rf32(got(HEADINGS).wrapping_add(at.wrapping_mul(4)));
            copy16(start, points.wrapping_add(at.wrapping_mul(16)));
            copy16(destination, got(DROP_OFF));
            set_up_short_cut(c, start, destination, heading, rf32(got(DROP_OFF_HEADING)));
        }
        (*c).x[31] = old;
    }
    w8(ready, 0);
}

/// Put the taxi back into traffic and end the short cut (the taxi was damaged, taken or left behind).
unsafe fn drive_taxi_away(c: *mut Cpu) {
    let slot = got(TAXI);
    let taxi = r64(slot);
    if r64(taxi + 0x248) != 0 {
        w8(taxi + 0x1c6, 1);
        w8(taxi + 0x1d0, 0x12);
        call(c, JOIN_ROAD, &[taxi]);
    }
    if r64(slot) != 0 {
        release_taxi(c);
    }
    w8(got(STATE), 0);
}

unsafe fn abandon_if_messed_with(c: *mut Cpu) {
    let slot = got(TAXI);
    let taxi = r64(slot);
    if taxi == 0 {
        return;
    }
    let driver = r64(taxi + 0x248);
    if driver != 0 {
        let state = r32(driver + 0x3dc);
        let listed = state <= 0x39 && (1u64 << state) & 0x02c0_0001_0000_0000 != 0;
        // a calm driver in an undamaged, unflagged taxi keeps the short cut going
        if !listed && r32(driver + 0x270) != 0x26 && !(rf32(taxi + 0x2e0) < 1000.0) && r8(taxi + 0x5a) & 0x20 == 0 {
            return;
        }
    }
    if call(c, PLAYER_PED, &[]).0 != 0 {
        let info = got(PLAYERS) + r8(got(PLAYER_IN_FOCUS)) as u64 * 0x1a0;
        call(c, CANCEL_ENTERING, &[info, r64(slot)]);
    }
    drive_taxi_away(c);
    let pad = call(c, GET_PAD, &[0]).0;
    w16(pad + 0xa2, r16(pad + 0xa2) & !0x100);
    let ped = call(c, PLAYER_PED, &[]).0;
    w8(ped + 0x946, r8(ped + 0x946) & !1);
}

unsafe fn abandon_if_far(c: *mut Cpu) {
    let slot = got(TAXI);
    let taxi = r64(slot);
    if taxi == 0 {
        return;
    }
    let (sp, old) = push(c, 0x20);
    player_coors(c, sp);
    let d = distance(rf32(taxi + 0x40) - rf32(sp), rf32(taxi + 0x44) - rf32(sp + 4), rf32(taxi + 0x48) - rf32(sp + 8));
    (*c).x[31] = old;
    if !(d > 200.0) {
        return;
    }
    drive_taxi_away(c);
}

// InitAtStartOfGame
change!(G_3bf078, G_3bf078_orig, None, |a| [(got(ACTIVE_PLAYERS), 1), (got(STATE), 1), (got(TAXI), 8), (got(POINT_COUNT), 4)], |c| {
    w8(got(ACTIVE_PLAYERS), 1);
    w8(got(STATE), 0);
    w64(got(TAXI), 0);
    w32(got(POINT_COUNT), 0);
});
// PassTime(u32), RewindTime(u32)
effect!(G_3c0064, |c, a| { pass_time(c, a.w(0)) });
effect!(G_3c092c, |c, a| { rewind_time(c, a.w(0)) });
// SortOutStreamingAndMemory(const CVector &)
effect!(G_3c0458, |c, a| {
    call(c, TIMER_STOP, &[]);
    call(c, FLUSH_REQUESTS, &[]);
    call(c, DELETE_AFTER_DEATH, &[a.x[0]]);
    call(c, TIMER_UPDATE, &[]);
});
// AfterDeathArrestSetUpShortCutTaxi
effect!(G_3c0484, |c, a| { short_cut_after_death(c) });
// RemoveShortCutDropOffPointForMission
change!(G_3c0670, G_3c0670_orig, None, |a| [(got(DROP_OFF_READY), 1)], |c| { w8(got(DROP_OFF_READY), 0) });
// ClearShortCut
effect!(G_3c0680, |c, a| { clear_short_cut(c) });
// SetUpShortCut(CVector, float, CVector, float)
effect!(G_3c09f8, |c, a| { set_up_short_cut(c, a.x[0], a.x[1], a.s(0), a.s(1)) });
// AbandonShortCutIfTaxiHasBeenMessedWith, AbandonShortCutIfPlayerMilesAway
effect!(G_3c0b2c, |c, a| { abandon_if_messed_with(c) });
effect!(G_3c0cc8, |c, a| { abandon_if_far(c) });
// AddShortCutPointAfterDeath(CVector, float)
effect!(G_3c0e2c, |c, a| {
    let count = got(POINT_COUNT);
    let n = r32(count) as i32;
    if n <= 0xf {
        let at = n as i64 as u64;
        let p = got(POINTS).wrapping_add(at.wrapping_mul(16));
        copy16(p, a.x[0]);
        w32(count, (n + 1) as u32);
        wf32(got(HEADINGS).wrapping_add(at.wrapping_mul(4)), a.s(0));
    }
});
// AddShortCutDropOffPointForMission(CVector, float)
change!(G_3c0e84, G_3c0e84_orig, None, |a| [(got(DROP_OFF), 16), (got(DROP_OFF_HEADING), 4), (got(DROP_OFF_READY), 1)], |c| {
    wf32(got(DROP_OFF_HEADING), c.s(0));
    copy16(got(DROP_OFF), c.x[0]);
    w8(got(DROP_OFF_READY), 1);
});
// Save(u8 *, u32 *): the count, then x, y, z and heading of 16 points
change!(G_3c0eb4, G_3c0eb4_orig, None, |a| [(a.x[0], 0x104), (a.x[1], 4)], |c| {
    let (out, size) = (c.x[0], c.x[1]);
    w32(out, r32(got(POINT_COUNT)));
    w32(size, r32(size).wrapping_add(4));
    for i in 0..16 {
        let (to, from) = (out + 4 + i * 16, got(POINTS) + i * 16);
        for k in 0..3 {
            w32(to + k * 4, r32(from + k * 4));
            w32(size, r32(size).wrapping_add(4));
        }
        w32(to + 12, r32(got(HEADINGS) + i * 4));
        w32(size, r32(size).wrapping_add(4));
    }
});
// Load(u8 *, u32)
change!(G_3c0f4c, G_3c0f4c_orig, None, |a| [(got(POINT_COUNT), 4), (got(POINTS), 0x100), (got(HEADINGS), 0x40)], |c| {
    let data = c.x[0];
    w32(got(POINT_COUNT), r32(data));
    for i in 0..16 {
        let (from, to) = (data + 4 + i * 16, got(POINTS) + i * 16);
        for k in 0..3 {
            w32(to + k * 4, r32(from + k * 4));
        }
        w32(got(HEADINGS) + i * 4, r32(from + 12));
    }
});
