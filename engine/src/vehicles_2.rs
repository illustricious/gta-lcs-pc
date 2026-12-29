//! CCarCtrl choosing and counting, passengers, damage and tyres of vehicles, the boat wake (libGame.so 2.4.379).

use crate::cpu::Cpu;
use crate::guest::{call, call_ptr, fma, sqrt};
use crate::mem::*;

const APPLY_TURN_FORCE: u64 = 0x7cee30;
const APPLY_MOVE_FORCE: u64 = 0x7cee20;
const DOOR_STATUS: u64 = 0x7caa60;
const CAN_DAMAGE_DOORS: u64 = 0x7d7060;
const SET_DOOR_STATUS: u64 = 0x7d3f00;
const SPAWN_COMPONENT: u64 = 0x7d7050;
const FOR_ALL_OBJECTS: u64 = 0x7d5310;
const PANEL_STATUS: u64 = 0x7d7030;
const PLAY_ONE_SHOT: u64 = 0x7cb710;
const WINDSCREEN_SHATTERS: u64 = 0x7d5fd0;
const WHEEL_STATUS: u64 = 0x7caa20;
const SET_WHEEL_STATUS: u64 = 0x7ce600;
const TO_REAL_PHYSICS: u64 = 0x7cee90;
const RANDOM_REAL: u64 = 0x7c92d0;
const RANDOM: u64 = 0x7c9330;
const RESET_DAMAGE: u64 = 0x7d6f40;
const FOR_ALL_ELEMENTS: u64 = 0x7c9670;
const VEHICLE_VALID: u64 = 0x7ccf10;
const REGISTER_EVENT: u64 = 0x7ccff0;
const FIND_PLAYER_PED: u64 = 0x7c9de0;
const FIND_PLAYER_VEHICLE: u64 = 0x7ca670;
const FIND_PLAYER_COORS: u64 = 0x7c9e40;
const SWAT_REQUIRED: u64 = 0x7d0320;
const FBI_REQUIRED: u64 = 0x7d0330;
const ARMY_REQUIRED: u64 = 0x7d0340;
const POSSIBLY_REMOVE: u64 = 0x7d1fe0;
const CENTRE_OF_WORLD: u64 = 0x7cf1f0;
const CULL_RANGE: u64 = 0x7d1ff0;
const ROADBLOCK_COPS: u64 = 0x7d2000;
const CHASE_CAR: u64 = 0x7d20a0;
const FOLLOW_PATH: u64 = 0x7d20b0;
const RANDOMLY: u64 = 0x7d20c0;
const KNOCK_OFF_RIDER: u64 = 0x7d4b80;

const OBJECT_CALLBACK: u64 = 0x7fcaa8; // GOT
const GLASS_CALLBACK: u64 = 0x7fc748; // GOT
const ELEMENT_CALLBACK: u64 = 0x7fc6b8; // GOT
const AUDIO: u64 = 0x7f9098; // GOT
const BURST_COUNT: u64 = 0x7fa390; // GOT
const CAR_BURST_PUSH: u64 = 0x7fcb60; // GOT
const BIKE_BURST_PUSH: u64 = 0x7fcbb8; // GOT
const BIKE_BURST_FALL: u64 = 0x7fcbc0; // GOT
const BIKE_BURST_FALL_STOPPED: u64 = 0x7fcbc8; // GOT
const WAKE_GAP: u64 = 0x7fcbf8; // GOT
const WAKE_AGE: u64 = 0x7fcc00; // GOT
const MODEL_COUNT: u64 = 0x7f8fa0; // GOT
const MODELS: u64 = 0x7f8fb0; // GOT
const TRACKS: u64 = 0x7f9718; // GOT
const VEHICLE_POOL: u64 = 0x7f9720; // GOT
const PLAYER_STORE: u64 = 0x7f9060; // GOT
const PLAYER_IN_FOCUS: u64 = 0x7f9118; // GOT
const PATHS: u64 = 0x7f9338; // GOT
const LOAD_ARRAY: u64 = 0x7fa890; // GOT
const LOAD_COUNTS: u64 = 0x7fa898; // GOT
const USED_COUNTS: u64 = 0x7faec8; // GOT
const RATING_SUMS: u64 = 0x7faed0; // GOT
const RATING_COUNTS: u64 = 0x7faed8; // GOT
const RATING_MODELS: u64 = 0x7faee0; // GOT
const INTERESTING: u64 = 0x7faf00; // GOT
const MISSION_CARS: u64 = 0x7faea0; // GOT
const COUNT_CIVILIAN: u64 = 0x7f9ef8; // GOT
const COUNT_POLICE: u64 = 0x7faea8; // GOT
const COUNT_2: u64 = 0x7faeb0; // GOT
const COUNT_3: u64 = 0x7faf08; // GOT
const UP_RIGHT: u64 = 0x2326f8;
const UP_FORWARD: u64 = 0x232e60;

const VEHICLE_SIZE: u64 = 0x7b0;

unsafe fn random(c: *mut Cpu) -> u32 {
    call(c, RANDOM, &[]).0 as u32
}

/// ApplyMoveForce (3 floats) or ApplyTurnForce (6 floats).
unsafe fn force(c: *mut Cpu, function: u64, this: u64, values: &[f32]) {
    for (i, v) in values.iter().enumerate() {
        (*c).set_s(i, *v);
    }
    call(c, function, &[this]);
}

/// What boarding a car does to it: the ped's weight tips it.
unsafe fn boarding_force(c: *mut Cpu, this: u64, ped: u64) {
    let mass = rf32(ped + 0xf0);
    let v = if r32(this + 0x3a8) == 5 {
        let k = mass * f32::from_bits(0xbca3_d70a);
        let tenth = f32::from_bits(0xbdcc_cccd);
        [
            rf32(this + 0x30) * k,
            k * rf32(this + 0x34),
            k * rf32(this + 0x38),
            rf32(this + 0x20) * tenth,
            rf32(this + 0x24) * tenth,
            rf32(this + 0x28) * tenth,
        ]
    } else {
        let z = mass * f32::from_bits(0xbe4c_cccd);
        [0.0, 0.0, z, rf32(ped + 0x40) - rf32(this + 0x40), rf32(ped + 0x44) - rf32(this + 0x44), 0.0]
    };
    force(c, APPLY_TURN_FORCE, this, &v);
}

unsafe fn take_seat(this: u64, seat: u64, ped: u64) {
    w64(this + 0x250 + seat * 8, ped);
    w8(this + 0x290, r8(this + 0x290).wrapping_add(1));
}

unsafe fn add_passenger(c: *mut Cpu, this: u64, ped: u64) -> u64 {
    boarding_force(c, this, ped);
    for seat in 0..r8(this + 0x294) as u64 {
        if r64(this + 0x250 + seat * 8) == 0 {
            take_seat(this, seat, ped);
            return 1;
        }
    }
    0
}

// bool CVehicle::AddPassenger(CPed *)
effect!(G_4f8900, |c, a| { (*c).x[0] = add_passenger(c, a.x[0], a.x[1]) });

// bool CVehicle::AddPassenger(CPed *, unsigned char)
effect!(G_4f8a14, |c, a| {
    let (this, ped, seat) = (a.x[0], a.x[1], a.x[2] as u8);
    (*c).x[0] = if r8(this + 0x2ce) & 2 != 0 {
        add_passenger(c, this, ped)
    } else {
        boarding_force(c, this, ped);
        if r8(this + 0x294) > seat && r64(this + 0x250 + seat as u64 * 8) == 0 {
            take_seat(this, seat as u64, ped);
            1
        } else {
            0
        }
    };
});

unsafe fn for_all_objects(c: *mut Cpu, node: u64, callback: u64, data: u64) {
    call(c, FOR_ALL_OBJECTS, &[node, got(callback), data]);
}

unsafe fn mark_damaged(this: u64) {
    w32(this + 0x2cd, r32(this + 0x2cd) | 0x20000);
}

// void CAutomobile::SetDoorDamage(int, eDoors, bool)
effect!(G_4c77c4, |c, a| {
    let (this, component, door, keep) = (a.x[0], a.w(1), a.w(2), a.w(3) & 1 != 0);
    let manager = this + 0x3b0;
    let status = call(c, DOOR_STATUS, &[manager, door as u64]).0 as u32;
    let slot = this.wrapping_add((component as i32 as i64 * 8) as u64) + 0x4c0;
    if r64(slot) == 0 {
        return;
    }
    let can = call(c, CAN_DAMAGE_DOORS, &[this]).0;
    let state = status & 0xff;
    let data = if door >= 2 && can & 0xff == 0 && status & 0xfe != 0 {
        call(c, SET_DOOR_STATUS, &[manager, door as u64, 1]);
        2
    } else if door == 1 && state == 2 && r8(r64(this + 0x188) + 0xcd) & 4 != 0 {
        call(c, SET_DOOR_STATUS, &[manager, 1, 3]);
        if !keep {
            call(c, SPAWN_COMPONENT, &[this, component as u64, 4]);
        }
        0
    } else if state == 3 {
        if !keep {
            let kind = if door == 0 { 3 } else if door == 1 { 4 } else { 2 };
            call(c, SPAWN_COMPONENT, &[this, component as u64, kind]);
        }
        0
    } else if state == 2 {
        for_all_objects(c, r64(slot), GLASS_CALLBACK, 0x800);
        return;
    } else if state == 1 {
        2
    } else {
        return;
    };
    let node = r64(slot);
    mark_damaged(this);
    for_all_objects(c, node, OBJECT_CALLBACK, data);
});

// void CAutomobile::SetPanelDamage(int, ePanels, bool)
effect!(G_4c7938, |c, a| {
    let (this, component, panel, keep) = (a.x[0], a.w(1), a.w(2), a.w(3) & 1 != 0);
    let status = call(c, PANEL_STATUS, &[this + 0x3b0, panel as u64]).0 & 0xff;
    let slot = this.wrapping_add((component as i32 as i64 * 8) as u64) + 0x4c0;
    if r64(slot) == 0 {
        return;
    }
    let data = if status == 3 {
        if !keep {
            call(c, SPAWN_COMPONENT, &[this, component as u64, 5]);
        } else if panel == 4 {
            call(c, WINDSCREEN_SHATTERS, &[this, 0]);
        }
        0
    } else if status == 1 {
        if panel == 4 {
            (*c).set_s(0, 0.0);
            call(c, PLAY_ONE_SHOT, &[got(AUDIO), r32(this + 0x84) as u64, 0xc]);
        }
        2
    } else {
        return;
    };
    let node = r64(slot);
    mark_damaged(this);
    for_all_objects(c, node, OBJECT_CALLBACK, data);
});

/// The first half of bursting a tyre: the sound, and a car on rails gets real physics.
unsafe fn burst_start(c: *mut Cpu, this: u64) {
    (*c).set_s(0, 0.0);
    call(c, PLAY_ONE_SHOT, &[got(AUDIO), r32(this + 0x84) as u64, 0xf]);
    let flags = r64(this + 0x58);
    if flags & 0x1f0 == 0x20 {
        w64(this + 0x58, flags & !0x1f0 | 0x30);
        call(c, TO_REAL_PHYSICS, &[this]);
    }
}

/// A random shove and twist of up to `push` in each direction.
unsafe fn burst_shove(c: *mut Cpu, this: u64, push: u64) {
    for turn in [false, true] {
        let limit = rf32(push);
        let r = call(c, RANDOM_REAL, &[]).1;
        let strength = fma(limit + limit, r, -limit) * rf32(this + if turn { 0xf4 } else { 0xf0 });
        let x = rf32(this + 0x10) * strength;
        let y = strength * rf32(this + 0x14);
        let z = strength * rf32(this + 0x18);
        if turn {
            force(c, APPLY_TURN_FORCE, this, &[x, y, z, rf32(this + 0x20), rf32(this + 0x24), rf32(this + 0x28)]);
        } else {
            force(c, APPLY_MOVE_FORCE, this, &[x, y, z]);
        }
    }
}

// void CAutomobile::BurstTyre(unsigned char, bool)
effect!(G_4d6f78, |c, a| {
    let (this, hit, shove) = (a.x[0], a.w(1), a.w(2) & 1 != 0);
    if r16(this + 0x7c) == 0xa2 || r16(this + 0x2d2) & 0x200 != 0 {
        return;
    }
    let part = hit.wrapping_sub(0xd) & 0xff;
    let wheel = if part < 4 { 0x0301_0200u32 >> (part * 8) } else { hit } & 0xff;
    if call(c, WHEEL_STATUS, &[this + 0x3b0, wheel as u64]).0 as u32 != 0 {
        return;
    }
    call(c, SET_WHEEL_STATUS, &[this + 0x3b0, wheel as u64, 1]);
    let count = got(BURST_COUNT);
    w32(count, r32(count).wrapping_add(1));
    burst_start(c, this);
    if shove {
        burst_shove(c, this, got(CAR_BURST_PUSH));
    }
});

// void CBike::BurstTyre(unsigned char, bool)
effect!(G_4e2cd4, |c, a| {
    let (this, hit, shove) = (a.x[0], a.w(1), a.w(2) & 1 != 0);
    if r16(this + 0x2d2) & 0x200 != 0 {
        return;
    }
    let wheel = match hit & 0xff {
        0xf => 1,
        0xd => 0,
        other => other,
    };
    let burst = this + wheel as u64 + 0x48c;
    if r8(burst) == 0 {
        w8(burst, 1);
        burst_start(c, this);
        if shove {
            burst_shove(c, this, got(BIKE_BURST_PUSH));
        }
    }
    let rider = r64(this + 0x248);
    if rider == 0 {
        return;
    }
    let leaning = match wheel {
        0xd => rf32(this + 0x560) < 1.0 || rf32(this + 0x564) < 1.0,
        0xe => rf32(this + 0x568) < 1.0 || rf32(this + 0x56c) < 1.0,
        _ => false,
    };
    if !leaning {
        return;
    }
    let (x, y, z) = (rf32(this + 0x90), rf32(this + 0x94), rf32(this + 0x98));
    let speed = sqrt(fma(z, z, fma(x, x, y * y)));
    if !(speed > rf32(got(BIKE_BURST_FALL))) {
        return;
    }
    if r16(this + 0x58) & 0x1f0 == 0 && !(speed > rf32(got(BIKE_BURST_FALL_STOPPED))) {
        return;
    }
    if wheel == 0xd {
        call(c, KNOCK_OFF_RIDER, &[this, 0x27, 0, rider, 0]);
        let passenger = r64(this + 0x250);
        if passenger != 0 {
            call(c, KNOCK_OFF_RIDER, &[this, 0x27, 0, passenger, 0]);
        }
    } else {
        let push = rf32(got(BIKE_BURST_PUSH));
        let strength = (push + push) * rf32(this + 0xf4);
        let v = [
            rf32(this + 0x10) * strength,
            strength * rf32(this + 0x14),
            strength * rf32(this + 0x18),
            rf32(this + 0x20),
            rf32(this + 0x24),
            rf32(this + 0x28),
        ];
        force(c, APPLY_TURN_FORCE, this, &v);
    }
});

// void CAutomobile::Fix
effect!(G_4d70e4, |c, a| {
    let this = a.x[0];
    let manager = this + 0x3b0;
    call(c, RESET_DAMAGE, &[manager]);
    if r8(r64(this + 0x188) + 0xcc) & 0x10 != 0 {
        for door in 2..6 {
            call(c, SET_DOOR_STATUS, &[manager, door, 3]);
        }
    }
    w32(this + 0x2cd, r32(this + 0x2cd) & !0x20000);
    call(c, FOR_ALL_ELEMENTS, &[r64(this + 0x70), got(ELEMENT_CALLBACK), 2]);
    for i in 0..13 {
        let m = r64(this + 0x4f8 + i * 8);
        if m != 0 && m.wrapping_add(0x20) != 0 {
            w64(m + 0x20, r64(G + UP_RIGHT));
            w32(m + 0x28, 0);
            w64(m + 0x30, r64(G + UP_FORWARD));
            w32(m + 0x38, 0);
            w64(m + 0x40, 0);
            w32(m + 0x48, 1.0f32.to_bits());
        }
    }
    for wheel in 0..4 {
        call(c, SET_WHEEL_STATUS, &[manager, wheel, 0]);
    }
});

// void CAutomobile::CloseAllDoors
effect!(G_4d8c90, |c, a| {
    let this = a.x[0];
    let id = ri16(this + 0x7c) as i32;
    let mut model = 0;
    if id >= 0 && ri32(got(MODEL_COUNT)) > id {
        model = r64(r64(got(MODELS)) + id as u64 * 8);
    }
    let doors = [(2u64, 0xfu64), (3, 0xb), (4, 0x10), (5, 0xc)];
    for (i, (door, component)) in doors.iter().enumerate() {
        if i == 1 && ri8(model + 0x68) < 2 || i == 2 && ri8(model + 0x68) < 3 {
            return;
        }
        if call_ptr(c, r64(r64(this) + 0x100), &[this, *door]).0 & 1 == 0 {
            (*c).set_s(0, 0.0);
            call_ptr(c, r64(r64(this) + 0xd8), &[this, *component, *door]);
        }
    }
});

// void CBoat::AddWakePoint(CVector)
effect!(G_4e6250, |c, a| {
    let (this, at) = (a.x[0], a.x[1]);
    let newest = |count: u16| {
        w32(this + 0x488, r32(at));
        let age = r32(got(WAKE_AGE));
        w32(this + 0x48c, r32(at + 4));
        w32(this + 0x588, age);
        w16(this + 0x486, count);
    };
    if rf32(this + 0x588) <= 0.0 {
        newest(1);
        return;
    }
    let dy = rf32(this + 0x44) - rf32(this + 0x48c);
    let dx = rf32(this + 0x40) - rf32(this + 0x488);
    let gap = rf32(got(WAKE_GAP));
    if !(fma(dx, dx, dy * dy) > gap * gap) {
        return;
    }
    let count = r16(this + 0x486) as u64;
    let limit = if r16(this + 0x58) & 0x1f0 == 0 {
        0x1f
    } else if r8(this + 0x2cc) == 2 {
        0x14
    } else if count <= 0xe {
        count
    } else {
        0xf
    };
    let mut k = count.min(limit);
    while k != 0 {
        w64(this + 0x488 + k * 8, r64(this + 0x488 + (k - 1) * 8));
        w32(this + 0x588 + k * 4, r32(this + 0x588 + (k - 1) * 4));
        k -= 1;
    }
    let count = r16(this + 0x486);
    w32(this + 0x488, r32(at));
    let age = r32(got(WAKE_AGE));
    w32(this + 0x48c, r32(at + 4));
    w32(this + 0x588, age);
    if count <= 0x1f {
        w16(this + 0x486, count + 1);
    }
});

// CTrainNode *CTrain::GetNearestTrainNode(CVector)
change!(G_4f6474, G_4f6474_orig, X0, |a| [], |c| {
    let at = c.x[0];
    let train = r64(got(TRACKS));
    let far = f32::from_bits(0x461c_3c00);
    let mut best = [far; 3];
    let mut found: Option<(u64, u64)> = None;
    for track in 0..2u64 {
        let line = r64(train + 0x70 + track * 8);
        if line == 0 || ri16(line + 8) < 1 {
            continue;
        }
        let nodes = r64(line + 0x10);
        for i in 0..r16(line + 8) as u64 {
            let dx = rf32(nodes + i * 16) - rf32(at);
            let dy = rf32(nodes + i * 16 + 4) - rf32(at + 4);
            let dz = rf32(nodes + i * 16 + 8) - rf32(at + 8);
            let limit = fma(best[2], best[2], fma(best[0], best[0], best[1] * best[1]));
            let distance = fma(dz, dz, fma(dx, dx, dy * dy));
            if distance < limit {
                best = [dx, dy, dz];
                found = Some((track, i));
            }
        }
    }
    c.x[0] = match found {
        Some((track, i)) => r64(r64(train + 0x70 + track * 8) + 0x10) + i * 16,
        None => 0,
    };
});

// int CCarCtrl::ChoosePoliceCarModel
effect!(G_3b445c, |c, a| {
    unsafe fn wanted(c: *mut Cpu, test: u64) -> bool {
        let wanted = call(c, FIND_PLAYER_PED, &[]).0 + 0x928;
        call(c, test, &[wanted]).0 & 1 != 0
    }
    if wanted(c, SWAT_REQUIRED) {
        let store = r64(got(PLAYER_STORE));
        if r8(store + 0x13d8) == 1 && r8(store + 0x58) == 1 {
            let r = random(c) as u64;
            (*c).x[0] = 0x9d + ((r * 3) & 0x3_8000_0000 == 1 << 32) as u64;
            return;
        }
    }
    if wanted(c, FBI_REQUIRED) {
        let store = r64(got(PLAYER_STORE));
        if r8(store + 0x1298) == 1 && r8(store + 0x78) == 1 {
            (*c).x[0] = 0x94;
            return;
        }
    }
    if wanted(c, ARMY_REQUIRED) {
        let store = r64(got(PLAYER_STORE));
        if r8(store + 0x1458) == 1 && r8(store + 0x1478) == 1 && r8(store + 0x98) == 1 {
            (*c).x[0] = 0xa2 + (random(c) >> 30 == 0) as u64;
            return;
        }
    }
    (*c).x[0] = 0x9d;
});

// int CCarCtrl::CountCarsOfType(int). The first pool entry is never looked at, as in the original.
change!(G_3b5528, G_3b5528_orig, W0, |a| [], |c| {
    let model = c.w(0) as i32;
    let pool = r64(got(VEHICLE_POOL));
    let size = r32(pool + 0x10) as i32 as i64;
    let mut count = 0u64;
    for i in 1..size.max(1) as u64 {
        if ri8(r64(pool + 8) + i) >= 0 {
            let vehicle = r64(pool).wrapping_add(i * VEHICLE_SIZE);
            if vehicle != 0 && ri16(vehicle + 0x7c) as i32 == model {
                count += 1;
            }
        }
    }
    c.x[0] = count;
});

// void CAutomobile::BlowUpCarsInPath
effect!(G_4ce09c, |c, a| {
    let this = a.x[0];
    let (x, y, z) = (rf32(this + 0x90), rf32(this + 0x94), rf32(this + 0x98));
    if !(sqrt(fma(z, z, fma(x, x, y * y))) > 0.1) || r16(this + 0x6a5) & 0x400 == 0 {
        return;
    }
    let mut i = 0;
    while i < r8(this + 0x12a) as u64 {
        let slot = this + 0x130 + i * 8;
        i += 1;
        let entity = r64(slot);
        if entity == 0 || r64(entity + 0x58) & 0xe != 4 || call(c, VEHICLE_VALID, &[entity]).0 & 1 == 0 {
            continue;
        }
        let vehicle = r64(slot);
        if r16(vehicle + 0x7c) == 0xa2 || r8(vehicle + 0x5a) & 0x20 != 0 {
            continue;
        }
        if call(c, FIND_PLAYER_VEHICLE, &[]).0 == this {
            let other = r64(slot);
            let ped = call(c, FIND_PLAYER_PED, &[]).0;
            call(c, REGISTER_EVENT, &[0xd, 2, other, ped, 0x7d0]);
        }
        let other = r64(slot);
        call_ptr(c, r64(r64(other) + 0x118), &[other, this]);
    }
});

// int CCarCtrl::ChooseCarModelToLoad(int)
effect!(G_3b4bc8, |c, a| {
    let rating = a.w(0) as i32 as i64;
    let count = ri32(r64(got(LOAD_COUNTS)).wrapping_add((rating * 4) as u64)) as i64 as u64;
    let r = random(c) as u64;
    let index = (count.wrapping_mul(r) >> 31) as u32 as i32 as i64;
    let row = r64(got(LOAD_ARRAY)).wrapping_add((rating * 100) as u64);
    (*c).x[0] = r32(row.wrapping_add((index * 4) as u64)) as u64;
});

// void CCarCtrl::AddToVehicleArray(int model, int rating)
change!(G_3b4c20, G_3b4c20_orig, None,
    |a| [(r64(got(LOAD_COUNTS)) + a.x[1] * 4, 4),
         (r64(got(LOAD_ARRAY)) + a.x[1] * 100 + r32(r64(got(LOAD_COUNTS)) + a.x[1] * 4) as u64 * 4, 4)],
    |c| {
        let rating = c.w(1) as i32 as i64;
        let counts = got(LOAD_COUNTS);
        let slot = (rating * 4) as u64;
        let n = ri32(r64(counts).wrapping_add(slot)) as i64;
        w32(r64(got(LOAD_ARRAY)).wrapping_add((rating * 100 + n * 4) as u64), c.w(0));
        let count = r64(counts).wrapping_add(slot);
        w32(count, r32(count).wrapping_add(1));
    }
);

// bool CCarCtrl::IsThisVehicleInteresting(CVehicle *)
change!(G_3b5504, G_3b5504_orig, W0, |a| [], |c| {
    let list = got(INTERESTING);
    c.x[0] = (r64(list) == c.x[0] || r64(list + 8) == c.x[0]) as u64;
});

// bool CCarCtrl::MapCouldMoveInThisArea(float, float)
change!(G_3bd4e4, G_3bd4e4_orig, W0, |a| [], |c| {
    let (x, y) = (c.s(0), c.s(1));
    c.x[0] = (x > -342.0 && x < -219.0 && y > -677.0 && y < -580.0) as u64;
});

/// The class of a vehicle's counter and whether it is one of the mission's cars.
unsafe fn count_car(vehicle: u64, leaving: bool) {
    let kind = r8(vehicle + 0x2cc).wrapping_sub(1);
    let change = |slot: u64| {
        let at = got(slot);
        let n = ri32(at);
        w32(at, if leaving { n.wrapping_sub(1).max(0) } else { n.wrapping_add(1) } as u32);
    };
    match kind {
        0 => {
            if r8(vehicle + 0x2cd) & 1 != 0 {
                change(MISSION_CARS);
            }
            change(COUNT_CIVILIAN);
        }
        1 => change(COUNT_POLICE),
        2 => change(COUNT_2),
        3 => change(COUNT_3),
        _ => {}
    }
}

// void CCarCtrl::UpdateCarCount(CVehicle *, unsigned char)
change!(G_3bd3e0, G_3bd3e0_orig, None,
    |a| [(got(MISSION_CARS), 4), (got(COUNT_CIVILIAN), 4), (got(COUNT_POLICE), 4), (got(COUNT_2), 4), (got(COUNT_3), 4)],
    |c| { count_car(c.x[0], c.w(1) & 0xff != 0) }
);

// void CCarCtrl::RemoveDistantCars. The first pool entry is never looked at, as in the original.
effect!(G_3b4db4, |c, a| {
    let pool = r64(got(VEHICLE_POOL));
    let size = r32(pool + 0x10);
    if size < 2 {
        return;
    }
    let focus = got(PLAYER_IN_FOCUS);
    let base = r64(pool);
    for i in (1..size as i64).rev() {
        if ri8(r64(pool + 8) + i as u64) < 0 {
            continue;
        }
        let vehicle = base.wrapping_add(i as u64 * VEHICLE_SIZE);
        if vehicle == 0 {
            continue;
        }
        call(c, POSSIBLY_REMOVE, &[vehicle]);
        if r8(vehicle + 0x2cf) & 0x20 == 0 {
            continue;
        }
        let centre = call(c, CENTRE_OF_WORLD, &[r8(focus) as u64]).0;
        let dy = rf32(vehicle + 0x44) - rf32(centre + 4);
        let dx = rf32(vehicle + 0x40) - rf32(centre);
        let distance = sqrt(fma(dx, dx, dy * dy));
        if distance < call(c, CULL_RANGE, &[]).1 {
            call(c, ROADBLOCK_COPS, &[vehicle, r8(vehicle + 0x2d7) as u64]);
            w32(vehicle + 0x2cd, r32(vehicle + 0x2cd) & !0x20_0000);
        }
    }
});

// int CCarCtrl::ChooseCarRating(CZoneInfo *)
effect!(G_3b49dc, |c, a| {
    let zone = a.x[0];
    let r = ((random(c) as u64 * 1000) >> 31) as u32;
    let mut rating = 8;
    for i in 0..8 {
        if r16(zone + 2 + i * 2) as u32 > r {
            rating = i;
            break;
        }
    }
    (*c).x[0] = rating;
});

// int CCarCtrl::ChooseCarModel(int)
effect!(G_3b4b10, |c, a| {
    let rating = a.w(0) as i32 as i64;
    let slot = (rating * 4) as u64;
    let used = got(USED_COUNTS).wrapping_add(slot);
    let n = r32(got(RATING_COUNTS).wrapping_add(slot));
    w32(used, r32(used).wrapping_add(1));
    if n == 0 {
        (*c).x[0] = 0xffff_ffff;
        return;
    }
    let sums = got(RATING_SUMS).wrapping_add((rating * 100) as u64);
    let total = ri32(sums.wrapping_add((n.wrapping_sub(1) as i32 as i64 * 4) as u64)) as i64 as u64;
    let r = random(c) as u64;
    let pick = (r.wrapping_mul(total) >> 31) as u32 as i32;
    let mut i = 0u64;
    while ri32(sums + i * 4) < pick {
        i += 1;
    }
    (*c).x[0] = r32(got(RATING_MODELS).wrapping_add((rating * 100) as u64) + i * 4) as u64;
});

// bool CCarCtrl::PickNextNodeAccordingStrategy(CVehicle *)
effect!(G_3b5b78, |c, a| {
    let this = a.x[0];
    let node = r64(r64(got(PATHS))).wrapping_add((ri32(this + 0x19c) as i64 * 0x14) as u64);
    let mission = ri8(this + 0x1c6) as i32 as u32;
    w8(this + 0x1d1, (r16(node + 0x10) >> 11 & 3) as u8);
    let bit = if mission <= 0x11 { 1u32 << mission } else { 0 };
    if bit & 0x14 != 0 {
        let mut coors = [0.0f32; 4];
        let out = core::ptr::addr_of_mut!(coors) as u64;
        (*c).x[8] = out;
        call(c, FIND_PLAYER_COORS, &[]);
        let x = rf32(out);
        (*c).x[8] = out;
        call(c, FIND_PLAYER_COORS, &[]);
        let y = rf32(out + 4);
        let vehicle = call(c, FIND_PLAYER_VEHICLE, &[]).0;
        (*c).set_s(0, x);
        (*c).set_s(1, y);
        call(c, CHASE_CAR, &[this, vehicle]);
    } else if bit & 0x1100 != 0 {
        // the only path that hands the callee's result on
        (*c).x[0] = call(c, FOLLOW_PATH, &[this]).0;
        return;
    } else if bit & 0x2_8000 != 0 {
        let target = r64(this + 0x238);
        (*c).set_s(0, rf32(target + 0x40));
        (*c).set_s(1, rf32(target + 0x44));
        call(c, CHASE_CAR, &[this]);
    } else {
        call(c, RANDOMLY, &[this]);
    }
    (*c).x[0] = 0;
});
