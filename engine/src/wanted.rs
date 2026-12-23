//! CWanted (libGame.so 2.4.379): the player's wanted level and the queue of crimes.
//!
//! +0 i32 chaos points, +4 i32 minimum chaos, +8 time of the last decay, +0xc time the level changed, +0x10 time the
//! minimum was set, +0x14 f32 sensitivity, +0x18 u8 cops in pursuit, +0x19 u8 most cops, +0x1a u8 most police cars,
//! +0x1c u16 road block density, +0x1e u8 police flags, +0x20 wanted level, +0x24 minimum level, +0x28 16 crimes of
//! 0x28 bytes (+0 type, +8 id, +0x10 time, +0x14 position, +0x24 reported, +0x25 reduced), +0x2a8 10 pursuing cops.

use crate::cpu::Cpu;
use crate::cullzones::player_coors;
use crate::guest::{call, call_f, fma, sqrt};
use crate::mem::*;
use crate::pathfind::push;

// globals, as GOT slots
const TIME: u64 = 0x7f9208; // CTimer::m_snTimeInMilliseconds
const MAXIMUM_LEVEL: u64 = 0x7f9f00; // CWanted::MaximumWantedLevel
const MAXIMUM_CHAOS: u64 = 0x7f9f08; // CWanted::nMaximumWantedLevel
const STARS_ATTAINED: u64 = 0x7fa3a8;
const STARS_EVADED: u64 = 0x7fa3b0;
const PED_POOL: u64 = 0x7f9a38;
const VEHICLE_POOL: u64 = 0x7f9720;
const DARKEL_STATUS: u64 = 0x7fa818;
const DM_AUDIO: u64 = 0x7f9098;

const RANDOM: u64 = 0x2e0ae8;
const FIND_PLAYER_VEHICLE: u64 = 0x354114;
const SET_WANDER_PATH: u64 = 0x41b6c8;
const CLEAR_OBJECTIVE: u64 = 0x43709c;
const WANTED_LEVEL_DROP: u64 = 0x4b8a2c;
const REPORT_CRIME_AUDIO: u64 = 0x30f9e8; // cDMAudio::ReportCrime

/// Chaos points at which level 0..6 begins, as SetMaximumWantedLevel stores them.
const MAXIMUM: [u32; 7] = [0, 115, 365, 875, 1800, 3600, 7200];
/// Chaos points SetWantedLevel gives for level 0..6.
const LEVEL_CHAOS: [u32; 7] = [0, 70, 200, 570, 1220, 2420, 4820];
/// Crime types 2..19: chaos points.
const CRIME_POINTS: [f32; 18] = [5.0, 45.0, 30.0, 80.0, 15.0, 10.0, 5.0, 5.0, 18.0, 80.0, 400.0, 20.0, 80.0, 20.0, 500.0, 25.0, 35.0, 100.0];

const SIZE: usize = 0x2f8;
const CRIMES: u64 = 16;
const COPS: u64 = 10;

unsafe fn now() -> u32 {
    r32(got(TIME))
}

/// Level and police response for the chaos points, with the statistics.
unsafe fn update_level(w: u64) {
    let mut chaos = ri32(w);
    let maximum = ri32(got(MAXIMUM_CHAOS));
    if chaos > maximum {
        chaos = maximum;
        w32(w, maximum as u32);
    }
    let old = ri32(w + 0x20);
    let (level, cops, cars, blocks): (i32, u8, u8, u16) = match chaos {
        4800.. => (6, 10, 3, 30),
        2400.. => (5, 8, 3, 24),
        1200.. => (4, 6, 2, 18),
        550.. => (3, 4, 2, 12),
        180.. => (2, 3, 2, 0),
        50.. => (1, 1, 1, 0),
        _ => (0, 0, 0, 0),
    };
    if level > 0 {
        let stat = got(STARS_ATTAINED);
        w32(stat, r32(stat).wrapping_add(level.wrapping_sub(old) as u32));
    } else if old == 1 {
        let stat = got(STARS_EVADED);
        w32(stat, r32(stat).wrapping_add(1));
    }
    w32(w + 0x20, level as u32);
    w8(w + 0x1a, cars);
    w8(w + 0x19, cops);
    w16(w + 0x1c, blocks);
    if old != level {
        w32(w + 0xc, now());
    }
}

unsafe fn clear_crimes(w: u64) {
    for k in 0..CRIMES {
        w32(w + 0x28 + k * 0x28, 0);
    }
}

unsafe fn initialise(w: u64) {
    w32(w + 0x18, 0);
    w16(w + 0x1c, 0);
    w64(w + 8, 0);
    w64(w + 0x10, 0x3f80_0000_0000_0000);
    let flags = r8(w + 0x1e);
    w64(w, 0);
    w64(w + 0x20, 0);
    w8(w + 0x1e, flags & 0xe0);
    clear_crimes(w);
    core::ptr::write_bytes((w + 0x2a8) as *mut u8, 0, 0x50);
}

/// Forget the pursuing cops and send them wandering.
unsafe fn release_cops(c: *mut Cpu, w: u64) {
    for k in 0..COPS {
        let slot = w + 0x2a8 + k * 8;
        let cop = r64(slot);
        if cop == 0 {
            continue;
        }
        let state = r32(cop + 0x3dc);
        w8(cop + 0x934, 0);
        w64(cop + 0x270, 0);
        w32(cop + 0x3e0, 0);
        if state & !1 != 0x36 {
            let random = call(c, RANDOM, &[]).0 as u32;
            call(c, SET_WANDER_PATH, &[cop, (random >> 28) as u64]);
        }
        w64(slot, 0);
    }
}

unsafe fn distance(a: u64, b: u64) -> f32 {
    let dy = rf32(a + 4) - rf32(b + 4);
    let dx = rf32(a) - rf32(b);
    let dz = rf32(a + 8) - rf32(b + 8);
    sqrt(fma(dz, dz, fma(dx, dx, dy * dy)))
}

/// Police peds and police vehicles within `radius` of a point.
unsafe fn police_presence(c: *mut Cpu, pos: u64, radius: f32) -> u32 {
    let mut count = 0u32;
    let pool = r64(got(PED_POOL));
    for i in (1..r32(pool + 0x10).max(1) as u64).rev() {
        if ri8(r64(pool + 8) + i) < 0 {
            continue;
        }
        let ped = r64(pool) + i * 0xdc0;
        if ped != 0 && (r16(ped + 0x7c) as u32).wrapping_sub(1) <= 3 && distance(pos, ped + 0x40) < radius {
            count += 1;
        }
    }
    let pool = r64(got(VEHICLE_POOL));
    for i in (1..r32(pool + 0x10).max(1) as u64).rev() {
        if ri8(r64(pool + 8) + i) < 0 {
            continue;
        }
        let vehicle = r64(pool) + i * 0x7b0;
        if vehicle == 0 {
            continue;
        }
        if r8(vehicle + 0x2cd) & 1 == 0 {
            let k = (r16(vehicle + 0x7c) as u32).wrapping_sub(0x9d);
            if k > 0x2a || (1u64 << k) & 0x0000_0480_0000_0003 == 0 {
                continue;
            }
        }
        if call(c, FIND_PLAYER_VEHICLE, &[]).0 == vehicle || r64(vehicle + 0x58) & 0x1e0 == 0x40 {
            continue;
        }
        if distance(pos, vehicle + 0x40) < radius {
            count += 1;
        }
    }
    count
}

/// Report the queued crimes that are old enough, and drop those that are too old.
unsafe fn update_crimes(c: *mut Cpu, w: u64) {
    for k in 0..CRIMES {
        let crime = w + 0x28 + k * 0x28;
        let kind = r32(crime);
        if kind == 0 {
            continue;
        }
        let mut since = r32(crime + 0x10);
        let mut time = now();
        if time > since.wrapping_add(500) && r8(crime + 0x24) == 0 {
            report(c, w, kind, crime + 0x14, r8(crime + 0x25) as u32);
            w8(crime + 0x24, 1);
            since = r32(crime + 0x10);
            time = now();
        }
        if time > since.wrapping_add(10000) {
            w32(crime, 0);
        }
    }
}

/// ReportCrimeNow(type, position, reduced)
unsafe fn report(c: *mut Cpu, w: u64, kind: u32, pos: u64, reduced: u32) {
    let sensitivity = rf32(w + 0x14);
    let scaled = if r16(got(DARKEL_STATUS)) == 1 { sensitivity * f32::from_bits(0x3e99_999a) } else { sensitivity };
    let drop = (call(c, WANTED_LEVEL_DROP, &[]).0 as i32).min(100);
    let mut factor = scaled * fma(drop as f32, f32::from_bits(0xbc23_d70a), 1.0);
    if reduced & 1 != 0 {
        factor *= f32::from_bits(0x3eaa_7efa);
    }
    let index = kind.wrapping_sub(2);
    let chaos = if index <= 0x11 {
        let points = CRIME_POINTS[index as usize];
        fma(factor, points, ri32(w) as f32) as i32
    } else {
        ri32(w)
    };
    w32(w, chaos.max(ri32(w + 4)) as u32);
    call(c, REPORT_CRIME_AUDIO, &[got(DM_AUDIO), kind as u64, pos]);
    update_level(w);
}

/// AddCrimeToQ(type, id, position, reported, reduced): whether the crime was queued and reported already.
unsafe fn add_crime(w: u64, kind: u32, id: u64, pos: u64, reported: u32, reduced: u32) -> u32 {
    let entry = |k: u64| w + 0x28 + k * 0x28;
    if let Some(k) = (0..CRIMES).find(|&k| r32(entry(k)) == kind && r64(entry(k) + 8) == id) {
        let crime = entry(k);
        if r8(crime + 0x24) != 0 {
            return 1;
        }
        if reported & 1 != 0 {
            w8(crime + 0x24, 1);
        }
        return 0;
    }
    if let Some(k) = (0..CRIMES).find(|&k| r32(entry(k)) == 0) {
        let crime = entry(k);
        w32(crime, kind);
        w64(crime + 8, id);
        for i in 0..4 {
            w32(crime + 0x14 + 4 * i, r32(pos + 4 * i));
        }
        let time = now();
        w8(crime + 0x24, (reported & 1) as u8);
        w8(crime + 0x25, (reduced & 1) as u8);
        w32(crime + 0x10, time);
    }
    0
}

unsafe fn set_level(w: u64, level: i32) {
    let maximum = ri32(got(MAXIMUM_LEVEL));
    clear_crimes(w);
    let level = maximum.min(level) as u32;
    if level <= 6 {
        w32(w, LEVEL_CHAOS[level as usize]);
    }
    update_level(w);
}

// Initialise
change!(G_3711f8, G_3711f8_orig, None, |a| [(a.x[0], SIZE)], |c| {
    initialise(c.x[0]);
});

// ClearQdCrimes
change!(G_371274, G_371274_orig, None, |a| [(a.x[0], SIZE)], |c| {
    clear_crimes(c.x[0]);
});

// Reset
effect!(G_3712b8, |c, a| {
    release_cops(c, a.x[0]);
    initialise(a.x[0]);
});

// ResetPolicePursuit
effect!(G_3713b0, |c, a| {
    release_cops(c, a.x[0]);
    w8(a.x[0] + 0x18, 0);
});

// Update
effect!(G_371434, |c, a| {
    let w = a.x[0];
    let time = now();
    if time > r32(w + 0x10).wrapping_add(20000) {
        w32(w + 4, 0);
        w32(w + 0x24, 0);
    }
    if time.wrapping_sub(r32(w + 8)) < 1001 {
        return;
    }
    if ri32(w + 0x20) > 1 {
        w32(w + 8, time);
    } else {
        let p = player_coors(c);
        let (sp, old) = push(c, 0x10);
        for i in 0..3 {
            w32f(sp + 4 * i as u64, p[i]);
        }
        let police = police_presence(c, sp, 18.0);
        (*c).x[31] = old;
        if police == 0 {
            let chaos = ri32(w).wrapping_sub(1).max(0);
            w32(w + 8, now());
            w32(w, chaos as u32);
            w32(w, chaos.min(ri32(got(MAXIMUM_CHAOS))) as u32);
            update_level(w);
        }
    }
    update_crimes(c, w);
    let count = (0..COPS).filter(|&k| r64(w + 0x2a8 + k * 8) != 0).count() as u8;
    if r8(w + 0x18) != count {
        w8(w + 0x18, count);
    }
    // close the gaps in the list of cops
    for i in 0..COPS {
        let slot = w + 0x2a8 + i * 8;
        if r64(slot) != 0 {
            continue;
        }
        if let Some(j) = (i + 1..COPS).find(|&j| r64(w + 0x2a8 + j * 8) != 0) {
            let from = w + 0x2a8 + j * 8;
            w64(slot, r64(from));
            w64(from, 0);
        }
    }
});

// WorkOutPolicePresence(position, radius), static
effect!(G_371878, |c, a| {
    let count = police_presence(c, a.x[0], a.s(0));
    (*c).set_w(0, count);
});

// UpdateWantedLevel
effect!(G_371a50, |c, a| {
    update_level(a.x[0]);
});

// UpdateCrimesQ
effect!(G_371bbc, |c, a| {
    update_crimes(c, a.x[0]);
});

// RegisterCrime(type, position, id, reduced)
effect!(G_371c70, |c, a| {
    let queued = add_crime(a.x[0], a.w(1), a.x[3], a.x[2], 0, a.w(4));
    (*c).set_w(0, queued);
});

// AddCrimeToQ(type, id, position, reported, reduced)
effect!(G_371c88, |c, a| {
    let queued = add_crime(a.x[0], a.w(1), a.x[2], a.x[3], a.w(4), a.w(5));
    (*c).set_w(0, queued);
});

// RegisterCrime_Immediately(type, position, id, reduced)
effect!(G_372050, |c, a| {
    let queued = add_crime(a.x[0], a.w(1), a.x[3], a.x[2], 0, a.w(4));
    if queued & 1 == 0 {
        report(c, a.x[0], a.w(1), a.x[2], a.w(4) & 1);
    }
});

// ReportCrimeNow(type, position, reduced)
effect!(G_3720b8, |c, a| {
    report(c, a.x[0], a.w(1), a.x[2], a.w(3));
});

// SetWantedLevel(level)
effect!(G_3723ec, |c, a| {
    set_level(a.x[0], a.w(1) as i32);
});

// CheatWantedLevel(level)
effect!(G_37260c, |c, a| {
    let level = a.w(1);
    if level <= 6 {
        w32(got(MAXIMUM_LEVEL), level);
        w32(got(MAXIMUM_CHAOS), MAXIMUM[level as usize]);
    }
    set_level(a.x[0], level as i32);
    update_level(a.x[0]);
});

// SetMaximumWantedLevel(level), static
change!(G_3727bc, G_3727bc_orig, None, |a| [(got(MAXIMUM_LEVEL), 4), (got(MAXIMUM_CHAOS), 4)], |c| {
    let level = c.w(0);
    if level <= 6 {
        w32(got(MAXIMUM_LEVEL), level);
        w32(got(MAXIMUM_CHAOS), MAXIMUM[level as usize]);
    }
});

// SetWantedLevelNoDrop(level)
effect!(G_3727ec, |c, a| {
    let (w, level) = (a.x[0], a.w(1) as i32);
    let minimum = ri32(w + 0x24);
    if ri32(w + 0x20) < minimum {
        set_level(w, minimum);
    }
    if ri32(w + 0x20) < level {
        set_level(w, level);
    }
});

// AreMiamiViceRequired
change!(G_372844, G_372844_orig, W0, |a| [], |c| {
    let value = ri32(c.x[0] + 0x20) > 2;
    c.set_w(0, value as u32);
});

/// A police unit is needed at its own level, or when its flag is set.
macro_rules! required {
    ($name:ident, $orig:ident, $level:expr, $bit:expr) => {
        change!($name, $orig, W0, |a| [], |c| {
            let value = if r32(c.x[0] + 0x20) == $level { 1 } else { (r8(c.x[0] + 0x1e) as u32 >> $bit) & 1 };
            c.set_w(0, value);
        });
    };
}
required!(G_372854, G_372854_orig, 4, 2); // AreSwatRequired
required!(G_372874, G_372874_orig, 5, 3); // AreFbiRequired
required!(G_372894, G_372894_orig, 6, 4); // AreArmyRequired

// NumOfHelisRequired
change!(G_3728b4, G_3728b4_orig, W0, |a| [], |c| {
    let value = if r8(c.x[0] + 0x1e) & 3 != 0 { 0 } else { (r32(c.x[0] + 0x20).wrapping_sub(3) < 4) as u32 };
    c.set_w(0, value);
});

// RemovePursuitCop(cop)
effect!(G_3728dc, |c, a| {
    let (w, cop) = (a.x[0], a.x[1]);
    if cop == 0 {
        return;
    }
    for k in 0..COPS {
        let slot = w + 0x2a8 + k * 8;
        if r64(slot) != cop {
            continue;
        }
        let count = r8(w + 0x18);
        w64(slot, 0);
        w8(w + 0x18, count.wrapping_sub(1));
        call(c, CLEAR_OBJECTIVE, &[cop]);
        let random = call(c, RANDOM, &[]).0 as u32;
        call(c, SET_WANDER_PATH, &[cop, (random >> 28) as u64]);
        let time = now();
        w8(cop + 0x934, 0);
        w32(cop + 0x95c, time.wrapping_add(2000));
    }
});
