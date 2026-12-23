//! CDarkel (libGame.so 2.4.379): kill frenzies (rampages). `DrawMessages` and `DrawTimer` are still recompiled.

use crate::cpu::Cpu;
use crate::guest::{call, call_f};
use crate::mem::*;

// globals, as GOT slots
const STATUS: u64 = 0x7fa818; // u16: 1 on, 2 passed, 3 failed
const TIME_OF_START: u64 = 0x7faf28;
const TIME_LIMIT: u64 = 0x7faf30; // ms, negative = none
const STANDARD_MESSAGES: u64 = 0x7faf38; // u8
const RANDOM_PEDS_TYPE: u64 = 0x7faf40; // CPopulation::m_AllRandomPedsThisType
const PREVIOUS_TIME: u64 = 0x7faf48; // seconds left at the last tick sound
const KILLS_NEEDED: u64 = 0x7faf50;
const PROPER_FRENZY: u64 = 0x7faf58; // u8
const WEAPON_TYPE: u64 = 0x7faf60;
const INTERRUPTED_WEAPON: u64 = 0x7faf68;
const INTERRUPTED_AMMO: u64 = 0x7faf70;
const PREVIOUS_WEAPON: u64 = 0x7faf78;
const START_MESSAGE: u64 = 0x7faf80; // u16 *
const TOTAL_NEEDED: u64 = 0x7faf88;
const MODELS: [u64; 4] = [0x7faf90, 0x7faf98, 0x7fafa0, 0x7fafa8];
const HEAD_SHOT_ONLY: u64 = 0x7fafb0; // u8
const REGISTERED_KILLS: u64 = 0x7fafb8; // u16[240], by model
const NOW: u64 = 0x7f9208; // CTimer::m_snTimeInMilliseconds
const AUDIO: u64 = 0x7f9098; // DMAudio
const CAMERA: u64 = 0x7f9190;
const TEXT: u64 = 0x7f91e0; // CText::msInstance
const MODEL_COUNT: u64 = 0x7f8fa0;
const MODEL_INFOS: u64 = 0x7f8fb0;
const APPEARANCE_STATS: u64 = 0x7edc98; // a table of five counters in .data.rel.ro, not a GOT slot

// functions
const FIND_PLAYER_PED: u64 = 0x354150;
const FIND_PLAYER_VEHICLE: u64 = 0x354114;
const PLAY_SOUND: u64 = 0x30fae8;
const WEAPON_INFO: u64 = 0x51594c;
const REMOVE_WEAPON_MODEL: u64 = 0x42cce4;
const SET_WEAPON_SLOT: u64 = 0x42cdc0;
const SET_WEAPON_TYPE: u64 = 0x42cf04;
const NEW_WEAPON_CHANGES: u64 = 0x460934;
const REMOVE_DRIVEBY_ANIMS: u64 = 0x448480;
const REMOVE_WEAPON_ANIMS: u64 = 0x457154;
const GIVE_WEAPON: u64 = 0x419ca0;
const SET_AMMO: u64 = 0x42cff8;
const CLEAR_WEAPON_TARGET: u64 = 0x45cc5c;
const CLEAR_POINT_GUN: u64 = 0x44d724;
const CLEAR_WEAPON_MODE: u64 = 0x327eb0;
const CLEAR_CROSS_HAIR: u64 = 0x51477c;
const ADD_REF: u64 = 0x469fd8;
const REMOVE_REF: u64 = 0x469ff0;
const SET_WANTED_LEVEL: u64 = 0x460e30;
const FRENZY_PASSED: u64 = 0x365294;
const VEHICLE_APPEARANCE: u64 = 0x4f71a0;
const OPERATOR_NEW: u64 = 0x2e1c9c;
const TEXT_CONSTRUCT: u64 = 0x4c3974;
const TEXT_GET: u64 = 0x4c3728;
const DEAL_WITH_WEAPON_CHANGE: u64 = 0x3bda48;
const START_KEY: u64 = 0x1d175e; // "PAGE_00"

const SLOT: u64 = 0x1c; // bytes per weapon slot in the ped, first one at +0x6a8

unsafe fn global(slot: u64) -> u32 {
    r32(got(slot))
}
unsafe fn set_global(slot: u64, v: u32) {
    w32(got(slot), v);
}
unsafe fn status() -> u16 {
    r16(got(STATUS))
}
unsafe fn player(c: *mut Cpu) -> u64 {
    call(c, FIND_PLAYER_PED, &[]).0
}
unsafe fn in_vehicle(c: *mut Cpu) -> bool {
    call(c, FIND_PLAYER_VEHICLE, &[]).0 != 0
}
unsafe fn sound(c: *mut Cpu, id: u64, value: u32) {
    call(c, PLAY_SOUND, &[got(AUDIO), id, value as u64]);
}
/// A field of the weapon slot the ped holds now.
unsafe fn current_slot(ped: u64) -> u64 {
    ped.wrapping_add((ri8(ped + 0x7cc) as i64 * SLOT as i64) as u64)
}
unsafe fn weapon_info(c: *mut Cpu, weapon: u32) -> u64 {
    call(c, WEAPON_INFO, &[weapon as u64]).0
}
unsafe fn model_info(model: i32) -> u64 {
    if model >= 0 && (global(MODEL_COUNT) as i32) > model {
        r64(r64(got(MODEL_INFOS)) + model as u64 * 8)
    } else {
        0
    }
}
/// The weapon the player is given for a frenzy of this kind: two mission kinds are fists, one is another weapon.
fn held(weapon: u32) -> u32 {
    if weapon == 0x2a {
        0x17
    } else if weapon.wrapping_sub(0x27) < 2 {
        0
    } else {
        weapon
    }
}

unsafe fn text(c: *mut Cpu, key: u64) -> u64 {
    let mut instance = r64(got(TEXT));
    if instance == 0 {
        instance = call(c, OPERATOR_NEW, &[0x9b8]).0;
        call(c, TEXT_CONSTRUCT, &[instance]);
        w64(got(TEXT), instance);
    }
    call(c, TEXT_GET, &[instance, crate::mem::G + key]).0
}

/// Remember what the player holds, before the frenzy weapon replaces it.
unsafe fn remember_weapon(c: *mut Cpu, weapon: u32) {
    let slot = r8(weapon_info(c, weapon) + 0x60) as u64 * SLOT;
    let ped = player(c);
    set_global(INTERRUPTED_WEAPON, r32(ped + slot + 0x6a8));
    let ped = player(c);
    set_global(INTERRUPTED_AMMO, r32(ped + slot + 0x6b4));
    let ped = player(c);
    let interrupted = global(INTERRUPTED_WEAPON);
    set_global(PREVIOUS_WEAPON, r32(current_slot(ped) + 0x6a8));
    if interrupted != 0 {
        let info = weapon_info(c, interrupted);
        call(c, ADD_REF, &[model_info(ri32(info + 0x58))]);
    }
}

unsafe fn remove_weapon_anims(c: *mut Cpu, ped: u64, weapon: u32) {
    call_f(c, REMOVE_WEAPON_ANIMS, &[ped, weapon as u64], &[-1000.0]);
}

/// In a car: hold the weapon of the new slot, with no more ammo than a clip.
unsafe fn arm_in_vehicle(c: *mut Cpu) {
    let ped = player(c);
    let other = player(c);
    call(c, SET_WEAPON_SLOT, &[ped, ri8(other + 0xc38) as i32 as u32 as u64]);
    let ped = player(c);
    let other = player(c);
    let weapon = r32(current_slot(other) + 0x6a8);
    let other = player(c);
    let ammo_slot = current_slot(other);
    let other = player(c);
    let info = weapon_info(c, r32(current_slot(other) + 0x6a8));
    let (ammo, clip) = (ri32(ammo_slot + 0x6b4), ri32(info + 0x10));
    let ammo = if ammo < clip { ammo } else { clip };
    call(c, SET_AMMO, &[ped, weapon as u64, ammo as u32 as u64]);
    let ped = player(c);
    call(c, CLEAR_WEAPON_TARGET, &[ped]);
}

unsafe fn deal_with_weapon_change(c: *mut Cpu) {
    let weapon = held(global(WEAPON_TYPE));
    let by_hand = weapon as i32 <= 0x24;
    let interrupted = global(INTERRUPTED_WEAPON);
    if by_hand && interrupted != 0 {
        let info = weapon_info(c, interrupted);
        call(c, REMOVE_REF, &[model_info(ri32(info + 0x58))]);
    }
    if by_hand {
        let slot = r8(weapon_info(c, weapon) + 0x60) as u64 * SLOT;
        let ped = player(c);
        let other = player(c);
        let info = weapon_info(c, r32(other + slot + 0x6a8));
        call(c, REMOVE_WEAPON_MODEL, &[ped, r32(info + 0x58) as u64]);
        for field in [0x6a8, 0x6b4, 0x6b0, 0x6ac] {
            let ped = player(c);
            w32(ped + slot + field, 0);
        }
        let ped = player(c);
        remove_weapon_anims(c, ped, weapon);
        let slot = r32(weapon_info(c, global(INTERRUPTED_WEAPON)) + 0x60);
        let ped = player(c);
        w8(ped + 0xc38, slot as u8);
        let ped = player(c);
        call(c, GIVE_WEAPON, &[ped, global(INTERRUPTED_WEAPON) as u64, global(INTERRUPTED_AMMO) as u64, 1]);
        let ped = player(c);
        call(c, SET_WEAPON_TYPE, &[ped, global(PREVIOUS_WEAPON) as u64]);
    }
    if in_vehicle(c) {
        let ped = player(c);
        let other = player(c);
        let info = weapon_info(c, r32(current_slot(other) + 0x6a8));
        call(c, REMOVE_WEAPON_MODEL, &[ped, r32(info + 0x58) as u64]);
        let ped = player(c);
        let drive_by = r32(ped + 0x734);
        let ped = player(c);
        w8(ped + 0xc38, if drive_by == 0 { 0 } else { 5 });
        let ped = player(c);
        let other = player(c);
        call(c, SET_WEAPON_SLOT, &[ped, ri8(other + 0xc38) as i32 as u32 as u64]);
        let ped = player(c);
        let other = player(c);
        call(c, NEW_WEAPON_CHANGES, &[ped, r32(current_slot(other) + 0x6a8) as u64]);
        let ped = player(c);
        call(c, REMOVE_DRIVEBY_ANIMS, &[ped]);
    } else {
        call(c, CLEAR_WEAPON_MODE, &[got(CAMERA)]);
        call(c, CLEAR_CROSS_HAIR, &[]);
        let ped = player(c);
        call(c, CLEAR_POINT_GUN, &[ped]);
        let ped = player(c);
        w64(ped + 0x7d0, 0);
        w8(ped + 0x2d4, 0xff);
    }
}

unsafe fn end(status: u16, now: u32) {
    w16(got(STATUS), status);
    set_global(RANDOM_PEDS_TYPE, u32::MAX);
    set_global(TIME_OF_START, now);
}

unsafe fn update(c: *mut Cpu) {
    if status() != 1 {
        return;
    }
    let now = global(NOW);
    let limit = global(TIME_LIMIT);
    let left = global(TIME_OF_START).wrapping_sub(now).wrapping_add(limit) as i32;
    if limit as i32 >= 0 && left <= 0 {
        end(3, now);
        if r8(got(STANDARD_MESSAGES)) != 0 {
            sound(c, 0x61, 0);
        }
        call(c, DEAL_WITH_WEAPON_CHANGE, &[]);
    } else {
        sound(c, 0x5f, crate::guest::fcvtzu(left as f32));
        let seconds = left / 1000;
        let previous = global(PREVIOUS_TIME) as i32;
        if seconds != previous {
            if previous <= 11 {
                sound(c, 0xa7, seconds as u32);
            }
            set_global(PREVIOUS_TIME, seconds as u32);
        }
        player(c);
    }
    if global(KILLS_NEEDED) as i32 > 0 {
        return;
    }
    w16(got(STATUS), 2);
    let proper = r8(got(PROPER_FRENZY));
    set_global(RANDOM_PEDS_TYPE, u32::MAX);
    if proper != 0 {
        call(c, FRENZY_PASSED, &[]);
    }
    set_global(TIME_OF_START, global(NOW));
    let ped = player(c);
    call(c, SET_WANTED_LEVEL, &[ped, 0]);
    call(c, DEAL_WITH_WEAPON_CHANGE, &[]);
    if r8(got(STANDARD_MESSAGES)) != 0 {
        sound(c, 0x60, 0);
    }
}

unsafe fn is_target(model: i16) -> bool {
    let first = global(MODELS[0]) as i32;
    first == -1 || MODELS.iter().any(|&m| global(m) as i32 == model as i32)
}

unsafe fn count_kill(model: i16) {
    let at = got(REGISTERED_KILLS).wrapping_add((model as i64 * 2) as u64);
    w16(at, r16(at).wrapping_add(1));
}

unsafe fn bump(a: u64) {
    w32(a, r32(a).wrapping_add(1));
}

unsafe fn kill_by_player(c: *mut Cpu, ped: u64, weapon: u32, head_shot: bool) {
    if status() == 1 {
        let kind = global(WEAPON_TYPE);
        let counts = kind == weapon
            || (weapon == 0x2a && kind == 0x17)
            || (weapon == 0x27 && kind == 0x28)
            || (weapon == 0x28 && kind == 0x27)
            || (weapon == 0x1f && kind == 0x0f);
        if counts && is_target(ri16(ped + 0x7c)) && (r8(got(HEAD_SHOT_ONLY)) == 0 || head_shot) {
            set_global(KILLS_NEEDED, global(KILLS_NEEDED).wrapping_sub(1));
            sound(c, 0x62, 0);
        }
    }
    count_kill(ri16(ped + 0x7c));
    bump(got(0x7fa348)); // PeopleKilledByPlayer
    let by_type = got(0x7fa368); // PedsKilledOfThisType
    let at = if r64(ped + 0x1c0) >> 63 != 0 {
        by_type + 0x48
    } else {
        by_type.wrapping_add((ri32(ped + 0x650) as i64 * 4) as u64)
    };
    bump(at);
    if head_shot {
        bump(got(0x7fa3a0)); // HeadsPopped
    }
    bump(got(0x7fa570)); // KillsSinceLastCheckpoint
}

unsafe fn car_blown_up(c: *mut Cpu, vehicle: u64) {
    if status() == 1 {
        let first = global(MODELS[0]) as i32;
        let model = ri16(vehicle + 0x7c) as i32;
        if first == -2 || MODELS.iter().any(|&m| global(m) as i32 == model) {
            set_global(KILLS_NEEDED, global(KILLS_NEEDED).wrapping_sub(1));
            sound(c, 0x63, 0);
        }
    }
    count_kill(ri16(vehicle + 0x7c));
    let appearance = (call(c, VEHICLE_APPEARANCE, &[vehicle]).0 as u32).wrapping_sub(1);
    if appearance <= 4 {
        bump(r64(crate::mem::G + APPEARANCE_STATS + appearance as u64 * 8));
    }
}

struct Frenzy {
    weapon: u32,
    time: u32,
    kills: u32,
    models: [u32; 4],
    message: u64,
    standard: u8,
    head_shot_only: u8,
}

/// Seconds as the original computes them: signed division by 1000.
fn seconds(ms: u32) -> u32 {
    (ms as i32 / 1000) as u32
}

unsafe fn start_multiplayer(c: *mut Cpu, weapon: u32, time: u32) {
    w16(got(STATUS), 1);
    set_global(WEAPON_TYPE, weapon);
    set_global(KILLS_NEEDED, u32::MAX);
    for m in MODELS {
        set_global(m, 0);
    }
    w64(got(START_MESSAGE), 0);
    let proper = (text(c, START_KEY) == 0) as u8;
    if proper != 0 {
        w64(got(START_MESSAGE), 0);
    }
    w8(got(PROPER_FRENZY), proper);
    set_global(TIME_LIMIT, time);
    let weapon = global(WEAPON_TYPE);
    set_global(TIME_OF_START, global(NOW));
    w8(got(STANDARD_MESSAGES), 1);
    w8(got(HEAD_SHOT_ONLY), 0);
    set_global(PREVIOUS_TIME, seconds(time));
    if weapon as i32 <= 0x24 {
        remember_weapon(c, weapon);
        let ped = player(c);
        w8(ped + 0xda0, r8(ped + 0xda0) | 8);
        let ped = player(c);
        remove_weapon_anims(c, ped, global(INTERRUPTED_WEAPON));
        let ped = player(c);
        call(c, GIVE_WEAPON, &[ped, global(WEAPON_TYPE) as u64, 30000, 1]);
        let ped = player(c);
        call(c, SET_WEAPON_TYPE, &[ped, global(WEAPON_TYPE) as u64]);
        let ped = player(c);
        call(c, NEW_WEAPON_CHANGES, &[ped, global(WEAPON_TYPE) as u64]);
        if in_vehicle(c) {
            arm_in_vehicle(c);
        }
    }
    if r8(got(STANDARD_MESSAGES)) != 0 {
        sound(c, 0x5e, 0);
    }
}

unsafe fn start(c: *mut Cpu, f: Frenzy) {
    let ped = player(c);
    call(c, SET_WANTED_LEVEL, &[ped, 0]);
    w16(got(STATUS), 1);
    set_global(KILLS_NEEDED, f.kills & 0xffff);
    set_global(TOTAL_NEEDED, f.kills & 0xffff);
    for (m, v) in MODELS.iter().zip(f.models) {
        set_global(*m, v);
    }
    let weapon = held(f.weapon);
    set_global(WEAPON_TYPE, f.weapon);
    w64(got(START_MESSAGE), f.message);
    let proper = (text(c, START_KEY) == f.message) as u8;
    if proper != 0 {
        w64(got(START_MESSAGE), 0);
    }
    w8(got(PROPER_FRENZY), proper);
    w8(got(HEAD_SHOT_ONLY), f.head_shot_only);
    let now = global(NOW);
    set_global(TIME_LIMIT, f.time);
    w8(got(STANDARD_MESSAGES), f.standard);
    set_global(TIME_OF_START, now);
    set_global(PREVIOUS_TIME, seconds(f.time));
    if weapon as i32 <= 0x24 {
        remember_weapon(c, weapon);
        let ped = player(c);
        remove_weapon_anims(c, ped, global(INTERRUPTED_WEAPON));
        let ped = player(c);
        call(c, GIVE_WEAPON, &[ped, weapon as u64, 30000, 1]);
        let ped = player(c);
        call(c, SET_WEAPON_TYPE, &[ped, weapon as u64]);
        let ped = player(c);
        call(c, NEW_WEAPON_CHANGES, &[ped, weapon as u64]);
        if in_vehicle(c) {
            arm_in_vehicle(c);
        }
    }
    if r8(got(STANDARD_MESSAGES)) != 0 {
        sound(c, 0x5e, 0);
    }
}

/// Opacity of a message shown from `from` to `to`, fading in and out over half a second.
fn fade(now: u32, from: u32, to: u32) -> u32 {
    let ramp = |d: u32| ((d.wrapping_mul(255) as u64 * 0x1062_4dd3) >> 37) as u32;
    if now < from || to < now {
        0
    } else if from.wrapping_add(500) > now {
        ramp(now - from)
    } else if to.wrapping_sub(500) >= now {
        255
    } else {
        ramp(to - now)
    }
}

// Init
change!(G_3bd888, G_3bd888_orig, None, |a| [(got(STATUS), 2)], |c| { w16(got(STATUS), 0) });
// Update
effect!(G_3bd898, |c, a| { update(c) });
// DealWithWeaponChangeAtEndOfFrenzy
effect!(G_3bda48, |c, a| { deal_with_weapon_change(c) });
// CalcFade(u32, u32, u32)
change!(G_3be2a4, G_3be2a4_orig, W0, |a| [], |c| { c.x[0] = fade(c.w(0), c.w(1), c.w(2)) as u64 });
// ReadStatus
change!(G_3be634, G_3be634_orig, W0, |a| [], |c| { c.x[0] = status() as u64 });
// FrenzyOnGoing
change!(G_3be644, G_3be644_orig, W0, |a| [], |c| { c.x[0] = (status() == 1) as u64 });
// ResetOnPlayerDeath
effect!(G_3be65c, |c, a| {
    if status() == 1 {
        end(3, global(NOW));
        call(c, DEAL_WITH_WEAPON_CHANGE, &[]);
    }
});
// RegisterKillByPlayer(CPed *, eWeaponType, bool)
effect!(G_3be6a8, |c, a| { kill_by_player(c, a.x[0], a.w(1), a.w(2) & 1 != 0) });
// RegisterKillNotByPlayer(CPed *, eWeaponType)
change!(G_3be850, G_3be850_orig, None, |a| [(got(0x7fa340), 4)], |c| { bump(got(0x7fa340)) });
// RegisterCarBlownUpByPlayer(CVehicle *)
effect!(G_3be868, |c, a| { car_blown_up(c, a.x[0]) });
// StartMultiplayerFrenzy(eWeaponType, int)
effect!(G_3be968, |c, a| { start_multiplayer(c, a.w(0), a.w(1)) });
// StartFrenzy(eWeaponType, int time, u16 kills, int model, u16 *message, int, int, int, bool, bool)
effect!(G_3bec7c, |c, a| {
    let sp = a.x[31];
    start(c, Frenzy {
        weapon: a.w(0),
        time: a.w(1),
        kills: a.w(2),
        models: [a.w(3), a.w(5), a.w(6), a.w(7)],
        message: a.x[4],
        standard: r8(sp) & 1,
        head_shot_only: r8(sp + 8) & 1,
    })
});
// ResetModelsKilledByPlayer
change!(G_3bf01c, G_3bf01c_orig, None, |a| [(got(REGISTERED_KILLS), 0x1e0)], |c| {
    core::ptr::write_bytes(got(REGISTERED_KILLS) as *mut u8, 0, 0x1e0);
});
// QueryModelsKilledByPlayer(int)
change!(G_3bf068, G_3bf068_orig, W0, |a| [], |c| {
    c.x[0] = r16(got(REGISTERED_KILLS).wrapping_add((c.w(0) as i32 as i64 * 2) as u64)) as u64;
});
