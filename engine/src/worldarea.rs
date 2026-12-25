//! CWorld (libGame.so 2.4.379): what acts on everything in an area (fire, choking, clearing, calling off a police
//! chase, fallen peds and cars, the detonator) and the height of the ground at a point. Behaviour unchanged.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, call_ptr, fma};
use crate::mem::*;

extern "C" {
    /// game/porttest_fx.c: a port test that replaces one of these ports with a recorder. 0 outside the tests.
    fn porttest_faked(address: u32, c: *mut Cpu) -> i32;
}

// globals, as GOT slots
const PED_POOL: u64 = 0x7f9a38;
const VEHICLE_POOL: u64 = 0x7f9720;
const OBJECT_POOL: u64 = 0x7f9a40;
const DUMMY_POOL: u64 = 0x7f9830;
const SECTORS: u64 = 0x7f9838; // CWorld::ms_aSectors: 100 x 100 of 0x58 bytes
const SCAN_CODE: u64 = 0x7f9e10;
const FIRE_MANAGER: u64 = 0x7f9200;
const PATHS: u64 = 0x7f9338; // gpThePaths
const TIME: u64 = 0x7f9208; // CTimer::m_snTimeInMilliseconds
const MODELS: u64 = 0x7f8fb0; // CModelInfo::ms_modelInfoPtrs

const FIND_PLAYER_PED: u64 = 0x354150;
const FIND_PLAYER_VEHICLE: u64 = 0x354114;
const IS_DOOR: u64 = 0x3c78e8; // CGarages::IsModelIndexADoor
const REMOVE_PED: u64 = 0x464a98; // CPopulation::RemovePed
const WORLD_REMOVE: u64 = 0x373250;
const IS_PLAYER: u64 = 0x41b1ac;
const FIND_NODE: u64 = 0x3cddc8; // CPathFind::FindNodeClosestToCoors
const START_FIRE: u64 = 0x339d28;
const INFLICT_DAMAGE: u64 = 0x452b20;
const SET_FLEE: u64 = 0x425418;
const ADD_STEAM: u64 = 0x40f94c; // CEntity::AddSteamsFromGround
const REPOSITION: u64 = 0x37c468;
const REGISTER_REFERENCE: u64 = 0x35dc00;
const REMOVE_DETONATORS: u64 = 0x507e6c;
const FLUSH_LIST: u64 = 0x3571e4;
const EXTINGUISH: u64 = 0x4f9d94;
const FORGET_INTERESTING: u64 = 0x3bc824;
const VEHICLE_DELETABLE: u64 = 0x4f7218;
const PED_DELETABLE: u64 = 0x42cbe0;
const MATRIX_TIMES: u64 = 0x3a5d20;
const COL_MODEL: u64 = 0x469e34;
const IN_CONTROL: u64 = 0x41b178;
const CLEAR_PURSUIT: u64 = 0x415cec;
const SET_IDLE: u64 = 0x41b988;
const SET_OBJECTIVE: u64 = 0x435ff0;
const VERTICAL_LINE: u64 = 0x3763c0;
const CHASE_VEHICLES: u64 = 0x37e188;
const CHASE_PEDS: u64 = 0x37e414;

const PED_SIZE: u64 = 0xdc0;
const VEHICLE_SIZE: u64 = 0x7b0;
const OBJECT_SIZE: u64 = 0x270;
const DUMMY_SIZE: u64 = 0x90;

/// The used slot `i` of a pool, or None.
unsafe fn slot(pool: u64, i: u32, size: u64) -> Option<u64> {
    if (r8(r64(pool + 8).wrapping_add(i as i32 as i64 as u64)) as i8) < 0 {
        return None;
    }
    let entity = r64(pool).wrapping_add((i as i32 as i64 as u64).wrapping_mul(size));
    (entity != 0).then_some(entity)
}

/// The used slots from the last one down; slot 0 is never visited.
pub(crate) unsafe fn each_down(pool_slot: u64, size: u64, mut body: impl FnMut(u64)) {
    let pool = r64(got(pool_slot));
    let n = r32(pool + 0x10);
    if n < 2 {
        return;
    }
    for i in (1..n).rev() {
        if let Some(e) = slot(pool, i, size) {
            body(e);
        }
    }
}

/// The used slots from slot 1 up.
unsafe fn each_up(pool_slot: u64, size: u64, mut body: impl FnMut(u64)) {
    let pool = r64(got(pool_slot));
    let n = r32(pool + 0x10) as i32;
    for i in 1..n {
        if let Some(e) = slot(pool, i as u32, size) {
            body(e);
        }
    }
}

#[inline]
unsafe fn position(e: u64) -> [f32; 3] {
    [rf32(e + 0x40), rf32(e + 0x44), rf32(e + 0x48)]
}

unsafe fn player_ped(c: *mut Cpu) -> u64 {
    call(c, FIND_PLAYER_PED, &[]).0
}

unsafe fn player_vehicle(c: *mut Cpu) -> u64 {
    call(c, FIND_PLAYER_VEHICLE, &[]).0
}

unsafe fn is_player(c: *mut Cpu, ped: u64) -> bool {
    call(c, IS_PLAYER, &[ped]).0 & 1 != 0
}

unsafe fn virtual_call(c: *mut Cpu, e: u64, offset: u64, arg: u64) {
    call_ptr(c, r64(r64(e) + offset), &[e, arg]);
}

/// CWorld::Remove, then the deleting destructor.
unsafe fn remove_and_delete(c: *mut Cpu, e: u64) {
    call(c, WORLD_REMOVE, &[e]);
    call_ptr(c, r64(r64(e) + 0x18), &[e]);
}

// CameraToIgnoreThisObject(entity)
effect!(G_376384, |c, a| {
    let e = a.x[0];
    let door = call(c, IS_DOOR, &[ri16(e + 0x7c) as i32 as u32 as u64]).0 & 1 != 0;
    (*c).x[0] = (!door && r8(e + 0x202) != 1) as u64;
});

// RemoveEntityInsteadOfProcessingIt(entity)
effect!(G_378a3c, |c, a| {
    let e = a.x[0];
    let flags = r64(e + 0x58);
    if flags & 0x4_0000_0000 != 0 {
        return;
    }
    if flags & 0xe == 6 {
        // a ped
        if player_ped(c) == e {
            call(c, WORLD_REMOVE, &[e]);
        } else {
            call(c, REMOVE_PED, &[e]);
        }
    } else {
        call(c, WORLD_REMOVE, &[e]);
        if e != 0 {
            call_ptr(c, r64(r64(e) + 0x18), &[e]);
        }
    }
});

/// Put something that fell through the map back on the nearest path node.
unsafe fn back_to_path(c: *mut Cpu, e: u64, cars: u64, lift: f32) {
    let from: [f32; 4] = [rf32(e + 0x40), rf32(e + 0x44), rf32(e + 0x48), rf32(e + 0x4c)];
    let paths = got(PATHS);
    let node = call_f(c, FIND_NODE, &[r64(paths), from.as_ptr() as u64, cars, 0, 0, 0, 0], &[f32::from_bits(0x4974_23fe)]).0;
    let n = r64(r64(paths)).wrapping_add((node as i32 as i64 * 0x14) as u64);
    let to: [f32; 4] = [
        ri16(n + 4) as f32 * 0.125 + 0.0,
        ri16(n + 6) as f32 * 0.125 + 0.0,
        ri16(n + 8) as f32 * 0.125 + lift,
        1.0,
    ];
    virtual_call(c, e, 0x68, to.as_ptr() as u64);
    // stop it
    w64(e + 0x90, 0);
    w64(e + 0x98, 0x3f80_0000u64 << 32);
}

// RemoveFallenPeds()
effect!(G_378abc, |c, a| {
    each_down(PED_POOL, PED_SIZE, |e| {
        if !(rf32(e + 0x48) < -100.0) {
            return;
        }
        if r8(e + 0x1d8) == 1 && !is_player(c, e) {
            call(c, REMOVE_PED, &[e]);
        } else {
            back_to_path(c, e, 1, 2.0);
        }
    });
});

// RemoveFallenCars()
effect!(G_378ca0, |c, a| {
    each_down(VEHICLE_POOL, VEHICLE_SIZE, |e| {
        if !(rf32(e + 0x48) < -100.0) {
            return;
        }
        let keep = (r8(e + 0x2cc) == 2 && r8(e + 0x5a) & 0x20 == 0)
            || player_vehicle(c) == e
            || (r64(e + 0x248) != 0 && is_player(c, r64(e + 0x248)));
        if keep {
            back_to_path(c, e, 0, 3.0);
        } else if r8(e + 0x2cc) | 2 == 3 {
            remove_and_delete(c, e);
        }
    });
});

/// A ped that fire and gas can still reach, within `r` of (x, y) and 5 of z.
unsafe fn ped_near(e: u64, x: f32, y: f32, z: f32, r: f32) -> bool {
    r32(e + 0x3dc) != 0x37
        && r8(e + 0x618) == 0
        && r64(e + 0x7f8) == 0
        && r8(e + 0x5b) & 8 == 0
        && (rf32(e + 0x48) - z).abs() < 5.0
        && (rf32(e + 0x40) - x).abs() < r
        && (rf32(e + 0x44) - y).abs() < r
}

unsafe fn start_fire(c: *mut Cpu, e: u64, culprit: u64) {
    call_f(c, START_FIRE, &[got(FIRE_MANAGER), e, culprit, 1, 1], &[0.8]);
}

// SetPedsOnFire(x, y, z, radius, culprit)
effect!(G_37be18, |c, a| {
    let (x, y, z, r) = (a.s(0), a.s(1), a.s(2), a.s(3));
    each_down(PED_POOL, PED_SIZE, |e| {
        if ped_near(e, x, y, z, r) {
            start_fire(c, e, a.x[0]);
        }
    });
});

// SetPedsChoking(x, y, z, radius, culprit): the player takes damage, others also run away
effect!(G_37bf7c, |c, a| {
    let (x, y, z, r) = (a.s(0), a.s(1), a.s(2), a.s(3));
    let from: [f32; 2] = [x, y];
    each_down(PED_POOL, PED_SIZE, |e| {
        if ped_near(e, x, y, z, r) {
            if !is_player(c, e) {
                call(c, SET_FLEE, &[e, from.as_ptr() as u64, 10000]);
            }
            call_f(c, INFLICT_DAMAGE, &[e, a.x[0], 0xe, 0, 0], &[1.0]);
        }
    });
});

// SetCarsOnFire(x, y, z, radius, culprit)
effect!(G_37c11c, |c, a| {
    let (x, y, z, r) = (a.s(0), a.s(1), a.s(2), a.s(3));
    each_down(VEHICLE_POOL, VEHICLE_SIZE, |e| {
        let flags = r64(e + 0x58);
        if flags & 0x1f0 != 0x50
            && r64(e + 0x2b8) == 0
            && flags & 0x800_0000 == 0
            && (rf32(e + 0x48) - z).abs() < 5.0
            && (rf32(e + 0x40) - x).abs() < r
            && (rf32(e + 0x44) - y).abs() < r
        {
            start_fire(c, e, a.x[0]);
        }
    });
});

// CheckObjectsEffectedByFire(x, y, z, radius)
effect!(G_37c270, |c, a| {
    let (x, y, z, r) = (a.s(0), a.s(1), a.s(2), a.s(3));
    each_down(OBJECT_POOL, OBJECT_SIZE, |e| {
        if (rf32(e + 0x48) - z).abs() < 5.0 && (rf32(e + 0x40) - x).abs() < r && (rf32(e + 0x44) - y).abs() < r {
            w8(e + 0x1f8, 0x1f);
        }
    });
});

// AddParticles(): steam from the ground under buildings and dummies
effect!(G_37c334, |c, a| {
    for sector in 0..10000u64 {
        let base = r64(got(SECTORS)) + sector * 0x58;
        for list in [0, 0x48] {
            let mut node = r64(base + list);
            while node != 0 {
                call(c, ADD_STEAM, &[r64(node), 0]);
                node = r64(node + 0x10);
            }
        }
    }
});

// RepositionCertainDynamicObjects()
effect!(G_37c3f4, |c, a| {
    each_down(DUMMY_POOL, DUMMY_SIZE, |e| {
        call(c, REPOSITION, &[e]);
    });
});

// UseDetonator(owner): every car bomb of this owner gets its half second fuse
effect!(G_37c848, |c, a| {
    let owner = a.x[0];
    each_down(VEHICLE_POOL, VEHICLE_SIZE, |e| {
        let fuse = r16(e + 0x2fe);
        if r32(e + 0x3a8) == 0 && r16(e + 0x6a5) & 7 == 3 && r64(e + 0x6a8) == owner && !(1..=500).contains(&fuse) {
            w16(e + 0x2fe, 500);
            w64(e + 0x300, owner);
            if owner != 0 {
                call(c, REGISTER_REFERENCE, &[owner, e + 0x300]);
            }
        }
    });
    call(c, REMOVE_DETONATORS, &[u32::MAX as u64]);
});

// RemoveStaticObjects(): buildings, treadables and dummies of every sector
effect!(G_37d468, |c, a| {
    for i in 0..10000u64 {
        let sector = r64(got(SECTORS)) + i * 0x58;
        for list in [0, 0x18, 0x48] {
            let mut node = r64(sector + list);
            while node != 0 {
                let next = r64(node + 0x10);
                call(c, WORLD_REMOVE, &[r64(node)]);
                let e = r64(node);
                if e != 0 {
                    call_ptr(c, r64(r64(e) + 0x18), &[e]);
                }
                node = next;
            }
        }
        for list in [0, 8, 0x48, 0x50] {
            call(c, FLUSH_LIST, &[sector + list]);
        }
    }
});

// ExtinguishAllCarFiresInArea(centre, radius)
effect!(G_37daf4, |c, a| {
    let (centre, r) = (a.x[0], a.s(0));
    each_up(VEHICLE_POOL, VEHICLE_SIZE, |e| {
        let [x, y, z] = position(e);
        let (dx, dy, dz) = (rf32(centre) - x, rf32(centre + 4) - y, rf32(centre + 8) - z);
        if fma(dz, dz, fma(dx, dx, dy * dy)) < r * r {
            call(c, EXTINGUISH, &[e]);
        }
    });
});

/// Is the entity inside the box [min x, min y, min z, max x, max y, max z]?
unsafe fn inside(e: u64, b: &[f32; 6]) -> bool {
    let p = position(e);
    (0..3).all(|i| p[i] >= b[i] && p[i] <= b[i + 3])
}

// ClearCarsFromArea(min x, min y, min z, max x, max y, max z)
effect!(G_37dbb8, |c, a| {
    let area: [f32; 6] = core::array::from_fn(|i| a.s(i));
    each_up(VEHICLE_POOL, VEHICLE_SIZE, |e| {
        if !inside(e, &area) || r8(e + 0x2cd) & 8 != 0 || call(c, VEHICLE_DELETABLE, &[e]).0 & 0xff == 0 {
            return;
        }
        if r64(e + 0x248) != 0 {
            call(c, REMOVE_PED, &[r64(e + 0x248)]);
            w64(e + 0x248, 0);
        }
        let mut seats = r8(e + 0x294);
        let mut i = 0u64;
        while i < seats as u64 {
            let passenger = r64(e + 0x250 + 8 * i);
            if passenger != 0 {
                call(c, REMOVE_PED, &[passenger]);
                w64(e + 0x250 + 8 * i, 0);
                let count = r8(e + 0x290);
                seats = r8(e + 0x294);
                w8(e + 0x290, count.wrapping_sub(1));
            }
            i += 1;
        }
        call(c, FORGET_INTERESTING, &[e]);
        remove_and_delete(c, e);
    });
});

// ClearPedsFromArea(min x, min y, min z, max x, max y, max z)
effect!(G_37dd44, |c, a| {
    let area: [f32; 6] = core::array::from_fn(|i| a.s(i));
    each_up(PED_POOL, PED_SIZE, |e| {
        if !is_player(c, e) && call(c, PED_DELETABLE, &[e]).0 & 0xff != 0 && inside(e, &area) {
            call(c, REMOVE_PED, &[e]);
        }
    });
});

/// The sector coordinate of a world coordinate: 40 m squares, the origin at 50.
#[inline]
pub(crate) fn sector_of(v: f32) -> i32 {
    (v / 40.0 + 50.0) as i32
}

const SCANNED_LISTS: [u64; 5] = [0, 0x28, 0x38, 0x18, 0x48];

/// Start a new scan; when the code wraps, clear every entity's mark first.
pub(crate) unsafe fn advance_scan() {
    let code = got(SCAN_CODE);
    if r16(code) != 0xffff {
        w16(code, r16(code) + 1);
        return;
    }
    for i in 0..10000u64 {
        let sector = r64(got(SECTORS)) + i * 0x58;
        for list in SCANNED_LISTS {
            let mut node = r64(sector + list);
            while node != 0 {
                w16(r64(node) + 0x78, 0);
                node = r64(node + 0x10);
            }
        }
    }
    w16(code, 1);
}

// CallOffChaseForArea(x1, y1, x2, y2)
effect!(G_37ded0, |c, a| {
    let (x1, y1, x2, y2) = (a.s(0), a.s(1), a.s(2), a.s(3));
    let wide = [x1 + -20.0, y1 + -20.0, x2 + 20.0, y2 + 20.0];
    let (x_max, y_max) = (sector_of(wide[2]).min(100), sector_of(wide[3]).min(100));
    let y_min = sector_of(wide[1]).max(0);
    advance_scan();
    if y_min > y_max {
        return;
    }
    let x_min = sector_of(wide[0]).max(0);
    let near = [x1, y1, x2, y2];
    let all = [x1, y1, x2, y2, wide[0], wide[1], wide[2], wide[3]];
    for row in y_min..=y_max {
        for column in x_min..=x_max {
            let index = (row as u32).min(99) as u64 * 100 + (column as u32).min(99) as u64;
            let sector = r64(got(SECTORS)) + index * 0x58;
            for list in [0x28, 0x30] {
                call_f(c, CHASE_VEHICLES, &[sector + list], &all);
            }
            for list in [0x38, 0x40] {
                call_f(c, CHASE_PEDS, &[sector + list], &near);
            }
        }
    }
});

/// The next entity of a list not yet seen in this scan.
pub(crate) unsafe fn next_unseen(node: &mut u64) -> Option<u64> {
    while *node != 0 {
        let e = r64(*node);
        let code = r16(got(SCAN_CODE));
        *node = r64(*node + 0x10);
        if r16(e + 0x78) != code {
            w16(e + 0x78, code);
            return Some(e);
        }
    }
    None
}

// CallOffChaseForAreaSectorListVehicles(list, x1, y1, x2, y2, min x, min y, max x, max y)
effect!(G_37e188, |c, a| {
    if porttest_faked(0x37e188, c) != 0 {
        return;
    }
    let (x1, y1, x2, y2) = (a.s(0), a.s(1), a.s(2), a.s(3));
    let (min_x, min_y, max_x, max_y) = (a.s(4), a.s(5), a.s(6), a.s(7));
    let (mid_x, mid_y) = ((x1 + x2) * 0.5, (y1 + y2) * 0.5);
    let mut node = r64(a.x[0]);
    while let Some(e) = next_unseen(&mut node) {
        if player_vehicle(c) == e {
            continue;
        }
        let (x, y) = (rf32(e + 0x40), rf32(e + 0x44));
        if !(x > min_x && x < max_x && y > min_y && y < max_y) {
            continue;
        }
        if r8(e + 0x2cd) & 1 == 0 || r8(e + 0x1c6).wrapping_sub(2) > 3 {
            continue;
        }
        w8(e + 0x1c7, 1);
        w32(e + 0x1c8, r32(got(TIME)).wrapping_add(2000));
        let info = r64(r64(got(MODELS)).wrapping_add((ri16(e + 0x7c) as i64 * 8) as u64));
        let col = call(c, COL_MODEL, &[info]).0;
        // does any collision sphere reach into the area?
        let mut hit = false;
        let mut i = 0i64;
        while i < ri16(col + 0x30) as i64 {
            let sphere = r64(col + 0x40) + 0x20 * i as u64;
            let centre: [f32; 4] = [rf32(sphere), rf32(sphere + 4), rf32(sphere + 8), 0.0];
            let mut world = [0.0f32; 4];
            (*c).x[8] = world.as_mut_ptr() as u64;
            call(c, MATRIX_TIMES, &[e + 0x10, centre.as_ptr() as u64]);
            let world = core::ptr::read_volatile(&world);
            let radius = rf32(r64(col + 0x40) + 0x20 * i as u64 + 0xc);
            hit |= world[0] + radius > x1 && world[0] - radius < x2 && world[1] + radius > y1 && world[1] - radius < y2;
            i += 1;
        }
        if !hit {
            continue;
        }
        // no more speed towards the middle of the area
        let (vx, vy) = (rf32(e + 0x90), rf32(e + 0x94));
        let towards_x = if rf32(e + 0x40) > mid_x { vx < 0.0 } else { vx > 0.0 };
        w32f(e + 0x90, if towards_x { 0.0 } else { vx });
        let towards_y = if rf32(e + 0x44) > mid_y { vy < 0.0 } else { vy > 0.0 };
        w32f(e + 0x94, if towards_y { 0.0 } else { vy });
    }
});

// CallOffChaseForAreaSectorListPeds(list, x1, y1, x2, y2): police after the player give up
effect!(G_37e414, |c, a| {
    if porttest_faked(0x37e414, c) != 0 {
        return;
    }
    let (x1, y1, x2, y2) = (a.s(0), a.s(1), a.s(2), a.s(3));
    let mut node = r64(a.x[0]);
    while let Some(e) = next_unseen(&mut node) {
        if e == player_ped(c) || r64(e + 0x2a0) == player_ped(c) {
            continue;
        }
        let (x, y) = (rf32(e + 0x40), rf32(e + 0x44));
        if !(x > x1 && x < x2 && y > y1 && y < y2) {
            continue;
        }
        if r64(e + 0x278) != player_ped(c) {
            let target = r64(e + 0x280);
            if target == 0 || target != player_vehicle(c) {
                continue;
            }
        }
        let objective = r32(e + 0x270);
        if r32(e + 0x3dc) & !1 == 0x36 || objective > 0x12 || (1u32 << objective) & 0x40300 == 0 {
            continue;
        }
        if call(c, IN_CONTROL, &[e]).0 & 1 == 0 {
            w32(e + 0x274, 0);
            w32(e + 0x3e0, 1);
            continue;
        }
        if r32(e + 0x650) == 6 {
            call(c, CLEAR_PURSUIT, &[e]);
        } else {
            call(c, SET_IDLE, &[e]);
        }
        call(c, SET_OBJECTIVE, &[e, 0]);
    }
});

/// ProcessVerticalLine from (x, y, z) to z2: the height of what it hits.
unsafe fn vertical_line(c: *mut Cpu, x: f32, y: f32, z: f32, z2: f32, last: u64) -> Option<f32> {
    let from: [f32; 4] = [x, y, z, 1.0];
    let mut point = [0.0f32; 12]; // a CColPoint
    point[3] = 1.0;
    point[8] = 1.0;
    let mut entity = 0u64;
    let saved: Cpu = *c;
    // the last three arguments go on the guest stack
    let sp = saved.x[31] - 0x40;
    w64(sp, 0);
    w64(sp + 8, 0);
    w64(sp + 16, 0);
    (*c).x[31] = sp;
    let args = [from.as_ptr() as u64, point.as_mut_ptr() as u64, core::ptr::addr_of_mut!(entity) as u64, 1, 0, 0, 0, last];
    let hit = call_f(c, VERTICAL_LINE, &args, &[z2]).0 & 1 != 0;
    *c = saved;
    let point = core::ptr::read_volatile(&point);
    hit.then_some(point[2])
}

// FindGroundZForCoord(x, y)
effect!(G_37b9c8, |c, a| {
    let z = vertical_line(c, a.s(0), a.s(1), 1000.0, -1000.0, 1).unwrap_or(20.0);
    (*c).set_s(0, z);
});

unsafe fn report(found: u64, z: Option<f32>) {
    if found != 0 {
        w8(found, z.is_some() as u8);
    }
}

// FindGroundZFor3DCoord(x, y, z, found): 0 when there is nothing below
effect!(G_37ba70, |c, a| {
    if porttest_faked(0x37ba70, c) != 0 {
        return;
    }
    let z = vertical_line(c, a.s(0), a.s(1), a.s(2), -1000.0, 0);
    report(a.x[0], z);
    (*c).set_s(0, z.unwrap_or(0.0));
});

// FindRoofZFor3DCoord(x, y, z, found): 20 when there is nothing above
effect!(G_37bb30, |c, a| {
    let z = vertical_line(c, a.s(0), a.s(1), a.s(2), 1000.0, 1);
    report(a.x[0], z);
    (*c).set_s(0, z.unwrap_or(20.0));
});

// FindLowestZForCoord(x, y)
effect!(G_37bbf0, |c, a| {
    let z = vertical_line(c, a.s(0), a.s(1), -1000.0, 1000.0, 1).unwrap_or(20.0);
    (*c).set_s(0, z);
});
