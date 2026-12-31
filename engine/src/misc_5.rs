//! Larger functions that call nothing: coronas, shadows, shiny texts, occluders, routes, pedestrian attractors, road
//! blocks, the crane and traffic making way for a siren (libGame.so 2.4.379).

use crate::cpu::Cpu;
use crate::guest::{fma, sqrt};
use crate::mem::*;

macro_rules! single {
    ($name:ident, |$c:ident| $body:block) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name($c: *mut Cpu) {
            $body
        }
    };
}

// globals, as GOT slots
const CAMERA: u64 = 0x7f9190;
const TIME_STEP: u64 = 0x7f91e8;
const TIME_MS: u64 = 0x7f9208;
const VEHICLE_POOL: u64 = 0x7f9720;

unsafe fn global(slot: u64) -> u64 {
    r64(G + slot)
}
unsafe fn vector(to: u64, from: u64) {
    for o in [0, 4, 8, 12] {
        w32(to + o, r32(from + o));
    }
}

// COcclusion::AddOne(float x, float y, float z, float width, float length, float height, float angle)
single!(G_4889b8, |c| {
    let count = global(0x7fc020);
    let n = r32(count) as i32;
    if n > 0x15d {
        return;
    }
    let table = global(0x7fc028);
    let entry = |i: i32| r64(table).wrapping_add((i as i64 * 16) as u64);
    for (o, reg) in [(6, 0), (8, 1), (0xa, 2), (0, 4), (2, 3), (4, 5)] {
        w16(entry(n) + o, ((*c).s(reg) as i32).clamp(-0x8000, 0x7fff) as u16);
    }
    let mut angle = (*c).s(6);
    while angle < 0.0 {
        angle += 360.0;
    }
    while angle > 360.0 {
        angle -= 360.0;
    }
    w16(entry(n) + 0xc, ((angle * f32::from_bits(0x43360b61)) as u32).min(0xffff) as u16);
    let previous = global(0x7fc030);
    w16(entry(n) + 0xe, r16(previous));
    w16(previous, n as u16);
    w32(count, n.wrapping_add(1) as u32);
});
// CShinyTexts::RegisterOne(CVector x4, float x8, unsigned char x4, float max distance)
single!(G_49c514, |c| {
    let kind = (*c).x[4] as u8;
    if (4..=11).contains(&kind) {
        return;
    }
    let count = global(0x7fc398);
    let n = r32(count) as i32;
    if n > 0x1f {
        return;
    }
    let corner = (*c).x[0];
    let camera = global(CAMERA);
    let d = |o: u64| rf32(corner + o) - rf32(camera + 0x30 + o);
    let (dx, dy, dz) = (d(0), d(4), d(8));
    let distance = sqrt(fma(dz, dz, fma(dx, dx, dy * dy)));
    let max = rf32((*c).x[31]);
    let e = global(0x7fc490).wrapping_add((n as i64 * 0x68) as u64);
    wf32(e + 0x60, distance);
    if !(distance <= max) {
        return;
    }
    for i in 0..3 {
        vector(e + i * 0x10, (*c).x[i as usize]);
    }
    vector(e + 0x30, (*c).x[3]);
    let colour = [(*c).x[5] as u8, (*c).x[6] as u8, (*c).x[7] as u8];
    for i in 0..8 {
        wf32(e + 0x40 + i * 4, (*c).s(i as usize));
    }
    w8(e + 0x64, kind);
    for (i, &v) in colour.iter().enumerate() {
        w8(e + 0x65 + i as u64, v);
    }
    let half = max * 0.5;
    if distance > half {
        let fade = 1.0 - (distance - half) / half;
        for (i, &v) in colour.iter().enumerate() {
            w8(e + 0x65 + i as u64, ((fade * v as f32) as u32).min(0xff) as u8);
        }
    }
    w32(count, n.wrapping_add(1) as u32);
});
// CRouteNode::RemoveRoute(short): as compiled, everything from the route's first node on goes
single!(G_458fc0, |c| {
    let id = (*c).x[0] as u16;
    let nodes = G + 0x8b6204;
    let Some(first) = (0..200u64).find(|&i| r16(nodes + i * 0x14) == id) else {
        return;
    };
    // the entries behind the array are copied down before the identifiers are cleared
    for k in 0..200 - first {
        let (to, from) = (nodes + (first + k) * 0x14, nodes + (200 + k) * 0x14);
        w16(to, r16(from));
        for o in [4, 8, 12, 16] {
            w32(to + o, r32(from + o));
        }
    }
    for i in first..200 {
        w16(nodes + i * 0x14, 0xffff);
    }
});
// CCoronas::RegisterCorona
single!(G_46e0a4, |c| {
    let id = (*c).x[0];
    let (red, green, blue) = ((*c).x[1] as u8, (*c).x[2] as u8, (*c).x[3] as u8);
    let mut alpha = (*c).x[4] as u32;
    let (position, texture, flare) = ((*c).x[5], (*c).x[6], (*c).x[7] as u8);
    let sp = (*c).x[31];
    let (size, range) = ((*c).s(0), (*c).s(1));
    let camera = global(CAMERA);
    let dy = rf32(camera + 0x34) - rf32(position + 4);
    let dx = rf32(camera + 0x30) - rf32(position);
    let flat = fma(dx, dx, dy * dy);
    if flat > range * range {
        return;
    }
    if r8(sp + 0x18) & 1 != 0 {
        let dz = rf32(camera + 0x38) - rf32(position + 8);
        let distance = sqrt(fma(dz, dz, flat));
        if distance >= 35.0 && distance < 50.0 {
            alpha = (((distance + -35.0) / 15.0 * (alpha & 0xff) as f32) as u32).min(0xff);
        }
        if distance < 35.0 {
            return;
        }
    }
    let table = global(0x7fba50);
    let find = |key: u64| (0..56u64).map(|i| table + i * 0x78).find(|&e| r64(e + 0x10) == key);
    let e = match find(id) {
        Some(e) => {
            if r8(e + 0x40) | alpha as u8 == 0 {
                w64(e + 0x10, 0);
                return;
            }
            e
        }
        None => {
            if alpha as u8 == 0 {
                return;
            }
            let Some(e) = find(0) else { return };
            let flags = r8(e + 0x44);
            w8(e + 0x40, 0);
            w32(e + 0x18, 0);
            w32(e + 0x70, 0);
            w16(e + 0x74, 0);
            w8(e + 0x44, flags & 0xa9 | 6);
            e
        }
    };
    w64(e + 0x10, id);
    for (o, v) in [(0x3c, red), (0x3d, green), (0x3e, blue), (0x3f, alpha as u8)] {
        w8(e + o, v);
    }
    vector(e, position);
    let size = if size > 0.0 { rf32(r64(global(0x7f90a0)) + 0x2b7c) * size } else { -size };
    let (reflect, check, streak, fade) = (r8(sp), r8(sp + 8), r8(sp + 0x10), r8(sp + 0x18));
    let new = if fade & 1 != 0 { 0x20 } else { 0 } | (check & 1) | (streak & 1) << 3;
    let kept = r8(e + 0x44) & 0xd6;
    wf32(e + 0x28, size);
    wf32(e + 0x2c, (*c).s(2));
    w8(e + 0x41, 1);
    w64(e + 0x20, texture);
    w8(e + 0x42, flare);
    w8(e + 0x43, reflect);
    wf32(e + 0x30, range);
    wf32(e + 0x34, (*c).s(3));
    w8(e + 0x44, new | kept);
});
// CPedAttractorManager::RemoveIceCreamVanEffects(C2dEffect *): records of 0x108 bytes holding four effects
single!(G_449478, |c| {
    let (this, effect) = ((*c).x[0], (*c).x[1]);
    let (begin, end) = (r64(this + 0x90), r64(this + 0x98));
    let count = (end.wrapping_sub(begin) as i64 / 0x108) as i32;
    if count < 1 {
        return;
    }
    let effects = |record: u64| [8, 0x48, 0x88, 0xc8].map(|o| record + o);
    let Some(record) = (0..count as u64).map(|i| begin + i * 0x108).find(|&r| effects(r).contains(&effect)) else {
        return;
    };
    let object = r64(record);
    if object == 0 || begin == end {
        return;
    }
    let mut at = begin;
    let mut end = end;
    loop {
        let removable = r64(at) == object && {
            let (list, list_end) = (r64(this + 0x78), r64(this + 0x80));
            let len = list_end.wrapping_sub(list);
            let used = (len >> 3) as u32 as i32 >= 1;
            !used
                || effects(at)
                    .iter()
                    .all(|&wanted| !(0..(len >> 3) as u32 as u64).any(|i| r64(r64(list + i * 8) + 8) == wanted))
        };
        if !removable {
            at += 0x108;
            if at == end {
                break;
            }
            continue;
        }
        let mut to = at;
        while to + 0x108 != end {
            w64(to, r64(to + 0x108));
            for i in 0..4 {
                let e = to + i * 0x40;
                let copy8 = |o: u64| w8(e + o, r8(e + 0x108 + o));
                let copy32 = |o: u64| w32(e + o, r32(e + 0x108 + o));
                let copy64 = |o: u64| w64(e + o, r64(e + 0x108 + o));
                copy8(0x18);
                copy32(0x19);
                copy64(0xc);
                copy32(8);
                copy32(0x34);
                copy64(0x20);
                copy64(0x2c);
                copy32(0x14);
                copy32(0x28);
                copy8(0x38);
            }
            to += 0x108;
        }
        w64(to, 0);
        end = to;
        w64(this + 0x98, end);
        if at == end {
            break;
        }
    }
});
// CRoadBlocks::RegisterScriptRoadBlock(CVector, CVector)
single!(G_3dc08c, |c| {
    let (from, to) = ((*c).x[0], (*c).x[1]);
    let table = global(0x7fb238);
    let Some(block) = (0..16u64).map(|i| table + i * 0x24).find(|&b| r8(b + 0x20) == 0) else {
        return;
    };
    w8(block + 0x20, 1);
    vector(block, from);
    vector(block + 0x10, to);
});
// bool CCrane::GoTowardsTarget(float angle, float distance, float height, float speed)
single!(G_4e9ce0, |c| {
    let this = (*c).x[0];
    let (angle, reach, height, speed) = ((*c).s(0), (*c).s(1), (*c).s(2), (*c).s(3));
    let (pi, two_pi) = (f32::from_bits(0x40490e56), f32::from_bits(0x40c90e56));
    let now = rf32(this + 0x48);
    let mut turn = angle - now;
    while turn > pi {
        turn += -two_pi;
    }
    while turn < -pi {
        turn += two_pi;
    }
    let step = rf32(global(TIME_STEP)) * speed;
    let turn_limit = step * f32::from_bits(0x3b83126f);
    let turn_left = if turn < 0.0 { -turn } else { turn };
    if turn_left < turn_limit {
        wf32(this + 0x48, angle);
    } else if turn < 0.0 {
        let mut next = now - turn_limit;
        wf32(this + 0x48, next);
        if next < 0.0 {
            next += two_pi;
            wf32(this + 0x48, next);
        }
    } else {
        let next = now + turn_limit;
        wf32(this + 0x48, next);
        if next > two_pi {
            wf32(this + 0x48, next + -two_pi);
        }
    }
    let approach = |offset: u64, target: f32, limit: f32| {
        let now = rf32(this + offset);
        let gap = target - now;
        let left = if gap < 0.0 { -gap } else { gap };
        let next = if left < limit {
            target
        } else if gap < 0.0 {
            now - limit
        } else {
            limit + now
        };
        wf32(this + offset, next);
        left < limit
    };
    let reached = approach(0x4c, reach, step * f32::from_bits(0x3dcccccd));
    let raised = approach(0x50, height, step * f32::from_bits(0x3d75c28f));
    (*c).x[0] = (turn_left < turn_limit && reached && raised) as u64;
});
// CShadows::StoreShadowToBeRendered(unsigned char type, CVector *, float x4, short, unsigned char x3)
single!(G_492dcc, |c| {
    let (slot, blend) = match (*c).x[0] as u8 {
        1 => (0x7fc2a8, 1),
        2 => (0x7f9888, 1),
        3 => (0x7f9870, 2),
        4 => (0x7fc2b0, 1),
        5 => (0x7fc2c8, 2),
        6 => (0x7fb5e0, 1),
        _ => return,
    };
    if r8(global(0x7f9880)) != 0 {
        return;
    }
    let count = global(0x7fc2f0);
    let n = r16(count);
    if n >= 0x30 {
        return;
    }
    let (position, angle) = ((*c).x[1], (*c).x[2] as u16);
    let e = global(0x7fc2f8) + n as u64 * 0x40;
    let texture = r64(global(slot));
    w8(e + 0x3a, blend);
    w64(e + 0x30, texture);
    for o in [0, 4, 8] {
        w32(e + o, r32(position + o));
    }
    let flags = r8(e + 0x3e);
    for i in 0..4 {
        wf32(e + 0x10 + i * 4, (*c).s(i as usize));
    }
    w16(e + 0x38, angle);
    for i in 0..3 {
        w8(e + 0x3b + i, (*c).x[3 + i as usize] as u8);
    }
    w8(e + 0x3e, flags & 0xfa);
    w64(e + 0x20, r64(G + 0x232770));
    w8(e + 0x3f, 0);
    w32(e + 0x28, 0);
    w32(e + 0xc, r32(position + 0xc));
    w16(count, n + 1);
});
// CCarAI::MakeWayForCarWithSiren(CVehicle *)
single!(G_3b226c, |c| {
    let siren = (*c).x[0];
    let (vx, vy) = (rf32(siren + 0x90), rf32(siren + 0x94));
    let speed = sqrt(fma(vx, vx, vy * vy));
    if speed < f32::from_bits(0x3dcccccd) {
        return;
    }
    let pool = r64(global(VEHICLE_POOL));
    let size = r32(pool + 0x10);
    if size < 2 {
        return;
    }
    let (ax, ay) = (vx / speed, vy / speed);
    let range = fma(speed, 45.0, 20.0);
    let mut i = size.wrapping_sub(1);
    while i != 0 {
        let index = i as i32 as i64;
        i = i.wrapping_sub(1);
        if (r8(r64(pool + 8).wrapping_add(index as u64)) as i8) < 0 {
            continue;
        }
        let car = r64(pool).wrapping_add((index * 0x7b0) as u64);
        if car == 0 || !matches!(r32(car + 0x3a8), 0 | 5) {
            continue;
        }
        let entity = r64(car + 0x58);
        let state = r32(car + 0x2cd);
        if entity & 0x1e0 != 0x20 || r8(car + 0x2cc) != 1 || state & 7 != 0 || car == siren || r8(car + 0x1c5) == 2 {
            continue;
        }
        let mut level = rf32(siren + 0x48) - rf32(car + 0x48);
        if level < 0.0 {
            level = -level;
        }
        if !(level < 5.0) {
            continue;
        }
        let ry = rf32(car + 0x44) - rf32(siren + 0x44);
        let rx = rf32(car + 0x40) - rf32(siren + 0x40);
        let distance = sqrt(fma(rx, rx, ry * ry));
        if !(distance < range) {
            continue;
        }
        let (cx, cy) = (rf32(car + 0x90), rf32(car + 0x94));
        if !(sqrt(fma(cx, cx, cy * cy)) > f32::from_bits(0x3d4ccccd)) {
            continue;
        }
        let ahead = fma(ax, rx, ay * ry) / distance;
        if !(ahead > 0.0) {
            continue;
        }
        let same_way = ahead > f32::from_bits(0x3f4ccccd)
            && fma(ax, rf32(car + 0x20), ay * rf32(car + 0x24)) > f32::from_bits(0x3f333333);
        let order = r8(car + 0x1c7);
        if same_way {
            if !matches!(order, 9 | 10) {
                let side = fma(rx, ay, ax * -ry);
                w8(car + 0x1c7, if side > 0.0 { 9 } else { 10 });
                w32(car + 0x1c8, r32(global(TIME_MS)).wrapping_add(2000));
            }
            w64(car + 0x58, entity & !0x1f0 | 0x30);
        } else if fma(cx, rx, ry * cy) < 0.0 && order != 1 {
            w8(car + 0x1c7, 1);
            w32(car + 0x1c8, r32(global(TIME_MS)).wrapping_add(2000));
        }
    }
});
// CStats::FindChaseString(float)
single!(G_365060, |c| {
    const STEPS: [(f32, u64); 20] = [
        (20.0, 0x1ff937),
        (50.0, 0x22bb81),
        (75.0, 0x1ff93e),
        (100.0, 0x20c24a),
        (150.0, 0x22bb88),
        (200.0, 0x202dec),
        (250.0, 0x20c251),
        (300.0, 0x1f01da),
        (350.0, 0x215c3a),
        (400.0, 0x1f32d4),
        (500.0, 0x2066a1),
        (600.0, 0x1ff945),
        (700.0, 0x22bb8f),
        (800.0, 0x20f61d),
        (900.0, 0x20c258),
        (1000.0, 0x20921d),
        (1200.0, 0x1f8d7d),
        (1400.0, 0x1ff94d),
        (1600.0, 0x22ef09),
        (1800.0, 0x20c260),
    ];
    let value = (*c).s(0);
    (*c).x[0] = G + STEPS.iter().find(|s| value < s.0).map_or(0x202df3, |s| s.1);
});
