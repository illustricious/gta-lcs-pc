//! Population, ped, siren and explosion functions (libGame.so 2.4.379). Their callees run through the guest, so hooks
//! still apply. They are not shadow-verified; `game/porttest_core_2.c` compares them with the originals.

use crate::cpu::Cpu;
use crate::guest::{call, fma, sqrt};
use crate::mem::*;

macro_rules! single {
    ($name:ident, |$c:ident| $body:block) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name($c: *mut Cpu) {
            $body
        }
    };
}

/// World coordinate to sector number (100 sectors of 40 units, the map centre at 50), truncating towards zero.
fn sector(v: f32) -> i32 {
    (v / 40.0 + 50.0) as i32
}

/// Occupations that may lead a couple.
fn can_lead(occupation: u32) -> bool {
    matches!(occupation,
        0x09..=0x0e | 0x18 | 0x20 | 0x21 | 0x24..=0x26 | 0x28..=0x2c | 0x30 | 0x32 | 0x34 | 0x35 | 0x37
        | 0x39 | 0x3a | 0x3e | 0x40)
}
/// Occupations that may accompany one.
fn can_follow(occupation: u32) -> bool {
    occupation & !5 == 0x1a
        || (occupation.wrapping_sub(0x11) <= 0x30
            && 0x0001_5ca5_7046_007fu64 >> occupation.wrapping_sub(0x11) & 1 != 0)
}

// CPopulation::ChooseCivilianCoupleOccupations(int group, int &first, int &second): -1 where none was found
single!(G_465080, |c| {
    let (group, first_out, second_out) = ((*c).x[0] as i32 as i64, (*c).x[1], (*c).x[2]);
    let groups = got(0x7fa8a8);
    let count = || ri32(got(0x7f8fa0));
    let model = |occupation: u32| r64(r64(got(0x7f8fb0)) + occupation as u64 * 8);
    w32(first_out, u32::MAX);
    w32(second_out, u32::MAX);
    for _ in 0..8 {
        let row = r64(groups).wrapping_add((group * 0x40) as u64);
        let random = call(c, 0x2e0ae8, &[]).0 as u32;
        if r32(first_out) != u32::MAX {
            break;
        }
        let occupation = r32(row + (random >> 27) as u64 * 4);
        if can_lead(occupation) && count() > occupation as i32 && r32(model(occupation) + 0x54) == 4 {
            w32(first_out, occupation);
            break;
        }
    }
    let first = r32(first_out);
    if first == u32::MAX {
        return;
    }
    let known = count() > first as i32 && first as i32 >= 0;
    let row = r64(groups).wrapping_add((group * 0x40) as u64);
    for i in 0..16u64 {
        let occupation = r32(row + i * 4);
        if !can_follow(occupation) || count() <= occupation as i32 {
            continue;
        }
        if r32(model(occupation) + 0x54) != 5 || !known {
            continue;
        }
        let (lead, follow) = (model(first), model(occupation));
        if lead == 0 || follow == 0 {
            continue;
        }
        if (r32(lead + 0x58) == 0x27) == (r32(follow + 0x58) == 0x27) {
            w32(second_out, occupation);
            return;
        }
    }
});

// CPed::DeadPedMakesTyresBloody
single!(G_4d7edc, |c| {
    let ped = (*c).x[0];
    let (x, y) = (rf32(ped + 0x40), rf32(ped + 0x44));
    let (x_high, y_high) = (sector(x + 2.0).min(99), sector(y + 2.0).min(99));
    let y_low = sector(y + -2.0).max(0);
    let counter = got(0x7f9e10);
    let mut code = r16(counter);
    if code == 0xffff {
        call(c, 0x378ef4, &[]); // CWorld::ClearScanCodes
        code = 1;
    } else {
        code += 1;
    }
    w16(counter, code);
    if y_low > y_high {
        return;
    }
    let x_low = sector(x + -2.0).max(0);
    let sectors = got(0x7f9838);
    for row in y_low..=y_high {
        for column in x_low..=x_high {
            let index = (column as u32).min(99) + (row as u32).min(99) * 100;
            let at = r64(sectors) + index as u64 * 0x58;
            call(c, 0x4d8070, &[ped, at + 0x28]); // MakeTyresMuddySectorList
            call(c, 0x4d8070, &[ped, at + 0x30]);
        }
    }
});

// CWorld::MakeSirenList: the vehicles with their siren on, and the occupied ones near enough to count, by distance
single!(G_378890, |c| {
    let mut node = r64(got(0x7f9e08));
    let count = got(0x7fa868);
    w32(count, 0);
    let player = call(c, 0x354150, &[]).0;
    let list = G + 0x872e18;
    let mut distances = [0i32; 20];
    while node != 0 {
        let vehicle = r64(node);
        node = r64(node + 0x10);
        let flags = r64(vehicle + 0x58);
        if flags & 0xe != 4 {
            continue;
        }
        if r8(vehicle + 0x331) == 0 {
            let model = r16(vehicle + 0x244);
            if model == 0 || model == 0xffff || flags & 0x1f0 == 0x50 {
                continue;
            }
        }
        if call(c, 0x354114, &[]).0 == vehicle {
            continue;
        }
        let at = ri32(count) as i64;
        w64(list.wrapping_add((at * 8) as u64), vehicle);
        w32(count, at as u32 + 1);
        let dy = rf32(player + 0x44) - rf32(vehicle + 0x44);
        let dx = rf32(player + 0x40) - rf32(vehicle + 0x40);
        distances[at as usize] = sqrt(fma(dx, dx, dy * dy)) as i32;
        if at + 1 > 0x13 {
            break;
        }
    }
    let pairs = ri32(count) - 1;
    if pairs < 1 {
        return;
    }
    loop {
        let mut swapped = false;
        for i in 0..pairs as usize {
            if distances[i] > distances[i + 1] {
                distances.swap(i, i + 1);
                let (a, b) = (list + i as u64 * 8, list + i as u64 * 8 + 8);
                let (first, second) = (r64(a), r64(b));
                w64(a, second);
                w64(b, first);
                swapped = true;
            }
        }
        if !swapped {
            break;
        }
    }
});

// CWorld::TriggerExplosion(CVector const &, float radius, float power, CEntity *, bool, bool)
single!(G_377374, |c| {
    let (at, entity) = ((*c).x[0], (*c).x[1]);
    let (first, second) = ((*c).x[2] & 1, (*c).x[3] & 1);
    let (radius, power) = ((*c).s(0), (*c).s(1));
    let (x, y) = (rf32(at), rf32(at + 4));
    let (x_high, y_high) = (sector(x + radius).min(99), sector(y + radius).min(99));
    let y_low = sector(y - radius).max(0);
    if y_low > y_high {
        return;
    }
    let x_low = sector(x - radius).max(0);
    let sectors = got(0x7f9838);
    for row in y_low..=y_high {
        for column in x_low..=x_high {
            let index = (column as u32).min(99) + (row as u32).min(99) * 100;
            let base = r64(sectors) + index as u64 * 0x58;
            for list in [0x28, 0x38, 0x18] {
                (*c).set_s(0, radius);
                (*c).set_s(1, power);
                call(c, 0x377530, &[base + list, at, entity, first, second]);
            }
        }
    }
});

// CPed::LookForSexyCars: turns the head to the most expensive car within 10, at most every ten seconds
single!(G_41d524, |c| {
    let ped = (*c).x[0];
    let state = ri32(ped + 0x3dc);
    if state <= 0x26 {
        if r64(ped + 0x1c0) & 0x1800 != 0 || rf32(ped + 0x5a0) <= 0.0 {
            return;
        }
    } else if state != 0x32 {
        return;
    }
    let time = got(0x7f9208);
    if r32(ped + 0x818) >= r32(time) {
        return;
    }
    // the guest stack of the call: three flags on the stack, the position, the count and the list
    let saved = *c;
    let sp = saved.x[31] - 0xb0;
    (*c).x[31] = sp;
    for o in [0, 8, 0x10] {
        w8(sp + o, 0);
    }
    let (position, found, list) = (sp + 0x20, sp + 0x34, sp + 0x38);
    w64(position, r64(ped + 0x40));
    w64(position + 8, r64(ped + 0x48));
    (*c).set_s(0, 10.0);
    // CWorld::FindObjectsInRange
    call(c, 0x3790e4, &[position, 1, found, 6, list, 0, 1, 0]);
    let n = ri16(found) as i32;
    let (mut best, mut value) = (0u64, 0u32);
    for i in 0..n.max(0) as u64 {
        let car = r64(list + i * 8);
        if car == r64(ped + 0x610) {
            continue;
        }
        let price = r32(r64(car + 0x188) + 0xd4);
        if value < price {
            (best, value) = (i, price);
        }
    }
    let target = if n >= 1 { r64(list + best * 8) } else { 0 };
    *c = saved;
    if n >= 1 && value >= 0x9c41 && r32(ped + 0x818) < r32(time) {
        let old = r64(ped + 0x1c0);
        w64(ped + 0x1c0, old & !0x40 | 0x10);
        w64(ped + 0x800, target);
        call(c, 0x35dc00, &[target, ped + 0x800]); // CEntity::RegisterReference
        let flags = r64(ped + 0x1c0);
        let state = r32(ped + 0x3dc);
        w32(ped + 0x808, 0x4974_23f0); // 999999.0
        w64(ped + 0x1c0, flags & !0x20);
        let kind = r32(ped + 0x370);
        if state != 0x32 && state != 0x39 && flags >> 36 & 1 == 0 && kind != 0x2d && kind != 0x30 {
            w32(ped + 0x3c8, r32(ped + 0x3c8) & !2);
        }
    }
    w32(ped + 0x818, r32(time).wrapping_add(10000));
});
