//! CPed's state, aim, look and animation flag functions (libGame.so 2.4.379).
//!
//! CPed: +0x70 element group, +0x1c0 flags, +0x3c8 more flags, +0x3dc state, +0x800 aim target,
//! +0x808 aim rotation, +0x824 shoot timer.

use crate::cpu::Cpu;
use crate::guest::call;
use crate::mem::*;

const TIME_MS: u64 = 0x7f9208; // GOT
const PED_POOL: u64 = 0x7f9a38; // GOT
const PLAYERS: u64 = 0x7f9190; // GOT
const CLEAN_REFERENCE: u64 = 0x7ca1c0;
const CLEAR_PATH: u64 = 0x7cd8f0;
const WEAPON_INFO: u64 = 0x7c9e00;
const REGISTER_REFERENCE: u64 = 0x7ca0d0;
const SET_IDLE: u64 = 0x7cd910;
const WORLD_REMOVE: u64 = 0x7ca1e0;
const WORLD_ADD: u64 = 0x7ca310;
const IS_PLAYER: u64 = 0x7cabf0;
const FIND_PLAYER_PED: u64 = 0x7c9de0;
const STOP_ENFORCERS: u64 = 0x7cf2d0;
const RANDOM: u64 = 0x7c9330;
const GET_FIRST: u64 = 0x7c9af0;
const GET_NEXT: u64 = 0x7ca4e0;
const GET_FIRST_FLAGGED: u64 = 0x7ca4d0;
const GET_NEXT_FLAGGED: u64 = 0x7ca4f0;
const RESTORE_LOOK: u64 = 0x7d45c0;
const RESTORE_GUN: u64 = 0x7d4620;
const ADD_ANIMATION: u64 = 0x7c9b70;
const RESTORE_STATE: u64 = 0x7d3770;
const ENTITY_VALID: u64 = 0x7ccef0;
const LINE_UP: u64 = 0x7d4ed0;

const MINUS_1000: u32 = 0xc47a_0000;

/// Drops the reference held at `slot`, if any, before something else is stored there.
unsafe fn clean(c: *mut Cpu, slot: u64) {
    let old = r64(slot);
    if old != 0 {
        call(c, CLEAN_REFERENCE, &[old, slot]);
    }
}

/// Leaving state 0xb drops its target and the path.
unsafe fn leave_follow_state(c: *mut Cpu, this: u64) {
    if r32(this + 0x3dc) != 0xb {
        return;
    }
    if r64(this + 0x448) != 0 {
        clean(c, this + 0x448);
        w64(this + 0x448, 0);
    }
    call(c, CLEAR_PATH, &[this]);
}

/// void CPed::SetPedState(ePedState)
#[no_mangle]
pub unsafe extern "C" fn G_3e4028(c: *mut Cpu) {
    let (this, state) = ((*c).x[0], (*c).x[1] as u32);
    if state != 0xb {
        leave_follow_state(c, this);
    }
    w32(this + 0x3dc, state);
}

/// void CPed::SetFacePhone
#[no_mangle]
pub unsafe extern "C" fn G_414484(c: *mut Cpu) {
    let this = (*c).x[0];
    leave_follow_state(c, this);
    w32(this + 0x3dc, 0x12);
}

/// void CPed::SetMakePhoneCall
#[no_mangle]
pub unsafe extern "C" fn G_4144d4(c: *mut Cpu) {
    let this = (*c).x[0];
    leave_follow_state(c, this);
    w32(this + 0x3dc, 0x13);
}

/// Sets or clears the running flag of every animation that is not a partial one.
unsafe fn non_partial(c: *mut Cpu, run: bool) {
    let mut a = call(c, GET_FIRST, &[r64((*c).x[0] + 0x70)]).0;
    while a != 0 {
        let flags = r16(a + 0x10);
        if flags & 0x10 == 0 {
            w16(a + 0x10, if run { flags | 1 } else { flags & !1 });
        }
        a = call(c, GET_NEXT, &[a]).0;
    }
}

/// void CPed::StopNonPartialAnims
#[no_mangle]
pub unsafe extern "C" fn G_41b300(c: *mut Cpu) {
    non_partial(c, false);
}

/// void CPed::RestartNonPartialAnims
#[no_mangle]
pub unsafe extern "C" fn G_41b338(c: *mut Cpu) {
    non_partial(c, true);
}

/// void CPed::RestoreHeadPosition
#[no_mangle]
pub unsafe extern "C" fn G_41cb20(c: *mut Cpu) {
    let this = (*c).x[0];
    if call(c, RESTORE_LOOK, &[this + 0x398]).0 & 1 != 0 {
        w64(this + 0x1c0, r64(this + 0x1c0) & !0x40);
    }
}

/// void CPed::SetAimFlag(float)
#[no_mangle]
pub unsafe extern "C" fn G_41cb54(c: *mut Cpu) {
    let (this, rotation) = ((*c).x[0], (*c).s(0));
    let flags = r64(this + 0x1c0);
    wf32(this + 0x808, rotation);
    w32(this + 0x818, 0);
    w64(this + 0x800, 0);
    w64(this + 0x608, 0);
    w64(this + 0x1c0, (flags & !0x180) | 0x80);
    if flags & 1 << 36 != 0 {
        w32(this + 0x3c8, r32(this + 0x3c8) & !4);
    }
    let slot = r8(this + 0x7cc) as i8 as i64;
    let weapon = r32(this.wrapping_add((slot * 0x1c) as u64) + 0x6a8);
    let info = call(c, WEAPON_INFO, &[weapon as u64]).0;
    let bit = (r32(info + 0x64) >> 7) & 1;
    w32(this + 0x3c8, (r32(this + 0x3c8) & !4) | (bit << 2));
}

/// void CPed::SetAimFlag(CEntity *)
#[no_mangle]
pub unsafe extern "C" fn G_41cbcc(c: *mut Cpu) {
    let (this, target) = ((*c).x[0], (*c).x[1]);
    w64(this + 0x1c0, (r64(this + 0x1c0) & !0x180) | 0x80);
    for slot in [this + 0x800, this + 0x608] {
        clean(c, slot);
        w64(slot, target);
        call(c, REGISTER_REFERENCE, &[target, slot]);
    }
    w32(this + 0x818, 0);
}

/// void CPed::RestoreGunPosition
#[no_mangle]
pub unsafe extern "C" fn G_41ce4c(c: *mut Cpu) {
    let this = (*c).x[0];
    if r64(this + 0x1c0) & 0x10 == 0 {
        if call(c, RESTORE_GUN, &[this + 0x398]).0 & 1 != 0 {
            w64(this + 0x1c0, r64(this + 0x1c0) & !0x100);
        } else if r32(this + 0x650) == 0 {
            w32(this + 0xd60, 0);
        }
    } else {
        w64(this + 0x1c0, r64(this + 0x1c0) & !0x100);
        w32(this + 0x3c8, r32(this + 0x3c8) & !2);
    }
}

/// void CPed::SetWeaponLockOnTarget(CEntity *)
#[no_mangle]
pub unsafe extern "C" fn G_42aa3c(c: *mut Cpu) {
    let (this, target) = ((*c).x[0], (*c).x[1]);
    let slot = this + 0x7d0;
    clean(c, slot);
    w64(slot, target);
    if target != 0 {
        call(c, REGISTER_REFERENCE, &[target, slot]);
    }
}

/// void CPed::SetIdleAndResetAnim
#[no_mangle]
pub unsafe extern "C" fn G_42e2c4(c: *mut Cpu) {
    let this = (*c).x[0];
    call(c, SET_IDLE, &[this]);
    let mut link = r64(r64(r64(this + 0x70) + 0x30));
    while link != 0 {
        w32(link + 0x38, MINUS_1000);
        link = r64(link);
    }
    call(c, ADD_ANIMATION, &[r64(this + 0x70), 0, 3]);
    w16(this + 0x1d0, (r16(this + 0x1d0) & 0xff0f) | 0x40);
    w64(this + 0x1c0, r64(this + 0x1c0) & !0x1800);
}

/// void CPed::Teleport(CVector)
#[no_mangle]
pub unsafe extern "C" fn G_4324e8(c: *mut Cpu) {
    let (this, position) = ((*c).x[0], (*c).x[1]);
    call(c, WORLD_REMOVE, &[this]);
    let flags = r64(this + 0x1c0);
    let (xy, z) = (r64(position), r32(position + 8));
    w32(this + 0x3d8, 0);
    w64(this + 0x168, 0);
    w64(this + 0x40, xy);
    w32(this + 0x48, z);
    w64(this + 0x3d0, 0);
    w64(this + 0x1c0, flags | 1);
    call(c, WORLD_ADD, &[this]);
}

/// void CPed::FinishHitHeadCB(CAnimBlendAssociation *, void *ped)
#[no_mangle]
pub unsafe extern "C" fn G_43468c(c: *mut Cpu) {
    let (a, this) = ((*c).x[0], (*c).x[1]);
    if a != 0 {
        let flags = r16(a + 0x10);
        w32(a + 0x38, 0xc080_0000); // -4.0
        w16(a + 0x10, flags | 4);
    }
    if r32(this + 0x3dc) == 0x29 {
        call(c, RESTORE_STATE, &[this]);
    }
    w64(this + 0x1c0, r64(this + 0x1c0) & !0x1000);
}

/// void CPed::PedLandCB(CAnimBlendAssociation *, void *ped)
#[no_mangle]
pub unsafe extern "C" fn G_42b410(c: *mut Cpu) {
    let (a, this) = ((*c).x[0], (*c).x[1]);
    if a != 0 {
        w32(a + 0x38, MINUS_1000);
    }
    let (flags, state) = (r64(this + 0x1c0), r32(this + 0x3dc));
    w64(this + 0x1c0, flags & !0x1000);
    if state == 0x29 {
        call(c, RESTORE_STATE, &[this]);
    }
}

/// void CPed::CheckThreatValidity: forgets threats that no longer exist.
#[no_mangle]
pub unsafe extern "C" fn G_41c388(c: *mut Cpu) {
    let this = (*c).x[0];
    for slot in [this + 0x2b0, this + 0x2c8] {
        let threat = r64(slot);
        if threat != 0 && call(c, ENTITY_VALID, &[threat]).0 & 1 == 0 {
            w32(this + 0x8d4, 0);
            w64(slot, 0);
        }
    }
    if r64(this + 0x2b0) == 0 && r64(this + 0x2c8) == 0 {
        w32(this + 0x8d4, 0);
    }
}

/// void CPed::SetPedPositionInTrain
#[no_mangle]
pub unsafe extern "C" fn G_447180(c: *mut Cpu) {
    let this = (*c).x[0];
    call(c, LINE_UP, &[this]);
    if call(c, IS_PLAYER, &[this]).0 & 1 != 0 {
        let player = call(c, FIND_PLAYER_PED, &[]).0;
        w8(player + 0x946, r8(player + 0x946) | 1);
        call(c, STOP_ENFORCERS, &[]);
    }
}

/// void CPed::ExitTrain
#[no_mangle]
pub unsafe extern "C" fn G_4474a8(c: *mut Cpu) {
    let this = (*c).x[0];
    if call(c, IS_PLAYER, &[this]).0 & 1 != 0 {
        let player = call(c, FIND_PLAYER_PED, &[]).0;
        w8(player + 0x946, r8(player + 0x946) & !1);
    }
    call(c, LINE_UP, &[this]);
}

/// void CPed::RemoveInCarAnims(bool)
#[no_mangle]
pub unsafe extern "C" fn G_44281c(c: *mut Cpu) {
    let mut a = call(c, GET_FIRST_FLAGGED, &[r64((*c).x[0] + 0x70), 0x2000]).0;
    while a != 0 {
        let flags = r16(a + 0x10);
        w32(a + 0x38, MINUS_1000);
        w16(a + 0x10, flags | 4);
        a = call(c, GET_NEXT_FLAGGED, &[a, 0x2000]).0;
    }
}

/// void CPed::SetShootTimer(unsigned)
#[no_mangle]
pub unsafe extern "C" fn G_42e934(c: *mut Cpu) {
    let this = (*c).x[0];
    let mut duration = (*c).x[1] as u32;
    let now = if r32(this + 0x5ac) != 0 {
        call(c, RANDOM, &[]);
        r32(r64(G + TIME_MS))
    } else {
        let now = r32(r64(G + TIME_MS));
        if now > r32(this + 0x824) && r64(this + 0x1c0) & 1 << 35 != 0 {
            duration = (duration as f32 * 1.5) as u32;
        }
        now
    };
    w32(this + 0x824, now.wrapping_add(duration));
}

/// bool CPed::IsPointerValid
#[no_mangle]
pub unsafe extern "C" fn G_41ac58(c: *mut Cpu) {
    let this = (*c).x[0];
    let pool = r64(r64(G + PED_POOL));
    let index = ((this.wrapping_sub(r64(pool)) >> 6) as u32).wrapping_mul(0x586f_b587);
    let mut valid = false;
    if r32(pool + 0x10) > index && (index << 8) >> 9 <= 0x22 {
        valid = r64(this + 0x118) != 0 || call(c, FIND_PLAYER_PED, &[]).0 == this;
    }
    (*c).x[0] = valid as u64;
}

/// bool CPed::IsPedDoingDriveByShooting
#[no_mangle]
pub unsafe extern "C" fn G_5144f8(c: *mut Cpu) {
    let this = (*c).x[0];
    let mut drive_by = false;
    if call(c, FIND_PLAYER_PED, &[]).0 == this {
        let slot = r8(this + 0x7cc) as i8 as i64;
        if r32(this.wrapping_add((slot * 0x1c) as u64) + 0x6a8) == 0x17 {
            let players = r64(G + PLAYERS);
            let player = players + r8(players + 0x8f) as u64 * 0x298;
            drive_by = r8(player + 0x1b8) != 0 || r8(player + 0x1b9) != 0;
        }
    }
    (*c).x[0] = drive_by as u64;
}
