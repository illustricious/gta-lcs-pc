//! More CPed functions (trains, talking, hit sounds, weapons, looking around), rewritten from libGame.so 2.4.379
//! (behaviour unchanged). See ped.rs for the CPed layout.

use crate::cpu::Cpu;
use crate::guest::{call, fma, fmax, sqrt};
use crate::mem::*;

const GOT_MODEL_COUNT: u64 = 0x7f8fa0;
const GOT_MODELS: u64 = 0x7f8fb0;
const GOT_DMAUDIO: u64 = 0x7f9098;
const GOT_TIME_MS: u64 = 0x7f9208;
const GOT_TALK_TABLE: u64 = 0x7f92d0; // 0x18 bytes per sound, from sound 0x67
const GOT_DEFAULT_COL: u64 = 0x7f9348;
const GOT_TALK_FLAG: u64 = 0x7f9970;
const GOT_GORE: u64 = 0x7f9a90;
const GOT_SCORCHED: u64 = 0x7fa2e8;
const GOT_PED_STATS: u64 = 0x7fb5d8;
const GOT_IN_CAR_POINTS: u64 = 0x7fb698;
const GOT_EXIT_TRAIN_CB: u64 = 0x7fb6a8;
const GOT_ENTER_TRAIN_CB: u64 = 0x7fb6f0;
const GOT_ATTACK_CB: u64 = 0x7fb748;
const DEFAULT_VECTOR: u64 = 0x235bc0;
const PARTICLE_DIR: u64 = 0x234d90;
const BUMP_JUMPS: u64 = 0x23c8fd;
const HIT_SOUNDS: u64 = 0x23cbde; // u16[10] per weapon fire type

const ACTIVATE_DIRECTIONAL: u64 = 0x7cfb00;
const SET_AMBIENT: u64 = 0x7cfb10;
const LIGHTS_AFFECTING: u64 = 0x7cfb40;
const SET_AMBIENT_DIRECTIONAL: u64 = 0x7cfb50;
const SCORCHED_LIGHTS: u64 = 0x7cfae0;
const FIND_PLAYER_PED: u64 = 0x7c9de0;
const HAS_UBER_PICKUP: u64 = 0x7d2f30;
const PICKUP_COORS: u64 = 0x7d2f40;
const DROP_UBER_PICKUP: u64 = 0x7d2f50;
const IS_FULLY_OPEN: u64 = 0x7cc630;
const NEAREST_TRAIN_POSITION: u64 = 0x7d4ec0;
const CLEAN_UP_REFERENCE: u64 = 0x7ca1c0;
const REGISTER_REFERENCE: u64 = 0x7ca0d0;
const CLEAR_FOLLOW_PATH: u64 = 0x7cd8f0;
const BLEND_ANIMATION: u64 = 0x7c9b80;
const ADD_ANIMATION: u64 = 0x7c9b70;
const GET_ASSOCIATION: u64 = 0x7ca4c0;
const LINE_UP_WITH_TRAIN: u64 = 0x7d4ed0;
const SET_FINISH_CALLBACK: u64 = 0x7c9830;
const SET_OUT_TRAIN_CB: u64 = 0x7d4ee0;
const SET_IN_TRAIN_CB: u64 = 0x7d5010;
const RESTART_NON_PARTIAL: u64 = 0x7d2580;
const SET_MOVE_STATE: u64 = 0x7cd8e0;
const ADD_PASSENGER: u64 = 0x7d5020;
const SET_OBJECTIVE_ENTITY: u64 = 0x7ce8c0;
const IS_PLAYER: u64 = 0x7cabf0;
const CLEAR_ADRENALINE: u64 = 0x7cf2e0;
const PLAY_ONE_SHOT: u64 = 0x7cb710;
const SAY: u64 = 0x7d1db0;
const SET_MODEL_INDEX: u64 = 0x7ccbc0;
const ANIM_INIT: u64 = 0x7c9640;
const FILL_NODES: u64 = 0x7ca420;
const COL_MODEL: u64 = 0x7cbfe0;
const HIT_COL_MODEL: u64 = 0x7d4510;
const UPDATE_ANIM: u64 = 0x7ca320;
const IS_ON_SCREEN: u64 = 0x7cc810;
const COMPONENT_POSITION: u64 = 0x7cc070;
const ADD_PARTICLE: u64 = 0x7cd800;
const WEAPON_INFO: u64 = 0x7c9e00;
const TOUCH_INSTANCE: u64 = 0x7d2da0;
const TOUCH_PLAY: u64 = 0x7d2db0;
const WEAPON_SHUTDOWN: u64 = 0x7d3680;
const REMOVE_WEAPON_MODEL: u64 = 0x7d2310;
const SET_CURRENT_WEAPON: u64 = 0x7d2320;
const CAN_SEE_ENTITY: u64 = 0x7d4670;
const MULTIPLY_3X3: u64 = 0x7cc400;
const SEEK: u64 = 0x7d41d0;
const SET_ENTER_CAR: u64 = 0x7cf170;
const RESTORE_PREVIOUS_STATE: u64 = 0x7d3770;
const FIND_Z_FOR_PED: u64 = 0x7d3000;
const SINCOSF: u64 = 0x7c9270;
const ATAN2F: u64 = 0x7c9280;
const RANDOM: u64 = 0x7c9330;
const SET_CURRENT_TIME: u64 = 0x7c97d0;
const FINISHED_ATTACK: u64 = 0x7d51d0;
const SET_LOCK_ON_TARGET: u64 = 0x7d3010;
const SET_POINT_GUN_AT: u64 = 0x7d4d10;
const USE_GROUND_COL: u64 = 0x7d4b40;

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

unsafe fn now() -> u32 {
    r32(got(GOT_TIME_MS))
}

unsafe fn is_player(c: *mut Cpu, p: u64) -> bool {
    call(c, IS_PLAYER, &[p]).0 & 1 != 0
}

/// Index of the current weapon's slot, and its type.
unsafe fn weapon_kind(p: u64) -> u32 {
    r32(p.wrapping_add((ri8(p + 0x7cc) as i64 * 0x1c) as u64) + 0x6a8)
}

unsafe fn weapon_info(c: *mut Cpu, kind: u32) -> u64 {
    call(c, WEAPON_INFO, &[kind as u64]).0
}

unsafe fn blend(c: *mut Cpu, p: u64, group: u32, id: u32, speed: f32) -> u64 {
    call_f(c, BLEND_ANIMATION, &[r64(p + 0x70), group as u64, id as u64], &[speed]).0
}

unsafe fn one_shot(c: *mut Cpu, p: u64, sound: u32, volume: f32) {
    call_f(c, PLAY_ONE_SHOT, &[got(GOT_DMAUDIO), r32(p + 0x84) as u64, sound as u64], &[volume]);
}

unsafe fn model_info(id: i32) -> u64 {
    if id >= 0 && ri32(got(GOT_MODEL_COUNT)) > id {
        r64(r64(got(GOT_MODELS)) + id as u64 * 8)
    } else {
        0
    }
}

unsafe fn clear_follow_state(c: *mut Cpu, p: u64) {
    if r32(p + 0x3dc) != 0xb {
        return;
    }
    let target = r64(p + 0x448);
    if target != 0 {
        call(c, CLEAN_UP_REFERENCE, &[target, p + 0x448]);
        w64(p + 0x448, 0);
    }
    call(c, CLEAR_FOLLOW_PATH, &[p]);
}

/// bool CPed::SetupLighting
#[no_mangle]
pub unsafe extern "C" fn G_35fb1c(c: *mut Cpu) {
    let this = (*c).x[0];
    call(c, ACTIVATE_DIRECTIONAL, &[]);
    call(c, SET_AMBIENT, &[]);
    let scorched = got(GOT_SCORCHED);
    let flags = r8(this + 0x5a);
    w8(scorched, 0);
    if flags & 0x20 != 0 {
        call_f(c, SCORCHED_LIGHTS, &[], &[f32::from_bits(0x3dcc_cccd)]);
        w8(scorched, 1);
        (*c).x[0] = 0;
        return;
    }
    let position = [r64(this + 0x40), r64(this + 0x48)];
    let light = call(c, LIGHTS_AFFECTING, &[position.as_ptr() as u64]).1;
    if light == 1.0 {
        (*c).x[0] = 0;
        return;
    }
    call_f(c, SET_AMBIENT_DIRECTIONAL, &[], &[light]);
    (*c).x[0] = 1;
}

/// void CPed::CreateDeadUberPickups
#[no_mangle]
pub unsafe extern "C" fn G_3d9064(c: *mut Cpu) {
    let this = (*c).x[0];
    let player = call(c, FIND_PLAYER_PED, &[]).0;
    if call(c, HAS_UBER_PICKUP, &[player]).0 & 1 == 0 {
        return;
    }
    let mut at = [r64(G + DEFAULT_VECTOR), r64(G + DEFAULT_VECTOR + 8)];
    let p = at.as_mut_ptr() as u64;
    call(c, PICKUP_COORS, &[this, p, p + 4, p + 8]);
    let at = core::ptr::read_volatile(&at);
    let z = f32::from_bits(at[1] as u32) + f32::from_bits(0x3f19_999a);
    let player = call(c, FIND_PLAYER_PED, &[]).0;
    let drop = [at[0], z.to_bits() as u64 | at[1] & 0xffff_ffff_0000_0000];
    call(c, DROP_UBER_PICKUP, &[player, drop.as_ptr() as u64]);
}

/// void CPed::SetExitTrain(CVehicle *)
#[no_mangle]
pub unsafe extern "C" fn G_43bfe8(c: *mut Cpu) {
    let (this, train) = ((*c).x[0], (*c).x[1]);
    let mut at = [0u64; 2];
    if r32(this + 0x3dc) == 0x30
        || r64(train + 0x58) & 0x1f0 != 0x70
        || call(c, IS_FULLY_OPEN, &[train + 0x3d0]).0 & 1 == 0
    {
        return;
    }
    w64(this + 0x58, r64(this + 0x58) & !(1 << 43));
    call(c, NEAREST_TRAIN_POSITION, &[this, train, at.as_mut_ptr() as u64]);
    clear_follow_state(c, this);
    w32(this + 0x3dc, 0x30);
    let a = blend(c, this, 0, 0x7f, 4.0);
    w64(this + 0x378, a);
    w64(this + 0x58, r64(this + 0x58) & !0x200);
    call(c, LINE_UP_WITH_TRAIN, &[this]);
    let a = r64(this + 0x378);
    if a != 0 {
        call(c, SET_FINISH_CALLBACK, &[a, got(GOT_EXIT_TRAIN_CB), this]);
    } else {
        call(c, SET_OUT_TRAIN_CB, &[0, this]);
    }
}

/// static void CPed::FinishBikeFallOffCB(CAnimBlendAssociation *, void *ped)
#[no_mangle]
pub unsafe extern "C" fn G_445ca8(c: *mut Cpu) {
    let this = (*c).x[1];
    blend(c, this, 0, 0x84, 1000.0);
    w32(this + 0x3e0, 0);
    w64(this + 0x378, 0);
    w64(this + 0x608, 0);
    call(c, RESTART_NON_PARTIAL, &[this]);
    clear_follow_state(c, this);
    w32(this + 0x3dc, 1);
    call(c, SET_MOVE_STATE, &[this, 1]);
    let flags = r64(this + 0x58);
    w8(this + 0x184, 1);
    w64(this + 0x58, flags | 0x200);
}

/// static void CPed::PedSetInTrainCB(CAnimBlendAssociation *, void *ped)
#[no_mangle]
pub unsafe extern "C" fn G_446cd0(c: *mut Cpu) {
    let this = (*c).x[1];
    if r64(this + 0x610) == 0 {
        return;
    }
    let state = r32(this + 0x3dc);
    w8(this + 0x618, 1);
    if state == 0xb {
        clear_follow_state(c, this);
    }
    let objective = r32(this + 0x270);
    w32(this + 0x3dc, 0x32);
    let mut restore = true;
    let mut update = true;
    if objective.wrapping_sub(0x10) >= 3 {
        if objective == 0 {
            update = false;
        } else {
            w64(this + 0x278, 0);
            if objective == 7 {
                let train = r64(this + 0x610);
                w32(this + 0x270, 0);
                if train != 0 {
                    call(c, SET_OBJECTIVE_ENTITY, &[this, 0x10, train]);
                }
                restore = false;
            }
        }
    }
    if update {
        if restore {
            let stored = r32(this + 0x274);
            w32(this + 0x274, 0);
            w32(this + 0x270, stored);
        }
        w64(this + 0x1c0, r64(this + 0x1c0) & !0x4000_0000);
    }
    call(c, SET_MOVE_STATE, &[this, 1]);
    call(c, ADD_PASSENGER, &[r64(this + 0x610), this]);
}

/// void CPed::SetEnterTrain(CVehicle *, unsigned door)
#[no_mangle]
pub unsafe extern "C" fn G_446da4(c: *mut Cpu) {
    let (this, train) = ((*c).x[0], (*c).x[1]);
    let mut at = [0u64; 2];
    if r32(this + 0x3dc) == 0x2f || call(c, IS_FULLY_OPEN, &[train + 0x3d0]).0 & 1 == 0 {
        return;
    }
    call(c, NEAREST_TRAIN_POSITION, &[this, train, at.as_mut_ptr() as u64]);
    let (x, y) = (rf32(train + 0x20), rf32(train + 0x24));
    let back = f32::from_bits(0xbfc9_0fdb);
    let heading = if x == 0.0 && y == 0.0 { back } else { call_f(c, ATAN2F, &[], &[-x, y]).1 + back };
    w32f(this + 0x5c8, heading);
    w64(this + 0x610, train);
    call(c, REGISTER_REFERENCE, &[train, this + 0x610]);
    clear_follow_state(c, this);
    w32(this + 0x3dc, 0x2f);
    let a = blend(c, this, 0, 0x7e, 4.0);
    w64(this + 0x378, a);
    w64(this + 0x58, r64(this + 0x58) & !0x200);
    call(c, LINE_UP_WITH_TRAIN, &[this]);
    if is_player(c, this) && r8(this + 0xc6f) != 0 {
        call(c, CLEAR_ADRENALINE, &[this]);
    }
    let a = r64(this + 0x378);
    if a != 0 {
        call(c, SET_FINISH_CALLBACK, &[a, got(GOT_ENTER_TRAIN_CB), this]);
    } else {
        call(c, SET_IN_TRAIN_CB, &[0, this]);
    }
}

/// void CPed::DoBumpNoiseWhenPassengerPulledOut
#[no_mangle]
pub unsafe extern "C" fn G_44286c(c: *mut Cpu) {
    let this = (*c).x[0];
    let a = r64(this + 0x378);
    if a == 0 || r8(this + 0x920) != 0 {
        return;
    }
    let which = (ri16(a + 0x44) as i32).wrapping_sub(0x3f) as u32;
    if which > 5 {
        return;
    }
    let time = rf32(a + 0x3c);
    let (after, sound) = match 0x44288c + r8(G + BUMP_JUMPS + which as u64) as u64 * 4 {
        0x4428c0 => (f32::from_bits(0x3f99_999a), 0xbb),
        0x4428cc => (f32::from_bits(0x3f19_999a), 0xba),
        0x4428f8 => (f32::from_bits(0x3fe6_6666), 0xbb),
        0x442938 => {
            if time > f32::from_bits(0x3fcc_cccd) {
                w8(this + 0x920, 1);
                one_shot(c, this, 0xce, 3.0);
                one_shot(c, this, 0x21, 1.0);
                one_shot(c, this, 0x22, 1.0);
                call(c, SAY, &[this, 0x8b]);
            }
            return;
        }
        _ => return,
    };
    if time > after {
        w8(this + 0x920, 1);
        one_shot(c, this, sound, 3.0);
    }
}

/// void CPed::SetModelIndex(unsigned)
#[no_mangle]
pub unsafe extern "C" fn G_41a4c8(c: *mut Cpu) {
    let (this, id) = ((*c).x[0], (*c).x[1]);
    call(c, SET_MODEL_INDEX, &[this, id]);
    call(c, ANIM_INIT, &[r64(this + 0x70)]);
    call(c, FILL_NODES, &[r64(this + 0x70), this + 0x2d8]);
    let id = ri16(this + 0x7c) as i32;
    let models = r64(got(GOT_MODELS));
    let info = model_info(id);
    let col = call(c, COL_MODEL, &[r64(models.wrapping_add((id as i64 * 8) as u64))]).0;
    let default = r64(got(GOT_DEFAULT_COL)) + 0x80;
    if col != default {
        let m = model_info(ri16(this + 0x7c) as i32);
        w64(m + 0x30, default);
        w8(m + 0x2a, 0);
    }
    let table = r64(got(GOT_PED_STATS));
    let stats = r64(table.wrapping_add((ri32(info + 0x58) as i64 * 8) as u64));
    w64(this + 0x658, stats);
    w32(this + 0x5d0, r32(stats + 0x20));
    let group = r32(info + 0x50);
    w32(this + 0x370, group);
    call(c, ADD_ANIMATION, &[r64(this + 0x70), group as u64, 3]);
    let state = r32(this + 0x3dc);
    let group = r32(this + 0x370);
    if state == 0x32 || state == 0x39 || r64(this + 0x1c0) & 1 << 36 != 0 || group == 0x30 || group == 0x2d {
        w32(this + 0x3c8, r32(this + 0x3c8) | 2);
    }
    let tree = r64(this + 0x70);
    w64(r64(tree + 0x30) + 0x18, this + 0x380);
    if r64(info + 0x60) == 0 {
        call(c, HIT_COL_MODEL, &[info, tree]);
    }
    call(c, UPDATE_ANIM, &[this]);
}

/// void CPed::RemoveBodyPart(PedNode, signed char)
#[no_mangle]
pub unsafe extern "C" fn G_454514(c: *mut Cpu) {
    let (this, part) = ((*c).x[0], (*c).w(1));
    let node = r64(this.wrapping_add((part as i32 as i64 * 8) as u64) + 0x2d8);
    let frame = r64(node + 0x10);
    if frame == 0 || r8(got(GOT_GORE)) == 0 {
        return;
    }
    if call(c, IS_ON_SCREEN, &[this]).0 & 1 != 0 {
        let still = [r64(G + DEFAULT_VECTOR), r64(G + DEFAULT_VECTOR + 8)];
        let mut at = still;
        let at = at.as_mut_ptr() as u64;
        call(c, COMPONENT_POSITION, &[this + 0x398, at, part as u64]);
        let mut dir = still;
        let d = dir.as_mut_ptr() as u64;
        call_f(c, ADD_PARTICLE, &[0x4a, at, d, 0, 0, 0, 0, 0], &[f32::from_bits(0x3dcc_cccd)]);
        for _ in 0..16 {
            w64(d, r64(G + PARTICLE_DIR));
            w64(d + 8, r64(G + PARTICLE_DIR + 8));
            call_f(c, ADD_PARTICLE, &[7, at, d, 0, 0, 0, 0, 0], &[0.0]);
        }
    }
    if part == 2 {
        w64(this + 0x1c0, r64(this + 0x1c0) | 0x20_0000);
    }
    w8(this + 0x846, part as u8);
}

/// Shake the pad for the player's hits.
unsafe fn hit_rumble(c: *mut Cpu, this: u64, effect: u64) {
    if is_player(c, this) {
        let touch = call(c, TOUCH_INSTANCE, &[]).0;
        call(c, TOUCH_PLAY, &[touch, 2, effect, effect, 0x73, 0x14]);
    }
}

/// void CPed::PlayHitSound(eFightState)
#[no_mangle]
pub unsafe extern "C" fn G_451f88(c: *mut Cpu) {
    let (this, state) = ((*c).x[0], (*c).w(1));
    let info = weapon_info(c, weapon_kind(this));
    let fire = r32(info + 0x38);
    let kind = r32(this + 0x7e8);
    if fire == 9 && kind as i32 >= 9 {
        if kind == 0xb {
            one_shot(c, this, 0x2d, (weapon_kind(this) << 8) as i32 as f32);
            hit_rumble(c, this, 9);
        } else if kind <= 0xa {
            one_shot(c, this, 0x32, (weapon_kind(this) << 8) as i32 as f32);
            hit_rumble(c, this, 0x2f);
        }
        return;
    }
    if state.wrapping_sub(0xd) > 5 || kind.wrapping_sub(1) > 0xb {
        return;
    }
    let sound = r16(G + HIT_SOUNDS + kind as u64 * 0x14 + (state - 0xd) as u64 * 2) as u32;
    if sound != 0xd1 {
        one_shot(c, this, sound, 0.0);
    }
    hit_rumble(c, this, 6);
}

/// void CPed::PlayHitSound(CPed *attacker's victim)
#[no_mangle]
pub unsafe extern "C" fn G_4520f0(c: *mut Cpu) {
    let (this, other) = ((*c).x[0], (*c).x[1]);
    let info = weapon_info(c, weapon_kind(this));
    let fire = r32(info + 0x38) & !1;
    let kind = r32(this + 0x7e8);
    let volume = |p: u64| (weapon_kind(p) << 8 | 3) as i32 as f32;
    if fire == 8 && kind as i32 >= 9 {
        let player = is_player(c, this);
        let kind = r32(this + 0x7e8);
        if player && kind == 0xc {
            one_shot(c, this, 0x2e, volume(this));
        } else {
            let loud = volume(this);
            one_shot(c, this, if kind == 0xb { 0x32 } else { 0x33 }, loud);
        }
    } else if kind.wrapping_sub(1) <= 0xb {
        let theirs = r32(other + 0x7e8).wrapping_sub(0xd);
        let (kind, column) = if theirs <= 5 {
            (kind, theirs as u64)
        } else if r32(other + 0x3dc) == 0x37 {
            (kind, 4)
        } else {
            let ground = call(c, USE_GROUND_COL, &[other]).0 & 1 != 0;
            (r32(this + 0x7e8), if ground { 4 } else { 0 })
        };
        let sound = r16(G + HIT_SOUNDS + kind as u64 * 0x14 + column * 2) as u32;
        if sound != 0xd1 {
            one_shot(c, this, sound, volume(this));
        }
    }
    if is_player(c, this) && r32(other + 0x3dc) != 0x37 && r16(other + 0x1cc) & 2 == 0 {
        call(c, SAY, &[this, 0x8a]);
    }
}

/// void CPed::ClearWeapons(bool all)
#[no_mangle]
pub unsafe extern "C" fn G_41a168(c: *mut Cpu) {
    let (this, all) = ((*c).x[0], (*c).w(1) & 1 != 0);
    if all {
        call(c, REMOVE_WEAPON_MODEL, &[this, 0xffff_ffff]);
    }
    for i in 0..10u64 {
        let slot = this + 0x6a8 + i * 0x1c;
        if all || r32(slot) == 0x22 {
            call(c, WEAPON_SHUTDOWN, &[slot]);
        }
    }
    if all {
        let info = weapon_info(c, 0);
        call(c, SET_CURRENT_WEAPON, &[this, r32(info + 0x60) as u64]);
    }
}

/// Stare at the entity (the common end of LookForSexyPeds).
unsafe fn look_at(c: *mut Cpu, this: u64, target: u64) {
    w64(this + 0x1c0, (r64(this + 0x1c0) & !0x40) | 0x10);
    w64(this + 0x800, target);
    call(c, REGISTER_REFERENCE, &[target, this + 0x800]);
    let flags = r64(this + 0x1c0);
    let state = r32(this + 0x3dc);
    w32(this + 0x808, 0x4974_23f0);
    w64(this + 0x1c0, flags & !0x20);
    if state == 0x32 || state == 0x39 || flags & 1 << 36 != 0 {
        return;
    }
    let group = r32(this + 0x370);
    if group != 0x2d && group != 0x30 {
        w32(this + 0x3c8, r32(this + 0x3c8) & !2);
    }
}

unsafe fn may_stare(this: u64) -> bool {
    let state = r32(this + 0x3dc) as i32;
    if state <= 0x26 {
        r64(this + 0x1c0) & 0x1800 == 0 && !(rf32(this + 0x5a0) <= 0.0)
    } else {
        state == 0x32
    }
}

/// void CPed::LookForSexyPeds
#[no_mangle]
pub unsafe extern "C" fn G_41d34c(c: *mut Cpu) {
    let this = (*c).x[0];
    if !may_stare(this) || r32(this + 0x818) >= now() || r32(this + 0x650) != 4 {
        return;
    }
    if r16(this + 0x898) != 0 {
        let mut i = 0u64;
        loop {
            let slot = this + 0x848 + i * 8;
            let seen = call_f(c, CAN_SEE_ENTITY, &[this, r64(slot)], &[f32::from_bits(0x3f86_0a92)]).0 & 1 != 0;
            if seen {
                let other = r64(slot);
                let dy = rf32(this + 0x44) - rf32(other + 0x44);
                let dx = rf32(this + 0x40) - rf32(other + 0x40);
                let dz = rf32(this + 0x48) - rf32(other + 0x48);
                if sqrt(fma(dz, dz, fma(dx, dx, dy * dy))) < 10.0
                    && ri8(r64(other + 0x658) + 0x27) > ri8(r64(this + 0x658) + 0x27)
                    && r32(other + 0x650) == 5
                {
                    if r32(this + 0x818) < now() {
                        look_at(c, this, other);
                    }
                    w32(this + 0x818, now().wrapping_add(4000));
                    call(c, SAY, &[this, 0x9a]);
                    return;
                }
            }
            i += 1;
            if i >= r16(this + 0x898) as u64 {
                break;
            }
        }
    }
    w32(this + 0x818, now().wrapping_add(10000));
}

/// void CPed::SeekBoatPosition
#[no_mangle]
pub unsafe extern "C" fn G_448128(c: *mut Cpu) {
    let this = (*c).x[0];
    let boat = r64(this + 0x280);
    if boat == 0 || r64(boat + 0x248) != 0 {
        call(c, RESTORE_PREVIOUS_STATE, &[this]);
        return;
    }
    let info = model_info(ri16(boat + 0x7c) as i32);
    let from = if r32(info + 0x5c) == 1 { info + 0x70 } else { info + 0x90 };
    let x = rf32(from);
    let offset = [(x - x).to_bits() as u64 | (r32(from + 4) as u64) << 32, r32(from + 8) as u64 | (r32(from + 0xc) as u64) << 32];
    let mut matrix = [0u64; 10];
    core::ptr::copy_nonoverlapping((boat + 0x10) as *const u8, matrix.as_mut_ptr() as *mut u8, 0x40);
    let mut out = [0u32; 4];
    call_into(c, MULTIPLY_3X3, &[matrix.as_ptr() as u64, offset.as_ptr() as u64], out.as_mut_ptr() as u64);
    let out = core::ptr::read_volatile(&out).map(f32::from_bits);
    let target = [
        out[0] + rf32(boat + 0x40),
        out[1] + rf32(boat + 0x44),
        out[2] + rf32(boat + 0x48),
        out[3],
    ];
    call(c, SET_MOVE_STATE, &[this, 2]);
    for (i, v) in target.iter().enumerate() {
        w32f(this + 0x5f8 + i as u64 * 4, *v);
    }
    if call(c, SEEK, &[this]).0 & 1 != 0 {
        w16(this + 0x5d4, 0);
        call(c, SET_ENTER_CAR, &[this, boat]);
    }
}

/// void CPed::ServiceTalking
#[no_mangle]
pub unsafe extern "C" fn G_44cce4(c: *mut Cpu) {
    let this = (*c).x[0];
    if r64(this + 0x1c0) & 0x20_0000 != 0 && r8(this + 0x846) == 2 {
        return;
    }
    if r8(got(GOT_TALK_FLAG)) == 0 && r64(this + 0x7f8) != 0 {
        w16(this + 0x8f2, 0x6c);
    }
    let sound = r16(this + 0x8f2) as u32;
    if sound == 0xd1 {
        return;
    }
    let time = now();
    let which = sound.wrapping_sub(0x67);
    if which == 0 {
        w32(this + 0x8ec, time.wrapping_sub(1));
        if time <= time.wrapping_sub(1) {
            return;
        }
    } else if time <= r32(this + 0x8ec) {
        return;
    }
    if which <= 0x37 {
        let table = got(GOT_TALK_TABLE);
        let entry = table + which as u64 * 0x18;
        if r32(entry + 0x14) < time {
            one_shot(c, this, sound, 1.0);
            let sound = r16(this + 0x8f2) as u64;
            w32(this + 0x8e8, time);
            let delay = table.wrapping_add(sound * 0x18).wrapping_sub(0x9a8);
            let (base, range) = (r32(delay), ri32(delay + 4) as i64 as u64);
            let end = base.wrapping_add(time);
            let random = call(c, RANDOM, &[]).0 as u32 as u64;
            let sound = r16(this + 0x8f2);
            w32(this + 0x8ec, end.wrapping_add((random.wrapping_mul(range) >> 31) as u32));
            if sound == 0x80 && is_player(c, this) {
                w32(this + 0x8ec, r32(this + 0x8ec).wrapping_add(2000));
            }
            let entry = table.wrapping_add(r16(this + 0x8f2) as u64 * 0x18);
            let until = r32(entry.wrapping_sub(0x998)).wrapping_add(now());
            w32(entry.wrapping_sub(0x994), until);
            w16(this + 0x8f0, r16(this + 0x8f2));
        }
    }
    w16(this + 0x8f2, 0xd1);
}

unsafe fn set_time(c: *mut Cpu, a: u64, time: f32) {
    call_f(c, SET_CURRENT_TIME, &[a], &[time]);
}

/// The reload animation of CPed::FinishedReloadCB.
unsafe fn after_reload(c: *mut Cpu, anim: u64, this: u64, info: u64) {
    let both = !r64(this + 0x1c0) & 0x18_0000_0000 == 0;
    let flags = r32(info + 0x64);
    let (other, flags) = if !both {
        let state = r64(this + 0x1c0);
        if flags & 0x800 == 0 || state & 4 == 0 {
            return;
        }
        let id = if flags & 0x20_0000 == 0 { 0xc9 } else { 0x39 };
        let a = blend(c, this, r32(info + 0x38), id, 8.0);
        if a == 0 {
            call(c, FINISHED_ATTACK, &[0, this]);
            return;
        }
        call(c, SET_FINISH_CALLBACK, &[a, got(GOT_ATTACK_CB), this]);
        w16(a + 0x10, r16(a + 0x10) | 1);
        let at = rf32(a + 0x3c);
        let total = rf32(r64(anim + 0x30) + 0x24);
        let fire = rf32(info + 0x3c);
        if at == total || at < fire {
            let back = fire + f32::from_bits(0xbd23_d70a);
            set_time(c, a, fmax(back, 0.0));
        }
        return;
    } else if flags & 0x2_0000 != 0 {
        let other = call(c, GET_ASSOCIATION, &[r64(this + 0x70), 0xca]).0;
        (other, r32(info + 0x64))
    } else {
        (0, flags)
    };
    if anim == 0 || flags & 0x8000 == 0 || r16(anim + 0x44) != 0xcc || other != 0 {
        return;
    }
    let a = blend(c, this, 0, 0x9b, 8.0);
    set_time(c, a, rf32(r64(a + 0x30) + 0x24));
    w16(a + 0x10, r16(a + 0x10) & !1);
}

/// static void CPed::FinishedReloadCB(CAnimBlendAssociation *, void *ped)
#[no_mangle]
pub unsafe extern "C" fn G_44eaf8(c: *mut Cpu) {
    let (anim, this) = ((*c).x[0], (*c).x[1]);
    let info = weapon_info(c, weapon_kind(this));
    if r32(this + 0x3dc) & !1 == 0x36 {
        return;
    }
    after_reload(c, anim, this, info);
    let player = call(c, FIND_PLAYER_PED, &[]).0;
    if player == this && r8(player + 0xda1) != 0 {
        call(c, SET_LOCK_ON_TARGET, &[player, r64(player + 0xda8)]);
        call(c, SET_POINT_GUN_AT, &[player, r64(player + 0xda8)]);
    }
}

/// static void CPed::PedWanky180CB(CAnimBlendAssociation *, void *ped): turn round and reset the matrix.
#[no_mangle]
pub unsafe extern "C" fn G_4474e0(c: *mut Cpu) {
    let this = (*c).x[1];
    let heading = rf32(this + 0x5cc) + f32::from_bits(0x4049_0fdb);
    let (x, y, z) = (rf32(this + 0x40), rf32(this + 0x44), rf32(this + 0x48));
    w32f(this + 0x5cc, heading);
    w32f(this + 0x5c8, heading);
    let mut sincos = [0u32; 2];
    let p = sincos.as_mut_ptr() as u64;
    call_f(c, SINCOSF, &[p + 4, p], &[heading]);
    let [cos, sin] = core::ptr::read_volatile(&sincos).map(f32::from_bits);
    w32(this + 0x28, 0);
    let s4 = sin * 0.0;
    let s6 = cos * 0.0;
    w32f(this + 0x24, cos);
    w32(this + 0x18, 0x8000_0000);
    w32f(this + 0x40, x + 0.0);
    w32f(this + 0x44, y + 0.0);
    let s7 = s4 * 0.0;
    w32f(this + 0x20, -sin);
    let s5 = s6 * 0.0;
    let s4 = fma(cos, 0.0, s4);
    let s6 = fma(sin, 0.0, -s6);
    w32(this + 0x38, 1.0f32.to_bits());
    w32f(this + 0x30, s4);
    w32f(this + 0x34, s6);
    w32f(this + 0x48, z + 0.0);
    w32f(this + 0x10, cos - s7);
    w32f(this + 0x14, sin + s5);
}

/// static void CPed::PedSetGetInCarPositionCB(CAnimBlendAssociation *, void *ped)
#[no_mangle]
pub unsafe extern "C" fn G_44452c(c: *mut Cpu) {
    let this = (*c).x[1];
    let mut matrix = [0u64; 10];
    let car = r64(this + 0x610);
    core::ptr::copy_nonoverlapping((this + 0x10) as *const u8, matrix.as_mut_ptr() as *mut u8, 0x40);
    let mut from = r64(got(GOT_IN_CAR_POINTS));
    if r8(car + 0x2ce) & 1 != 0 {
        let door = r16(this + 0x5d4);
        if door == 0x10 || door == 0xc {
            from = r64(got(GOT_IN_CAR_POINTS)) + 0x20;
        }
    }
    let mut out = [0u32; 4];
    call_into(c, MULTIPLY_3X3, &[matrix.as_ptr() as u64, from], out.as_mut_ptr() as u64);
    let out = core::ptr::read_volatile(&out).map(f32::from_bits);
    let mut at = [
        out[0] + rf32(this + 0x40),
        out[1] + rf32(this + 0x44),
        rf32(this + 0x48) + out[2],
        out[3],
    ]
    .map(f32::to_bits);
    call(c, FIND_Z_FOR_PED, &[at.as_mut_ptr() as u64, 0]);
    let at = core::ptr::read_volatile(&at);
    let (still0, still1) = (r64(G + DEFAULT_VECTOR), r64(G + DEFAULT_VECTOR + 8));
    w32(this + 0x40, at[0]);
    w32(this + 0x44, at[1]);
    w32(this + 0x48, at[2]);
    w64(this + 0x90, still0);
    w64(this + 0x98, still1);
}

/// bool CPed::GetNearestTrainDoor(CVehicle *, CVector &)
#[no_mangle]
pub unsafe extern "C" fn G_446898(c: *mut Cpu) {
    let (this, train) = ((*c).x[0], (*c).x[1]);
    let mut at = [r64(G + DEFAULT_VECTOR), r64(G + DEFAULT_VECTOR + 8)];
    call(c, NEAREST_TRAIN_POSITION, &[this, train, at.as_mut_ptr() as u64]);
    // the door's position is then worked out into a local and thrown away
    (*c).x[0] = 1;
}
