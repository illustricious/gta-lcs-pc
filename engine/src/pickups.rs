//! CPickups, rewritten from libGame.so 2.4.379 (behaviour unchanged).
//! Not ported: DoPickUpEffects (very large) and RenderPickUpText (font rendering).
//!
//! aPickUps: 0x150 entries of 0x58: +0 CVector position, +0x10 value, +0x18 CObject *, +0x20 second object, +0x28
//! quantity, +0x2c timer, +0x30 u16 money, +0x32 u16 model, +0x34 u16 reference count, +0x36 name[8], +0x3e type,
//! +0x3f removed, +0x40 flags. A pickup id is slot | reference count << 16. Only the first 0x140 slots are used for
//! ordinary pickups.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, call_ptr, fcvtzu, fma, sqrt};
use crate::mem::*;
use crate::pathfind::push;

const SIZE: u64 = 0x58;
const COUNT: u64 = 0x150;
const GOT_PICKUPS: u64 = 0x7fb158;
const GOT_NUM_MESSAGES: u64 = 0x7fb160;
const GOT_COLLECTED: u64 = 0x7fb168;
const GOT_COLLECTED_INDEX: u64 = 0x7fb170;
const GOT_BUTTON_BUFFER: u64 = 0x7fb178;
const GOT_ON_WEAPON: u64 = 0x7f95c0;
const GOT_OBJECT_POOL: u64 = 0x7f9a40;
const GOT_TIME: u64 = 0x7f9208;
const GOT_FRAME: u64 = 0x7f96c0;
const GOT_PLAYER_IN_FOCUS: u64 = 0x7f9118;
const GOT_PLAYERS: u64 = 0x7f9120;
const GOT_MODEL_INDICES: u64 = 0x7f9608;
const GOT_NUM_MODELS: u64 = 0x7f8fa0;
const GOT_MODEL_INFOS: u64 = 0x7f8fb0;
const GOT_CAMERA: u64 = 0x7f9190;
const GOT_AUDIO: u64 = 0x7f9098;
const GOT_SHADOW_TEX: u64 = 0x7f9870;
const CAR_HANDLING_KEY: u64 = 0x1dcb54;

const GET_PAD: u64 = 0x343870;
const PICKUP_JUST_DOWN: u64 = 0x346758;
const FIND_PLAYER_PED: u64 = 0x354150;
const FIND_PLAYER_VEHICLE: u64 = 0x354114;
const PICKUP_UPDATE: u64 = 0x3d499c;
const GIVE_OBJECT: u64 = 0x3d594c;
const PROCESS_GUN_SHOT: u64 = 0x3d64a8;
const WORLD_ADD: u64 = 0x37359c;
const WORLD_REMOVE: u64 = 0x373250;
const GROUND_Z: u64 = 0x37ba70;
const WEAPON_INFO: u64 = 0x51594c;
const MODEL_WEAPON_INFO: u64 = 0x4b5864;
const RANDOM: u64 = 0x2e0ae8;
const SINF: u64 = 0x7c92a0;
const COSF: u64 = 0x7c92c0;
const PLAY_FRONT_END: u64 = 0x30fae8;
const SET_WANTED: u64 = 0x460e30;
const GIVE_HANDLING: u64 = 0x461960;
const THE_TEXT: u64 = 0x340ba0;
const TEXT_GET: u64 = 0x4c3728;
const BIG_MESSAGE: u64 = 0x4bfc30;
const STATIC_SHADOW: u64 = 0x4926e4;
const CORONA: u64 = 0x46e070;

unsafe fn pickups() -> u64 {
    got(GOT_PICKUPS)
}

/// The slot of an id, sign extended like the original.
unsafe fn entry(i: i32) -> u64 {
    pickups().wrapping_add((i as i64 * SIZE as i64) as u64)
}

/// The entry of a pickup id whose reference count still matches.
unsafe fn valid(id: u32) -> Option<u64> {
    if id == u32::MAX {
        return None;
    }
    let p = pickups() + (id & 0xffff) as u64 * SIZE;
    if r16(p + 0x34) as u32 == id >> 16 { Some(p) } else { None }
}

unsafe fn distance(p: u64, pos: u64) -> f32 {
    let dy = rf32(p + 4) - rf32(pos + 4);
    let dx = rf32(p) - rf32(pos);
    let dz = rf32(p + 8) - rf32(pos + 8);
    sqrt(fma(dz, dz, fma(dx, dx, dy * dy)))
}

/// Append slot `i` to the ring of collected pickups.
unsafe fn collect(i: u32, p: u64) {
    let cursor = got(GOT_COLLECTED_INDEX);
    let at = r16(cursor) as u32;
    let v = i | (r16(p + 0x34) as u32) << 16;
    w32(got(GOT_COLLECTED) + at as u64 * 4, v);
    w16(cursor, if (at + 1) & 0xffff > 0x13 { 0 } else { (at + 1) as u16 });
}

fn next_count(v: u16) -> u16 {
    if v >= 0xfffe { 1 } else { v + 1 }
}

// ---------------------------------------------------------------- state

change!(G_3d4780, G_3d4780_orig, None,
    |a| [(got(GOT_PICKUPS), (COUNT * SIZE) as usize), (got(GOT_NUM_MESSAGES), 2), (got(GOT_COLLECTED), 0x50),
         (got(GOT_COLLECTED_INDEX), 2)],
    |c| {
    w16(got(GOT_NUM_MESSAGES), 0);
    for i in 0..COUNT {
        let p = pickups() + i * SIZE;
        w8(p + 0x3e, 0);
        w16(p + 0x34, 1);
        w8(p + 0x41, 0);
        w64(p + 0x20, 0);
        w64(p + 0x18, 0);
        w8(p + 0x54, 0xff);
    }
    core::ptr::write_bytes(got(GOT_COLLECTED) as *mut u8, 0, 0x50);
    w16(got(GOT_COLLECTED_INDEX), 0);
});

// AddToCollectedPickupsArray(int)
change!(G_3d55d4, G_3d55d4_orig, None, |a| [(got(GOT_COLLECTED), 0x50), (got(GOT_COLLECTED_INDEX), 2)], |c| {
    collect(c.w(0), entry(c.w(0) as i32));
});

// GetNewUniquePickupIndex(int)
change!(G_3d5f60, G_3d5f60_orig, W0, |a| [(entry(a.w(0) as i32) + 0x34, 2)], |c| {
    let p = entry(c.w(0) as i32);
    let v = next_count(r16(p + 0x34));
    w16(p + 0x34, v);
    c.set_w(0, c.w(0) | (v as u32) << 16);
});

// IsPickUpPickedUp(int)
change!(G_3d618c, G_3d618c_orig, W0, |a| [(got(GOT_COLLECTED), 0x50)], |c| {
    let id = c.w(0);
    let list = got(GOT_COLLECTED);
    let mut found = 0;
    for k in 0..20u64 {
        if r32(list + 4 * k) == id {
            w32(list + 4 * k, 0);
            found = 1;
            break;
        }
    }
    c.set_w(0, found);
});

// GetActualPickupIndex(int)
change!(G_3d6398, G_3d6398_orig, W0, |a| [], |c| {
    let id = c.w(0);
    let r = if valid(id).is_some() { id & 0xffff } else { u32::MAX };
    c.set_w(0, r);
});

// GetValue(int), SetValue(int, float)
change!(G_3d63c8, G_3d63c8_orig, S0, |a| [], |c| {
    let v = match valid(c.w(0)) {
        Some(p) => rf32(p + 0x10),
        None => 0.0,
    };
    c.set_s(0, v);
});
change!(G_3d6408, G_3d6408_orig, None,
    |a| [(match valid(a.w(0)) { Some(p) => p + 0x10, None => 0 }, 4)], |c| {
    if let Some(p) = valid(c.w(0)) {
        w32f(p + 0x10, c.s(0));
    }
});

// CanPickUpInCar(unsigned model)
change!(G_3d663c, G_3d663c_orig, W0, |a| [], |c| {
    let g = r64(got(GOT_MODEL_INDICES));
    let model = c.w(0);
    let yes = [0x124u64, 0x128, 0x116, 0x118, 0x110, 0x112, 0x114].iter().any(|&at| r16(g + at) as u32 == model);
    c.set_w(0, yes as u32);
});

// FindPickUpForThisObject(CObject *)
change!(G_3d828c, G_3d828c_orig, X0, |a| [], |c| {
    let object = c.x[0];
    let mut found = 0;
    for i in 0..COUNT {
        let p = pickups() + i * SIZE;
        if r8(p + 0x3e) != 0 && (r64(p + 0x18) == object || r64(p + 0x20) == object) {
            found = p;
            break;
        }
    }
    c.x[0] = found;
});

// TestForPickupsInBubble(CVector, float radius)
change!(G_3d96a0, G_3d96a0_orig, W0, |a| [], |c| {
    let (pos, r) = (c.x[0], c.s(0));
    let near = (0..COUNT).any(|i| distance(pickups() + i * SIZE, pos) < r);
    c.set_w(0, near as u32);
});

// PassTime(unsigned milliseconds)
change!(G_3d9734, G_3d9734_orig, None, |a| [(got(GOT_PICKUPS), (COUNT * SIZE) as usize)], |c| {
    for i in 0..COUNT {
        let p = pickups() + i * SIZE;
        if r8(p + 0x3e) | 0x10 != 0x10 {
            w32(p + 0x2c, r32(p + 0x2c).saturating_sub(c.w(0)));
        }
    }
});

// ---------------------------------------------------------------- frame update

effect!(G_3d47f0, |c, a| {
    let pad = call(c, GET_PAD, &[0]).0;
    let down = call(c, PICKUP_JUST_DOWN, &[pad]).0 & 1 != 0;
    let buffer = got(GOT_BUTTON_BUFFER);
    let left = (r32(buffer) as i32).wrapping_sub(1).max(0);
    w32(buffer, if down { 6 } else { left as u32 });
    let on_weapon = got(GOT_ON_WEAPON);
    let v = r32(on_weapon) as i32;
    if v != 0 {
        w32(on_weapon, v.wrapping_sub(1).max(0) as u32);
    }
    // a sixth of the slots each frame, then the 16 extra ones
    let start = (r32(got(GOT_FRAME)) % 6) as u64 * 0x35;
    for i in (start..start + 0x35).chain(0x140..0x150) {
        let p = pickups() + i * SIZE;
        if r8(p + 0x3e) == 0 {
            continue;
        }
        let ped = call(c, FIND_PLAYER_PED, &[]).0;
        let vehicle = call(c, FIND_PLAYER_VEHICLE, &[]).0;
        let player = r8(got(GOT_PLAYER_IN_FOCUS)) as u64;
        if call(c, PICKUP_UPDATE, &[p, ped, vehicle, player]).0 & 1 != 0 {
            collect(i as u32, p);
        }
    }
});

// ---------------------------------------------------------------- creating and removing

/// CPickups::GenerateNewOne(position, model, type, quantity, money, flag, name) -> id, -1 when there is no room.
unsafe fn generate(c: *mut Cpu, pos: u64, model: u32, ty: u32, quantity: u32, money: u32, flag: u32, name: u64) -> u32 {
    let pool = r64(got(GOT_OBJECT_POOL));
    let size = ri32(pool + 0x10);
    let mut used = 0i32;
    if size >= 1 {
        let marks = r64(pool + 8);
        for i in 0..size as u64 {
            used += (r8(marks + i) & 0x80 == 0) as i32;
        }
    }
    if size.wrapping_sub(used) < 8 {
        return u32::MAX;
    }
    let t = ty & 0xff;
    let base = pickups();
    let kind = |i: u64| unsafe { r8(base + i * SIZE + 0x3e) };
    let mut slot = None;
    if t == 0xb || t == 0xd || flag & 1 != 0 {
        slot = (0..COUNT).rev().find(|&i| kind(i) == 0);
    }
    let slot = slot
        .or_else(|| (0..0x140).find(|&i| kind(i) == 0))
        .or_else(|| (0..0x140).find(|&i| kind(i) == 8))
        .or_else(|| (0..0x140).find(|&i| kind(i) & 0xfe == 4));
    let Some(slot) = slot else { return u32::MAX };
    let p = base + slot * SIZE;
    let old_flags = r8(p + 0x40);
    w8(p + 0x3f, 0);
    w16(p + 0x30, money as u16);
    w32(p + 0x28, quantity);
    let time = r32(got(GOT_TIME));
    w32(p + 0x10, 0);
    w8(p + 0x54, 0xff);
    w8(p + 0x40, (old_flags & 0xfc) | (flag & 1) as u8);
    w8(p + 0x3e, t as u8);
    w32(p + 0x2c, time);
    let life = match t {
        4 => Some(20000),
        5 => Some(120000),
        8 => Some(22000),
        20 => Some(quantity.wrapping_mul(1000)),
        9 | 10 => {
            w8(p + 0x3e, 9);
            Some(1500)
        }
        11 | 12 => {
            w8(p + 0x3e, 0xb);
            Some(1500)
        }
        _ => None,
    };
    if let Some(life) = life {
        w32(p + 0x2c, time.wrapping_add(life));
    }
    w16(p + 0x32, model as u16);
    if name != 0 {
        // strncpy(p + 0x36, name, 8)
        let mut end = false;
        for i in 0..8u64 {
            let ch = if end { 0 } else { r8(name + i) };
            end |= ch == 0;
            w8(p + 0x36 + i, ch);
        }
    } else {
        w8(p + 0x36, 0);
    }
    for at in [0u64, 4, 8, 0xc] {
        w32(p + at, r32(pos + at));
    }
    call(c, GIVE_OBJECT, &[p, p + 0x18, p + 0x20, u32::MAX as u64, u32::MAX as u64]);
    let object = r64(p + 0x18);
    if object != 0 {
        call(c, WORLD_ADD, &[object]);
    }
    let extra = r64(p + 0x20);
    if extra != 0 {
        call(c, WORLD_ADD, &[extra]);
    }
    let count = next_count(r16(p + 0x34));
    w16(p + 0x34, count);
    slot as u32 | (count as u32) << 16
}

effect!(G_3d5620, |c, a| {
    let r = generate(c, a.x[0], a.w(1), a.w(2), a.w(3), a.w(4), a.w(5), a.x[6]);
    (*c).set_w(0, r);
});

unsafe fn weapon_info(c: *mut Cpu, weapon: u64) -> u64 {
    call(c, WEAPON_INFO, &[weapon]).0
}

// GenerateNewOne_WeaponType(position, weapon, type, quantity, flag, name)
effect!(G_3d5f94, |c, a| {
    let (sp, old) = push(c, 0x20);
    core::ptr::copy_nonoverlapping(a.x[0] as *const u8, sp as *mut u8, 16);
    let info = weapon_info(c, a.x[1]);
    let model = r32(info + 0x58);
    let r = generate(c, sp, model, a.w(2), a.w(3), 0, a.w(4), a.x[5]);
    (*c).x[31] = old;
    (*c).set_w(0, r);
});

// ModelForWeapon(weapon)
effect!(G_3d6024, |c, a| {
    let info = weapon_info(c, a.x[0]);
    (*c).set_w(0, r32(info + 0x58));
});

// TryToMerge_WeaponType(position, weapon, type, quantity, flag)
effect!(G_3d603c, |c, a| {
    let info = weapon_info(c, a.x[1]);
    let model = r32(info + 0x58);
    let mut merged = 0;
    for i in 0..COUNT {
        let p = pickups() + i * SIZE;
        if r8(p + 0x3e) as u32 == a.w(2) & 0xff && r16(p + 0x32) as u32 == model && distance(p, a.x[0]) < 7.5 {
            w32(p + 0x28, r32(p + 0x28).wrapping_add(a.w(3)));
            merged = 1;
            break;
        }
    }
    (*c).set_w(0, merged);
});

/// The model info of a model index as the pickup code looks it up (0 when out of range).
unsafe fn model_info(model: i32) -> u64 {
    if model >= 0 && ri32(got(GOT_NUM_MODELS)) > model {
        r64(r64(got(GOT_MODEL_INFOS)) + model as u64 * 8)
    } else {
        0
    }
}

/// The weapon a pickup model stands for (0 = none).
unsafe fn weapon_for_model(c: *mut Cpu, model: i32) -> u64 {
    let g = r64(got(GOT_MODEL_INDICES));
    if r16(g + 0x11c) as i32 == model {
        return 0x26;
    }
    if r16(g + 0x120) as i32 == model {
        return 0x25;
    }
    if r16(g + 0x11a) as i32 == model {
        return 0x26;
    }
    if model == -1 {
        return 0;
    }
    let info = model_info(model);
    call(c, MODEL_WEAPON_INFO, &[info]).0
}

// WeaponForModel(int)
effect!(G_3d6108, |c, a| {
    let w = weapon_for_model(c, a.w(0) as i32);
    (*c).x[0] = w;
});

/// Take the object in the field at `at` out of the world and delete it. False when the field is empty.
unsafe fn destroy(c: *mut Cpu, at: u64) -> bool {
    let object = r64(at);
    if object == 0 {
        return false;
    }
    call(c, WORLD_REMOVE, &[object]);
    let object = r64(at);
    if object != 0 {
        let f = r64(r64(object) + 0x18);
        call_ptr(c, f, &[object]);
    }
    true
}

unsafe fn remove(c: *mut Cpu, p: u64) {
    if destroy(c, p + 0x18) {
        w64(p + 0x18, 0);
    }
    if destroy(c, p + 0x20) {
        w64(p + 0x20, 0);
    }
    w16(p + 0x3e, 0x100); // type none, removed
}

// RemovePickUp(int id)
effect!(G_3d62e4, |c, a| {
    if let Some(p) = valid(a.w(0)) {
        remove(c, p);
    }
});

// RemoveUnnecessaryPickups(CVector const&, float radius): dropped weapons and money near a point
effect!(G_3d8d20, |c, a| {
    let base = pickups();
    for i in 0..COUNT {
        let p = base + i * SIZE;
        let t = r8(p + 0x3e);
        if (t == 8 || t == 4) && distance(p, a.x[0]) < a.s(0) {
            remove(c, p);
        }
    }
});

// DetonateMinesHitByGunShot(CVector *from, CVector *to)
effect!(G_3d6444, |c, a| {
    let base = pickups();
    for i in 0..0x140 {
        let p = base + i * SIZE;
        if r8(p + 0x3e) == 0xc {
            call(c, PROCESS_GUN_SHOT, &[p, a.x[0], a.x[1]]);
        }
    }
});

// RemoveAllPickupsOfACertainWeaponGroupWithNoAmmo(weapon)
effect!(G_3d977c, |c, a| {
    let group = r32(weapon_info(c, a.x[0]) + 0x60);
    if group.wrapping_sub(4) > 2 {
        return;
    }
    let base = pickups();
    for i in 0..COUNT {
        let p = base + i * SIZE;
        if r8(p + 0x3e).wrapping_sub(3) as u32 > 2 {
            continue;
        }
        let object = r64(p + 0x18);
        if object == 0 {
            continue;
        }
        let weapon = weapon_for_model(c, ri16(object + 0x7c) as i32);
        if r32(weapon_info(c, weapon) + 0x60) != group || r32(p + 0x28) != 0 {
            continue;
        }
        call(c, WORLD_REMOVE, &[r64(p + 0x18)]);
        let object = r64(p + 0x18);
        if object != 0 {
            let f = r64(r64(object) + 0x18);
            call_ptr(c, f, &[object]);
        }
        w64(p + 0x18, 0);
        w16(p + 0x3e, 0x100);
    }
});

// CreateSomeMoney(CVector position, int amount): up to four money pickups scattered around
effect!(G_3d8ef8, |c, a| {
    let pos = a.x[0];
    let amount = a.w(1) as i32;
    let n = (amount / 30).min(3);
    if n < 0 {
        return;
    }
    let mut left = n + 1;
    let each = amount / left;
    let scale = f32::from_bits(0x3cc9_0fdb);
    loop {
        let r = call(c, RANDOM, &[]).0 as u32;
        let s = call_f(c, SINF, &[], &[(r & 0xff) as f32 * scale]).1;
        w32f(pos, fma(s, 1.5, rf32(pos)));
        let r = call(c, RANDOM, &[]).0 as u32;
        let s = call_f(c, COSF, &[], &[(r & 0xff) as f32 * scale]).1;
        let (x, y, z) = (rf32(pos), rf32(pos + 4), rf32(pos + 8));
        let y = fma(s, 1.5, y);
        w32f(pos + 4, y);
        let (sp, old) = push(c, 0x30);
        let found = sp + 0x20;
        let ground = call_f(c, GROUND_Z, &[found], &[x, y, z]).1 + 0.5;
        w32f(pos + 8, ground);
        if r8(found) != 0 {
            let model = r16(r64(got(GOT_MODEL_INDICES)) + 0x7a) as u32;
            let xy = r64(pos);
            let w = r32(pos + 0xc);
            w64(sp, xy);
            w32f(sp + 8, ground);
            w32(sp + 0xc, w);
            let r = call(c, RANDOM, &[]).0 as u32;
            generate(c, sp, model, 8, (r & 3).wrapping_add(each as u32), 0, 0, 0);
        }
        (*c).x[31] = old;
        left -= 1;
        if left == 0 {
            break;
        }
    }
});

// ---------------------------------------------------------------- using

// GivePlayerGoodiesWithPickUpMI(model, player)
effect!(G_3d7204, |c, a| {
    let player = a.w(1) as i32;
    let idx = if player > 0 { player as i64 } else { r8(got(GOT_PLAYER_IN_FOCUS)) as i64 };
    let g = r64(got(GOT_MODEL_INDICES));
    let model = a.w(0) & 0xffff;
    let players = got(GOT_PLAYERS);
    let ped = r64(players.wrapping_add((idx * 0x1a0) as u64));
    let info = players.wrapping_add((player as i64 * 0x1a0) as u64); // indexed by the argument itself
    let is = |at: u64| unsafe { r16(g + at) as u32 == model };
    let audio = got(GOT_AUDIO);
    let mut sound = 0u64;
    let mut handled = 1u32;
    if is(0x11a) {
        let saved = r32(ped + 0xc30);
        w8(ped + 0xc6f, 1);
        let time = r32(got(GOT_TIME));
        w32(ped + 0xc2c, saved);
        w32(ped + 0xc68, time.wrapping_add(20000));
        sound = 0x52;
    } else if is(0x11c) {
        w32f(ped + 0x5a4, r8(info + 0x190) as f32);
        sound = 0x53;
    } else if is(0x11e) {
        sound = 0x54;
    } else if is(0x120) {
        w32f(ped + 0x5a0, r8(info + 0x18f) as f32);
        sound = 0x4f;
    } else if is(0x122) {
        sound = 0x54;
    } else if is(0x124) {
        let p = call(c, FIND_PLAYER_PED, &[]).0;
        let level = (r32(p + 0x948) as i32).wrapping_sub(1).max(0);
        call(c, SET_WANTED, &[ped, level as u32 as u64]);
        sound = 0x54;
    } else if is(0x126) {
        sound = 0x54;
    } else if is(0x116) {
        call(c, FIND_PLAYER_PED, &[]);
    } else if is(0x118) {
        if r8(ped + 0x618) != 0 {
            let text = call(c, THE_TEXT, &[]).0;
            let line = call(c, TEXT_GET, &[text, G + CAR_HANDLING_KEY]).0;
            call(c, BIG_MESSAGE, &[line, 1000, 1]);
            let p = call(c, FIND_PLAYER_PED, &[]).0;
            call(c, GIVE_HANDLING, &[p, 30000]);
        }
    } else {
        handled = 0;
    }
    if sound != 0 {
        call(c, PLAY_FRONT_END, &[audio, sound, 0]);
    }
    (*c).set_w(0, handled);
});

// ---------------------------------------------------------------- glow effects

/// The effects of one kind of pickup: the pulse of its shadow and light, then how fast it spins.
struct Glow {
    reach: f32,
    pulse_mask: u32,
    pulse_step: u32,
    swing: f32,
    bias: f32,
    scale: f32,
    spin_mask: u32,
    spin_step: u32,
    corona_height: f32,
    corona_range: f32,
    shadow: fn(u64) -> [u64; 3],
    corona: fn(u64) -> [u64; 3],
}

/// DoCollectableEffects, DoMoneyEffects and DoMineEffects differ only in the numbers above.
unsafe fn glow(c: *mut Cpu, e: u64, g: &Glow) {
    let camera = got(GOT_CAMERA);
    let (x, y) = (rf32(e + 0x40), rf32(e + 0x44));
    let zw = r64(e + 0x48);
    let dy = rf32(camera + 0x34) - y;
    let dx = rf32(camera + 0x30) - x;
    let dz = rf32(camera + 0x38) - f32::from_bits(zw as u32);
    let d = sqrt(fma(dz, dz, fma(dx, dx, dy * dy)));
    let time = got(GOT_TIME);
    if d < g.reach {
        let t = r32(time).wrapping_add(e as u32) & g.pulse_mask;
        let s = call_f(c, SINF, &[], &[t as f32 * f32::from_bits(g.pulse_step)]).1;
        let mut v = fma(s, g.swing, g.bias);
        v = (g.reach - d) * v;
        v = v / g.reach;
        let v = fcvtzu(v * g.scale);
        let v = if v < 0xff { v as u64 } else { 0xff };
        let (sp, old) = push(c, 0x40);
        let pos = sp + 0x30;
        w32f(pos, x);
        w32f(pos + 4, y);
        w64(pos + 8, zw);
        let tex = r64(got(GOT_SHADOW_TEX));
        let rgb = (g.shadow)(v);
        call_f(c, STATIC_SHADOW, &[e, 2, tex, pos, 0, rgb[0], rgb[1], rgb[2]], &[2.0, 0.0, 0.0, -2.0, 4.0, 1.0, 40.0, 0.0]);
        let rgb = (g.corona)(v);
        call_f(c, CORONA, &[e, rgb[0], rgb[1], rgb[2], 0xff, pos, 5, 0], &[g.corona_height, g.corona_range, 0.0, 1.5]);
        (*c).x[31] = old;
    }
    let t = r32(time) & g.spin_mask;
    let angle = t as f32 * f32::from_bits(g.spin_step);
    let sin = call_f(c, SINF, &[], &[angle]).1;
    let cos = call_f(c, COSF, &[], &[angle]).1;
    w32(e + 0x18, 0);
    w32(e + 0x28, 0);
    w64(e + 0x30, 0);
    w32f(e + 0x10, cos);
    w32f(e + 0x14, sin);
    w32f(e + 0x38, 1.0);
    w32f(e + 0x20, -sin);
    w32f(e + 0x24, cos);
}

const COLLECTABLE: Glow = Glow {
    reach: 14.0,
    pulse_mask: 0x7ff,
    pulse_step: 0x3b48_f5c3,
    swing: 0.5,
    bias: 0.5,
    scale: 255.0,
    spin_mask: 0xfff,
    spin_step: 0x3ac8_51ec,
    corona_height: -0.6,
    corona_range: 40.0,
    shadow: |v| [v, v, v],
    corona: |v| [v, v, v],
};
const MONEY: Glow = Glow {
    reach: 20.0,
    pulse_mask: 0x3ff,
    pulse_step: 0x3bc8_f5c3,
    swing: 0.2,
    bias: 0.3,
    scale: 64.0,
    spin_mask: 0x7ff,
    spin_step: 0x3b48_51ec,
    corona_height: -0.4,
    corona_range: 40.0,
    shadow: |v| [0, v, 0],
    corona: |v| [0, v, 0],
};
const MINE: Glow = Glow {
    reach: 20.0,
    pulse_mask: 0x1ff,
    pulse_step: 0x3c48_f5c3,
    swing: 0.5,
    bias: 0.5,
    scale: 64.0,
    spin_mask: 0x3ff,
    spin_step: 0x3bc8_51ec,
    corona_height: -0.6,
    corona_range: 60.0,
    shadow: |v| [v, 0, 0],
    corona: |v| [v, 0, 0],
};

effect!(G_3d82d8, |c, a| {
    glow(c, a.x[0], &COLLECTABLE);
});
effect!(G_3d84c8, |c, a| {
    glow(c, a.x[0], &MONEY);
});
effect!(G_3d86c0, |c, a| {
    glow(c, a.x[0], &MINE);
});
