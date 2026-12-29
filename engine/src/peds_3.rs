//! More CPed functions (events, death, phone, weapon models, routes, cars), rewritten from libGame.so 2.4.379
//! (behaviour unchanged). See ped.rs for the CPed layout.

use crate::cpu::Cpu;
use crate::guest::{call, call_ptr, fma};
use crate::mem::*;

const GOT_TIME_MS: u64 = 0x7f9208;
const GOT_CAMERA: u64 = 0x7f9190;
const GOT_PHONE: u64 = 0x7f9210;
const GOT_PATHS: u64 = 0x7f9338;
const GOT_EVENTS: u64 = 0x7f9320; // 0x30 bytes each
const GOT_MODEL_COUNT: u64 = 0x7f8fa0;
const GOT_MODELS: u64 = 0x7f8fb0;
const GOT_FRENZY_WEAPON: u64 = 0x7faf60;
const GOT_STAGGER_CB: u64 = 0x7fb628;
const GOT_SHUFFLE_CB: u64 = 0x7fb650;
const GOT_ANSWER_CB: u64 = 0x7fb660;
const GOT_DOOR_POINTS: u64 = 0x7fb698;
const GOT_ATTACK_CB: u64 = 0x7fb748;
const DEFAULT_VECTOR: u64 = 0x235bc0;
const DOOR_JUMPS: u64 = 0x23c37e;

const ATAN2F: u64 = 0x7c9280;
const LIMIT_ANGLE: u64 = 0x7cbf70;
const ANGLE_BETWEEN: u64 = 0x7ce520;
const CLOSEST_EVENT: u64 = 0x7cd0a0;
const REGISTER_EVENT: u64 = 0x7ccff0;
const CLEAR_EVENT: u64 = 0x7cbaa0;
const GET_PED: u64 = 0x7cba90;
const GET_VEHICLE: u64 = 0x7cf360;
const GET_OBJECT: u64 = 0x7cf370;
const REGISTER_REFERENCE: u64 = 0x7ca0d0;
const CLEAN_UP_REFERENCE: u64 = 0x7ca1c0;
const CROSSES_ROAD: u64 = 0x7d2c80;
const GET_ASSOCIATION: u64 = 0x7ca4c0;
const ADD_ANIMATION: u64 = 0x7c9b70;
const BLEND_ANIMATION: u64 = 0x7c9b80;
const SET_FINISH_CALLBACK: u64 = 0x7c9830;
const SET_DELETE_CALLBACK: u64 = 0x7c9820;
const FIND_PLAYER_PED: u64 = 0x7c9de0;
const WEAPON_INFO: u64 = 0x7c9e00;
const REMOVE_WEAPON_MODEL: u64 = 0x7d2310;
const SET_CURRENT_WEAPON: u64 = 0x7d2320;
const REMOVE_WEAPON_ANIMS: u64 = 0x7c9eb0;
const DEAD_WEAPON_PICKUPS: u64 = 0x7d2f60;
const DEAD_MONEY: u64 = 0x7d2f20;
const DOOR_POSITION: u64 = 0x7d4a80;
const ADD_REF: u64 = 0x7ccc50;
const PLAYER_INFO: u64 = 0x7d2590;
const FRENZY_ON: u64 = 0x7d23f0;
const CLEAR_WEAPON_MODE: u64 = 0x7cc670;
const CLEAR_CROSSHAIR: u64 = 0x7d2360;
const CLEAR_POINT_GUN: u64 = 0x7d2370;
const CLEAR_ATTACK: u64 = 0x7d49c0;
const SET_PED_STATE: u64 = 0x7d3520;
const SET_FOLLOW_ROUTE: u64 = 0x7d4d40;
const ROUTE_START: u64 = 0x7d4d50;
const ROUTE_OF_POINT: u64 = 0x7d4d60;
const POINT_POSITION: u64 = 0x7d4d70;
const SET_OBJECTIVE_ENTITY: u64 = 0x7ce8c0;
const REMOVE_PASSENGER: u64 = 0x7d2490;
const SET_IN_CAR_CB: u64 = 0x7d4bb0;
const HOLD_POSITION: u64 = 0x7d4b90;
const STOP_NON_PARTIAL: u64 = 0x7d4550;
const IS_PLAYER: u64 = 0x7cabf0;
const TOUCH_INSTANCE: u64 = 0x7d2da0;
const TOUCH_STOP: u64 = 0x7d5210;
const IS_IN_CONTROL: u64 = 0x7cd860;
const SET_STORED_STATE: u64 = 0x7d4560;
const CLEAR_FOLLOW_PATH: u64 = 0x7cd8f0;
const ANIM_TREE: u64 = 0x7ca100;
const BONE_INDEX: u64 = 0x7ca110;
const MATRIX_ARRAY: u64 = 0x7d4000;
const TRANSFORM_POINTS: u64 = 0x7ccea0;

const PI: f32 = f32::from_bits(0x4049_0fdb);
const TWO_PI: f32 = f32::from_bits(0x40c9_0fdb);
const HALF_PI: f32 = f32::from_bits(0x3fc9_0fdb);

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

/// Call a function that returns a structure through x8.
unsafe fn call_into(c: *mut Cpu, va: u64, args: &[u64], out: u64) {
    let saved = (*c).x[8];
    (*c).x[8] = out;
    call(c, va, args);
    (*c).x[8] = saved;
}

unsafe fn weapon_kind(p: u64) -> u32 {
    r32(p.wrapping_add((ri8(p + 0x7cc) as i64 * 0x1c) as u64) + 0x6a8)
}

unsafe fn weapon_info(c: *mut Cpu, kind: u32) -> u64 {
    call(c, WEAPON_INFO, &[kind as u64]).0
}

unsafe fn association(c: *mut Cpu, p: u64, id: u32) -> u64 {
    call(c, GET_ASSOCIATION, &[r64(p + 0x70), id as u64]).0
}

unsafe fn blend(c: *mut Cpu, p: u64, group: u32, id: u32, speed: f32) -> u64 {
    call_f(c, BLEND_ANIMATION, &[r64(p + 0x70), group as u64, id as u64], &[speed]).0
}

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

/// CPed::SetStoredState, inlined in the callers: does nothing above state 0x26.
unsafe fn store_state(p: u64) {
    let state = r32(p + 0x3dc);
    if r32(p + 0x3e0) != 0 || state as i32 > 0x26 {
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
                moving = 2;
                w32(p + 0x3e4, 2);
            }
        }
    }
    w32(p + 0x3e0, state);
    if moving as i32 >= ri32(p + 0x3ec) {
        w32(p + 0x3ec, moving);
    }
}

unsafe fn model_info(id: u32) -> u64 {
    if (id as i32) >= 0 && ri32(got(GOT_MODEL_COUNT)) > id as i32 {
        r64(r64(got(GOT_MODELS)) + id as u64 * 8)
    } else {
        0
    }
}

/// bool CPed::CheckForExplosions(CVector2D &)
#[no_mangle]
pub unsafe extern "C" fn G_41c03c(c: *mut Cpu) {
    let (this, out) = ((*c).x[0], (*c).x[1]);
    let mut position = [r64(this + 0x40), r64(this + 0x48)];
    let mut found = 0u32;
    let found_at = &mut found as *mut u32 as u64;
    let event = |i: u32| got(GOT_EVENTS).wrapping_add((i as i32 as i64 * 0x30) as u64);
    if call(c, CLOSEST_EVENT, &[0xd, position.as_mut_ptr() as u64, found_at]).0 & 1 != 0 {
        let e = event(core::ptr::read_volatile(&found));
        w64(out, r64(e + 0x18));
        let (kind, handle) = (r32(e + 4), r32(e + 8) as u64);
        let pool = match kind {
            1 => GET_PED,
            2 => GET_VEHICLE,
            3 => GET_OBJECT,
            _ => 0,
        };
        let source = if pool != 0 { call(c, pool, &[handle]).0 } else { 0 };
        let flags = if source != 0 {
            w64(this + 0x2c8, source);
            call(c, REGISTER_REFERENCE, &[source, this + 0x2c8]);
            r64(this + 0x1c0) | 0x200_0000
        } else {
            r64(this + 0x1c0) & !0x200_0000
        };
        let index = core::ptr::read_volatile(&found) as u64;
        w64(this + 0x1c0, flags);
        call(c, CLEAR_EVENT, &[index]);
        (*c).x[0] = 1;
        return;
    }
    position = [r64(this + 0x40), r64(this + 0x48)];
    let any = call(c, CLOSEST_EVENT, &[7, position.as_mut_ptr() as u64, found_at]).0 & 1;
    if any != 0 {
        let index = core::ptr::read_volatile(&found);
        w64(out, r64(event(index) + 0x18));
        call(c, CLEAR_EVENT, &[index as u64]);
    }
    w64(this + 0x1c0, r64(this + 0x1c0) & !0x200_0000);
    (*c).x[0] = any;
}

/// bool CPed::WillChat(CPed *)
#[no_mangle]
pub unsafe extern "C" fn G_41de68(c: *mut Cpu) {
    let (this, other) = ((*c).x[0], (*c).x[1]);
    let (from, to) = (r64(this + 0x578), r64(this + 0x580));
    if from != 0 && to != 0 && from != to && call(c, CROSSES_ROAD, &[r64(got(GOT_PATHS)), from, to]).0 & 1 != 0 {
        (*c).x[0] = 0;
        return;
    }
    (*c).x[0] = will_chat(this, other) as u64;
}

unsafe fn will_chat(this: u64, other: u64) -> bool {
    if this == other || r8(this + 0x185) == 1 {
        return false;
    }
    let model = (r16(other + 0x7c) as u32).wrapping_sub(0x2f);
    if model < 0xf && 0x7001u32 >> model & 1 != 0 {
        return false;
    }
    let (mine, theirs) = (r32(this + 0x650), r32(other + 0x650));
    mine == theirs
        || (mine != 0x12 && theirs != 6 && theirs != 0 && mine.wrapping_sub(0x10) < 0xffff_fff7 && theirs.wrapping_sub(0x10) < 0xffff_fff7)
}

/// Turn towards what is being looked at; returns how far off the heading still was.
unsafe fn turn_towards(c: *mut Cpu, this: u64) -> f32 {
    let target = r64(this + 0x800);
    let angle = if target != 0 {
        let y = rf32(this + 0x40) - rf32(target + 0x40);
        let x = rf32(target + 0x44) - rf32(this + 0x44);
        let a = call_f(c, ATAN2F, &[], &[y, x]).1;
        w32f(this + 0x808, a);
        a
    } else {
        rf32(this + 0x808)
    };
    let mut angle = call_f(c, LIMIT_ANGLE, &[], &[angle]).1;
    let mut heading = rf32(this + 0x5c8);
    if heading + PI < angle {
        angle += -TWO_PI;
    } else if heading + -PI > angle {
        angle += TWO_PI;
    }
    let off = heading - angle;
    w32f(this + 0x5cc, angle);
    let size = if off < 0.0 { -off } else { off };
    if size > f32::from_bits(0x3d4c_cccd) {
        heading += off / -5.0;
    }
    w32f(this + 0x5c8, heading);
    w32f(this + 0x808, angle);
    size
}

/// bool CPed::TurnBody
#[no_mangle]
pub unsafe extern "C" fn G_425330(c: *mut Cpu) {
    let this = (*c).x[0];
    let size = turn_towards(c, this);
    (*c).x[0] = !(size > f32::from_bits(0x3d4c_cccd)) as u64;
}

/// void CPed::Look
#[no_mangle]
pub unsafe extern "C" fn G_4290b8(c: *mut Cpu) {
    let this = (*c).x[0];
    turn_towards(c, this);
}

/// void CPed::SetDead
#[no_mangle]
pub unsafe extern "C" fn G_425f84(c: *mut Cpu) {
    let this = (*c).x[0];
    if association(c, this, 0x98) == 0 {
        w64(this + 0x58, r64(this + 0x58) & !0x200);
    }
    let state = r32(this + 0x3dc);
    w32(this + 0x5a0, 0);
    if state == 0xb {
        clear_follow_path(c, this);
    } else if state == 0x32 {
        w64(this + 0x58, r64(this + 0x58) & !0x8_0000);
    }
    w64(this + 0x378, 0);
    w64(this + 0x690, 0);
    w32(this + 0x3dc, 0x37);
    if call(c, FIND_PLAYER_PED, &[]).0 == this || r16(this + 0x1d0) & 1 != 0 {
        let info = weapon_info(c, weapon_kind(this));
        call(c, REMOVE_WEAPON_MODEL, &[this, r32(info + 0x58) as u64]);
    }
    call(c, REGISTER_EVENT, &[5, 1, this, 0, 0xfa]);
    if call(c, FIND_PLAYER_PED, &[]).0 != this {
        call_f(c, REMOVE_WEAPON_ANIMS, &[this, 0], &[-1000.0]);
        if r16(this + 0x1d0) & 1 == 0 {
            call(c, DEAD_WEAPON_PICKUPS, &[this]);
        }
        call(c, DEAD_MONEY, &[this]);
    }
    let time = now();
    w8(this + 0x7cc, 0);
    w8(this + 0x845, 0);
    w32(this + 0x838, time);
    w64(this + 0x1c0, r64(this + 0x1c0) & !0x40_0000_0000);
    w32(this + 0x1c8, r32(this + 0x1c8) & !4);
    call(c, REGISTER_EVENT, &[6, 1, this, 0, 1000]);
}

/// void CPed::Idle
#[no_mangle]
pub unsafe extern "C" fn G_428f3c(c: *mut Cpu) {
    let this = (*c).x[0];
    let upper = r16(this + 0x1cc);
    if upper & 0x1000 != 0 {
        let turned = rf32(this + 0x5c8) + PI;
        w16(this + 0x1cc, upper & !0x1000);
        w32f(this + 0x5c8, turned);
        w32f(this + 0x5cc, turned);
    }
    let vehicle = r64(this + 0x610);
    if vehicle != 0 && r8(vehicle + 0x293) != 0 {
        let doors = r8(vehicle + 0x293);
        let door = r16(this + 0x5d4) as u64;
        let mask = if door <= 0x10 {
            match 0x428fdc + r8(G + DOOR_JUMPS + door) as u64 * 4 {
                0x428fdc => 4,
                0x428fec => 8,
                0x428ffc => 1,
                0x429064 => 2,
                _ => 0,
            }
        } else {
            0
        };
        if doors & mask != 0 && r32(this + 0x270) != 8 {
            let mut at = [0u32; 4];
            call_into(c, DOOR_POSITION, &[vehicle, door, this], at.as_mut_ptr() as u64);
            let at = core::ptr::read_volatile(&at).map(f32::from_bits);
            let dy = rf32(this + 0x44) - at[1];
            let dx = rf32(this + 0x40) - at[0];
            let dz = rf32(this + 0x48) - at[2];
            if fma(dz, dz, fma(dx, dx, dy * dy)) < 0.25 {
                w32(this + 0x3e4, 2);
                return;
            }
        }
    }
    if r32(this + 0x3e4) != 1 && r32(this + 0x650) != 0 {
        w32(this + 0x3e4, 1);
    }
    w64(this + 0x5c0, 0);
}

/// Let go of the phone (also the tail of AnswerMobile).
unsafe fn put_phone_away(c: *mut Cpu, this: u64) {
    call(c, REMOVE_WEAPON_MODEL, &[this, 0x102]);
    let info = weapon_info(c, r32(this + 0x7c0));
    call(c, SET_CURRENT_WEAPON, &[this, r32(info + 0x60) as u64]);
    w32(this + 0x7c0, 0x2d);
}

/// Hang a weapon model on the ped.
unsafe fn hold_model(c: *mut Cpu, this: u64, model: u64) {
    let object = call_ptr(c, r64(r64(model) + 0x20), &[model]).0;
    w64(this + 0x368, object);
    call(c, ADD_REF, &[model]);
}

/// The second model of weapon 0x122 in the player's hands.
unsafe fn second_model(c: *mut Cpu, this: u64, id: u32) {
    if id == 0x122 && r32(this + 0x650) == 0 {
        let model = if ri32(got(GOT_MODEL_COUNT)) >= 0x127 { r64(r64(got(GOT_MODELS)) + 0x930) } else { 0 };
        let object = call_ptr(c, r64(r64(model) + 0x20), &[model]).0;
        w64(this + 0xd68, object);
    }
}

/// void CPed::AnswerMobile
#[no_mangle]
pub unsafe extern "C" fn G_429c14(c: *mut Cpu) {
    let this = (*c).x[0];
    if !can_act(this) {
        return;
    }
    let take = association(c, this, 0xa0);
    let put = association(c, this, 0xa1);
    let talk = association(c, this, 0xa2);
    if take == 0 && talk == 0 && put == 0 {
        blend(c, this, 0, 0xa2, 4.0);
    } else if take != 0 {
        if rf32(take + 0x3c) >= f32::from_bits(0x3eb3_3333) && r64(this + 0x368) == 0 {
            let model = if ri32(got(GOT_MODEL_COUNT)) >= 0x103 { r64(r64(got(GOT_MODELS)) + 0x810) } else { 0 };
            hold_model(c, this, model);
            w32(this + 0x80c, 0x102);
        }
    } else if put != 0 {
        let at = rf32(put + 0x3c);
        if at >= 0.5 && at - rf32(put + 0x14) < 0.5 {
            put_phone_away(c, this);
        }
    }
}

/// void CPed::ReplaceWeaponWhenExitingVehicle
#[no_mangle]
pub unsafe extern "C" fn G_42bce4(c: *mut Cpu) {
    let this = (*c).x[0];
    let skip = r32(this + 0x650) == 0 && r32(weapon_info(c, weapon_kind(this)) + 0x60) == 5;
    if !skip {
        let id = r32(weapon_info(c, weapon_kind(this)) + 0x58);
        if id != u32::MAX {
            let model = model_info(id);
            if r64(this + 0x368) != 0 {
                call(c, REMOVE_WEAPON_MODEL, &[this, 0xffff_ffff]);
            }
            hold_model(c, this, model);
            w32(this + 0x80c, id);
            second_model(c, this, id);
        }
    }
    let kind = r32(this + 0x7c0);
    if kind != 0x2d {
        let info = weapon_info(c, kind);
        call(c, SET_CURRENT_WEAPON, &[this, r32(info + 0x60) as u64]);
        w32(this + 0x7c0, 0x2d);
    }
}

/// void CPed::AddWeaponModel(int)
#[no_mangle]
pub unsafe extern "C" fn G_42cc10(c: *mut Cpu) {
    let (this, id) = ((*c).x[0], (*c).w(1));
    if id == u32::MAX {
        return;
    }
    let model = model_info(id);
    if r64(this + 0x368) != 0 {
        call(c, REMOVE_WEAPON_MODEL, &[this, 0xffff_ffff]);
    }
    hold_model(c, this, model);
    w32(this + 0x80c, id);
    second_model(c, this, id);
}

/// void CPed::RemoveWeaponWhenEnteringVehicle
#[no_mangle]
pub unsafe extern "C" fn G_42cb10(c: *mut Cpu) {
    let this = (*c).x[0];
    let mut drive_by = false;
    if r32(this + 0x650) == 0 && r32(this + 0x734) != 0 && ri32(this + 0x740) >= 1 {
        let info = call(c, PLAYER_INFO, &[this]).0;
        drive_by = r8(info + 0x193) != 0;
    }
    if r32(this + 0x7c0) == 0x2d {
        w32(this + 0x7c0, weapon_kind(this));
    }
    if drive_by && (call(c, FRENZY_ON, &[]).0 & 1 == 0 || r32(got(GOT_FRENZY_WEAPON)) == 0x2a) {
        let info = weapon_info(c, r32(this + 0x734));
        call(c, SET_CURRENT_WEAPON, &[this, r32(info + 0x60) as u64]);
        return;
    }
    let info = weapon_info(c, weapon_kind(this));
    call(c, REMOVE_WEAPON_MODEL, &[this, r32(info + 0x58) as u64]);
    let info = weapon_info(c, 0);
    call(c, SET_CURRENT_WEAPON, &[this, r32(info + 0x60) as u64]);
}

/// void CPed::SetStagger(AnimationId)
#[no_mangle]
pub unsafe extern "C" fn G_431048(c: *mut Cpu) {
    let (this, anim) = ((*c).x[0], (*c).w(1));
    let state = r32(this + 0x3dc);
    if state <= 0x3e && 0x4dc0_0000_0000_0000u64 >> state & 1 != 0 {
        return;
    }
    store_state(this);
    if r32(this + 0x3dc) == 0xb {
        clear_follow_path(c, this);
    }
    w32(this + 0x3dc, 0x2c);
    let a = call(c, ADD_ANIMATION, &[r64(this + 0x70), 0, anim as u64]).0;
    if a != 0 {
        w32(a + 0x18, 0);
        w32(a + 0x38, 8.0f32.to_bits());
        call(c, SET_FINISH_CALLBACK, &[a, got(GOT_STAGGER_CB), this]);
    }
}

/// void CPed::SetAnswerMobile
#[no_mangle]
pub unsafe extern "C" fn G_4322a0(c: *mut Cpu) {
    let this = (*c).x[0];
    let phone = r64(got(GOT_PHONE));
    if phone != 0 && r32(phone) == 1 {
        w32(phone + 0x5c4, 1);
    }
    let state = r32(this + 0x3dc);
    if state <= 0x37 && 0x00c0_0010_0000_0000u64 >> state & 1 != 0 {
        return;
    }
    call(c, CLEAR_WEAPON_MODE, &[got(GOT_CAMERA)]);
    call(c, CLEAR_CROSSHAIR, &[got(GOT_CAMERA)]);
    call(c, CLEAR_POINT_GUN, &[this]);
    let state = r32(this + 0x3dc);
    w64(this + 0x7d0, 0);
    w8(this + 0x2d4, 0xff);
    if state == 0xb {
        clear_follow_path(c, this);
    }
    let kind = weapon_kind(this);
    w32(this + 0x3dc, 0x24);
    call_f(c, REMOVE_WEAPON_ANIMS, &[this, kind as u64], &[-4.0]);
    let a = blend(c, this, 0, 0xa0, 4.0);
    if a != 0 {
        call(c, SET_FINISH_CALLBACK, &[a, got(GOT_ANSWER_CB), this]);
    } else if r32(this + 0x3dc) == 0x24 {
        blend(c, this, 0, 0xa2, 4.0);
    }
    let kept = r32(this + 0x7c0);
    w32(this + 0x818, 0x7fff_ffff);
    if kept == 0x2d {
        w32(this + 0x7c0, weapon_kind(this));
    }
    call(c, REMOVE_WEAPON_MODEL, &[this, 0xffff_ffff]);
}

/// void CPed::SetSeekCar(CVehicle *, unsigned door)
#[no_mangle]
pub unsafe extern "C" fn G_43253c(c: *mut Cpu) {
    let (this, vehicle, door) = ((*c).x[0], (*c).x[1], (*c).w(2));
    let state = r32(this + 0x3dc);
    if state <= 0x3e && 0x4dc4_0000_0100_0000u64 >> state & 1 != 0 {
        return;
    }
    store_state(this);
    for at in [0x608u64, 0x280, 0x610] {
        w64(this + at, vehicle);
        call(c, REGISTER_REFERENCE, &[vehicle, this + at]);
    }
    call(c, REGISTER_REFERENCE, &[r64(this + 0x608), this + 0x608]);
    let state = r32(this + 0x3dc);
    w16(this + 0x5d4, door as u16);
    w32(this + 0x61c, 0.5f32.to_bits());
    if state == 0xb {
        clear_follow_path(c, this);
    }
    w32(this + 0x3dc, 0x18);
}

/// void CPed::SetSolicit(unsigned time)
#[no_mangle]
pub unsafe extern "C" fn G_432e28(c: *mut Cpu) {
    let (this, time) = ((*c).x[0], (*c).w(1));
    if r32(this + 0x3dc) == 0x1c || !can_act(this) {
        return;
    }
    let car = r64(this + 0x280);
    if car == 0 || r8(this + 0x1d8) == 2 || r8(car + 0x291) != 0 {
        return;
    }
    let time_now = now();
    if time_now >= r32(this + 0x82c) {
        return;
    }
    let mut side = if r16(this + 0x5d4) == 0xf { -HALF_PI } else { HALF_PI };
    let (x, y) = (rf32(car + 0x20), rf32(car + 0x24));
    if x != 0.0 || y != 0.0 {
        side = call_f(c, ATAN2F, &[], &[-x, y]).1 + side;
    }
    let off = side - rf32(this + 0x5c8);
    w32f(this + 0x5cc, side);
    let size = if off < 0.0 { -off } else { off };
    if !(size < HALF_PI) {
        return;
    }
    w32(this + 0x81c, time_now.wrapping_add(time));
    if r8(car + 0x2ce) & 3 == 0 {
        let a = blend(c, this, 0, 0x7d, 4.0);
        w64(this + 0x378, a);
    }
    call(c, SET_PED_STATE, &[this, 0x1c]);
}

/// void CPed::SetObjective(eObjective, short route, short type)
#[no_mangle]
pub unsafe extern "C" fn G_436910(c: *mut Cpu) {
    let (this, objective, route, kind) = ((*c).x[0], (*c).w(1), (*c).w(2), (*c).w(3));
    if r32(this + 0x3dc) & !1 == 0x36 {
        return;
    }
    let stored = r32(this + 0x274);
    if stored == objective && stored != 0 {
        return;
    }
    if objective == 0x1e && r32(this + 0x270) == 0x1e && r16(this + 0x5b4) == route as u16 && r16(this + 0x5ba) == kind as u16 {
        return;
    }
    call(c, CLEAR_POINT_GUN, &[this]);
    let flags = r64(this + 0x1c0);
    w32(this + 0x82c, 0);
    let current = r32(this + 0x270);
    w64(this + 0x1c0, flags & !0x4000_0000);
    if current <= 0x26 && 0x40_2007_0000u64 >> current & 1 != 0 {
        w32(this + 0x274, objective);
    } else {
        if current != objective
            && r32(this + 0x274) != current
            && !(current <= 0x35 && 0x0022_3980_0300_ff08u64 >> current & 1 != 0)
        {
            w32(this + 0x274, current);
        }
        w32(this + 0x270, objective);
    }
    if objective == 0x1e {
        call(c, SET_FOLLOW_ROUTE, &[this, route as u64, kind as u64]);
    }
}

/// The point to go to when the next one is not on the route: the route's type says how it ends.
unsafe fn route_end(p: u64, kind: i32, next: u32) -> u32 {
    match kind {
        3 => {
            let index = (r16(p + 0x5b6) as u32 + r16(p + 0x5bc) as u32).wrapping_sub(1);
            w16(p + 0x5b8, 0xffff);
            index
        }
        2 => {
            let step = r16(p + 0x5bc) as u32;
            let index = (r16(p + 0x5b6) as u32).wrapping_sub(step).wrapping_add(r16(p + 0x5b8) as u32);
            w16(p + 0x5bc, step.wrapping_neg() as u16);
            index
        }
        1 => 0xffff,
        _ => next,
    }
}

/// void CPed::SetFollowRoute(short route, short type)
#[no_mangle]
pub unsafe extern "C" fn G_436a40(c: *mut Cpu) {
    let (this, route, kind) = ((*c).x[0], (*c).w(1), (*c).w(2));
    w16(this + 0x5b4, route as u16);
    let start = call(c, ROUTE_START, &[route as u64]).0 as u32;
    let next = start.wrapping_add(1);
    w16(this + 0x5b8, 0);
    w16(this + 0x5ba, kind as u16);
    w16(this + 0x5b6, start as u16);
    w16(this + 0x5bc, 1);
    w32(this + 0x270, 0x1e);
    let on_route = next & 0xffff <= 0xc8 && r16(this + 0x5b4) == call(c, ROUTE_OF_POINT, &[next as u64]).0 as u16;
    let index = if on_route {
        next
    } else {
        let kind = r16(this + 0x5ba);
        route_end(this, if kind == 3 { 3 } else { kind as i16 as i32 }, next)
    };
    let mut at = [0u64; 2];
    call_into(c, POINT_POSITION, &[index as u64], at.as_mut_ptr() as u64);
    let at = core::ptr::read_volatile(&at);
    w64(this + 0x288, at[0]);
    w64(this + 0x290, at[1]);
}

/// int CPed::GetNextPointOnRoute
#[no_mangle]
pub unsafe extern "C" fn G_43aaa8(c: *mut Cpu) {
    let this = (*c).x[0];
    let next = r16(this + 0x5b8) as u32 + r16(this + 0x5b6) as u32 + r16(this + 0x5bc) as u32;
    let on_route = next & 0xffff <= 0xc8 && r16(this + 0x5b4) == call(c, ROUTE_OF_POINT, &[next as u64]).0 as u16;
    let index = if on_route { next } else { route_end(this, ri16(this + 0x5ba) as i32, next) };
    (*c).x[0] = index as u64;
}

/// bool CPed::CanSeeEntity(CEntity *, float fov)
#[no_mangle]
pub unsafe extern "C" fn G_43e404(c: *mut Cpu) {
    let (this, other) = ((*c).x[0], (*c).x[1]);
    let fov = (*c).s(0);
    let points = [rf32(other + 0x40), rf32(other + 0x44), rf32(this + 0x40), rf32(this + 0x44)];
    let degrees = call_f(c, ANGLE_BETWEEN, &[], &points).1;
    let mut angle = degrees * PI / 180.0;
    if !(angle <= TWO_PI) {
        angle += -TWO_PI;
    } else if angle < 0.0 {
        angle += TWO_PI;
    }
    let h = rf32(this + 0x5c8);
    let raised = if h < 0.0 { h + TWO_PI } else { h };
    let heading = if h > TWO_PI { h + -TWO_PI } else { raised };
    let off = angle - heading;
    let size = if off < 0.0 { -off } else { off };
    (*c).x[0] = (size < fov || size > TWO_PI - fov) as u64;
}

/// void CPed::InformMyGangOfAttack(CEntity *)
#[no_mangle]
pub unsafe extern "C" fn G_43eee0(c: *mut Cpu) {
    let (this, mut attacker) = ((*c).x[0], (*c).x[1]);
    if r32(this + 0x270) & !1 == 8 {
        return;
    }
    let kind = r32(attacker + 0x58) >> 1 & 7;
    if kind == 2 {
        attacker = r64(attacker + 0x248);
        if attacker == 0 {
            return;
        }
    } else if kind != 3 {
        return;
    }
    if r32(attacker + 0x650) == 6 || r16(this + 0x898) == 0 {
        return;
    }
    let mut i = 0u64;
    loop {
        let slot = this + 0x848 + i * 8;
        let member = r64(slot);
        if member != this && r64(member + 0x2a0) == this {
            let stats = r64(member + 0x658);
            if ri8(stats + 0x24) < ri8(stats + 0x25) {
                call(c, SET_OBJECTIVE_ENTITY, &[member, 8, attacker]);
                let member = r64(slot);
                let time = now();
                if time > r32(member + 0x82c) {
                    w32(member + 0x82c, time.wrapping_add(30000));
                }
            }
        }
        i += 1;
        if i >= r16(this + 0x898) as u64 {
            break;
        }
    }
}

/// void CPed::PedShuffle: move over to the driver's seat.
#[no_mangle]
pub unsafe extern "C" fn G_440bac(c: *mut Cpu) {
    let this = (*c).x[0];
    let vehicle = r64(this + 0x610);
    if r64(vehicle + 0x250) != this {
        return;
    }
    let driver = r64(vehicle + 0x248);
    if driver != 0 && r32(driver + 0x270) != 0x10 {
        return;
    }
    let anim = if r32(vehicle + 0x2cd) & 0x800 != 0 { 0x60 } else { 0x5f };
    let a = call(c, ADD_ANIMATION, &[r64(this + 0x70), 0, anim]).0;
    let vehicle = r64(this + 0x610);
    w64(this + 0x378, a);
    w32(this + 0x270, 0x12);
    call(c, REMOVE_PASSENGER, &[vehicle, this]);
    let a = r64(this + 0x378);
    w8(this + 0x618, 0);
    if a != 0 {
        call(c, SET_FINISH_CALLBACK, &[a, got(GOT_SHUFFLE_CB), this]);
    } else {
        call(c, SET_IN_CAR_CB, &[0, this]);
    }
}

/// void CPed::Duck
#[no_mangle]
pub unsafe extern "C" fn G_447f98(c: *mut Cpu) {
    let this = (*c).x[0];
    let until = r32(this + 0x830);
    if until != u32::MAX && now() > until {
        let mut a = association(c, this, 0x99);
        if a == 0 {
            a = association(c, this, 0x9a);
        }
        if a == 0 {
            a = association(c, this, 0x9b);
        }
        if a != 0 {
            let flags = r16(a + 0x10);
            w32(a + 0x38, (-4.0f32).to_bits());
            w16(a + 0x10, flags | 4);
        }
    } else {
        if !r64(this + 0x1c0) & 0x18_0000_0000 != 0 {
            return;
        }
        let info = weapon_info(c, weapon_kind(this));
        if association(c, this, 0x9b) != 0 {
            return;
        }
        let mut flags = r32(info + 0x64);
        if flags & 0x2_0000 != 0 {
            if association(c, this, 0xca) != 0 {
                return;
            }
            flags = r32(info + 0x64);
        }
        if flags & 0x8000 != 0 && association(c, this, 0xcc) != 0 {
            return;
        }
    }
    w64(this + 0x1c0, r64(this + 0x1c0) & !0x10_0000_0000);
}

/// bool CPed::IsRoomToBeCarJacked
#[no_mangle]
pub unsafe extern "C" fn G_4482a0(c: *mut Cpu) {
    let this = (*c).x[0];
    let vehicle = r64(this + 0x610);
    if vehicle == 0 {
        (*c).x[0] = 0;
        return;
    }
    let points = r64(got(GOT_DOOR_POINTS));
    let offset = if r32(vehicle + 0x3a8) == 5 {
        0x70
    } else if r8(vehicle + 0x2ce) & 8 != 0 || r32(this + 0x650) == 6 {
        0x40
    } else {
        0x50
    };
    let at = [r64(points + offset), (r32(points + offset + 0xc) as u64) << 32];
    let room = call_ptr(c, r64(r64(vehicle) + 0x130), &[vehicle, 0xf, at.as_ptr() as u64]).0;
    (*c).x[0] = room & 1;
}

/// void CPed::AddInCarAnims(CVehicle *, bool driver)
#[no_mangle]
pub unsafe extern "C" fn G_448384(c: *mut Cpu) {
    let (this, vehicle, driver) = ((*c).x[0], (*c).x[1], (*c).w(2) & 1 != 0);
    call(c, HOLD_POSITION, &[this]);
    let kind = r32(vehicle + 0x3a8);
    let (group, anim) = if kind == 1 {
        (0, if r8(r64(vehicle + 0x188) + 0xce) & 0x80 != 0 { 0x61 } else { 0x6e })
    } else if kind == 5 {
        (r32(vehicle + 0x488), if driver { 0xb7 } else { 0xc8 })
    } else {
        let low = r8(vehicle + 0x2ce) & 8 != 0;
        (0, match (driver, low) {
            (true, true) => 0x62,
            (true, false) => 0x61,
            (false, true) => 0x64,
            (false, false) => 0x63,
        })
    };
    let a = blend(c, this, group, anim, 100.0);
    w64(this + 0x378, a);
    call(c, STOP_NON_PARTIAL, &[this]);
}

/// void CPed::ClearAttackByRemovingAnim
#[no_mangle]
pub unsafe extern "C" fn G_44e9b4(c: *mut Cpu) {
    let this = (*c).x[0];
    if r32(this + 0x3dc) != 0x10 {
        return;
    }
    if call(c, IS_PLAYER, &[this]).0 & 1 != 0 {
        let kind = weapon_kind(this);
        if kind <= 0x21 && 0x2_8000_0800u64 >> kind & 1 != 0 {
            let touch = call(c, TOUCH_INSTANCE, &[]).0;
            call(c, TOUCH_STOP, &[touch]);
        }
    }
    let info = weapon_info(c, weapon_kind(this));
    let mut a = association(c, this, if r32(info + 0x64) & 0x20_0000 == 0 { 0xc9 } else { 0x39 });
    for (bit, id) in [(0x11, 0xca), (0xe, 0xcd), (0xc, 0xca), (0x12, 0xcd)] {
        if a != 0 {
            break;
        }
        if r32(info + 0x64) >> bit & 1 != 0 {
            a = association(c, this, id);
        }
    }
    if a == 0 {
        call(c, CLEAR_ATTACK, &[this]);
        return;
    }
    let flags = r16(a + 0x10);
    w32(a + 0x38, (-8.0f32).to_bits());
    w16(a + 0x10, flags & !1 | 4);
    call(c, SET_DELETE_CALLBACK, &[a, got(GOT_ATTACK_CB), this]);
}

/// void CPed::SetInvestigateEvent(eEventType, CVector2D, float, unsigned short time, float)
#[no_mangle]
pub unsafe extern "C" fn G_453de0(c: *mut Cpu) {
    let (this, kind, time) = ((*c).x[0], (*c).w(1), (*c).w(2) & 0xffff);
    let (x, y, near, last) = ((*c).s(0), (*c).s(1), (*c).s(2), (*c).s(3));
    if call(c, IS_IN_CONTROL, &[this]).0 & 1 == 0 || r8(this + 0x1d8) == 2 {
        return;
    }
    call(c, SET_STORED_STATE, &[this]);
    let flags = r64(this + 0x1c0);
    let state = r32(this + 0x3dc);
    w64(this + 0x1c0, flags & !0x80_0000);
    if state == 0xb {
        let target = r64(this + 0x448);
        if target != 0 {
            call(c, CLEAN_UP_REFERENCE, &[target, this + 0x448]);
            w64(this + 0x448, 0);
        }
        call(c, CLEAR_FOLLOW_PATH, &[this]);
    }
    w32(this + 0x2c0, kind);
    w32f(this + 0x2b8, x);
    w32f(this + 0x2bc, y);
    w32f(this + 0x61c, near);
    w32(this + 0x3dc, 0x1e);
    w32f(this + 0x2d0, last);
    w32(this + 0x81c, now().wrapping_add(time));
    if kind as i32 > 0x13 {
        w32(this + 0x818, 0);
    } else {
        blend(c, this, 0, 0x9e, 4.0);
    }
}

/// bool CPed::GetPedBoneWorldPosition(CVector &, int bone) const
#[no_mangle]
pub unsafe extern "C" fn G_454a1c(c: *mut Cpu) {
    let (this, out, bone) = ((*c).x[0], (*c).x[1], (*c).w(2));
    let known = bone.wrapping_sub(1) <= 0x10;
    let mut at = [r64(G + DEFAULT_VECTOR), r64(G + DEFAULT_VECTOR + 8)];
    if known {
        let tree = call(c, ANIM_TREE, &[r64(this + 0x70)]).0;
        let node = r64(this + 0x2d8 + bone as u64 * 8);
        let index = call(c, BONE_INDEX, &[tree, r32(node + 0x18) as u64]).0 as u32 as i32 as i64;
        let matrices = call(c, MATRIX_ARRAY, &[tree]).0;
        let p = at.as_mut_ptr() as u64;
        call(c, TRANSFORM_POINTS, &[p, p, 1, matrices.wrapping_add((index << 6) as u64)]);
    }
    let at = core::ptr::read_volatile(&at);
    w64(out, at[0]);
    w64(out + 8, at[1]);
    (*c).x[0] = known as u64;
}
