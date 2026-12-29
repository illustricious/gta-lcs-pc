//! More of CPed: looking, threats, phones, ducking, weapons and some animation callbacks (libGame.so 2.4.379).

use crate::cpu::Cpu;
use crate::guest::{call, call_f, call_ptr};
use crate::mem::*;

const TIME_MS: u64 = 0x7f9208; // GOT
const TOUCHSCREEN: u64 = 0x7f9210; // GOT
const PHONES: u64 = 0x7f9a18; // GOT
const PED_POOL: u64 = 0x7f9a38; // GOT
const AMMO_CAPS: u64 = 0x7fb5c8; // GOT
const ANSWER_DONE: u64 = 0x7fb668; // GOT: the callback given to the animation
const FIGHT_MOVES: u64 = 0x7fb750; // GOT
const RESTORE_STATE: u64 = 0x7d3770;
const SCAN_THREATS: u64 = 0x7d4570;
const ANIM_ASSOCIATION: u64 = 0x7c9b50;
const BLEND_ANIMATION: u64 = 0x7c9b80;
const CLEAR_ATTACK: u64 = 0x7d49c0;
const CLEAR_POINT_GUN: u64 = 0x7d2370;
const END_FIGHT: u64 = 0x7d49d0;
const SET_IDLE: u64 = 0x7cd910;
const GET_ASSOCIATION: u64 = 0x7ca4c0;
const SET_FINISH_CALLBACK: u64 = 0x7c9830;
const REMOVE_WEAPON_MODEL: u64 = 0x7d2310;
const WEAPON_INFO: u64 = 0x7c9e00;
const SET_CURRENT_WEAPON: u64 = 0x7d2320;
const CLEAN_REFERENCE: u64 = 0x7ca1c0;
const SET_GET_UP: u64 = 0x7d44b0;
const CLEAR_WAIT: u64 = 0x7d3d00;
const WAIT: u64 = 0x7d4830;
const FIND_PLAYER_PED: u64 = 0x7c9de0;
const SET_OBJECTIVE: u64 = 0x7ce8c0;
const IN_CONTROL: u64 = 0x7cd860;
const SET_STORED_STATE: u64 = 0x7d4560;
const REGISTER_REFERENCE: u64 = 0x7ca0d0;
const CLEAR_PATH: u64 = 0x7cd8f0;
const CLEAR_LOOK: u64 = 0x7d3760;
const SET_MOVE_STATE: u64 = 0x7cd8e0;
const SET_LOCK_ON: u64 = 0x7d3010;
const SET_POINT_GUN: u64 = 0x7d4d10;
const IS_PLAYER: u64 = 0x7cabf0;
const DOOR_STATUS: u64 = 0x7caa60;
const SET_DOOR_STATUS: u64 = 0x7d3f00;

/// Clears the reference held at `slot`, if any.
unsafe fn drop_reference(c: *mut Cpu, slot: u64) {
    let old = r64(slot);
    if old != 0 {
        call(c, CLEAN_REFERENCE, &[old, slot]);
        w64(slot, 0);
    }
}

unsafe fn time() -> u32 {
    r32(r64(G + TIME_MS))
}

/// Ends an animation: blend delta, then the "delete when done" flag.
unsafe fn fade_out(a: u64, delta: f32) {
    let flags = r16(a + 0x10);
    wf32(a + 0x38, delta);
    w16(a + 0x10, flags | 4);
}

/// The first of these animations that the ped is playing.
unsafe fn playing(c: *mut Cpu, this: u64, ids: &[u64]) -> u64 {
    for &id in ids {
        let a = call(c, GET_ASSOCIATION, &[r64(this + 0x70), id]).0;
        if a != 0 {
            return a;
        }
    }
    0
}

/// void CPed::ClearLookFlag
#[no_mangle]
pub unsafe extern "C" fn G_41b218(c: *mut Cpu) {
    let this = (*c).x[0];
    while r64(this + 0x1c0) & 0x10 != 0 {
        let flags = r64(this + 0x1c0);
        let state = r32(this + 0x3dc);
        w64(this + 0x1c0, (flags & !0x10) | 0x40);
        w32(this + 0x1c8, r32(this + 0x1c8) & !1);
        let other = r32(this + 0x370);
        if state != 0x32 && state != 0x39 && flags & 1 << 36 == 0 && other != 0x2d && other != 0x30 {
            w32(this + 0x3c8, r32(this + 0x3c8) & !2);
        }
        let delay = if r32(this + 0x650) == 0 { 2000 } else { 4000 };
        w32(this + 0x818, time().wrapping_add(delay));
        if state & !1 != 2 {
            return;
        }
        call(c, RESTORE_STATE, &[this]);
    }
}

/// void CPed::ScanForDelayedResponseThreats
#[no_mangle]
pub unsafe extern "C" fn G_41c318(c: *mut Cpu) {
    let this = (*c).x[0];
    if r32(this + 0x8d4) != 0 {
        return;
    }
    w64(this + 0x2b0, 0);
    w64(this + 0x2c8, 0);
    let found = call(c, SCAN_THREATS, &[this]).0 as u32;
    w32(this + 0x8d4, found);
    let mut when = 0;
    if found != 0 {
        if r64(this + 0x2b0) != 0 || r64(this + 0x2c8) != 0 {
            when = r32(this + 0x8dc).wrapping_add(time());
        } else {
            w32(this + 0x8d4, 0);
        }
    }
    w32(this + 0x8d8, when);
}

/// void CPed::SetInTheAir
#[no_mangle]
pub unsafe extern "C" fn G_427040(c: *mut Cpu) {
    let this = (*c).x[0];
    let flags = r64(this + 0x1c0);
    if flags & 0x800 != 0 {
        return;
    }
    w32(this + 0x1d4, 0);
    w64(this + 0x1c0, flags | 0x800);
    let a = call(c, ANIM_ASSOCIATION, &[0, 0x8c]).0;
    w16(a + 0x10, 0x16);
    call_f(c, BLEND_ANIMATION, &[r64(this + 0x70), 0, 0x8c], &[4.0]);
    match r32(this + 0x3dc) {
        0x11 => {
            call(c, END_FIGHT, &[this, 2]);
        }
        0x10 => {
            call(c, CLEAR_ATTACK, &[this]);
            call(c, CLEAR_POINT_GUN, &[this]);
        }
        _ => {}
    }
}

/// bool CPed::MakePhonecall: true once the call's time is up.
#[no_mangle]
pub unsafe extern "C" fn G_4321bc(c: *mut Cpu) {
    let this = (*c).x[0];
    let (now, until) = (time(), r32(this + 0x644));
    if now > until {
        call(c, SET_IDLE, &[this]);
        let phone = r16(this + 0x63e) as i16 as i64;
        w32(r64(G + PHONES).wrapping_add((phone * 0x58) as u64) + 0x58, 0);
        w16(this + 0x63e, 0xffff);
    }
    (*c).x[0] = (now > until) as u64;
}

/// void CPed::ClearAnswerMobile
#[no_mangle]
pub unsafe extern "C" fn G_432408(c: *mut Cpu) {
    let this = (*c).x[0];
    let screen = r64(r64(G + TOUCHSCREEN));
    if screen != 0 && r32(screen + 0x5c4) == 1 {
        w32(screen + 0x5c4, 0);
    }
    if r32(this + 0x3e0) == 0x24 {
        w32(this + 0x3e0, 0);
    }
    let mut putting_away = 0;
    if playing(c, this, &[0xa2]) != 0 {
        putting_away = call_f(c, BLEND_ANIMATION, &[r64(this + 0x70), 0, 0xa1], &[8.0]).0;
    }
    if putting_away != 0 {
        call(c, SET_FINISH_CALLBACK, &[putting_away, r64(G + ANSWER_DONE), this]);
    } else {
        if r32(this + 0x7c0) != 0x2d {
            call(c, REMOVE_WEAPON_MODEL, &[this, 0x102]);
            let info = call(c, WEAPON_INFO, &[r32(this + 0x7c0) as u64]).0;
            call(c, SET_CURRENT_WEAPON, &[this, r32(info + 0x60) as u64]);
            w32(this + 0x7c0, 0x2d);
        }
        w32(this + 0x818, 0);
    }
    if r32(this + 0x3dc) == 0x24 {
        w32(this + 0x3dc, 1);
        call(c, RESTORE_STATE, &[this]);
        w64(this + 0x378, 0);
    }
}

/// void CPed::SetBuyIceCream
#[no_mangle]
pub unsafe extern "C" fn G_432f70(c: *mut Cpu) {
    let this = (*c).x[0];
    let state = r32(this + 0x3dc);
    if state == 0x1d || state as i32 > 0x26 || r64(this + 0x1c0) & 0x1800 != 0 || rf32(this + 0x5a0) <= 0.0 || r64(this + 0x280) == 0 {
        return;
    }
    if state == 0xb {
        drop_reference(c, this + 0x448);
        core::ptr::write_bytes((this + 0x3f8) as *mut u8, 0, 0x44);
    }
    w32(this + 0x3dc, 0x1d);
}

/// void CPed::DeleteSunbatheIdleAnimCB(CAnimBlendAssociation *, void *ped)
#[no_mangle]
pub unsafe extern "C" fn G_433d34(c: *mut Cpu) {
    let this = (*c).x[1];
    // unless the ped gets up first, only the end of this happens
    if time() <= r32(this + 0x3f4) && r32(this + 0x1c8) & 0x1800 == 0 && r64(this + 0x678) == 0 {
        w64(this + 0x580, 0);
        w32(this + 0x1c8, r32(this + 0x1c8) | 0x800);
        let player = call(c, FIND_PLAYER_PED, &[]).0;
        w64(this + 0x678, player);
        call(c, SET_GET_UP, &[this]);
        call(c, CLEAR_WAIT, &[this]);
    }
    let heading = r32(r64(this + 0x658) + 0x20);
    w32(this + 0x3f4, 0);
    w32(this + 0x5d0, heading);
    call(c, WAIT, &[this]);
}

/// void CPed::RestorePreviousObjective
#[no_mangle]
pub unsafe extern "C" fn G_436678(c: *mut Cpu) {
    let this = (*c).x[0];
    let objective = r32(this + 0x270);
    if objective.wrapping_sub(0x10) >= 3 {
        if objective == 0 {
            return;
        }
        if r32(this + 0x3dc) != 0x38 {
            w64(this + 0x278, 0);
        }
        if objective == 7 {
            let target = r64(this + 0x610);
            w32(this + 0x270, 0);
            if target != 0 {
                call(c, SET_OBJECTIVE, &[this, 0x10, target]);
            }
            w64(this + 0x1c0, r64(this + 0x1c0) & !0x4000_0000);
            return;
        }
    }
    let previous = r32(this + 0x274);
    w32(this + 0x274, 0);
    w32(this + 0x270, previous);
    w64(this + 0x1c0, r64(this + 0x1c0) & !0x4000_0000);
}

/// void CPed::SetSeekBoatPosition(CVehicle *)
#[no_mangle]
pub unsafe extern "C" fn G_43b2a4(c: *mut Cpu) {
    let (this, boat) = ((*c).x[0], (*c).x[1]);
    if call(c, IN_CONTROL, &[this]).0 & 1 == 0 || r32(this + 0x3dc) == 0x19 || r64(boat + 0x248) != 0 {
        return;
    }
    call(c, SET_STORED_STATE, &[this]);
    for slot in [this + 0x280, this + 0x610] {
        w64(slot, boat);
        call(c, REGISTER_REFERENCE, &[boat, slot]);
    }
    let state = r32(this + 0x3dc);
    w32(this + 0x61c, 0.5f32.to_bits());
    if state == 0xb {
        drop_reference(c, this + 0x448);
        call(c, CLEAR_PATH, &[this]);
    }
    w32(this + 0x3dc, 0x19);
}

/// void CPed::SetDuck(unsigned, bool)
#[no_mangle]
pub unsafe extern "C" fn G_43ee70(c: *mut Cpu) {
    let this = (*c).x[0];
    let a = playing(c, this, &[0x99]);
    if a != 0 && !(rf32(a + 0x38) < 0.0) {
        return;
    }
    let down = call_f(c, BLEND_ANIMATION, &[r64(this + 0x70), 0, 0x9b], &[4.0]).0;
    if down != 0 {
        w16(down + 0x10, r16(down + 0x10) & !8);
    }
    let flags = r64(this + 0x1c0);
    w32(this + 0x830, u32::MAX);
    w64(this + 0x1c0, flags | 1 << 36);
}

/// void CPed::ClearDuck(bool)
#[no_mangle]
pub unsafe extern "C" fn G_447f20(c: *mut Cpu) {
    let (this, forget) = ((*c).x[0], (*c).x[1]);
    let a = playing(c, this, &[0x99, 0x9a, 0x9b]);
    if a != 0 {
        fade_out(a, -4.0);
    }
    w64(this + 0x1c0, r64(this + 0x1c0) & !(1 << 36));
    if forget & 1 != 0 {
        w32(this + 0x830, 0);
    }
}

// CPed::operator delete: marks the pool slot free.
change!(G_41a340, G_41a340_orig, None, |a| [(r64(r64(r64(G + PED_POOL)) + 8).wrapping_add(slot_of(a.x[0]) as i64 as u64), 1), (r64(r64(G + PED_POOL)) + 0x14, 4)], |c| {
    let pool = r64(r64(G + PED_POOL));
    let slot = slot_of(c.x[0]);
    let flag = r64(pool + 8).wrapping_add(slot as i64 as u64);
    w8(flag, r8(flag) | 0x80);
    if r32(pool + 0x14) as i32 > slot {
        w32(pool + 0x14, slot as u32);
    }
});

/// The index of a ped in the pool, by the original's multiply with the inverse of the element size.
unsafe fn slot_of(ped: u64) -> i32 {
    let pool = r64(r64(G + PED_POOL));
    ((ped.wrapping_sub(r64(pool)) as i64 >> 6) as u64).wrapping_mul(0x6fb5_86fb_586f_b587) as i32
}

/// void CPed::GrantAmmo(eWeaponType, unsigned)
#[no_mangle]
pub unsafe extern "C" fn G_42cf34(c: *mut Cpu) {
    let (this, kind, ammo) = ((*c).x[0], (*c).x[1] as u32, (*c).x[2] as u32);
    let slot = r32(call(c, WEAPON_INFO, &[kind as u64]).0 + 0x60) as i32;
    if slot == -1 {
        return;
    }
    let entry = this.wrapping_add((slot as i64 * 0x1c) as u64);
    let total = r32(entry + 0x6b4).wrapping_add(ammo);
    w32(entry + 0x6b4, total);
    let mut cap = 99999;
    if kind.wrapping_sub(1) <= 0x23 {
        let listed = r32(r64(G + AMMO_CAPS) + kind as u64 * 4) as i32;
        if listed >= 0 {
            cap = listed;
        }
    }
    let mut kept = (total as i32).min(cap) as u32;
    if kept.wrapping_sub(10000) >> 5 >= 0x271 {
    } else {
        kept = 9999;
    }
    let state = r32(entry + 0x6ac);
    w32(entry + 0x6b4, kept);
    if state == 3 && kept as i32 >= 1 {
        w32(entry + 0x6ac, 0);
    }
}

/// void CPed::ClearInvestigateEvent
#[no_mangle]
pub unsafe extern "C" fn G_454440(c: *mut Cpu) {
    let this = (*c).x[0];
    let a = playing(c, this, &[0x95, 0x94, 8, 0xb]);
    if a != 0 {
        fade_out(a, -8.0);
    }
    if r32(this + 0x2c0) as i32 >= 0xe {
        w32(this + 0x81c, time().wrapping_add(15000));
    }
    let flags = r64(this + 0x1c0);
    w64(this + 0x2c8, 0);
    w64(this + 0x1c0, flags & !0x200_0000);
    call(c, CLEAR_LOOK, &[this]);
    call(c, RESTORE_STATE, &[this]);
    if r32(this + 0x3e4) <= 1 {
        call(c, SET_MOVE_STATE, &[this, 2]);
    }
}

/// void CPed::FinishFightMoveCB(CAnimBlendAssociation *, void *ped)
#[no_mangle]
pub unsafe extern "C" fn G_450758(c: *mut Cpu) {
    let (a, this) = ((*c).x[0], (*c).x[1]);
    if a != 0 {
        let moves = r64(r64(G + FIGHT_MOVES));
        let animation = r32(moves + r32(this + 0x7e8) as u64 * 0x1c) as i32;
        if animation != r16(a + 0x44) as i16 as i32 {
            return;
        }
        w8(this + 0x7f1, 0xfe);
        wf32(a + 0x38, -1000.0);
    } else {
        w8(this + 0x7f1, 0xfe);
    }
    if call(c, IS_PLAYER, &[this]).0 & 1 != 0 && r8(this + 0xda1) != 0 {
        call(c, SET_LOCK_ON, &[this, r64(this + 0xda8)]);
        call(c, SET_POINT_GUN, &[this, r64(this + 0xda8)]);
    }
}

/// void CPed::PedAnimDoorCloseRollingCB(CAnimBlendAssociation *, void *ped)
#[no_mangle]
pub unsafe extern "C" fn G_448094(c: *mut Cpu) {
    let (a, this) = ((*c).x[0], (*c).x[1]);
    let car = r64(this + 0x610);
    if a != 0 {
        wf32(a + 0x38, -1000.0);
    }
    if car == 0 {
        return;
    }
    let component = if r32(car + 0x2cd) & 0x800 != 0 { 0x50 } else { 0x4f };
    (*c).set_s(0, 1.0);
    call_ptr(c, r64(r64(car) + 0xe0), &[car, 0xf, component]);
    w8(car + 0x293, r8(car + 0x293) & !1);
    let damage = car + 0x3b0;
    if call(c, DOOR_STATUS, &[damage, 2]).0 as u32 == 2 {
        call(c, SET_DOOR_STATUS, &[damage, 2, 0]);
    }
}
