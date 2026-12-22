//! CTheZones set-up, searches by label and position, the zone info of the time of day, and saving (libGame.so 2.4.379).
//! The zone and info layouts are described in zones.rs.

use crate::cpu::Cpu;
use crate::guest::{call, fcvtzu, fma};
use crate::mem::*;
use crate::zones::{add_audio, inside, ZONE};

const NEW: u64 = 0x2e1c9c;
const NEW_ARRAY: u64 = 0x2e1d20;
const PLAYER_COORS: u64 = 0x354174; // returns a CVector through x8
const TIME_IN_RANGE: u64 = 0x32ea2c; // CClock::GetIsTimeInRange(from, to)
const ALLOCATE: u64 = 0x2d2eb8; // cRelocatableChunkWriter::AllocateRaw
const ADD_PATCH: u64 = 0x2d2ddc;

// the four zone arrays of CTheZones: (pointer field, count field)
const NAV: (u64, u64) = (0x08, 0x20);
const INFO: (u64, u64) = (0x10, 0x22);
const DATA: (u64, u64) = (0x18, 0x24);
const MAP: (u64, u64) = (0x28, 0x78);

unsafe fn element(this: u64, array: (u64, u64), i: u64) -> u64 {
    r64(this + array.0).wrapping_add(i * ZONE)
}
/// The default 4 km box of the root zones.
unsafe fn world_box(zone: u64) {
    for (k, v) in [-2000.0f32, -2000.0, -500.0, 2000.0, 2000.0, 500.0].iter().enumerate() {
        w32f(zone + 8 + 4 * k as u64, *v);
    }
}
unsafe fn clear_zone(zone: u64, kind: Option<u32>) {
    w64(zone, 0);
    core::ptr::write_bytes((zone + 8) as *mut u8, 0, 0x18);
    if let Some(kind) = kind {
        w32(zone + 0x20, kind);
    }
    w32(zone + 0x28, 0);
    core::ptr::write_bytes((zone + 0x30) as *mut u8, 0, 0x18);
}

// Init
effect!(G_37ecb8, |c, a| {
    let global = got(0x7f9310);
    let mut this = a.x[0];
    if r64(global) == 0 {
        loop {
            this = call(c, NEW, &[0x80]).0;
            w64(global, this);
            if this != 0 {
                break;
            }
        }
    }
    for (field, size) in [(NAV.0, 0x13b0), (INFO.0, 0x2f88), (DATA.0, 0x59c8), (MAP.0, 0x1ef0)] {
        w64(this + field, call(c, NEW_ARRAY, &[size]).0);
    }
    w16(this + 0x7a, 0);
    core::ptr::write_bytes((this + 0x30) as *mut u8, 0xff, 0x48);
    for i in 0..70 {
        clear_zone(element(this, NAV, i), None);
        w32(element(this, NAV, i) + 0x20, 0);
    }
    for i in 0..169 {
        clear_zone(element(this, INFO, i), Some(2));
    }
    for i in 0..338 {
        let at = r64(this + DATA.0) + i * 0x44;
        w16(at, 10);
        for k in 0..8 {
            w16(at + 2 + 2 * k, 111 * (k as u16 + 1));
        }
        w16(at + 0x12, 1000);
        w16(at + 0x14, 500);
        w16(at + 0x16, 1000);
        w16(at + 0x2a, 50);
        for k in 0..9 {
            w16(at + 0x18 + 2 * k, 50);
        }
        w16(at + 0x2c, 12);
        w16(at + 0x40, 50);
        for k in 0..9 {
            w16(at + 0x2e + 2 * k, 50);
        }
        w16(at + 0x42, 0);
    }
    let city = r64(this + INFO.0);
    w32(this + NAV.1, 0x10001); // one navigation and one info zone
    w16(this + DATA.1, 1);
    w64(city, u64::from_le_bytes(*b"CITYINF\0"));
    world_box(city);
    w32(city + 0x24, 0);
    w32(city + 0x20, 2);
    let nav = r64(this + NAV.0);
    core::ptr::copy_nonoverlapping(b"E_C\0".as_ptr(), (nav + 3) as *mut u8, 4);
    core::ptr::copy_nonoverlapping(b"VICE".as_ptr(), nav as *mut u8, 4);
    world_box(nav);
    w32(nav + 0x24, 0);
    w32(nav + 0x20, 0);
    w32(this, 0);
    for i in 0..110 {
        clear_zone(element(this, MAP, i), Some(3));
    }
    w16(this + MAP.1, 1);
    let map = r64(this + MAP.0);
    core::ptr::copy_nonoverlapping(b"MAP\0".as_ptr(), (map + 3) as *mut u8, 4);
    core::ptr::copy_nonoverlapping(b"THEM".as_ptr(), map as *mut u8, 4);
    world_box(map);
    w32(map + 0x24, 0);
});

/// GetLevelFromPosition: the level of the map zones around a point, preferring the current one.
unsafe fn level_at(this: u64, point: u64) -> u32 {
    let count = r16(this + MAP.1) as u64;
    if count < 2 {
        return 0;
    }
    let current = r32(got(0x7f9a10));
    let mut found = 0;
    for i in 1..count {
        let zone = element(this, MAP, i);
        if inside(point, zone) {
            let level = r32(zone + 0x24);
            if level == current {
                return current;
            }
            found = if current != 4 && level == 4 {
                if found == 0 { 4 } else { found }
            } else {
                level
            };
        }
    }
    found
}
// GetLevelFromPosition
change!(G_37f37c, G_37f37c_orig, W0, |a| [], |c| {
    let level = level_at(c.x[0], c.x[1]);
    c.set_w(0, level);
});
// Update: remember the level the player is in
effect!(G_37f2d4, |c, a| {
    let this = a.x[0];
    let info = got(0x7f9120).wrapping_add(r8(got(0x7f9118)) as u64 * 0x1a0);
    if r64(info) == 0 {
        return;
    }
    let vehicle = r64(info + 8);
    let mut point = [0u32; 4];
    if vehicle != 0 && r8(vehicle + 0x2cd) & 8 != 0 {
        core::ptr::copy_nonoverlapping((vehicle + 0x40) as *const u8, point.as_mut_ptr() as *mut u8, 16);
    } else {
        call(c, PLAYER_COORS, &[0, 0, 0, 0, 0, 0, 0, 0, point.as_mut_ptr() as u64]);
    }
    let level = level_at(this, point.as_ptr() as u64);
    w32(this, level);
});

/// ZoneIsEntirelyContainedWithinOtherZone.
unsafe fn contained(zone: u64, outer: u64) -> bool {
    (0..3).all(|k| rf32(zone + 8 + 4 * k) >= rf32(outer + 8 + 4 * k) && rf32(zone + 0x14 + 4 * k) <= rf32(outer + 0x14 + 4 * k))
}
change!(G_37fafc, G_37fafc_orig, W0, |a| [], |c| {
    let inside = contained(c.x[1], c.x[2]);
    c.set_w(0, inside as u32);
});
// CheckZonesForOverlap: it only formats debug messages that are thrown away
change!(G_37f9ec, G_37f9ec_orig, None, |a| [], |c| {});

/// InsertZoneIntoZoneHierRecursive: below the smallest zone that contains it, taking over contained siblings.
unsafe fn insert(zone: u64, parent: u64) -> bool {
    if parent == 0 || !contained(zone, parent) {
        return false;
    }
    let first = r64(parent + 0x30);
    let mut child = first;
    while child != 0 {
        if insert(zone, child) {
            return true;
        }
        child = r64(child + 0x40);
    }
    let first = r64(parent + 0x30);
    if first == 0 {
        w64(zone + 0x38, parent);
        w64(zone + 0x40, 0);
        w64(parent + 0x30, zone);
        return true;
    }
    let mut count = 0u16;
    let mut sibling = first;
    while sibling != 0 {
        let inner = contained(sibling, zone);
        sibling = r64(sibling + 0x40);
        if inner {
            count = count.wrapping_add(1);
        }
    }
    let next = r64(parent + 0x30);
    w64(zone + 0x38, parent);
    w64(zone + 0x40, next);
    w64(parent + 0x30, zone);
    if count == 0 {
        return true;
    }
    let mut previous = zone;
    let mut current = r64(zone + 0x40);
    while current != 0 {
        let next = r64(current + 0x40);
        if contained(current, zone) {
            w64(previous + 0x40, next);
            w64(current + 0x38, zone);
            w64(current + 0x40, r64(zone + 0x30));
            w64(zone + 0x30, current);
        } else {
            previous = current;
        }
        current = next;
    }
    true
}
/// The zones a tree operation may write: all navigation zones.
unsafe fn tree(this: u64) -> (u64, usize) {
    (r64(this + NAV.0), 0x13b0)
}
change!(G_37ff90, G_37ff90_orig, W0, |a| [tree(a.x[0])], |c| {
    let done = insert(c.x[1], c.x[2]);
    c.set_w(0, done as u32);
});
unsafe fn add_to_tree(this: u64, zone: u64) -> bool {
    core::ptr::write_bytes((zone + 0x30) as *mut u8, 0, 0x18);
    insert(zone, r64(this + NAV.0))
}
change!(G_37fe8c, G_37fe8c_orig, W0, |a| [tree(a.x[0])], |c| {
    let done = add_to_tree(c.x[0], c.x[1]);
    c.set_w(0, done as u32);
});
// PostZoneCreation: build the tree, then the list of audio zones
change!(G_37fd2c, G_37fd2c_orig, None, |a| [tree(a.x[0]), (a.x[0] + 0x30, 0x4c)], |c| {
    let this = c.x[0];
    let mut i = 1;
    if r16(this + NAV.1) >= 2 {
        loop {
            add_to_tree(this, element(this, NAV, i));
            i += 1;
            if i >= r16(this + NAV.1) as u64 {
                break;
            }
        }
    }
    let mut zone = r64(this + NAV.0);
    let mut up = false;
    while zone != 0 {
        if !up {
            let child = r64(zone + 0x30);
            if child != 0 {
                zone = child;
                continue;
            }
        }
        if r32(zone + 0x20) == 0 {
            add_audio(this, zone);
        }
        let sibling = r64(zone + 0x40);
        up = sibling == 0;
        zone = if up { r64(zone + 0x38) } else { sibling };
    }
});

/// __strcpy_chk into a zone label: the string and its NUL.
unsafe fn copy_label(to: u64, from: &[u8; 8]) {
    let n = from.iter().position(|&b| b == 0).unwrap_or(7) + 1;
    core::ptr::copy_nonoverlapping(from.as_ptr(), to as *mut u8, n);
}
// CreateZone(label, type, level, x1, y1, z1, x2, y2, z2)
change!(G_37f510, G_37f510_orig, None,
    |a| [(a.x[1], a_len(a.x[1])), (a.x[0] + 0x20, 6), (a.x[0] + 0x78, 2), created(a.x[0], a.w(2))],
    |c| {
        let (this, label, kind, level) = (c.x[0], c.x[1], c.w(2), c.w(3));
        // the corners in either order
        let order = |p: f32, q: f32| if p > q { (q, p) } else { (p, q) };
        let (x0, x1) = order(c.s(0), c.s(3));
        let (y0, y1) = order(c.s(1), c.s(4));
        let (z0, z1) = order(c.s(2), c.s(5));
        for i in 0..a_len(label) as u64 {
            let ch = r8(label + i);
            if ch.is_ascii_lowercase() {
                w8(label + i, ch - 0x20);
            }
        }
        let mut name = [0u8; 8];
        for i in 0..7 {
            name[i] = r8(label + i as u64);
            if name[i] == 0 {
                break;
            }
        }
        let (array, stored) = match kind {
            0 | 1 => (NAV, kind),
            2 => (INFO, 2),
            3 => (MAP, 3),
            _ => return,
        };
        let zone = element(this, array, r16(this + array.1) as u64);
        copy_label(zone, &name);
        w32(zone + 0x20, stored);
        for (k, v) in [x0, y0, z0, x1, y1, z1].iter().enumerate() {
            w32f(zone + 8 + 4 * k as u64, *v);
        }
        w32(zone + 0x24, level);
        if kind == 2 {
            // an info zone owns two entries of zone info, day and night
            w16(zone + 0x28, r16(this + DATA.1));
            let night = r16(this + DATA.1).wrapping_add(1);
            w16(this + DATA.1, night);
            w16(zone + 0x2a, night);
            w16(this + DATA.1, r16(this + DATA.1).wrapping_add(1));
        }
        w16(this + array.1, r16(this + array.1).wrapping_add(1));
    });
/// strlen of a label, as the original truncates it to 16 bits.
unsafe fn a_len(label: u64) -> usize {
    let mut n = 0u64;
    while r8(label + n) != 0 {
        n += 1;
    }
    (n & 0xffff) as usize
}
/// The zone CreateZone is about to fill.
unsafe fn created(this: u64, kind: u32) -> (u64, usize) {
    let array = match kind {
        0 | 1 => NAV,
        2 => INFO,
        3 => MAP,
        _ => return (0, 0),
    };
    (element(this, array, r16(this + array.1) as u64), ZONE as usize)
}

/// The array a zone type searches.
fn searched(kind: u32) -> Option<(u64, u64)> {
    match kind {
        0 | 1 => Some(NAV),
        2 => Some(INFO),
        3 => Some(MAP),
        _ => None,
    }
}
/// The label as the eight bytes the searches compare.
unsafe fn key(label: u64) -> u64 {
    let mut name = [0u8; 8];
    for i in 0..8 {
        name[i] = r8(label + i as u64);
        if name[i] == 0 {
            break;
        }
    }
    u64::from_le_bytes(name)
}
/// Walk from the zone counter at this + 4 until a label matches; returns its index.
unsafe fn search(this: u64, label: u64, array: (u64, u64)) -> Option<u16> {
    loop {
        let i = r16(this + 4);
        if i >= r16(this + array.1) {
            return None;
        }
        if r64(element(this, array, i as u64)) == label {
            return Some(i);
        }
        w16(this + 4, i.wrapping_add(1));
    }
}
// FindZoneByLabel
change!(G_380100, G_380100_orig, X0, |a| [(a.x[0] + 4, 2)], |c| {
    let (this, label) = (c.x[0], key(c.x[1]));
    let mut found = 0;
    if let Some(array) = searched(c.w(2)) {
        w16(this + 4, 0);
        if let Some(i) = search(this, label, array) {
            found = element(this, array, i as u64);
        }
    }
    c.x[0] = found;
});
// FindZoneByLabelAndReturnIndex
change!(G_380268, G_380268_orig, W0, |a| [(a.x[0] + 4, 2)], |c| {
    let (this, label) = (c.x[0], key(c.x[1]));
    let mut found = 0xffff;
    if let Some(array) = searched(c.w(2)) {
        w16(this + 4, 0);
        if let Some(i) = search(this, label, array) {
            found = i as u32;
        }
    }
    c.set_w(0, found);
});
// FindNextZoneByLabelAndReturnIndex
change!(G_3803ac, G_3803ac_orig, W0, |a| [(a.x[0] + 4, 2)], |c| {
    let (this, kind) = (c.x[0], c.w(2));
    w16(this + 4, r16(this + 4).wrapping_add(1));
    let label = key(c.x[1]);
    let found = searched(kind).and_then(|array| search(this, label, array)).map_or(0xffff, |i| i as u32);
    c.set_w(0, found);
});
macro_rules! get {
    ($name:ident, $orig:ident, $array:expr) => {
        change!($name, $orig, X0, |a| [], |c| { c.x[0] = element(c.x[0], $array, c.w(1) as u16 as u64) });
    };
}
get!(G_38022c, G_38022c_orig, NAV); // GetNavigationZone
get!(G_380240, G_380240_orig, INFO); // GetInfoZone
get!(G_380254, G_380254_orig, MAP); // GetMapZone

/// FindInformationZoneForPosition: the first info zone after the city that holds the point, else the city.
unsafe fn info_zone(this: u64, point: u64) -> u64 {
    let city = r64(this + INFO.0);
    let count = r16(this + INFO.1) as u64;
    (1..count).map(|i| city + i * ZONE).find(|&z| inside(point, z)).unwrap_or(city)
}
change!(G_3804fc, G_3804fc_orig, X0, |a| [], |c| { c.x[0] = info_zone(c.x[0], c.x[1]) });
/// The zone info a zone (possibly null) uses by day or at night.
unsafe fn data_of(this: u64, zone: u64, day: bool) -> u64 {
    let base = r64(this + DATA.0);
    if zone == 0 {
        base
    } else {
        base + r16(zone + if day { 0x28 } else { 0x2a }) as u64 * 0x44
    }
}
// GetZoneInfo(point, day)
change!(G_380774, G_380774_orig, X0, |a| [], |c| {
    let zone = info_zone(c.x[0], c.x[1]);
    c.x[0] = data_of(c.x[0], zone, c.w(2) as u8 != 0);
});
// GetZoneInfoForTimeOfDay(point, out): between day and night only the first field mixes both; the rest read the night
// values alone, as the original does.
effect!(G_380a60, |c, a| {
    let (this, point, out) = (a.x[0], a.x[1], a.x[2]);
    let day = data_of(this, info_zone(this, point), true);
    let night = data_of(this, info_zone(this, point), false);
    let in_range = |from: u64, to: u64| call(c, TIME_IN_RANGE, &[from, to]).0 & 1 != 0;
    // the order the fields are written in
    let fields = (0..=0x2c).step_by(2).chain([0x40]).chain((0x2e..=0x3e).step_by(2));
    if in_range(8, 0x13) {
        for at in fields {
            w16(out + at, r16(day + at));
        }
    } else if in_range(0x16, 5) {
        for at in fields {
            w16(out + at, r16(night + at));
        }
    } else {
        let evening = in_range(0x13, 0x16);
        let hour = r8(got(0x7f9770));
        // value = first * s0 + s1 * night
        let (s0, s1) = if evening {
            let w = hour.wrapping_sub(0x13) as f32 / 3.0;
            (w, 1.0 - w)
        } else {
            let w = hour.wrapping_sub(5) as f32 / 3.0;
            (1.0 - w, w)
        };
        for at in fields {
            let other = r16(night + at) as f32;
            let first = if at == 0 { r16(day + at) as f32 } else { other };
            w16(out + at, fcvtzu(fma(first, s0, s1 * other)).min(0xffff) as u16);
        }
    }
    let source = if in_range(5, 0x13) { day } else { night };
    w16(out + 0x42, r16(source + 0x42));
});
// GetZonePedGroupForTimeOfDay(point)
effect!(G_381194, |c, a| {
    let day = call(c, TIME_IN_RANGE, &[5, 0x13]).0 & 1 != 0;
    let zone = info_zone(a.x[0], a.x[1]);
    let data = data_of(a.x[0], zone, day);
    (*c).x[0] = r16(data + 0x42) as u64;
});

// Write(writer): the object, its four arrays, and every tree pointer as a patch
effect!(G_381340, |c, a| {
    let (this, writer) = (a.x[0], a.x[1]);
    call(c, ALLOCATE, &[writer, this, 0x80, 8, 0, 1]);
    for (array, size, align) in [(NAV, ZONE, 8), (INFO, ZONE, 8), (DATA, 0x44, 4), (MAP, ZONE, 8)] {
        let bytes = r16(this + array.1) as u64 * size;
        call(c, ALLOCATE, &[writer, r64(this + array.0), bytes, align, 0, 1]);
        call(c, ADD_PATCH, &[writer, this + array.0]);
    }
    for array in [NAV, INFO, MAP] {
        let mut i = 0;
        while i < r16(this + array.1) as u64 {
            for field in [0x30, 0x38, 0x40] {
                call(c, ADD_PATCH, &[writer, element(this, array, i) + field]);
            }
            i += 1;
        }
    }
});
