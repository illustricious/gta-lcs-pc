//! CRestart (libGame.so 2.4.379): where the player wakes up after being killed or arrested.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, fma};
use crate::mem::*;
use crate::pathfind::push;

// globals, as GOT slots
const HOSPITAL_POINTS: u64 = 0x7fb1e0; // 8 x (x, y, z, w)
const HOSPITAL_HEADINGS: u64 = 0x7fb1d8;
const HOSPITAL_COUNT: u64 = 0x7fb200; // u16
const HOSPITAL_LEVEL: u64 = 0x7fafd8; // u8 override
const POLICE_POINTS: u64 = 0x7fb1f0;
const POLICE_HEADINGS: u64 = 0x7fb1e8;
const POLICE_COUNT: u64 = 0x7fb1f8;
const POLICE_LEVEL: u64 = 0x7fafe0;
const OVERRIDE: u64 = 0x7fb208;
const OVERRIDE_POSITION: u64 = 0x7fb210;
const OVERRIDE_HEADING: u64 = 0x7fb218;
const FADE_AFTER_DEATH: u64 = 0x7faff8;
const FADE_AFTER_ARREST: u64 = 0x7fb000;
const ZONES: u64 = 0x7f9310; // gpTheZones
const PATHS: u64 = 0x7f9338; // gpThePaths

const GET_LEVEL: u64 = 0x37f37c; // CTheZones::GetLevelFromPosition
const CLOSEST_NODE: u64 = 0x3cddc8; // CPathFind::FindNodeClosestToCoors

struct Kind {
    points: u64,
    headings: u64,
    count: u64,
    level: u64,
}
const HOSPITAL: Kind = Kind { points: HOSPITAL_POINTS, headings: HOSPITAL_HEADINGS, count: HOSPITAL_COUNT, level: HOSPITAL_LEVEL };
const POLICE: Kind = Kind { points: POLICE_POINTS, headings: POLICE_HEADINGS, count: POLICE_COUNT, level: POLICE_LEVEL };

unsafe fn initialise() {
    for k in [HOSPITAL, POLICE] {
        core::ptr::write_bytes(got(k.headings) as *mut u8, 0, 32);
        for i in 0..8 {
            let p = got(k.points) + i * 16;
            w64(p, 0);
            w32(p + 8, 0);
            wf32(p + 12, 1.0);
        }
    }
    w16(got(HOSPITAL_COUNT), 0);
    w16(got(POLICE_COUNT), 0);
    w8(got(OVERRIDE), 0);
    let pos = got(OVERRIDE_POSITION);
    w64(pos, 0);
    w32(pos + 8, 0);
    wf32(pos + 12, 1.0);
    w8(got(FADE_AFTER_ARREST), 1);
    w8(got(FADE_AFTER_DEATH), 1);
    w32(got(OVERRIDE_HEADING), 0);
    w8(got(HOSPITAL_LEVEL), 0);
    w8(got(POLICE_LEVEL), 0);
}

unsafe fn add(k: Kind, pos: u64, heading: f32) {
    let count = r16(got(k.count));
    let p = got(k.points) + count as u64 * 16;
    w32(p, r32(pos));
    w32(p + 4, r32(pos + 4));
    w16(got(k.count), count.wrapping_add(1));
    w32(p + 8, r32(pos + 8));
    wf32(got(k.headings) + count as u64 * 4, heading);
    w32(p + 12, r32(pos + 12));
}

unsafe fn square_distance(pos: u64, p: u64) -> f32 {
    let dy = rf32(pos + 4) - rf32(p + 4);
    let dx = rf32(pos) - rf32(p);
    let dz = rf32(pos + 8) - rf32(p + 8);
    fma(dz, dz, fma(dx, dx, dy * dy))
}

/// The closest restart point on the player's island (or the island a mission forces), else the closest one anywhere,
/// else the closest road node. `hospital` also accepts any point when the position is on no island.
unsafe fn find_closest(c: *mut Cpu, k: Kind, hospital: bool, pos: u64, out: u64, heading: u64) {
    let level_of = |c: *mut Cpu, p: u64| call(c, GET_LEVEL, &[r64(got(ZONES)), p]).0 as u32;
    let level = level_of(c, pos);
    if r8(got(OVERRIDE)) != 0 {
        let from = got(OVERRIDE_POSITION);
        for i in 0..3 {
            w32(out + i * 4, r32(from + i * 4));
        }
        w8(got(OVERRIDE), 0);
        w32(out + 12, r32(from + 12));
        w32(heading, r32(got(OVERRIDE_HEADING)));
        return;
    }
    let count = |k: &Kind| r16(got(k.count)) as u64;
    let points = got(k.points);
    let mut best = 16_000_000.0f32;
    let mut index = 8u64;
    if count(&k) != 0 {
        let mut i = 0;
        loop {
            let p = points + i * 16;
            let here = level_of(c, p);
            let forced = r8(got(k.level)) as u32;
            let accept = if forced != 0 { here == forced } else { (hospital && level == 0) || here == level };
            if accept {
                let d = square_distance(pos, p);
                if d < best {
                    best = d;
                    index = i;
                }
            }
            i += 1;
            if i >= count(&k) {
                break;
            }
        }
        if index == 8 {
            for i in 0..count(&k) {
                let d = square_distance(pos, points + i * 16);
                if d < best {
                    best = d;
                    index = i;
                }
            }
        }
    }
    if index != 8 {
        let p = points + index * 16;
        for i in 0..4 {
            w32(out + i * 4, r32(p + i * 4));
        }
        w32(heading, r32(got(k.headings) + index * 4));
        return;
    }
    let paths = r64(got(PATHS));
    let nodes = r64(paths);
    let (sp, old) = push(c, 0x20);
    for i in 0..4 {
        w32(sp + 8 + i * 4, r32(pos + i * 4));
    }
    let node = call_f(c, CLOSEST_NODE, &[paths, sp + 8, 1, 0, 0, 0, 0], &[f32::from_bits(0x4974_23fe)]).0 as i32;
    (*c).x[31] = old;
    let node = nodes.wrapping_add((node as i64 * 0x14) as u64);
    let coord = |at: u64| ri16(node + at) as f32 * 0.125;
    wf32(out + 12, 1.0);
    wf32(out, coord(4));
    wf32(out + 4, coord(6));
    wf32(out + 8, coord(8));
    w32(heading, 0);
}

// Initialise
change!(G_3d9ca4, G_3d9ca4_orig, None, |a| [(got(HOSPITAL_POINTS), 128), (got(HOSPITAL_HEADINGS), 32),
    (got(HOSPITAL_COUNT), 2), (got(HOSPITAL_LEVEL), 1), (got(POLICE_POINTS), 128), (got(POLICE_HEADINGS), 32),
    (got(POLICE_COUNT), 2), (got(POLICE_LEVEL), 1), (got(OVERRIDE), 1), (got(OVERRIDE_POSITION), 16),
    (got(OVERRIDE_HEADING), 4), (got(FADE_AFTER_DEATH), 1), (got(FADE_AFTER_ARREST), 1)], |c| { initialise() });
// AddHospitalRestartPoint(const CVector &, float), AddPoliceRestartPoint
effect!(G_3d9d6c, |c, a| { add(HOSPITAL, a.x[0], a.s(0)) });
effect!(G_3d9dbc, |c, a| { add(POLICE, a.x[0], a.s(0)) });
// FindClosestHospitalRestartPoint(const CVector &, CVector *, float *), FindClosestPoliceRestartPoint
effect!(G_3d9e0c, |c, a| { find_closest(c, HOSPITAL, true, a.x[0], a.x[1], a.x[2]) });
effect!(G_3da0fc, |c, a| { find_closest(c, POLICE, false, a.x[0], a.x[1], a.x[2]) });
// OverrideNextRestart(const CVector &, float)
change!(G_3da3e4, G_3da3e4_orig, None, |a| [(got(OVERRIDE_POSITION), 16), (got(OVERRIDE_HEADING), 4), (got(OVERRIDE), 1)], |c| {
    wf32(got(OVERRIDE_HEADING), c.s(0));
    core::ptr::copy(c.x[0] as *const u8, got(OVERRIDE_POSITION) as *mut u8, 16);
    w8(got(OVERRIDE), 1);
});
// CancelOverrideRestart
change!(G_3da414, G_3da414_orig, None, |a| [(got(OVERRIDE), 1)], |c| { w8(got(OVERRIDE), 0) });

/// The save block: "RST\0", its length, then 8 hospital and 8 police points with their headings, and the flags.
// SaveAllRestartPoints(u8 *, u32 *)
change!(G_3da424, G_3da424_orig, None, |a| [(a.x[0], 0x168), (a.x[1], 4)], |c| {
    let out = c.x[0];
    w32(c.x[1], 0x168);
    w64(out, 0x0000_0160_0054_5352);
    for (base, k) in [(out + 8, HOSPITAL), (out + 0xa8, POLICE)] {
        for i in 0..8 {
            let (to, from) = (base + i * 20, got(k.points) + i * 16);
            for j in 0..4 {
                w32(to + j * 4, r32(from + j * 4));
            }
            w32(to + 16, r32(got(k.headings) + i * 4));
        }
    }
    w16(out + 0x148, r16(got(HOSPITAL_COUNT)));
    w8(out + 0x14c, r8(got(OVERRIDE)));
    w8(out + 0x14d, 0);
    w16(out + 0x14e, 0);
    w16(out + 0x14a, r16(got(POLICE_COUNT)));
    for j in 0..4 {
        w32(out + 0x150 + j * 4, r32(got(OVERRIDE_POSITION) + j * 4));
    }
    w8(out + 0x164, r8(got(FADE_AFTER_DEATH)));
    w32(out + 0x160, r32(got(OVERRIDE_HEADING)));
    w8(out + 0x165, r8(got(FADE_AFTER_ARREST)));
    w8(out + 0x166, r8(got(HOSPITAL_LEVEL)));
    w8(out + 0x167, r8(got(POLICE_LEVEL)));
});
// LoadAllRestartPoints(u8 *, u32)
effect!(G_3da790, |c, a| {
    let from = a.x[0];
    initialise();
    for (base, k) in [(from + 8, HOSPITAL), (from + 0xa8, POLICE)] {
        for i in 0..8 {
            let (at, to) = (base + i * 20, got(k.points) + i * 16);
            for j in 0..4 {
                w32(to + j * 4, r32(at + j * 4));
            }
            w32(got(k.headings) + i * 4, r32(at + 16));
        }
    }
    w16(got(HOSPITAL_COUNT), r16(from + 0x148));
    w16(got(POLICE_COUNT), r16(from + 0x14a));
    for j in 0..4 {
        w32(got(OVERRIDE_POSITION) + j * 4, r32(from + 0x150 + j * 4));
    }
    w8(got(OVERRIDE), r8(from + 0x14c));
    w32(got(OVERRIDE_HEADING), r32(from + 0x160));
    w8(got(FADE_AFTER_DEATH), r8(from + 0x164));
    w8(got(FADE_AFTER_ARREST), r8(from + 0x165));
    w8(got(HOSPITAL_LEVEL), r8(from + 0x166));
    w8(got(POLICE_LEVEL), r8(from + 0x167));
});
