//! More CPed and CPlayerPed functions (looking, seeking, weapons, leaving), rewritten from libGame.so 2.4.379
//! (behaviour unchanged). See ped.rs for the CPed layout.

use crate::cpu::Cpu;
use crate::guest::{call, call_ptr, fma, sqrt};
use crate::mem::*;

const GOT_TIME_MS: u64 = 0x7f9208;
const GOT_CAMERA: u64 = 0x7f9190;
const GOT_DMAUDIO: u64 = 0x7f9098;
const GOT_MODEL_COUNT: u64 = 0x7f8fa0;
const GOT_MODELS: u64 = 0x7f8fb0;
const GOT_EVENTS: u64 = 0x7f9320; // 0x30 bytes each
const GOT_JUMP_CB: u64 = 0x7fb680; // &CPed::FinishJumpCB
const ATTRACTOR_OBJECTIVES: u64 = 0x23c530;
const DEFAULT_VECTOR: u64 = 0x235bc0;
const SPRAY_JUMPS: u64 = 0x23cdbb;

const ATAN2F: u64 = 0x7c9280;
const SINCOSF: u64 = 0x7c9270;
const LIMIT_ANGLE: u64 = 0x7cbf70;
const WEAPON_INFO: u64 = 0x7c9e00;
const GET_PAD: u64 = 0x7c9f00;
const PAD_WALK_LR: u64 = 0x7cea30;
const PAD_WALK_UD: u64 = 0x7cea50;
const PAD_ANALOGUE_LR: u64 = 0x7cea40;
const PAD_ANALOGUE_UD: u64 = 0x7cea60;
const PAD_JUMP: u64 = 0x7ceac0;
const IS_TWO_HANDED: u64 = 0x7cc350;
const REAPPLY_MOVE_ANIMS: u64 = 0x7d5610;
const CLEAR_ATTACK: u64 = 0x7d49c0;
const SET_LOCK_ON: u64 = 0x7d3010;
const CLEAR_WEAPON_MODE: u64 = 0x7cc670;
const CLEAR_CROSSHAIR: u64 = 0x7d2360;
const CLEAR_POINT_GUN: u64 = 0x7d2370;
const EVASIVE_DIVE: u64 = 0x7d2150;
const SET_JUMP: u64 = 0x7d4780;
const GET_ASSOCIATION: u64 = 0x7ca4c0;
const ADD_ANIMATION: u64 = 0x7c9b70;
const SET_FINISH_CALLBACK: u64 = 0x7c9830;
const FINISH_JUMP: u64 = 0x7d4cd0;
const RESTORE_PREVIOUS_STATE: u64 = 0x7d3770;
const SET_CHAT: u64 = 0x7d3b60;
const SET_OBJECTIVE: u64 = 0x7cd8d0;
const SET_OBJECTIVE_ENTITY: u64 = 0x7ce8c0;
const SET_OBJECTIVE_HEADING: u64 = 0x7d4d00;
const SET_OBJECTIVE_TIMER: u64 = 0x7d4320;
const RANDOM: u64 = 0x7c9330;
const SET_WANDER_PATH: u64 = 0x7cd920;
const REMOVE_PASSENGER: u64 = 0x7d2490;
const CLEAN_UP_REFERENCE: u64 = 0x7ca1c0;
const REGISTER_REFERENCE: u64 = 0x7ca0d0;
const FAVOURITE_STATION: u64 = 0x7cb9b0;
const REMOVE_WEAPON_MODEL: u64 = 0x7d2310;
const SET_CURRENT_WEAPON: u64 = 0x7d2320;
const REQUEST_SPECIAL_MODEL: u64 = 0x7ca010;
const WORLD_REMOVE: u64 = 0x7ca1e0;
const IS_IN_CONTROL: u64 = 0x7cd860;
const IS_PLAYER: u64 = 0x7cabf0;
const SET_IDLE: u64 = 0x7cd910;
const NEAREST_DOOR: u64 = 0x7d4a50;
const SET_SEEK_POS: u64 = 0x7d4340;
const SET_MOVE_STATE: u64 = 0x7cd8e0;
const ANIM_TREE: u64 = 0x7ca100;
const BONE_INDEX: u64 = 0x7ca110;
const MATRIX_ARRAY: u64 = 0x7d4000;
const TRANSFORM_POINTS: u64 = 0x7ccea0;
const SET_CURRENT_TIME: u64 = 0x7c97d0;
const CLOSEST_EVENT: u64 = 0x7cd0a0;
const GET_PED: u64 = 0x7cba90;
const SET_FLEE: u64 = 0x7cd880;
const SAY: u64 = 0x7d1db0;

unsafe fn now() -> u32 {
    r32(got(GOT_TIME_MS))
}

/// Call a function that takes floats in s0.. and returns s0.
unsafe fn call_f(c: *mut Cpu, va: u64, args: &[u64], floats: &[f32]) -> (u64, f32) {
    let saved = (*c).v;
    for (i, f) in floats.iter().enumerate() {
        (*c).v[i] = [f.to_bits() as u64, 0];
    }
    let result = call(c, va, args);
    (*c).v = saved;
    result
}

unsafe fn ret_f(c: *mut Cpu, v: f32) {
    (*c).v[0] = [v.to_bits() as u64, 0];
}

unsafe fn weapon_slot(p: u64) -> u64 {
    p.wrapping_add((ri8(p + 0x7cc) as i64 * 0x1c) as u64) + 0x6a8
}

unsafe fn weapon_info(c: *mut Cpu, kind: u32) -> u64 {
    call(c, WEAPON_INFO, &[kind as u64]).0
}

unsafe fn association(c: *mut Cpu, p: u64, id: u32) -> u64 {
    call(c, GET_ASSOCIATION, &[r64(p + 0x70), id as u64]).0
}

unsafe fn random(c: *mut Cpu) -> u32 {
    call(c, RANDOM, &[]).0 as u32
}

unsafe fn wander(c: *mut Cpu, p: u64) {
    let direction = random(c) >> 28;
    call(c, SET_WANDER_PATH, &[p, direction as u64]);
}

/// Distance between the positions of two entities.
unsafe fn distance(a: u64, b: u64) -> f32 {
    let dy = rf32(a + 0x44) - rf32(b + 0x44);
    let dx = rf32(a + 0x40) - rf32(b + 0x40);
    let dz = rf32(a + 0x48) - rf32(b + 0x48);
    sqrt(fma(dz, dz, fma(dx, dx, dy * dy)))
}

/// state <= idle limit, not dying, alive (a NaN health counts as alive).
unsafe fn can_act(p: u64) -> bool {
    ri32(p + 0x3dc) <= 0x26 && r64(p + 0x1c0) & 0x1800 == 0 && !(rf32(p + 0x5a0) <= 0.0)
}

unsafe fn clear_follow_path(c: *mut Cpu, p: u64) {
    let target = r64(p + 0x448);
    if target != 0 {
        call(c, CLEAN_UP_REFERENCE, &[target, p + 0x448]);
        w64(p + 0x448, 0);
    }
    core::ptr::write_bytes((p + 0x3f8) as *mut u8, 0, 0x44);
}

/// CPed::SetStoredState: remember the state (and move state) to come back to.
unsafe fn store_state(p: u64) {
    let state = r32(p + 0x3dc);
    if r32(p + 0x3e0) != 0 {
        return;
    }
    let mut moving = r32(p + 0x3e4);
    if state <= 0x1f {
        if 0x8043_1006u32 >> state & 1 != 0 {
            return;
        }
        if state == 5 {
            w64(p + 0x1c0, r64(p + 0x1c0) | 0x80_0000);
            if moving as i32 <= 1 {
                w32(p + 0x3e4, 2);
            }
        }
    }
    moving = if state == 5 && moving as i32 <= 1 { 2 } else { moving };
    w32(p + 0x3e0, state);
    if moving as i32 >= ri32(p + 0x3ec) {
        w32(p + 0x3ec, moving);
    }
}

/// Look at an entity (the tail shared by SetLookFlag and SetLook).
unsafe fn look_at(c: *mut Cpu, p: u64, target: u64, keep_head: bool) {
    let flags = r64(p + 0x1c0);
    w64(p + 0x800, target);
    w64(p + 0x1c0, flags & !0x40 | 0x10);
    call(c, REGISTER_REFERENCE, &[target, p + 0x800]);
    let flags = r64(p + 0x1c0);
    let state = r32(p + 0x3dc);
    w32(p + 0x818, 0);
    w32(p + 0x808, 0x4974_23f0); // 999999.0
    w64(p + 0x1c0, flags & !0x20 | if keep_head { 0x20 } else { 0 });
    if state == 0x32 || state == 0x39 || flags >> 36 & 1 != 0 {
        return;
    }
    let group = r32(p + 0x370);
    if group != 0x2d && group != 0x30 {
        w32(p + 0x3c8, r32(p + 0x3c8) & !2);
    }
}

/// void CPlayerPed::ProcessAnimGroups
#[no_mangle]
pub unsafe extern "C" fn G_45f478(c: *mut Cpu) {
    let this = (*c).x[0];
    let pad = call(c, GET_PAD, &[0]).0;
    call(c, PAD_ANALOGUE_LR, &[pad]);
    let pad = call(c, GET_PAD, &[0]).0;
    call(c, PAD_ANALOGUE_UD, &[pad]);
    let slot = weapon_slot(this);
    let kind = r32(slot);
    let wanted = if kind <= 0x21 && 0x03c6_0648u64 >> kind & 1 != 0 {
        0x21
    } else if kind <= 0x21 && 0x2_8000_0800u64 >> kind & 1 != 0 {
        0x25
    } else if kind == 0x1e {
        0x20
    } else if call(c, IS_TWO_HANDED, &[slot]).0 & 1 != 0 {
        0x22
    } else {
        0x1f
    };
    if r32(this + 0x370) != wanted {
        w32(this + 0x370, wanted);
        call(c, REAPPLY_MOVE_ANIMS, &[this]);
    }
}

/// bool CPlayerPed::DoesTargetHaveToBeBroken(CVector, CWeapon *)
#[no_mangle]
pub unsafe extern "C" fn G_460754(c: *mut Cpu) {
    let (this, at, weapon) = ((*c).x[0], (*c).x[1], (*c).x[2]);
    if r8(this + 0xda1) != 0 {
        (*c).x[0] = 0;
        return;
    }
    let dy = rf32(at + 4) - rf32(this + 0x44);
    let dx = rf32(at) - rf32(this + 0x40);
    let dz = rf32(at + 8) - rf32(this + 0x48);
    let far = sqrt(fma(dz, dz, fma(dx, dx, dy * dy)));
    let info = weapon_info(c, r32(weapon));
    (*c).x[0] = (far > rf32(info + 4)) as u64;
}

/// void CPlayerPed::RotatePlayerToTrackTarget
#[no_mangle]
pub unsafe extern "C" fn G_4607bc(c: *mut Cpu) {
    let this = (*c).x[0];
    let info = weapon_info(c, r32(weapon_slot(this)));
    if r8(info + 0x64) & 0x80 != 0 && r32(this + 0x3dc) != 0x11 {
        return;
    }
    let target = r64(this + 0x7d0);
    let y = rf32(this + 0x40) - rf32(target + 0x40);
    let x = rf32(target + 0x44) - rf32(this + 0x44);
    let angle = call_f(c, ATAN2F, &[], &[y, x]).1;
    let turn = call_f(c, LIMIT_ANGLE, &[], &[rf32(this + 0x5c8) - angle]).1;
    const LIMIT: f32 = f32::from_bits(0x3edf_66f3);
    let step = if turn < -LIMIT {
        turn + LIMIT
    } else if turn > LIMIT {
        turn + -LIMIT
    } else {
        return;
    };
    let (a, b) = (rf32(this + 0x5c8), rf32(this + 0x5cc));
    w32f(this + 0x5c8, a - step);
    w32f(this + 0x5cc, b - step);
}

/// bool CPlayerPed::CanIKReachThisTarget(CVector, CWeapon *, bool)
#[no_mangle]
pub unsafe extern "C" fn G_460a4c(c: *mut Cpu) {
    let (this, at, weapon) = ((*c).x[0], (*c).x[1], (*c).x[2]);
    if (*c).x[3] & 1 != 0 {
        let y = rf32(this + 0x40) - rf32(at);
        let x = rf32(at + 4) - rf32(this + 0x44);
        let angle = call_f(c, ATAN2F, &[], &[y, x]).1;
        let turn = call_f(c, LIMIT_ANGLE, &[], &[angle - rf32(this + 0x5c8)]).1;
        let info = weapon_info(c, r32(weapon));
        if r8(info + 0x64) & 0x80 == 0 {
            let size = if turn < 0.0 { -turn } else { turn };
            if size > f32::from_bits(0x3fc9_0fdb) {
                (*c).x[0] = 0;
                return;
            }
        }
    }
    let info = weapon_info(c, r32(weapon));
    if r8(info + 0x64) & 0x80 != 0 {
        (*c).x[0] = 1;
        return;
    }
    let dy = rf32(at + 4) - rf32(this + 0x44);
    let dx = rf32(at) - rf32(this + 0x40);
    let flat = sqrt(fma(dx, dx, dy * dy));
    let dz = rf32(at + 8) - rf32(this + 0x48);
    let height = if dz < 0.0 { -dz } else { dz };
    (*c).x[0] = !(height > flat) as u64;
}

/// void CPlayerPed::DoJumpingStuff(CPad *)
#[no_mangle]
pub unsafe extern "C" fn G_45f890(c: *mut Cpu) {
    let (this, pad) = ((*c).x[0], (*c).x[1]);
    if r8(this + 0xda1) != 0 || r64(this + 0x1c0) & 0x800 != 0 {
        return;
    }
    let info = weapon_info(c, r32(weapon_slot(this)));
    if r8(info + 0x65) & 2 != 0 || call(c, PAD_JUMP, &[pad]).0 & 1 == 0 || r32(this + 0x3dc) == 0x29 {
        return;
    }
    call(c, CLEAR_ATTACK, &[this]);
    if r32(this + 0x650) == 0 {
        call(c, SET_LOCK_ON, &[this, 0]);
        call(c, CLEAR_WEAPON_MODE, &[got(GOT_CAMERA)]);
        call(c, CLEAR_CROSSHAIR, &[got(GOT_CAMERA)]);
    }
    call(c, CLEAR_POINT_GUN, &[this]);
    let dive = r8(this + 0xc3a);
    w8(this + 0xda1, 0);
    w8(this + 0xd84, 0);
    if dive != 0 && r64(this + 0xc50) != 0 {
        call(c, EVASIVE_DIVE, &[this, r64(this + 0xc50), 1]);
        w8(this + 0xc3a, 0);
        w64(this + 0xc50, 0);
    } else {
        call(c, SET_JUMP, &[this]);
    }
}

/// float CPlayerPed::DoWeaponSmoothSpray: how fast to turn while spraying, -1 for the usual way.
#[no_mangle]
pub unsafe extern "C" fn G_45f6e4(c: *mut Cpu) {
    let this = (*c).x[0];
    let usual = f32::from_bits(0x3ce5_c8fa);
    if !(r32(this + 0x3dc) == 0x10 && r64(this + 0x7d0) == 0) {
        ret_f(c, if r64(this + 0x1c0) >> 36 & 1 != 0 { usual } else { -1.0 });
        return;
    }
    let info = weapon_info(c, r32(weapon_slot(this)));
    let index = r32(weapon_slot(this)).wrapping_sub(3);
    let mut result = -1.0;
    if index <= 0x20 {
        let flags = r32(info + 0x64);
        let firing = f32::from_bits(0x3c92_3a14);
        let other = if flags & 0x2000 != 0 { 0xca } else if flags & 0x8_0000 != 0 { 0xcd } else { 0 };
        match 0x45f714 + r8(G + SPRAY_JUMPS + index as u64) as u64 * 4 {
            0x45f728 => result = usual,
            0x45f7c8 => result = firing,
            0x45f830 => result = f32::from_bits(0x3d20_d97c),
            0x45f790 => {
                if flags & 0x8_2000 != 0 && association(c, this, other) != 0 {
                    result = firing;
                }
            }
            0x45f7d4 => {
                let mut flags = flags;
                let mut crouched = false;
                if flags & 0x10_0000 != 0 {
                    crouched = association(c, this, 0xcb) != 0;
                    flags = r32(info + 0x64);
                }
                result = if crouched {
                    f32::from_bits(0x3cc9_0fdb)
                } else {
                    let id = if flags & 0x2000 != 0 { 0xca } else if flags & 0x8_0000 != 0 { 0xcd } else { 0 };
                    if flags & 0x8_2000 != 0 && association(c, this, id) != 0 {
                        firing
                    } else {
                        f32::from_bits(0x3d20_d97c)
                    }
                };
            }
            _ => {}
        }
    }
    ret_f(c, result);
}

/// void CPlayerPed::RunningLand(CPad *)
#[no_mangle]
pub unsafe extern "C" fn G_45ccac(c: *mut Cpu) {
    let (this, pad) = ((*c).x[0], (*c).x[1]);
    let landing = association(c, this, 0x8d);
    if landing == 0 || rf32(landing + 0x3c) != 0.0 || pad == 0 || !(rf32(this + 0xc28) > 1.5) {
        return;
    }
    if call(c, PAD_WALK_LR, &[pad]).0 & 0xffff == 0 && call(c, PAD_WALK_UD, &[pad]).0 & 0xffff == 0 {
        return;
    }
    let flags = r16(landing + 0x10);
    w32(landing + 0x38, (-1000.0f32).to_bits());
    w16(landing + 0x10, flags | 4);
    let step = call(c, ADD_ANIMATION, &[r64(this + 0x70), 0, 0x8a]).0;
    if step != 0 {
        call(c, SET_FINISH_CALLBACK, &[step, got(GOT_JUMP_CB), this]);
    } else {
        call(c, FINISH_JUMP, &[0, this]);
    }
    if r32(this + 0x3dc) == 0x29 {
        call(c, RESTORE_PREVIOUS_STATE, &[this]);
    }
}

/// void CPed::BuyIceCream
#[no_mangle]
pub unsafe extern "C" fn G_429b8c(c: *mut Cpu) {
    let this = (*c).x[0];
    let van = r64(this + 0x280);
    if van != 0 && r64(van + 0x248) != 0 && now() > r32(this + 0x81c) {
        call(c, SET_CHAT, &[this, r64(van + 0x248), 8000]);
        let driver = r64(r64(this + 0x280) + 0x248);
        call(c, SET_CHAT, &[driver, this, 8000]);
        return;
    }
    call(c, SET_OBJECTIVE, &[this, 0]);
    wander(c, this);
}

/// void CPed::FlagToDestroyWhenNextProcessed
#[no_mangle]
pub unsafe extern "C" fn G_433df0(c: *mut Cpu) {
    let this = (*c).x[0];
    w64(this + 0x58, r64(this + 0x58) | 0x1_0000_0000);
    if r8(this + 0x618) == 0 {
        return;
    }
    let vehicle = r64(this + 0x610);
    if vehicle == 0 {
        return;
    }
    if r64(vehicle + 0x248) == this {
        w64(vehicle + 0x248, 0);
        if r32(this + 0x650) == 0 {
            let vehicle = r64(this + 0x610);
            let flags = r64(vehicle + 0x58);
            if flags & 0x1f0 != 0x50 {
                w64(vehicle + 0x58, flags & !0x1f0 | 0x40);
            }
        }
    } else {
        call(c, REMOVE_PASSENGER, &[vehicle, this]);
    }
    let kind = r8(this + 0x1d8);
    w8(this + 0x618, 0);
    let state = r32(this + 0x3dc);
    w64(this + 0x610, 0);
    if state == 0xb {
        clear_follow_path(c, this);
    }
    w32(this + 0x3dc, if kind == 2 { 0x37 } else { 0 });
    w64(this + 0x378, 0);
}

/// void CPed::SetRadioStation: a driver tunes the car's radio.
#[no_mangle]
pub unsafe extern "C" fn G_434794(c: *mut Cpu) {
    let this = (*c).x[0];
    let id = ri16(this + 0x7c) as i32;
    let mut model = 0;
    if id >= 0 && ri32(got(GOT_MODEL_COUNT)) > id {
        model = r64(r64(got(GOT_MODELS)) + id as u64 * 8);
    }
    if r32(this + 0x650) == 0 {
        return;
    }
    let vehicle = r64(this + 0x610);
    if vehicle == 0 || r64(vehicle + 0x248) != this {
        return;
    }
    let station = if (id.wrapping_sub(0x5b) as u32) <= 1 {
        call(c, FAVOURITE_STATION, &[got(GOT_DMAUDIO)]).0 as u8
    } else {
        if ri8(model + 0x68) as i32 == r8(vehicle + 0x324) as i32 {
            return;
        }
        if random(c) >> 30 == 0 {
            r8(model + 0x68)
        } else {
            r8(model + 0x69)
        }
    };
    w8(r64(this + 0x610) + 0x324, station);
}

/// void CPed::SetNewAttraction(CPedAttractor *, const CVector &, float, float, int)
#[no_mangle]
pub unsafe extern "C" fn G_434ac0(c: *mut Cpu) {
    let (this, attractor, pos, extra) = ((*c).x[0], (*c).x[1], (*c).x[2], (*c).x[3] as u32);
    let (heading, time) = ((*c).s(0), (*c).s(1));
    let current = r64(this + 0x630);
    if current == 0 {
        w64(this + 0x630, attractor);
    } else if current != attractor {
        return;
    }
    let kind = ri8(r64(attractor + 8) + 0x30) as i64 as u64;
    if kind > 5 {
        return;
    }
    let objective = r32(G + ATTRACTOR_OBJECTIVES + kind * 4);
    call_f(c, SET_OBJECTIVE_HEADING, &[this, objective as u64, pos], &[heading]);
    call(c, SET_OBJECTIVE_TIMER, &[this, time as u32 as u64]);
    w32(this + 0x638, extra);
}

/// void CPed::Undress(char *name): reload the ped as another special model.
#[no_mangle]
pub unsafe extern "C" fn G_435404(c: *mut Cpu) {
    let (this, name) = ((*c).x[0], (*c).x[1]);
    let model = ri16(this + 0x7c) as i32 as u32;
    if association(c, this, 0xa1) != 0 {
        if r32(this + 0x7c0) != 0x2d {
            call(c, REMOVE_WEAPON_MODEL, &[this, 0x102]);
            let info = weapon_info(c, r32(this + 0x7c0));
            call(c, SET_CURRENT_WEAPON, &[this, r32(info + 0x60) as u64]);
            w32(this + 0x7c0, 0x2d);
        }
        w32(this + 0x818, 0);
    }
    call_ptr(c, r64(r64(this) + 0x40), &[this]); // DeleteRslObject
    let id = if r32(this + 0x650) == 0 { 0 } else { model };
    call(c, REQUEST_SPECIAL_MODEL, &[id as u64, name, 6]);
    call(c, WORLD_REMOVE, &[this]);
}

/// void CPed::ClearLeader
#[no_mangle]
pub unsafe extern "C" fn G_4371d4(c: *mut Cpu) {
    let this = (*c).x[0];
    if r64(this + 0x2a0) == 0 {
        return;
    }
    w64(this + 0x2a0, 0);
    if call(c, IS_IN_CONTROL, &[this]).0 & 1 == 0 {
        if r32(this + 0x270) != 0 {
            w64(this + 0x1c0, r64(this + 0x1c0) | 0x0800_0000_0000_0000);
        }
        return;
    }
    let target = r64(this + 0x280);
    if target != 0 {
        w32(target + 0x2cd, r32(target + 0x2cd) & 0xfeff_ffff);
    }
    if r32(this + 0x3dc) & !1 != 0x36 && r64(this + 0x8a8) == 0 {
        let objective = r32(this + 0x270);
        if objective <= 0x26
            && 0x40_0007_0000u64 >> objective & 1 != 0
            && call(c, IS_IN_CONTROL, &[this]).0 & 1 == 0
            && call(c, IS_PLAYER, &[this]).0 & 1 == 0
        {
            w64(this + 0x1c0, r64(this + 0x1c0) | 0x0008_0000_0000_0000);
        } else {
            w64(this + 0x270, 0);
        }
    }
    if r8(this + 0x1d8) == 2 {
        call(c, SET_IDLE, &[this]);
    } else {
        wander(c, this);
    }
}

/// void CPed::GoToNearestDoor(CVehicle *)
#[no_mangle]
pub unsafe extern "C" fn G_4444b4(c: *mut Cpu) {
    let (this, vehicle) = ((*c).x[0], (*c).x[1]);
    let mut door = [r64(vehicle + 0x40), r64(vehicle + 0x48)];
    call(c, NEAREST_DOOR, &[this, vehicle, door.as_mut_ptr() as u64]);
    let target = core::ptr::read_volatile(&door);
    call_f(c, SET_SEEK_POS, &[this, target.as_ptr() as u64], &[0.5]);
    call(c, SET_MOVE_STATE, &[this, 4]);
}

/// bool CPed::IsPedHeadAbovePos(float)
#[no_mangle]
pub unsafe extern "C" fn G_44d338(c: *mut Cpu) {
    extern "C" {
        fn porttest_faked(address: u32, c: *mut Cpu) -> i32;
    }
    if porttest_faked(0x44d338, c) != 0 {
        return;
    }
    let this = (*c).x[0];
    let height = (*c).s(0);
    let mut head = [r64(G + DEFAULT_VECTOR), r64(G + DEFAULT_VECTOR + 8)];
    let tree = call(c, ANIM_TREE, &[r64(this + 0x70)]).0;
    let node = r64(this + 0x2e8);
    let index = call(c, BONE_INDEX, &[tree, r32(node + 0x18) as u64]).0 as u32 as i32 as i64;
    let matrices = call(c, MATRIX_ARRAY, &[tree]).0;
    let at = head.as_mut_ptr() as u64;
    call(c, TRANSFORM_POINTS, &[at, at, 1, matrices.wrapping_add((index << 6) as u64)]);
    let z = f32::from_bits(core::ptr::read_volatile(&head)[1] as u32);
    (*c).x[0] = (z > rf32(this + 0x48) + height) as u64;
}

/// void CPed::PointGunAt
#[no_mangle]
pub unsafe extern "C" fn G_44d62c(c: *mut Cpu) {
    let this = (*c).x[0];
    let info = weapon_info(c, r32(weapon_slot(this)));
    if r32(info) == 0 {
        return;
    }
    let mut aim = association(c, this, 0xc9);
    let mut at = rf32(info + 0x3c);
    if aim == 0 || rf32(aim + 0x38) < 0.0 {
        if r8(info + 0x66) & 2 != 0 {
            aim = association(c, this, 0xca);
            at = rf32(info + 0x48);
        }
        if aim == 0 {
            return;
        }
    }
    if !(rf32(aim + 0x3c) > at * f32::from_bits(0x3ecc_cccd)) {
        return;
    }
    call_f(c, SET_CURRENT_TIME, &[aim], &[at]);
    w16(aim + 0x10, r16(aim + 0x10) & 0xfffe);
    if r64(this + 0x1c0) >> 36 & 1 != 0 {
        w32(this + 0x3c8, r32(this + 0x3c8) & !4);
    }
    let info = weapon_info(c, r32(weapon_slot(this)));
    let bit = r32(info + 0x64) >> 7 & 1;
    w32(this + 0x3c8, r32(this + 0x3c8) & !4 | bit << 2);
}

/// void CPed::SetAttackTimer(unsigned)
#[no_mangle]
pub unsafe extern "C" fn G_42e87c(c: *mut Cpu) {
    let (this, delay) = ((*c).x[0], (*c).w(1));
    let base = r32(this + 0x5b0);
    let wait = if base != 0 {
        let roll = random(c);
        if now() <= r32(this + 0x820) {
            return;
        }
        let span = ((base as f32 * 1.5) as i32).wrapping_sub(base as i32) as i64 as u64;
        base.wrapping_add(((roll as u64).wrapping_mul(span) >> 31) as u32)
    } else {
        if now() <= r32(this + 0x820) {
            return;
        }
        delay
    };
    let from = if r32(this + 0x824) > now() { r32(this + 0x824) } else { now() };
    w32(this + 0x820, from.wrapping_add(wait));
}

/// CPed *CPed::CheckForGunShots
#[no_mangle]
pub unsafe extern "C" fn G_41c194(c: *mut Cpu) {
    let this = (*c).x[0];
    let mut position = [r64(this + 0x40), r64(this + 0x48)];
    let mut found = 0u32;
    let any = call(c, CLOSEST_EVENT, &[4, position.as_mut_ptr() as u64, &mut found as *mut u32 as u64]).0;
    let index = core::ptr::read_volatile(&found) as i32 as i64;
    let event = got(GOT_EVENTS).wrapping_add((index * 0x30) as u64);
    let shot = any & 1 != 0 && r32(event + 4) == 1;
    let source = if shot { r32(event + 8) } else { 0 };
    w64(this + 0x1c0, r64(this + 0x1c0) & !0x200_0000);
    (*c).x[0] = if shot { call(c, GET_PED, &[source as u64]).0 } else { 0 };
}

/// void CPed::SetLookFlag(CEntity *, bool, bool)
#[no_mangle]
pub unsafe extern "C" fn G_41c470(c: *mut Cpu) {
    let (this, target, keep, force) = ((*c).x[0], (*c).x[1], (*c).x[2] & 1 != 0, (*c).x[3] & 1 != 0);
    if r32(this + 0x818) >= now() && !force {
        return;
    }
    look_at(c, this, target, keep);
}

/// float CPed::WorkOutHeadingForMovingFirstPerson(float)
#[no_mangle]
pub unsafe extern "C" fn G_41e50c(c: *mut Cpu) {
    let this = (*c).x[0];
    if r32(this + 0x650) != 0 {
        ret_f(c, 0.0);
        return;
    }
    let base = (*c).s(0);
    let pad = call(c, GET_PAD, &[0]).0;
    let side = call(c, PAD_WALK_LR, &[pad]).0 as u16 as i16 as i32;
    let pad = call(c, GET_PAD, &[0]).0;
    let ahead = call(c, PAD_WALK_UD, &[pad]).0 as u16 as i16 as i32;
    let turn = if ahead != 0 {
        let angle = call_f(c, ATAN2F, &[], &[-(side as f32), 0.0 - ahead as f32]).1;
        w32f(this + 0xd5c, angle);
        angle
    } else if side >= 1 {
        w32(this + 0xd5c, 0xbfc9_0fdb);
        f32::from_bits(0xbfc9_0fdb)
    } else if side < 0 {
        w32(this + 0xd5c, 0x3fc9_0fdb);
        f32::from_bits(0x3fc9_0fdb)
    } else {
        rf32(this + 0xd5c)
    };
    let result = call_f(c, LIMIT_ANGLE, &[], &[turn + base]).1;
    ret_f(c, result);
}

/// void CPed::CalculateNewOrientation: an upright matrix from the heading.
#[no_mangle]
pub unsafe extern "C" fn G_41e934(c: *mut Cpu) {
    let this = (*c).x[0];
    if !can_act(this) {
        return;
    }
    let heading = rf32(this + 0x5c8);
    let (x, y, z) = (rf32(this + 0x40), rf32(this + 0x44), rf32(this + 0x48));
    let mut sine = 0.0f32;
    let mut cosine = 0.0f32;
    call_f(c, SINCOSF, &[&mut sine as *mut f32 as u64, &mut cosine as *mut f32 as u64], &[heading]);
    let sin = core::ptr::read_volatile(&sine);
    let cos = core::ptr::read_volatile(&cosine);
    let zero = 0.0f32;
    w32(this + 0x28, 0);
    let s4 = sin * zero;
    let s6 = cos * zero;
    w32f(this + 0x24, cos);
    w32(this + 0x18, 0x8000_0000);
    w32f(this + 0x40, x + 0.0);
    w32f(this + 0x44, y + 0.0);
    let s7 = s4 * zero;
    w32f(this + 0x20, -sin);
    let s5 = s6 * zero;
    w32f(this + 0x30, fma(cos, zero, s4));
    w32f(this + 0x34, fma(sin, zero, -s6));
    w32(this + 0x38, 1.0f32.to_bits());
    w32f(this + 0x48, z + zero);
    w32f(this + 0x10, cos - s7);
    w32f(this + 0x14, sin + s5);
}

/// void CPed::ClearAll
#[no_mangle]
pub unsafe extern "C" fn G_41ea00(c: *mut Cpu) {
    let this = (*c).x[0];
    let state = r32(this + 0x3dc);
    if state as i32 <= 0x26 {
        if r64(this + 0x1c0) & 0x1800 != 0 || rf32(this + 0x5a0) <= 0.0 {
            return;
        }
        if state == 0xb {
            clear_follow_path(c, this);
        }
    } else if state != 0x37 {
        return;
    }
    let flags = r64(this + 0x58);
    w32(this + 0x3dc, 0);
    let vector = [r64(G + DEFAULT_VECTOR), r64(G + DEFAULT_VECTOR + 8)];
    w32(this + 0x3e4, 0);
    w64(this + 0x608, 0);
    w64(this + 0x678, 0);
    w32(this + 0x670, 0);
    w64(this + 0x660, 0);
    w64(this + 0x668, 0);
    w64(this + 0x5f8, vector[0]);
    w64(this + 0x600, vector[1]);
    w64(this + 0x58, flags | 0x200);
    call(c, CLEAR_POINT_GUN, &[this]);
    let flags = r64(this + 0x1c0);
    w64(this + 0x690, 0);
    let top = r16(this + 0x1cc);
    w64(this + 0x1c0, flags & 0xfeff_ffff_fffb_fff7 | 0x4_0000);
    w16(this + 0x1cc, top & !8);
}

/// Which quarter (0..3) a direction is in, seen from a heading.
unsafe fn quarter(c: *mut Cpu, direction: u64, heading: f32) -> i32 {
    let (x, y) = (rf32(direction), rf32(direction + 4));
    let towards = if x != 0.0 || y != 0.0 { call_f(c, ATAN2F, &[], &[-x, y]).1 } else { 0.0 };
    let mut angle = towards - heading + f32::from_bits(0x3f49_0fdb);
    if angle < 0.0 {
        loop {
            angle += f32::from_bits(0x40c9_0fdb);
            if !(angle < 0.0) {
                break;
            }
        }
    }
    let index = (angle / f32::from_bits(0x3fc9_0fdb)) as i32;
    let low = if index < 3 { index } else { 3 };
    index.wrapping_sub(index.wrapping_sub(low).wrapping_add(3) & !3)
}

/// int CPed::GetLocalDirection(const CVector2D &)
#[no_mangle]
pub unsafe extern "C" fn G_422f34(c: *mut Cpu) {
    let (this, direction) = ((*c).x[0], (*c).x[1]);
    let result = quarter(c, direction, rf32(this + 0x5c8));
    (*c).x[0] = result as u32 as u64;
}

/// static int CPed::GetLocalDirection(float, const CVector2D &)
#[no_mangle]
pub unsafe extern "C" fn G_42af78(c: *mut Cpu) {
    let (direction, heading) = ((*c).x[0], (*c).s(0));
    let result = quarter(c, direction, heading);
    (*c).x[0] = result as u32 as u64;
}

/// void CPed::Mug
#[no_mangle]
pub unsafe extern "C" fn G_42e484(c: *mut Cpu) {
    let this = (*c).x[0];
    let victim = r64(this + 0x608);
    if victim == 0 || r64(victim + 0x58) & 0xe != 6 {
        call(c, SET_IDLE, &[this]);
        return;
    }
    if now() > r32(this + 0x820).wrapping_sub(2000) {
        let direction = random(c) & 7;
        call(c, SET_WANDER_PATH, &[this, direction as u64]);
        call(c, SET_FLEE, &[this, r64(this + 0x608), 20000]);
        return;
    }
    if distance(victim, this) > 3.0 {
        w8(this + 0x7cd, 0x32);
    }
    call(c, SAY, &[this, 0x7a]);
    call(c, SAY, &[r64(this + 0x608), 0x7c]);
}

/// void CPed::SetLook(CEntity *)
#[no_mangle]
pub unsafe extern "C" fn G_42e6d8(c: *mut Cpu) {
    let (this, target) = ((*c).x[0], (*c).x[1]);
    if !can_act(this) {
        return;
    }
    store_state(this);
    if r32(this + 0x3dc) == 0xb {
        clear_follow_path(c, this);
    }
    w32(this + 0x3dc, 2);
    if r32(this + 0x818) < now() {
        look_at(c, this, target, false);
    }
}

/// void CPed::SetSeek(CVector, float)
#[no_mangle]
pub unsafe extern "C" fn G_42e9a8(c: *mut Cpu) {
    let (this, pos) = ((*c).x[0], (*c).x[1]);
    let near = (*c).s(0);
    if !can_act(this) || r32(this + 0x3dc) == 0xb {
        return;
    }
    if r32(this + 0x3dc) == 6 && rf32(this + 0x5f8) == rf32(pos) && rf32(this + 0x5fc) == rf32(pos + 4) {
        return;
    }
    let info = weapon_info(c, r32(weapon_slot(this)));
    if r8(info + 0x64) & 0x80 == 0 {
        call(c, CLEAR_POINT_GUN, &[this]);
    }
    if r32(this + 0x3dc) != 6 {
        store_state(this);
        if r32(this + 0x3dc) == 0xb {
            clear_follow_path(c, this);
        }
    }
    w32f(this + 0x61c, near);
    w32(this + 0x3dc, 6);
    for i in 0..4 {
        w32(this + 0x5f8 + i * 4, r32(pos + i * 4));
    }
}

/// void CPed::SetSeek(CEntity *, float)
#[no_mangle]
pub unsafe extern "C" fn G_42eb3c(c: *mut Cpu) {
    let (this, target) = ((*c).x[0], (*c).x[1]);
    let near = (*c).s(0);
    if !can_act(this) {
        return;
    }
    let state = r32(this + 0x3dc);
    if state == 7 {
        if target == 0 || r64(this + 0x608) == target {
            return;
        }
    } else {
        if target == 0 || state == 0xb {
            return;
        }
        store_state(this);
        if r32(this + 0x3dc) == 0xb {
            clear_follow_path(c, this);
        }
    }
    w32f(this + 0x61c, near);
    w64(this + 0x608, target);
    w32(this + 0x3dc, 7);
    call(c, REGISTER_REFERENCE, &[target, this + 0x608]);
    w32(this + 0x3e4, 1);
}
