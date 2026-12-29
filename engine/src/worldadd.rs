//! Entity list management, rewritten from libGame.so 2.4.379 (behaviour unchanged): `CWorld::Add` / `Remove`,
//! `CPhysical::AddToMovingList` / `RemoveFromMovingList` / `Remove`.
//!
//! The test that decides whether an entity is in the moving list is the same on Add and Remove: kind bits (flags & 0xe | 8)
//! != 0xa, and flags bits 11 and 44 clear (mask 0x100000000800). Remove's code ANDs two immediates (0x1ffffffff800 and
//! 0xfffff00000000fff) that reduce to that same mask.
//!
//! CEntity: +0 vtable (slot 0 Add, slot 8 Remove), +0x58 u64 flags (bits 2-3: model reference kind, bit 23: lives in the
//! big-building lists), +0x5d flags (bit 4: not in the moving list), +0x7e u8 big-building list index, +0x84 model index,
//! +0x118 first CEntryInfoNode (the sector lists the physical object is in), +0x120 its CPtrNode in the moving list.
//! CPtrNode: {entity, previous at +8, next at +0x10}, 0x18 bytes from a pool (alloc 0x357104, free 0x35719c).
//! CEntryInfoNode: {CPtrList *, CPtrNode *, ?, previous at +0x18, next at +0x20}, 0x28 bytes from a pool (free 0x3331cc).
//!
//! These allocate and free pool nodes through the recompiled pool functions, whose state a shadow run could not undo, so
//! they are not shadow-verified at run time: rt/porttest.c runs the original and the port on two copies of the same
//! random world and compares the resulting lists and pools.

use crate::cpu::Cpu;
use crate::guest::{call, call_ptr, call_ptr_rect};
use crate::mem::*;

const GOT_STREAMING_OBJECT: u64 = 0x7f9098;
const GOT_BIG_BUILDING_LISTS: u64 = 0x7fa850; // CPtrNode *[] *
const GOT_MOVING_LIST: u64 = 0x7f9e08; // CPtrNode * (head)
const GOT_SECTORS: u64 = 0x7f9838; // CWorld::ms_aSectors: 100 x 100 sectors of 0x58 bytes, 40 units wide, centred on the origin

const PTR_NODE_NEW: u64 = 0x357104;
const PTR_NODE_DELETE: u64 = 0x35719c;
const ENTRY_NODE_DELETE: u64 = 0x3331cc;
const STREAMING_REF: u64 = 0x30f948; // (object, model index, add)

const FLAG_BIG_BUILDING: u64 = 1 << 23;

unsafe fn add_to_moving_list(c: *mut Cpu, entity: u64) {
    if r64(entity + 0x120) != 0 || r8(entity + 0x5d) & 0x10 != 0 {
        return;
    }
    let node = call(c, PTR_NODE_NEW, &[]).0;
    let head_var = got(GOT_MOVING_LIST);
    w64(node, entity);
    w64(entity + 0x120, node);
    let head = r64(head_var);
    w64(node + 8, 0);
    w64(node + 0x10, head);
    if head != 0 {
        w64(head + 8, node);
    }
    w64(head_var, node);
}

unsafe fn remove_from_moving_list(c: *mut Cpu, entity: u64) {
    let node = r64(entity + 0x120);
    if node == 0 {
        return;
    }
    let head_var = got(GOT_MOVING_LIST);
    if r64(head_var) == node {
        w64(head_var, r64(node + 0x10));
    }
    let prev = r64(node + 8);
    if prev != 0 {
        w64(prev + 0x10, r64(node + 0x10));
    }
    let next = r64(node + 0x10);
    if next != 0 {
        w64(next + 8, r64(node + 8));
    }
    let node = r64(entity + 0x120);
    if node != 0 {
        call(c, PTR_NODE_DELETE, &[node]);
    }
    w64(entity + 0x120, 0);
}

/// Physical objects that move are tracked in the moving list; static ones and the model kinds below are not.
fn in_moving_list_kind(flags: u64) -> bool {
    (flags | 8) & 0xe != 0xa
}

// CPhysical::AddToMovingList(), RemoveFromMovingList()
#[no_mangle]
pub unsafe extern "C" fn G_34842c(c: *mut Cpu) {
    add_to_moving_list(c, (*c).x[0]);
}
#[no_mangle]
pub unsafe extern "C" fn G_348484(c: *mut Cpu) {
    remove_from_moving_list(c, (*c).x[0]);
}

// CWorld::Add(CEntity *)
#[no_mangle]
pub unsafe extern "C" fn G_37359c(c: *mut Cpu) {
    if porttest_faked(0x37359c, c) != 0 {
        return;
    }
    let e = (*c).x[0];
    let mut flags = r64(e + 0x58);
    if flags & 0xc == 4 {
        call(c, STREAMING_REF, &[got(GOT_STREAMING_OBJECT), r32(e + 0x84) as u64, 1]);
        flags = r64(e + 0x58);
    }
    if flags & FLAG_BIG_BUILDING == 0 {
        call_ptr(c, r64(r64(e)), &[e]);
    } else {
        let node = call(c, PTR_NODE_NEW, &[]).0;
        w64(node, e);
        let index = r8(e + 0x7e) as u64;
        w64(node + 8, 0);
        let lists = r64(got(GOT_BIG_BUILDING_LISTS));
        let head = r64(lists + index * 8);
        w64(node + 0x10, head);
        if r64(lists + index * 8) != 0 {
            w64(r64(lists + index * 8) + 8, node);
        }
        w64(lists + index * 8, node);
    }
    let flags = r64(e + 0x58);
    if in_moving_list_kind(flags) && flags & 0x1000_0000_0800 == 0 {
        add_to_moving_list(c, e);
    }
}

// CWorld::Remove(CEntity *)
#[no_mangle]
pub unsafe extern "C" fn G_373250(c: *mut Cpu) {
    if porttest_faked(0x373250, c) != 0 {
        return;
    }
    let e = (*c).x[0];
    let mut flags = r64(e + 0x58);
    if flags & 0xc == 4 {
        call(c, STREAMING_REF, &[got(GOT_STREAMING_OBJECT), r32(e + 0x84) as u64, 0]);
        flags = r64(e + 0x58);
    }
    if flags & FLAG_BIG_BUILDING == 0 {
        call_ptr(c, r64(r64(e) + 8), &[e]);
    } else {
        let var = got(GOT_BIG_BUILDING_LISTS);
        let mut node = r64(r64(var) + r8(e + 0x7e) as u64 * 8);
        while node != 0 {
            let next = r64(node + 0x10);
            if r64(node) == e {
                let slot = r64(var) + r8(e + 0x7e) as u64 * 8;
                if r64(slot) == node {
                    w64(slot, next);
                }
                let prev = r64(node + 8);
                if prev != 0 {
                    w64(prev + 0x10, r64(node + 0x10));
                }
                let following = r64(node + 0x10);
                if following != 0 {
                    w64(following + 8, r64(node + 8));
                }
                call(c, PTR_NODE_DELETE, &[node]);
            }
            node = next;
        }
    }
    let flags = r64(e + 0x58);
    if in_moving_list_kind(flags) && flags & 0x1000_0000_0800 == 0 {
        remove_from_moving_list(c, e);
    }
}

// CPhysical::Remove(): take the object out of every sector list it is in and free its entry nodes
#[no_mangle]
pub unsafe extern "C" fn G_347d78(c: *mut Cpu) {
    let this = (*c).x[0];
    let mut entry = r64(this + 0x118);
    while entry != 0 {
        let (list, node) = (r64(entry), r64(entry + 8));
        if r64(list) == node {
            w64(list, r64(node + 0x10));
        }
        let prev = r64(node + 8);
        if prev != 0 {
            w64(prev + 0x10, r64(node + 0x10));
        }
        let next = r64(node + 0x10);
        if next != 0 {
            w64(next + 8, r64(node + 8));
        }
        call(c, PTR_NODE_DELETE, &[node]);
        let following = r64(entry + 0x20);
        if r64(this + 0x118) == entry {
            w64(this + 0x118, following);
        }
        let before = r64(entry + 0x18);
        if before != 0 {
            w64(before + 0x20, r64(entry + 0x20));
        }
        let after = r64(entry + 0x20);
        if after != 0 {
            w64(after + 0x18, r64(entry + 0x18));
        }
        call(c, ENTRY_NODE_DELETE, &[entry]);
        entry = following;
    }
}

/// Offsets of the sector list for an entity type 1..5 (buildings, vehicles, peds, objects, dummies): the list used for the
/// sector that holds the entity's centre, and the list used for every other sector it touches.
const CENTRE_LIST: [u64; 5] = [0x00, 0x28, 0x38, 0x18, 0x48];
const OTHER_LIST: [u64; 5] = [0x08, 0x30, 0x40, 0x20, 0x50];

/// The sector range an entity's bound rect covers: rows `y_first..=y_last`, columns `x_first..=x_last`, the sector of its
/// centre, and its type minus one. None when the rect has no rows. Both CEntity::Add and Remove start with this.
struct Cells {
    y_first: i32,
    y_last: i32,
    x_first: i32,
    x_last: i32,
    centre_x: i32,
    centre_y: i32,
    kind: u32,
}

unsafe fn bound_cells(c: *mut Cpu, e: u64) -> Option<Cells> {
    let r = call_ptr_rect(c, r64(r64(e) + 0x48), &[e]);
    let cell = |v: f32| (v / 40.0 + 50.0) as i32;
    let (y_first, y_last) = (cell(r[3]), cell(r[1]));
    if y_first > y_last {
        return None;
    }
    Some(Cells {
        y_first,
        y_last,
        x_first: cell(r[0]),
        x_last: cell(r[2]),
        centre_x: (((r[0] + r[2]) * 0.5) / 40.0 + 50.0) as i32,
        centre_y: (((r[3] + r[1]) * 0.5) / 40.0 + 50.0) as i32,
        kind: (r32(e + 0x58) >> 1 & 7).wrapping_sub(1),
    })
}

/// Visit every sector of the range in the original's order, with the address of the list slot for the entity's type.
/// `slot` carries the previous list address: for an invalid type the original reuses it (its register is not reset).
unsafe fn each_sector_list(cells: &Cells, slot: &mut u64, mut f: impl FnMut(u64)) {
    let sector_var = got(GOT_SECTORS);
    let mut y = cells.y_first;
    while y <= cells.y_last {
        if cells.x_first <= cells.x_last {
            let row = y.min(99).max(0) * 100;
            let mut x = cells.x_first;
            loop {
                let index = (x.min(99).max(0) + row) as u64;
                let sector = r64(sector_var).wrapping_add(index * 0x58);
                let table = if x == cells.centre_x && y == cells.centre_y { &CENTRE_LIST } else { &OTHER_LIST };
                if cells.kind <= 4 {
                    *slot = sector + table[cells.kind as usize];
                }
                f(*slot);
                x += 1;
                if x > cells.x_last {
                    break;
                }
            }
        }
        y += 1;
    }
}

// CEntity::Add(): put the entity into the sector list of every sector its bound rect (virtual GetBoundRect, slot 0x48)
// touches. The rect comes back in s0..s3 as (min x, max y, max x, min y). A type outside 1..5 has no list: the original
// then reads address 0 right after allocating the node, and so does this.
#[no_mangle]
pub unsafe extern "C" fn G_3321bc(c: *mut Cpu) {
    let e = (*c).x[0];
    let cells = match bound_cells(c, e) {
        Some(cells) => cells,
        None => return,
    };
    let mut slot = 0u64;
    each_sector_list(&cells, &mut slot, |list| unsafe {
        let node = call(c, PTR_NODE_NEW, &[]).0;
        w64(node, e);
        w64(node + 8, 0);
        w64(node + 0x10, r64(list));
        let head = r64(list);
        if head != 0 {
            w64(head + 8, node);
        }
        w64(list, node);
    });
}

// CEntity::Remove(): take the entity out of the same sector lists again (every node of it, in each list), freeing the nodes
#[no_mangle]
pub unsafe extern "C" fn G_332418(c: *mut Cpu) {
    let e = (*c).x[0];
    let cells = match bound_cells(c, e) {
        Some(cells) => cells,
        None => return,
    };
    let mut slot = (*c).x[28];
    each_sector_list(&cells, &mut slot, |list| unsafe {
        let mut node = r64(list);
        while node != 0 {
            let next = r64(node + 0x10);
            if r64(node) == e {
                if r64(list) == node {
                    w64(list, next);
                }
                let prev = r64(node + 8);
                if prev != 0 {
                    w64(prev + 0x10, r64(node + 0x10));
                }
                let following = r64(node + 0x10);
                if following != 0 {
                    w64(following + 8, r64(node + 8));
                }
                call(c, PTR_NODE_DELETE, &[node]);
            }
            node = next;
        }
    });
}

extern "C" {
    fn porttest_faked(address: u32, c: *mut Cpu) -> i32;
}
