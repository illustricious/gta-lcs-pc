//! More small functions: animation records, ropes, cranes, scripts, particles, the HUD and a few systems' reset
//! routines (libGame.so 2.4.379). None of them calls anything.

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
const MODEL_COUNT: u64 = 0x7f8fa0;
const MODELS: u64 = 0x7f8fb0;
const TIME_MS: u64 = 0x7f9208;
const TIME_STEP: u64 = 0x7f91e8;
const FONT: u64 = 0x7fbbd8;
const EVENTS: u64 = 0x7f9320;
const IDENTITY: u64 = 0x235bc0;

unsafe fn global(slot: u64) -> u64 {
    r64(G + slot)
}
/// Sixteen bytes of read-only data of the library.
unsafe fn constant(at: u64) -> (u64, u64) {
    (r64(G + at), r64(G + at + 8))
}
unsafe fn put16(to: u64, (a, b): (u64, u64)) {
    w64(to, a);
    w64(to + 8, b);
}
unsafe fn player_ped() -> u64 {
    let player = r8(global(0x7f9118)) as u64;
    r64(global(0x7f9120) + player * 0x1a0)
}
unsafe fn stopped_limit() -> f32 {
    rf32(global(TIME_STEP)) * f32::from_bits(0x3c23d70a)
}

// CAnimBlendAssocGroup::GetAnimation(unsigned)
single!(G_2e6488, |c| {
    let (this, id) = ((*c).x[0], (*c).x[1] as u32);
    let (count, first) = (r32(this + 0x10), r32(this + 0x14));
    let i = id.wrapping_sub(first);
    (*c).x[0] = if i < count { r64(this + 8) + i as u64 * 0x68 } else { 0 };
});
// CAnimBlendAssociation::CAnimBlendAssociation
single!(G_2e6874, |c| {
    let this = (*c).x[0];
    w16(this + 0x10, 0);
    w8(this + 0x1c, 0);
    w64(this + 0x28, 0);
    w32(this + 0x40, 0x3f800000);
    w64(this + 0x38, 0);
    w64(this + 0x14, r64(G + 0x232e60));
    w16(this + 0x44, 0xffff);
    w32(this + 0x48, 0);
    w8(this + 0x60, 0);
    w64(this, 0);
    w64(this + 8, 0);
});
// CAnimBlendSequence::SetBoneTag(int)
single!(G_2e881c, |c| {
    let (this, tag) = ((*c).x[0], (*c).x[1] as u32);
    if tag != u32::MAX {
        let flags = r16(this);
        w16(this + 0x28, tag as u16);
        w16(this, flags | 0x10);
    }
});
// CDirectory::AddItem(const DirectoryInfo &)
single!(G_32f4c8, |c| {
    let (this, item) = ((*c).x[0], (*c).x[1]);
    let count = r32(this + 0xc) as i32;
    let entries = r64(this);
    w32(this + 0xc, count.wrapping_add(1) as u32);
    let to = entries.wrapping_add((count as i64 * 32) as u64);
    let (a, b) = ((r64(item), r64(item + 8)), (r64(item + 16), r64(item + 24)));
    put16(to, a);
    put16(to + 16, b);
});
// CGlass::IsObjectGlass(CEntity *)
single!(G_33092c, |c| {
    let index = r16((*c).x[0] + 0x7c) as i16 as i64;
    let mut info = 0;
    if index >= 0 && index < r32(global(MODEL_COUNT)) as i32 as i64 {
        info = r64(r64(global(MODELS)) + index as u64 * 8);
    }
    let mut glass = 0;
    if r8(info + 0x28) | 2 == 3 {
        let flags = r16(info + 0x56);
        glass = if flags & 0x2000 != 0 { 1 } else { (flags >> 14) as u64 & 1 };
    }
    (*c).x[0] = glass;
});
// CRopes::Init
single!(G_36301c, |_c| {
    let ropes = global(0x7fa310);
    for o in [0x1060, 0, 0x418, 0x830, 0xc48, 0x1478, 0x1890, 0x1ca8] {
        w8(ropes + o, 0);
    }
});
// CCarAI::MellowOutChaseSpeedBoat(CVehicle *)
single!(G_3b1cec, |c| {
    let level = r32(player_ped() + 0x948);
    if level <= 6 {
        w8((*c).x[0] + 0x1d0, (0x0028_1e19_140f_0a08u64 >> (level * 8)) as u8);
    }
});
// COnscreenTimer::ChangeCounterPrefix(unsigned, bool)
single!(G_3cb4d8, |c| {
    let (this, id, prefix) = ((*c).x[0], (*c).x[1] as u32, (*c).x[2]);
    if let Some(at) = [0x44, 0x9c, 0xf4].into_iter().find(|&o| r32(this + o) == id) {
        w8(this + at + 0x54, (prefix & 1) as u8);
    }
});
// CMissionCleanup::CMissionCleanup, AddEntityToList(int, unsigned char)
single!(G_3dc4e0, |c| {
    let this = (*c).x[0];
    w8(this + 0x190, 0);
    for i in 0..50 {
        w8(this + i * 8, 0);
        w32(this + i * 8 + 4, 0);
    }
});
single!(G_3dc99c, |c| {
    let (this, id, kind) = ((*c).x[0], (*c).x[1] as u32, (*c).x[2] as u8);
    if let Some(i) = (0..50).find(|&i| r8(this + i * 8) == 0) {
        let entry = this + i * 8;
        w32(entry + 4, id);
        w8(entry, kind);
        w8(this + 0x190, r8(this + 0x190).wrapping_add(1));
    }
});
// CRunningScript::UpdateCompareFlag(bool)
single!(G_3e3e20, |c| {
    let (this, value) = ((*c).x[0], (*c).x[1] as u32);
    let flag = (r8(this + 0x21e) != 0) as u32 ^ value;
    let state = r16(this + 0x21c) as u32;
    if state == 0 {
        w8(this + 0x215, (flag & 1) as u8);
        return;
    }
    let left = state - 1;
    let old = (r8(this + 0x215) != 0) as u32;
    w16(this + 0x21c, left as u16);
    if state <= 8 {
        w8(this + 0x215, (flag & old) as u8);
    } else {
        w8(this + 0x215, ((flag | old) & 1) as u8);
        if left & 0xffff <= 0x14 {
            w16(this + 0x21c, 0);
        }
    }
});
// CRouteNode::AddRoutePoint(short, CVector)
single!(G_459150, |c| {
    let (id, point) = ((*c).x[0] as u16, (*c).x[1]);
    let nodes = G + 0x8b6204;
    let i = (0..200).find(|&i| r16(nodes + i * 0x14) == 0xffff).unwrap_or(200);
    let node = nodes + i * 0x14;
    w16(node, id);
    for o in [0, 4, 8, 12] {
        w32(node + 4 + o, r32(point + o));
    }
});
// CTheScripts::UndoEntityInvisibilitySettings
single!(G_3f2e54, |_c| {
    let table = global(0x7fb3b0);
    for i in 0..52 {
        let entity = r64(table + i * 8);
        if entity != 0 {
            w64(entity + 0x58, r64(entity + 0x58) | 0x80000);
            w64(table + i * 8, 0);
        }
    }
});
// CRunningScript::CheckDamagedWeaponType(int, int)
single!(G_3f6d80, |c| {
    let (used, asked) = ((*c).x[1] as u32, (*c).x[2] as u32);
    let mask: u64 = match asked {
        0x2f => 0x0000_061f_ffff_ffff,
        0x2e => 0xfff,
        _ => 0,
    };
    (*c).x[0] = if used < 0x2e { mask >> used & 1 } else { 0 };
});
// CMovingThings::Shutdown
single!(G_470330, |_c| {
    for i in 0..12 {
        w8(G + 0x8bbc35 + i * 0x70, 0);
    }
});
// CPlaneBanners::RegisterPoint(CVector, unsigned), Init
single!(G_473ba0, |c| {
    let (point, banner) = ((*c).x[0], (*c).x[1] as u32 as u64);
    let v = (r64(point), r64(point + 8));
    put16(global(0x7fbaf0) + (banner << 7), v);
});
single!(G_46ffbc, |_c| {
    let banners = global(0x7fbaf0);
    let rows = [0x234810, 0x235800, 0x235360, 0x234dc0, 0x235a90, 0x236010, 0x233d80, 0x235c50];
    let values = rows.map(|at| constant(at));
    for i in 0..40 {
        put16(banners + i * 16, values[i as usize % 8]);
    }
});
// CFont::ClearSpecialLanguages, InitPerFrame
single!(G_474ba0, |_c| {
    for slot in [0x7fbb68, 0x7fbb78, 0x7fbb70, 0x7fa6d0] {
        w8(global(slot), 0);
    }
});
single!(G_475990, |_c| {
    let (a, b, font) = (global(0x7fbbf8), global(0x7fbc00), global(FONT));
    w16(a + 0x2c, 0xffff);
    w16(b, 0);
    w32(font + 0x54, 0);
    let extent = r64(G + 0x2326f8);
    w16(font + 0x40, 0);
    w32(font + 0x5c, 0);
    w32(font + 0x6c, 0);
    w64(font + 0x64, extent);
    w64(G + 0x8ec580, G + 0x8ec17c);
});
// CHud::DoHudFade
single!(G_4828ec, |_c| {
    let (timer, alpha) = (global(0x7fbec8), global(0x7fa178));
    let left = r32(timer);
    if left != 0 {
        let a = r8(alpha) as u32;
        w32(timer, left - 1);
        if a >= 0x65 {
            let next = a - 8;
            w8(alpha, if next > 0x64 { next as u8 } else { 0x64 });
        }
    } else {
        let a = r8(alpha) as u32;
        if a <= 0xd0 {
            let base = if a < 0xc9 { a as i32 } else { -0x37 };
            w8(alpha, (base + 8) as u8);
        }
    }
});
// CHud::SetMessage(unsigned short *, unsigned char)
single!(G_485460, |c| {
    let (text, style) = ((*c).x[0], (*c).x[1] as u8);
    let to = global(0x7fbdb0);
    let mut i = 0;
    while i < 256 {
        let ch = r16(text + i * 2);
        if ch == 0 {
            break;
        }
        w16(to + i * 2, ch);
        i += 1;
    }
    let flag = global(0x7fbdb8);
    w16(to + i * 2, 0);
    w8(flag, style);
});
// CMBlur::CMBlur
single!(G_4859a0, |c| {
    let this = (*c).x[0];
    w64(this + 0x10, 0);
    w32(this + 0x18, 0);
    let value = constant(0x234960);
    w32(this + 0x34, 0);
    w32(this + 8, u32::MAX);
    w64(this, u64::MAX);
    put16(this + 0x24, value);
});
// CParticle::RemoveParticle(CParticle *, CParticle *previous, tParticleSystemData *)
single!(G_48d7fc, |c| {
    let (this, previous, system) = ((*c).x[0], (*c).x[1], (*c).x[2]);
    let counts = global(0x7fc0b0);
    let kind = r32(system) as u64;
    let count = r16(counts + kind * 2);
    if count != 0 {
        w16(counts + kind * 2, count - 1);
    }
    let link = if previous == 0 { system + 0x98 } else { previous + 0x48 };
    let free = global(0x7fc0a0);
    let (next, head) = (r64(this + 0x48), r64(free));
    w64(free, this);
    w64(link, next);
    w64(this + 0x48, head);
});
// CBulletTraces::Init
single!(G_498c7c, |_c| {
    let traces = global(0x7fc378);
    for i in 0..16 {
        w8(traces + 0x20 + i * 0x34, 0);
    }
});
// CVisibilityComponents::GetElementGroupDistanceAlpha(RslElementGroup *)
single!(G_4bdcfc, |c| {
    let list = (*c).x[0] + 0x10;
    let first = r64(list);
    (*c).x[0] = if first == list { 0xff } else { r32(first + 0xa8) as u64 };
});
// CVisibilityComponents::GetDistanceSquaredFromCamera(RslV3 *)
single!(G_4bdfe4, |c| {
    let at = (*c).x[0];
    let camera = r64(global(0x7fca28));
    let d = |o: u64| rf32(at + o) - rf32(camera + o);
    let (dx, dy, dz) = (d(0), d(4), d(8));
    (*c).set_s(0, fma(dz, dz, fma(dx, dx, dy * dy)));
});
// CMenuManager::IsAdjustingControls, SetRadioStation(signed char)
single!(G_52b0dc, |c| {
    let screen = r32((*c).x[0] + 0x110).wrapping_sub(13);
    let listed = 0x0004_0000_0000_0041u64 >> (screen & 63) & 1;
    (*c).x[0] = if screen < 0x33 { listed } else { 0 };
});
single!(G_534614, |c| {
    let station = (*c).x[1];
    if station as u8 <= 10 {
        w8(global(0x7fd390), station as u8);
    }
});
// CEventList::Update
single!(G_3333f4, |_c| {
    let (time, newest, events) = (r32(global(TIME_MS)), global(0x7f9968), global(EVENTS));
    w32(newest, 0);
    for i in 0..64 {
        let e = events + i * 0x30;
        if r32(e) == 0 {
            continue;
        }
        let state = if time > r32(e + 0x28) { 1 } else { r32(e + 0x2c) };
        if state == 2 {
            w32(e + 0x2c, 1);
        } else if state == 1 {
            w32(e, 0);
            w32(e + 0x2c, 0);
        }
    }
});
// float CCurves::CalcSpeedScaleFactor(const CVector *, const CVector *, float, float, float, float)
single!(G_3bd614, |c| {
    let (p, q) = ((*c).x[0], (*c).x[1]);
    let (a, b, cc, d) = ((*c).s(0), (*c).s(1), (*c).s(2), (*c).s(3));
    let (px, py, qx, qy) = (rf32(p), rf32(p + 4), rf32(q), rf32(q + 4));
    let (dy, dx) = (py - qy, px - qx);
    let dot = fma(a, cc, b * d);
    let distance = sqrt(fma(dx, dx, dy * dy));
    let mut across = fma(px, b, -py * a) - fma(qx, b, -qy * a);
    if across < 0.0 {
        across = -across;
    }
    let turning = fma(1.0 - dot, 0.25, 1.0) * distance;
    let straight = distance + across;
    (*c).set_s(0, if dot > f32::from_bits(0x3f666666) { straight } else { turning });
});
// CUpsideDownCarCheck::RemoveCarFromCheck(int), HasCarBeenUpsideDownForAWhile(int)
single!(G_3dd6c4, |c| {
    let (this, id) = ((*c).x[0], (*c).x[1] as u32);
    for i in 0..6 {
        if r32(this + i * 8) == id {
            w64(this + i * 8, 0xffff_ffff);
        }
    }
});
single!(G_3dd740, |c| {
    let (this, id) = ((*c).x[0], (*c).x[1] as u32);
    let long = (0..6).find(|&i| r32(this + i * 8) == id).is_some_and(|i| r32(this + i * 8 + 4) > 1000);
    (*c).x[0] = long as u64;
});
// CTheScripts::IsPedStopped(CPed *)
single!(G_3f4130, |c| {
    let ped = (*c).x[0];
    let stopped = if r8(ped + 0x618) != 0 && r64(ped + 0x610) != 0 {
        let limit = stopped_limit();
        rf32(r64(ped + 0x610) + 0x160) <= limit
    } else {
        r32(ped + 0x3e4) <= 1 && r64(ped + 0x1c0) & 0x1801 == 1 && rf32(ped + 0x380) == 0.0 && rf32(ped + 0x384) == 0.0
    };
    (*c).x[0] = stopped as u64;
});
// CPointLights::Init
single!(G_48fc40, |_c| {
    let (lights, count, other) = (global(0x7fc1f0), global(0x7fc1f8), global(0x7fc200));
    let value = constant(IDENTITY);
    for i in 0..8 {
        put16(lights + i * 16, (0, 0));
    }
    w32(count, 0);
    for i in 0..32 {
        put16(other + i * 16, value);
    }
});
// int CMessages::WideStringCompare(unsigned short *, unsigned short *, unsigned short)
single!(G_4be478, |c| {
    let (a, b, limit) = ((*c).x[0], (*c).x[1], (*c).x[2] as u16);
    let length = |s: u64| {
        let mut n = 0u32;
        while r16(s + n as u64 * 2) != 0 {
            n += 1;
        }
        n
    };
    let (first, in_a, in_b) = (r16(a), length(a) as u16, length(b) as u16);
    let mut same = 1;
    if in_a != in_b && (in_a < limit || in_b < limit) {
        same = 0;
    } else if first != 0 && limit != 0 {
        if first != r16(b) {
            same = 0;
        } else {
            let mut i = 1u64;
            loop {
                let ch = r16(a + i * 2);
                if ch == 0 || i >= limit as u64 {
                    break;
                }
                if ch != r16(b + i * 2) {
                    same = 0;
                    break;
                }
                i += 1;
            }
        }
    }
    (*c).x[0] = same;
});
// CCranes::DeActivateCrane(float, float): the nearest crane within 100 units; without one the record before the first
single!(G_4e8ac4, |c| {
    let (x, y) = ((*c).s(0), (*c).s(1));
    let count = r32(global(0x7fcc48)) as i32;
    let cranes = global(0x7fcc50);
    let mut nearest = -1i64;
    let mut best = f32::from_bits(0x47c34ff3);
    for i in 0..count.max(0) as i64 {
        let object = r64(cranes + i as u64 * 0x90);
        let dy = y - rf32(object + 0x44);
        let dx = x - rf32(object + 0x40);
        let distance = sqrt(fma(dx, dx, dy * dy));
        if distance < best && distance < 100.0 {
            best = distance;
            nearest = i;
        }
    }
    w16(cranes.wrapping_add((nearest * 0x90) as u64).wrapping_add(0x84), 2);
});
// CShotInfo::Initialise
single!(G_5088ec, |_c| {
    let value = constant(IDENTITY);
    for i in 0..100 {
        let shot = G + 0x9cd350 + i * 0x38;
        w8(shot + 0x34, 0);
        w32(shot, 0x11);
        put16(shot + 4, value);
        put16(shot + 0x14, value);
        w32(shot + 0x24, 0x3f800000);
        w64(shot + 0x28, 0);
        w32(shot + 0x30, 0);
    }
    let table = global(0x7fcf40);
    for (i, at) in [0x233510, 0x235af0, 0x234fe0, 0x234df0, 0x235840].into_iter().enumerate() {
        put16(table + i as u64 * 16, constant(at));
    }
});
