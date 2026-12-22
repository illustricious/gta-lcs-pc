//! CTheZones lookups and setters (libGame.so 2.4.379).
//!
//! A zone is 0x48 bytes: min corner +0x08, max corner +0x14, type +0x20, first child +0x30, parent +0x38, next sibling
//! +0x40, info indices +0x28 (day) and +0x2a (night). CTheZones: +0x08 navigation zones, +0x10 info zones, +0x18 zone
//! info (0x44 bytes each), +0x30 audio zone indices, +0x7a their count.

use crate::cpu::Cpu;
use crate::mem::*;

pub(crate) const ZONE: u64 = 0x48;
const AUDIO: (u64, usize) = (0x30, 0x4c); // the audio zone list and its count

pub(crate) unsafe fn inside(point: u64, zone: u64) -> bool {
    // every comparison is false for NaN, as in the original
    (0..3).all(|k| {
        let v = rf32(point + 4 * k);
        v >= rf32(zone + 8 + 4 * k) && v <= rf32(zone + 0x14 + 4 * k)
    })
}
pub(crate) unsafe fn add_audio(this: u64, zone: u64) {
    let base = r64(this + 8);
    let index = (0..0x46u64).find(|&i| base.wrapping_add(i * ZONE) == zone).map_or(0xffff, |i| i as u16);
    let count = r16(this + 0x7a);
    w16(this + 0x30 + count as u64 * 2, index);
    w16(this + 0x7a, r16(this + 0x7a).wrapping_add(1));
}
/// The zone info a zone uses by day or at night.
unsafe fn info(a: &Cpu) -> u64 {
    let zone = r64(a.x[0] + 0x10).wrapping_add((a.w(1) as u16 as u64) * ZONE);
    let index = r16(zone + if a.w(2) as u8 != 0 { 0x28 } else { 0x2a });
    r64(a.x[0] + 0x18).wrapping_add(index as u64 * 0x44)
}
/// Running totals of `n` 16-bit values starting at `first`.
unsafe fn totals(out: u64, values: u64, n: u64, first: u16) {
    let mut sum = first;
    for k in 0..n {
        sum = sum.wrapping_add(r16(values + 2 * k));
        w16(out + 2 * k, sum);
    }
}

// InitialiseAudioZoneArray: walk the zone tree depth first, collecting zones of type 0
change!(G_37fe9c, G_37fe9c_orig, None, |a| [(a.x[0] + AUDIO.0, AUDIO.1)], |c| {
    let this = c.x[0];
    let mut zone = r64(this + 8);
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
// PointLiesWithinZone
change!(G_38009c, G_38009c_orig, W0, |a| [], |c| { c.set_w(0, inside(c.x[1], c.x[2]) as u32) });
// FindSmallestNavigationZoneForPosition
change!(G_38065c, G_38065c_orig, X0, |a| [], |c| {
    let (point, want0, want1) = (c.x[1], c.w(2) & 1 != 0, c.w(3) & 1 != 0);
    let wanted = |z: u64| (want0 && r32(z + 0x20) == 0) || (want1 && r32(z + 0x20) == 1);
    let mut zone = r64(c.x[0] + 8);
    let mut best = 0;
    if inside(point, zone) {
        loop {
            if wanted(zone) {
                best = zone;
            }
            zone = r64(zone + 0x30);
            while zone != 0 && !inside(point, zone) {
                zone = r64(zone + 0x40);
            }
            if zone == 0 {
                break;
            }
        }
    }
    c.x[0] = best;
});
// SetZoneCarInfo
change!(G_3807c4, G_3807c4_orig, None, |a| [(info(&a), 0x44)], |c| {
    let out = info(c);
    w16(out, c.w(3) as u16);
    w16(out + 0x2a, c.w(4) as u16);
    totals(out + 0x18, c.x[5], 9, c.w(4) as u16);
});
// SetZoneCivilianCarInfo
change!(G_38086c, G_38086c_orig, None, |a| [(info(&a), 0x44)], |c| {
    let out = info(c);
    totals(out + 2, c.x[3], 9, 0);
    totals(out + 0x14, c.x[4], 2, 0);
});
// SetZonePedInfo: the last six groups are on the stack
change!(G_38091c, G_38091c_orig, None, |a| [(info(&a), 0x44)], |c| {
    let out = info(c);
    let stack = |k: u64| r16(c.x[31] + 8 * k);
    let last = stack(5);
    w16(out + 0x40, last);
    w16(out + 0x2c, c.w(3) as u16);
    let mut sum = last;
    let groups = [c.w(4) as u16, c.w(5) as u16, c.w(6) as u16, c.w(7) as u16, stack(0), stack(1), stack(2), stack(3), stack(4)];
    for (k, g) in groups.iter().enumerate() {
        sum = sum.wrapping_add(*g);
        w16(out + 0x2e + 2 * k as u64, sum);
    }
});

macro_rules! set {
    ($name:ident, $orig:ident, $at:expr) => {
        change!($name, $orig, None, |a| [(info(&a) + $at, 2)], |c| { w16(info(c) + $at, c.w(3) as u16) });
    };
}
set!(G_3809bc, G_3809bc_orig, 0); // SetCarDensity
set!(G_3809f0, G_3809f0_orig, 0x2c); // SetPedDensity
set!(G_380a28, G_380a28_orig, 0x42); // SetPedGroup

// AddZoneToAudioZoneArray
change!(G_381200, G_381200_orig, None, |a| [(a.x[0] + AUDIO.0, AUDIO.1)], |c| {
    if r32(c.x[1] + 0x20) == 0 {
        add_audio(c.x[0], c.x[1]);
    }
});
// FindAudioZone
change!(G_38124c, G_38124c_orig, W0, |a| [], |c| {
    let (this, point) = (c.x[0], c.x[1]);
    let count = r16(this + 0x7a) as u64;
    let zones = r64(this + 8);
    let found = (0..count).find(|&i| inside(point, zones.wrapping_add(r16(this + 0x30 + 2 * i) as u64 * ZONE)));
    c.set_w(0, found.map_or(0xffff, |i| i as u32));
});
// GetIndexForNavigationZonePointer: exact division by 0x48
change!(G_3812f8, G_3812f8_orig, W0, |a| [], |c| {
    let index = if c.x[1] == 0 {
        u32::MAX
    } else {
        ((c.x[1].wrapping_sub(r64(c.x[0] + 8)) >> 3) as u32).wrapping_mul(0x38e3_8e39)
    };
    c.set_w(0, index);
});
// GetPointerForNavigationZoneIndex
change!(G_381320, G_381320_orig, X0, |a| [], |c| {
    let index = c.w(1) as i32;
    c.x[0] = if index == -1 { 0 } else { r64(c.x[0] + 8).wrapping_add((index as i64 * ZONE as i64) as u64) };
});
