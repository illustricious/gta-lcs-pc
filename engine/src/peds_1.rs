//! Small CPed and CPlayerPed functions, rewritten from libGame.so 2.4.379 (behaviour unchanged). See ped.rs for the
//! CPed layout.

use crate::cpu::Cpu;
use crate::guest::{call, call_ptr};
use crate::mem::*;

const GOT_TIME_MS: u64 = 0x7f9208; // CTimer::m_snTimeInMilliseconds
const GOT_PLAYER_INFOS: u64 = 0x7f9120;
const GOT_CAMERA: u64 = 0x7f9190;
const GOT_DIRECTIONAL: u64 = 0x7fa2e8; // a byte
const GOT_FIGHT_DATA: u64 = 0x7fb750; // the block that WriteFightData saves
const DRESS_STATE: u64 = 0x232da8; // state and stored state after dressing
const WAIT_ANIM_BLOCKS: u64 = 0x23c548; // name offsets for wait states 0x24..0x55

const REMOVE_LIGHTS: u64 = 0x7cfb20;
const RESET_COLOURS: u64 = 0x7cfb30;
const SET_AMBIENT: u64 = 0x7cf9b0;
const NO_DIRECTIONAL: u64 = 0x7cf9a0;
const MATRIX_DESTROY: u64 = 0x7caa70;
const PED_TYPES_INIT: u64 = 0x7d0980;
const LOAD_FIGHT_DATA: u64 = 0x7d0960;
const SET_ANIM_OFFSETS: u64 = 0x7d0970;
const REQUEST_DELAYED_WEAPON: u64 = 0x7d47f0;
const SET_IDLE: u64 = 0x7cd910;
const GET_ASSOCIATION: u64 = 0x7ca4c0;
const RESTORE_PREVIOUS_STATE: u64 = 0x7d3770;
const SET_OBJECTIVE: u64 = 0x7cd8d0;
const RANDOM: u64 = 0x7c9330;
const SET_WANDER_PATH: u64 = 0x7cd920;
const WAIT: u64 = 0x7d4830;
const WRITE_CHUNK: u64 = 0x7c8dd0;
const WORLD_REMOVE: u64 = 0x7ca1e0;
const WORLD_ADD: u64 = 0x7ca310;
const SET_WANTED_NO_DROP: u64 = 0x7d0310;
const CLEAR_WEAPON_MODE: u64 = 0x7cc670;
const REGISTER_REFERENCE: u64 = 0x7ca0d0;
const SET_FOLLOW_PATH: u64 = 0x7d3460;
const ANIM_BLOCK_INDEX: u64 = 0x7c9b30;
const REQUEST_MODEL: u64 = 0x7c9e10;
const LOAD_REQUESTED: u64 = 0x7c9e20;

unsafe fn now() -> u32 {
    r32(got(GOT_TIME_MS))
}

/// The heading rate of the ped's stats.
unsafe fn restore_heading_rate(p: u64) {
    w32(p + 0x5d0, r32(r64(p + 0x658) + 0x20));
}

/// void CPed::RemoveLighting(bool)
#[no_mangle]
pub unsafe extern "C" fn G_35fbd0(c: *mut Cpu) {
    let (this, reset) = ((*c).x[0], (*c).x[1]);
    if r8(this + 0x5a) & 0x20 == 0 {
        call(c, REMOVE_LIGHTS, &[this]);
        if reset & 1 != 0 {
            call(c, RESET_COLOURS, &[]);
        }
    }
    w8(got(GOT_DIRECTIONAL), 0);
    call(c, SET_AMBIENT, &[]);
    call(c, NO_DIRECTIONAL, &[]);
}

/// CPed::SaveVehicleInfo::~SaveVehicleInfo
#[no_mangle]
pub unsafe extern "C" fn G_419ee8(c: *mut Cpu) {
    let this = (*c).x[0];
    if r8(this + 0x58) & 1 != 0 && r64(this + 0x50) != 0 {
        call(c, MATRIX_DESTROY, &[r64(this + 0x50)]);
    }
}

/// static void CPed::Initialise
#[no_mangle]
pub unsafe extern "C" fn G_41a4a4(c: *mut Cpu) {
    call(c, PED_TYPES_INIT, &[0]);
    call(c, LOAD_FIGHT_DATA, &[0]);
    call(c, SET_ANIM_OFFSETS, &[0]);
}

/// void CPed::GiveDelayedWeapon(eWeaponType, unsigned)
#[no_mangle]
pub unsafe extern "C" fn G_42cdb4(c: *mut Cpu) {
    let this = (*c).x[0];
    w32(this + 0x7c4, (*c).w(1));
    w32(this + 0x7c8, (*c).w(2));
    call(c, REQUEST_DELAYED_WEAPON, &[this]);
}

/// void CPed::ClearSeek
#[no_mangle]
pub unsafe extern "C" fn G_42eca4(c: *mut Cpu) {
    let this = (*c).x[0];
    call(c, SET_IDLE, &[this]);
    w8(this + 0x63c, 0);
}

/// void CPed::ClearChat
#[no_mangle]
pub unsafe extern "C" fn G_431e00(c: *mut Cpu) {
    let this = (*c).x[0];
    let anim = call(c, GET_ASSOCIATION, &[r64(this + 0x70), 0xb]).0;
    if anim != 0 {
        let flags = r16(anim + 0x10);
        w32(anim + 0x38, (-8.0f32).to_bits());
        w16(anim + 0x10, flags | 4);
    }
    let before = r64(this + 0x1c0);
    let mut flags = before & !0x400;
    let mut upper = r32(this + 0x1c8);
    let mut top = r16(this + 0x1cc);
    w64(this + 0x1c0, flags);
    if before & 0x10 != 0 {
        loop {
            let state = r32(this + 0x3dc);
            w16(this + 0x1cc, top);
            w64(this + 0x1c0, flags & !0x10 | 0x40);
            w32(this + 0x1c8, upper & !1);
            if state != 0x32 && state != 0x39 && flags >> 36 & 1 == 0 {
                let group = r32(this + 0x370);
                if group != 0x2d && group != 0x30 {
                    w32(this + 0x3c8, r32(this + 0x3c8) & !2);
                }
            }
            let wait = if r32(this + 0x650) == 0 { 2000u32 } else { 4000 };
            w32(this + 0x818, wait.wrapping_add(now()));
            if state & !1 != 2 {
                break;
            }
            call(c, RESTORE_PREVIOUS_STATE, &[this]);
            top = r16(this + 0x1cc);
            upper = r32(this + 0x1c8);
            flags = r64(this + 0x1c0);
            if flags & 0x10 == 0 {
                break;
            }
        }
    }
    call(c, RESTORE_PREVIOUS_STATE, &[this]);
    if r32(this + 0x270) == 0x22 {
        w16(this + 0x1cc, r16(this + 0x1cc) | 0x40);
        call(c, SET_OBJECTIVE, &[this, 0]);
        let random = call(c, RANDOM, &[]).0 as u32;
        call(c, SET_WANDER_PATH, &[this, (random >> 28) as u64]);
    }
}

/// static void CPed::FinishedWaitCB(CAnimBlendAssociation *, void *ped)
#[no_mangle]
pub unsafe extern "C" fn G_433b90(c: *mut Cpu) {
    let ped = (*c).x[1];
    w32(ped + 0x3f4, 0);
    restore_heading_rate(ped);
    call(c, WAIT, &[ped]);
}

// static void CPed::RestoreHeadingRateCB
change!(G_433de0, G_433de0_orig, None, |a| [(a.x[1] + 0x5d0, 4)], |c| {
    restore_heading_rate(c.x[1]);
});

// static void CPed::FinishJumpCB
change!(G_4346e0, G_4346e0_orig, None, |a| [(a.x[1] + 0x1c0, 8), (if a.x[0] != 0 { a.x[0] + 0x38 } else { 0 }, 4)], |c| {
    let ped = c.x[1];
    w64(ped + 0x1c0, r64(ped + 0x1c0) & !0x1000 | 0x4_0000_0000_0000);
    if c.x[0] != 0 {
        w32(c.x[0] + 0x38, (-1000.0f32).to_bits());
    }
});

/// void CPed::ClearCarJack
#[no_mangle]
pub unsafe extern "C" fn G_442800(c: *mut Cpu) {
    let this = (*c).x[0];
    w32(this + 0x828, now().wrapping_add(30000));
    call(c, RESTORE_PREVIOUS_STATE, &[this]);
}

// void CPed::SetFormation(eFormation), bool ServiceTalkingWhenDead, void StopNextCommentPhrase
change!(G_440c8c, G_440c8c_orig, None, |a| [(a.x[0] + 0x2a8, 4)], |c| {
    w32(c.x[0] + 0x2a8, c.w(1));
});
change!(G_44ccc8, G_44ccc8_orig, W0, |a| [], |c| {
    c.x[0] = (r16(c.x[0] + 0x8f2) == 0x67) as u64;
});
change!(G_44ccd8, G_44ccd8_orig, None, |a| [(a.x[0] + 0x8f2, 2)], |c| {
    w16(c.x[0] + 0x8f2, 0xd1);
});

/// static void *CPed::WriteFightData(base::cRelocatableChunkWriter &)
#[no_mangle]
pub unsafe extern "C" fn G_453da4(c: *mut Cpu) {
    let writer = (*c).x[0];
    let data = got(GOT_FIGHT_DATA);
    call(c, WRITE_CHUNK, &[writer, r64(data), 0x230, 4, 0, 1]);
    (*c).x[0] = r64(data);
}

unsafe fn player_ped(slot: u32) -> u64 {
    r64(got(GOT_PLAYER_INFOS).wrapping_add((slot as i32 as i64 * 0x1a0) as u64))
}

/// static void CPlayerPed::DeactivatePlayerPed(int), ReactivatePlayerPed(int)
#[no_mangle]
pub unsafe extern "C" fn G_45aa88(c: *mut Cpu) {
    let ped = player_ped((*c).w(0));
    call(c, WORLD_REMOVE, &[ped]);
}
#[no_mangle]
pub unsafe extern "C" fn G_45aaa0(c: *mut Cpu) {
    let ped = player_ped((*c).w(0));
    call(c, WORLD_ADD, &[ped]);
}

/// void CPlayerPed::SetWantedLevelNoDrop(int)
#[no_mangle]
pub unsafe extern "C" fn G_460e38(c: *mut Cpu) {
    if crate::porttest_hook(0x460e38, c) {
        return;
    }
    let (this, level) = ((*c).x[0], (*c).x[1]);
    call(c, SET_WANTED_NO_DROP, &[this + 0x928, level]);
}

/// void CPlayerPed::DoStuffToGoOnFire
#[no_mangle]
pub unsafe extern "C" fn G_461270(c: *mut Cpu) {
    if r32((*c).x[0] + 0x3dc) == 0xc {
        call(c, CLEAR_WEAPON_MODE, &[got(GOT_CAMERA)]);
    }
}

// bool CPlayerPed::HasQuadDamage() const
change!(G_4618ec, G_4618ec_orig, W0, |a| [], |c| {
    c.x[0] = (r8(c.x[0] + 0xda0) & 1) as u64;
});

// void CPed::ProcessAnimation: empty
change!(G_42aa38, G_42aa38_orig, None, |a| [], |c| {});

/// void CPed::SetLeader(CPed *)
#[no_mangle]
pub unsafe extern "C" fn G_429d78(c: *mut Cpu) {
    let (this, leader) = ((*c).x[0], (*c).x[1]);
    w64(this + 0x2a0, leader);
    if leader != 0 {
        w64(leader + 0x1c0, r64(leader + 0x1c0) | 0x200_0000_0000);
        call(c, REGISTER_REFERENCE, &[r64(this + 0x2a0), this + 0x2a0]);
    }
}

/// void CPed::SetDirectionToWalkAroundVehicle(CPhysical *)
#[no_mangle]
pub unsafe extern "C" fn G_423f64(c: *mut Cpu) {
    let (this, vehicle) = ((*c).x[0], (*c).x[1]);
    let move_state = r32(this + 0x3e4);
    let time = if move_state == 2 { 2000 } else { 250 };
    let saved = (*c).v[0];
    (*c).v[0] = [0, 0];
    call(c, SET_FOLLOW_PATH, &[this, this + 0x5f8, move_state as u64, vehicle, r64(this + 0x278), time]);
    (*c).v[0] = saved;
}

/// void CPed::Dress
#[no_mangle]
pub unsafe extern "C" fn G_4354a4(c: *mut Cpu) {
    let this = (*c).x[0];
    let model = ri16(this + 0x7c) as i32 as u32 as u64;
    w16(this + 0x7c, 0xffff);
    call_ptr(c, r64(r64(this) + 0x28), &[this, model]); // SetModelIndex
    w32(this + 0x3f0, 0);
    w64(this + 0x270, 0);
    w64(this + 0x3dc, r64(G + DRESS_STATE));
    call(c, WORLD_ADD, &[this]);
    restore_heading_rate(this);
}

/// static void CPed::LoadNonStandardPedAnim(eWaitState)
#[no_mangle]
pub unsafe extern "C" fn G_4357f0(c: *mut Cpu) {
    let index = (*c).w(0).wrapping_sub(0x24);
    let mut model = 0x17e3u32;
    if index <= 0x31 {
        let offset = ri32(G + WAIT_ANIM_BLOCKS + index as u64 * 4) as i64;
        let block = call(c, ANIM_BLOCK_INDEX, &[(G + WAIT_ANIM_BLOCKS).wrapping_add(offset as u64)]).0 as u32;
        model = model.wrapping_add(block);
    }
    call(c, REQUEST_MODEL, &[model as u64, 6]);
    call(c, LOAD_REQUESTED, &[0]);
}
