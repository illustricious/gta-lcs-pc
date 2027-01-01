//! CWorld searches (libGame.so 2.4.379): the entities in range of a point, touching a sphere, a box or a turned box,
//! mission entities in a box, and dropping every reference to a deleted entity. Behaviour unchanged.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, call_ptr, fma, sqrt};
use crate::mem::*;
use crate::worldarea::{advance_scan, each_down, next_unseen, sector_of};

extern "C" {
    /// game/porttest_fx.c: a port test that replaces one of these ports with a recorder. 0 outside the tests.
    fn porttest_faked(address: u32, c: *mut Cpu) -> i32;
}

const PED_POOL: u64 = 0x7f9a38;
const VEHICLE_POOL: u64 = 0x7f9720;
const OBJECT_POOL: u64 = 0x7f9a40;
const SECTORS: u64 = 0x7f9838;
const MODELS: u64 = 0x7f8fb0;

const COL_MODEL: u64 = 0x469e34;
const ROTATE_TRANSPOSED: u64 = 0x3a5c98; // Multiply3x3(CVector, CMatrix)
const REMOVE_REFS: u64 = 0x352168; // CPhysical::RemoveRefsToEntity

const KINDA_LIST: u64 = 0x37a80c;
const CUBE_LIST: u64 = 0x37ad14;
const BOX_LIST: u64 = 0x37b2bc;
const MISSION_LIST: u64 = 0x37b7e0;

// the two lists of each kind in a sector
const BUILDINGS: [u64; 2] = [0, 8];
const VEHICLES: [u64; 2] = [0x28, 0x30];
const PEDS: [u64; 2] = [0x38, 0x40];
const OBJECTS: [u64; 2] = [0x18, 0x20];
const DUMMIES: [u64; 2] = [0x48, 0x50];

/// The sectors from (x0, y0) to (x1, y1), both ends included, after starting a new scan and emptying the result.
struct Area {
    x: (i32, i32),
    y: (i32, i32),
}

impl Area {
    /// `most` is where each search caps the far end: 99 or 100.
    fn new(min_x: f32, min_y: f32, max_x: f32, max_y: f32, most: i32) -> Area {
        Area {
            x: (sector_of(min_x).max(0), sector_of(max_x).min(most)),
            y: (sector_of(min_y).max(0), sector_of(max_y).min(most)),
        }
    }

    unsafe fn each(&self, count: u64, mut body: impl FnMut(u64)) {
        advance_scan();
        w16(count, 0);
        for row in self.y.0..=self.y.1 {
            for column in self.x.0..=self.x.1 {
                let index = (row as u32).min(99) as u64 * 100 + (column as u32).min(99) as u64;
                body(r64(got(SECTORS)) + index * 0x58);
            }
        }
    }
}

/// Count a found entity and store it, up to `most`.
unsafe fn add(count: u64, most: u64, out: u64, e: u64) {
    let n = ri16(count);
    if n >= most as i16 {
        return;
    }
    if out != 0 {
        w64(out.wrapping_add((n as i64 * 8) as u64), e);
    }
    w16(count, r16(count).wrapping_add(1));
}

/// Stack argument `n` of a function with more than eight integer arguments, as a flag.
unsafe fn stack_flag(a: &Cpu, n: u64) -> bool {
    r8(a.x[31] + 8 * n) & 1 != 0
}

/// Which lists the flags select, in the order they are walked.
fn selected<'a>(groups: &'a [(bool, &'a [u64])]) -> impl Iterator<Item = u64> + 'a {
    groups.iter().filter(|g| g.0).flat_map(|g| g.1.iter().copied())
}

/// Is the entity closer than the radius to the centre, ignoring height when `flat`?
unsafe fn within(centre: u64, flat: bool, radius: f32, e: u64) -> bool {
    let dx = rf32(centre) - rf32(e + 0x40);
    let dy = rf32(centre + 4) - rf32(e + 0x44);
    let mut d = fma(dx, dx, dy * dy);
    if !flat {
        let dz = rf32(centre + 8) - rf32(e + 0x48);
        d = fma(dz, dz, d);
    }
    d < radius * radius
}

unsafe fn range_search(centre: u64, flat: bool, radius: f32, count: u64, most: u64, out: u64, most_sector: i32,
                       lists: &[(bool, &[u64])], model: Option<u32>) {
    let (cx, cy) = (rf32(centre), rf32(centre + 4));
    let area = Area::new(cx - radius, cy - radius, cx + radius, cy + radius, most_sector);
    area.each(count, |sector| {
        for list in selected(lists) {
            let mut node = r64(sector + list);
            while let Some(e) = next_unseen(&mut node) {
                if model.is_some_and(|m| ri16(e + 0x7c) as i32 as u32 != m) {
                    continue;
                }
                if within(centre, flat, radius, e) {
                    add(count, most, out, e);
                }
            }
        }
    });
}

// FindObjectsInRange(centre, radius, flat, count, max, out, buildings, vehicles, peds, objects, dummies)
effect!(G_3790e4, |c, a| {
    if porttest_faked(0x3790e4, c) != 0 {
        return;
    }
    let lists: [(bool, &[u64]); 5] = [
        (a.w(5) & 1 != 0, &BUILDINGS),
        (a.w(6) & 1 != 0, &VEHICLES),
        (a.w(7) & 1 != 0, &PEDS),
        (stack_flag(&a, 0), &OBJECTS),
        (stack_flag(&a, 1), &DUMMIES),
    ];
    range_search(a.x[0], a.w(1) & 1 != 0, a.s(0), a.x[2], a.x[3], a.x[4], 99, &lists, None);
});

// FindObjectsOfTypeInRange(model, centre, radius, flat, count, max, out, buildings, vehicles, peds, objects, dummies)
effect!(G_379a04, |c, a| {
    let lists: [(bool, &[u64]); 5] = [
        (a.w(6) & 1 != 0, &BUILDINGS),
        (a.w(7) & 1 != 0, &VEHICLES),
        (stack_flag(&a, 0), &PEDS),
        (stack_flag(&a, 1), &OBJECTS),
        (stack_flag(&a, 2), &DUMMIES),
    ];
    range_search(a.x[1], a.w(2) & 1 != 0, a.s(0), a.x[3], a.x[4], a.x[5], 100, &lists, Some(a.w(0)));
});

// FindObjectsInRangeSectorListMulti
effect!(G_379a00, |c, a| {});

unsafe fn col_radius(c: *mut Cpu, e: u64) -> f32 {
    let info = r64(r64(got(MODELS)).wrapping_add((ri16(e + 0x7c) as i64 * 8) as u64));
    rf32(call(c, COL_MODEL, &[info]).0 + 0xc)
}

// FindObjectsKindaColliding(centre, radius, flat, count, max, out, buildings, vehicles, peds, objects, dummies)
effect!(G_37a3a8, |c, a| {
    let (centre, radius) = (a.x[0], a.s(0));
    let (cx, cy) = (rf32(centre), rf32(centre + 4));
    let lists: [(bool, &[u64]); 5] = [
        (a.w(5) & 1 != 0, &BUILDINGS),
        (a.w(6) & 1 != 0, &[0x28, 0x30, 0x10]),
        (a.w(7) & 1 != 0, &PEDS),
        (stack_flag(&a, 0), &OBJECTS),
        (stack_flag(&a, 1), &DUMMIES),
    ];
    let area = Area::new(cx - radius, cy - radius, cx + radius, cy + radius, 100);
    area.each(a.x[2], |sector| {
        for list in selected(&lists) {
            call_f(c, KINDA_LIST, &[sector + list, centre, (a.w(1) & 1) as u64, a.x[2], a.x[3], a.x[4]], &[radius]);
        }
    });
});

// FindObjectsKindaCollidingSectorList(list, centre, radius, flat, count, max, out)
effect!(G_37a80c, |c, a| {
    if porttest_faked(0x37a80c, c) != 0 {
        return;
    }
    let (centre, flat, count, most, out, radius) = (a.x[1], a.w(2) & 1 != 0, a.x[3], a.x[4], a.x[5], a.s(0));
    let mut node = r64(a.x[0]);
    while let Some(e) = next_unseen(&mut node) {
        let dx = rf32(centre) - rf32(e + 0x40);
        let dy = rf32(centre + 4) - rf32(e + 0x44);
        let mut d = fma(dx, dx, dy * dy);
        if !flat {
            let dz = rf32(centre + 8) - rf32(e + 0x48);
            d = fma(dz, dz, d);
        }
        let d = sqrt(d);
        col_radius(c, e); // the original asks twice
        if d < col_radius(c, e) + radius {
            add(count, most, out, e);
        }
    }
});

/// Does the entity's bounding sphere reach into the box? Asks for the collision model once per test, as the original.
unsafe fn touches_box(c: *mut Cpu, e: u64, min: u64, max: u64) -> bool {
    for axis in 0..3 {
        let at = rf32(e + 0x40 + 4 * axis);
        let r = col_radius(c, e);
        if !(at + r >= rf32(min + 4 * axis)) {
            return false;
        }
        let at = rf32(e + 0x40 + 4 * axis);
        let r = col_radius(c, e);
        if !(at - r <= rf32(max + 4 * axis)) {
            return false;
        }
    }
    true
}

unsafe fn box_area(min: u64, max: u64) -> Area {
    Area::new(rf32(min), rf32(min + 4), rf32(max), rf32(max + 4), 100)
}

// FindObjectsIntersectingCube(min, max, count, max, out, buildings, vehicles, peds, objects, dummies)
effect!(G_37a934, |c, a| {
    let lists: [(bool, &[u64]); 5] = [
        (a.w(5) & 1 != 0, &BUILDINGS),
        (a.w(6) & 1 != 0, &VEHICLES),
        (a.w(7) & 1 != 0, &PEDS),
        (stack_flag(&a, 0), &OBJECTS),
        (stack_flag(&a, 1), &DUMMIES),
    ];
    box_area(a.x[0], a.x[1]).each(a.x[2], |sector| {
        for list in selected(&lists) {
            call(c, CUBE_LIST, &[sector + list, a.x[0], a.x[1], a.x[2], a.x[3], a.x[4]]);
        }
    });
});

// FindObjectsIntersectingCubeSectorList(list, min, max, count, max, out)
effect!(G_37ad14, |c, a| {
    if porttest_faked(0x37ad14, c) != 0 {
        return;
    }
    let mut node = r64(a.x[0]);
    while let Some(e) = next_unseen(&mut node) {
        if touches_box(c, e, a.x[1], a.x[2]) {
            add(a.x[3], a.x[4], a.x[5], e);
        }
    }
});

// FindMissionEntitiesIntersectingCube(min, max, count, max, out, vehicles, peds, objects)
effect!(G_37b464, |c, a| {
    // (selected, lists, only mission vehicles, only mission peds); neither: mission objects
    let groups: [(bool, [u64; 2], u64, u64); 3] = [
        (a.w(5) & 1 != 0, VEHICLES, 1, 0),
        (a.w(6) & 1 != 0, PEDS, 0, 1),
        (a.w(7) & 1 != 0, OBJECTS, 0, 0),
    ];
    box_area(a.x[0], a.x[1]).each(a.x[2], |sector| {
        for (on, lists, vehicles, peds) in groups {
            if !on {
                continue;
            }
            for list in lists {
                call(c, MISSION_LIST, &[sector + list, a.x[0], a.x[1], a.x[2], a.x[3], a.x[4], vehicles, peds]);
            }
        }
    });
});

// FindMissionEntitiesIntersectingCubeSectorList(list, min, max, count, max, out, vehicles, peds, -)
effect!(G_37b7e0, |c, a| {
    if porttest_faked(0x37b7e0, c) != 0 {
        return;
    }
    let mut node = r64(a.x[0]);
    while let Some(e) = next_unseen(&mut node) {
        // where each kind of entity keeps who created it; 2 is a mission script
        let created_by = if a.w(6) & 1 != 0 {
            0x2cc
        } else if a.w(7) & 1 != 0 {
            0x1d8
        } else {
            0x1f4
        };
        if r8(e + created_by) == 2 && touches_box(c, e, a.x[1], a.x[2]) {
            add(a.x[3], a.x[4], a.x[5], e);
        }
    }
});

// FindObjectsIntersectingAngledCollisionBox(box, matrix, position, min x, min y, max x, max y, count, max, out,
//                                           buildings, vehicles, peds, objects, dummies)
effect!(G_37aebc, |c, a| {
    let lists: [(bool, &[u64]); 5] = [
        (a.w(6) & 1 != 0, &BUILDINGS),
        (a.w(7) & 1 != 0, &VEHICLES),
        (stack_flag(&a, 0), &PEDS),
        (stack_flag(&a, 1), &OBJECTS),
        (stack_flag(&a, 2), &DUMMIES),
    ];
    Area::new(a.s(0), a.s(1), a.s(2), a.s(3), 100).each(a.x[3], |sector| {
        for list in selected(&lists) {
            call(c, BOX_LIST, &[sector + list, a.x[0], a.x[1], a.x[2], a.x[3], a.x[4], a.x[5]]);
        }
    });
});

// FindObjectsIntersectingAngledCollisionBoxSectorList(list, box, matrix, position, count, max, out)
effect!(G_37b2bc, |c, a| {
    if porttest_faked(0x37b2bc, c) != 0 {
        return;
    }
    let (bounds, matrix, position) = (a.x[1], a.x[2], a.x[3]);
    let mut node = r64(a.x[0]);
    while let Some(e) = next_unseen(&mut node) {
        let offset: [f32; 4] = [
            rf32(e + 0x40) - rf32(position),
            rf32(e + 0x44) - rf32(position + 4),
            rf32(e + 0x48) - rf32(position + 8),
            1.0,
        ];
        // the offset in the box's own axes
        let mut local = [0.0f32; 4];
        (*c).x[8] = local.as_mut_ptr() as u64;
        call(c, ROTATE_TRANSPOSED, &[offset.as_ptr() as u64, matrix]);
        let local = core::ptr::read_volatile(&local);
        let r = col_radius(c, e);
        // a NaN counts as inside here, unlike in the upright box
        let outside = (0..3).any(|i| local[i] + r < rf32(bounds + 4 * i as u64) || local[i] - r > rf32(bounds + 0x10 + 4 * i as u64));
        if !outside {
            add(a.x[4], a.x[5], a.x[6], e);
        }
    }
});

// RemoveReferencesToDeletedObject(deleted)
effect!(G_37bc9c, |c, a| {
    let deleted = a.x[0];
    each_down(PED_POOL, 0xdc0, |e| {
        if e != deleted {
            call(c, REMOVE_REFS, &[e, deleted]);
            if r64(e + 0x5d8) == deleted {
                w64(e + 0x5d8, 0);
            }
        }
    });
    each_down(VEHICLE_POOL, 0x7b0, |e| {
        if e != deleted {
            call(c, REMOVE_REFS, &[e, deleted]);
            call_ptr(c, r64(r64(e) + 0x110), &[e, deleted]);
        }
    });
    each_down(OBJECT_POOL, 0x270, |e| {
        if e != deleted {
            call(c, REMOVE_REFS, &[e, deleted]);
        }
    });
});

// CheckBlockListIntegrity, TestForBuildingsOnTopOfEachOther (two), HandleCollisionZoneChange, DoZoneTestForChaser:
// empty in this build
effect!(G_37bc98, |c, a| {});
effect!(G_37d59c, |c, a| {});
effect!(G_37d5a0, |c, a| {});
effect!(G_37e8a0, |c, a| {});
effect!(G_37e8a4, |c, a| {});
