//! CColStore (libGame.so 2.4.379).
//!
//! `CColStore::ms_pColPool` is a `CPool<ColDef>`: +0 entries, +8 one flag byte per slot (bit 7: free, low bits:
//! reuse count), +0x10 i32 size, +0x14 i32 last slot taken (or the lowest one freed). `ColDef` is 0x38 bytes: +4 u8
//! loaded, +8 bounding rect (f32 left, top, right, bottom), +0x18 name, +0x2c/+0x2e i16 first and last model index,
//! +0x30 chunk data. The collision file of slot i is streaming model 0x17d4 + i; the game has slots 1..15.

use crate::cpu::Cpu;
use crate::guest::call;
use crate::mem::*;
use core::sync::atomic::{AtomicU8, Ordering};

// globals, as GOT slots
const POOL: u64 = 0x7f9988; // CColStore::ms_pColPool
const ONLY_BB: u64 = 0x7fadd0; // CColStore::m_onlyBB
const NUM_MODELS: u64 = 0x7f8fa0; // CModelInfo::msNumModelInfos
const MODELS: u64 = 0x7f8fb0; // CModelInfo::ms_modelInfoPtrs
const CHUNK_FILES: u64 = 0x7f9000; // gUseChunkFiles
const NULL_COLLISION: u64 = 0x7fadb0; // nullCollision
const SMALL_HEAP: u64 = 0x7f8fd8; // cSmallHeap::msInstance
const DISABLE_STREAMING: u64 = 0x7f9178; // CStreaming::ms_disableStreaming
const STREAMING: u64 = 0x7f9060; // CStreaming::mspInst
const ALLOWED: u64 = 0x7fadb8; // CTheScripts::AllowedCollision
const DESTROYED_FLAG: u64 = 0x7fadc0; // CTheScripts::FSDestroyedFlag (offset of a script variable)
const SCRIPT_SPACE: u64 = 0x7fadc8; // CTheScripts::ScriptSpace

// static data of libGame
const GENERIC: u64 = 0x1ff7af; // "generic"
const INTACT_NAME: u64 = 0x22bc3a; // exists until the script destroys it
const DESTROYED_NAME: u64 = 0x1e3641; // exists once it is destroyed
const ALWAYS_NAME: u64 = 0x218e54; // only depends on the level
const LEVEL_POS: u64 = 0x876590; // one CVector4 per level, a function-local static
const LEVEL_POS_GUARD: u64 = 0x8765d0;

const NEW: u64 = 0x2e1c9c;
const NEW_ARRAY: u64 = 0x2e1d20;
const DELETE: u64 = 0x2e1da4;
const DELETE_ARRAY: u64 = 0x2e1e24;
const FREE: u64 = 0x2e131c; // base::cMemoryManager::Free
const ADD_SLOT: u64 = 0x3a76c4;
const REMOVE_COL: u64 = 0x3a79d0;
const HAS_LOADED: u64 = 0x3a8724;
const POOL_WRITE: u64 = 0x3a8b88;
const LEVEL_OF: u64 = 0x3a830c; // eLevelName of a position near or far from the player
const GET_COL_MODEL: u64 = 0x469e34;
const REMOVE_VOLUMES: u64 = 0x3a69d8;
const REGISTER_POINTER: u64 = 0x4b0c50;
const UNREGISTER_POINTER: u64 = 0x4b0c58;
const LOAD_FILE_NAME: u64 = 0x3352bc;
const LOAD_FILE: u64 = 0x33898c;
const LOAD_FILE_FIRST: u64 = 0x338b50;
const REMOVE_MODEL: u64 = 0x4a981c;
const REQUEST_MODEL: u64 = 0x4aa318;
const LOAD_ALL_REQUESTED: u64 = 0x4aacc0;
const TIMER_SUSPEND: u64 = 0x370cfc;
const TIMER_RESUME: u64 = 0x370d10;
const SETUP_GARAGES: u64 = 0x3c52a0;
// imports (PLT)
const STRCMP: u64 = 0x7c8fc0;
const STRCASECMP: u64 = 0x7c92f0;
const STRCPY_CHK: u64 = 0x7c9fc0;
const GUARD_ACQUIRE: u64 = 0x7c8c30;
const GUARD_RELEASE: u64 = 0x7c8c50;

const DEF: u64 = 0x38;
const COL_MODEL_ID: u64 = 0x17d4;
const INV7: u64 = 0x6db6_db6d_b6db_6db7; // divides an exact multiple of 7

#[inline]
pub(crate) fn sx(i: u32) -> u64 {
    i as i32 as i64 as u64
}

/// CPool::GetSlot for the `...Store` accessors: null when i is 0 (the pool is not even read) or the slot is free.
pub(crate) unsafe fn slot(pool_slot: u64, stride: u64, i: u32) -> u64 {
    if i == 0 {
        return 0;
    }
    let pool = r64(got(pool_slot));
    let i = sx(i);
    if ri8(r64(pool + 8).wrapping_add(i)) < 0 {
        return 0;
    }
    r64(pool).wrapping_add(i.wrapping_mul(stride))
}

/// CPool::New: the next free slot after the last one taken, or null when the pool is full.
pub(crate) unsafe fn pool_new(pool: u64, stride: u64) -> u64 {
    let size = ri32(pool + 0x10);
    let mut i = ri32(pool + 0x14);
    let mut wrapped = false;
    loop {
        i = i.wrapping_add(1);
        w32(pool + 0x14, i as u32);
        if i == size {
            if wrapped {
                return 0;
            }
            wrapped = true;
            i = 0;
            w32(pool + 0x14, 0);
        }
        let at = r64(pool + 8).wrapping_add(sx(i as u32));
        let flag = r8(at);
        if flag & 0x80 != 0 {
            w8(at, flag & 0x7f);
            let at = r64(pool + 8).wrapping_add(sx(r32(pool + 0x14)));
            let flag = r8(at);
            w8(at, (flag & 0x80) | (flag.wrapping_add(1) & 0x7f));
            return r64(pool).wrapping_add(sx(r32(pool + 0x14)).wrapping_mul(stride));
        }
    }
}

/// Mark slot `index` of a pool free and remember it when it is the lowest.
unsafe fn free_slot(pool: u64, flags: u64, index: u32) {
    let at = flags.wrapping_add(sx(index));
    w8(at, r8(at) | 0x80);
    if ri32(pool + 0x14) > index as i32 {
        w32(pool + 0x14, index);
    }
}

fn slot_index(entry: u64, entries: u64) -> u32 {
    (((entry.wrapping_sub(entries) as i64) >> 3) as u64).wrapping_mul(INV7) as u32
}

/// The function-local static with the positions that stand for the levels, built on first use.
unsafe fn level_positions(c: *mut Cpu) {
    let guard = G + LEVEL_POS_GUARD;
    if (*(guard as *const AtomicU8)).load(Ordering::Acquire) & 1 != 0 {
        return;
    }
    if call(c, GUARD_ACQUIRE, &[guard]).0 as u32 == 0 {
        return;
    }
    const BEACH: [u32; 4] = [0x4484_8000, 0xc448_0000, 0, 0x3f80_0000];
    const MAINLAND: [u32; 4] = [0x43af_0000, 0xc41c_0000, 0, 0x3f80_0000];
    const OTHER: [u32; 4] = [0xc427_8000, 0xc3ff_8000, 0, 0x3f80_0000];
    for (k, v) in [BEACH, BEACH, MAINLAND, OTHER].iter().enumerate() {
        for (j, word) in v.iter().enumerate() {
            w32(G + LEVEL_POS + 16 * k as u64 + 4 * j as u64, *word);
        }
    }
    call(c, GUARD_RELEASE, &[guard]);
}

unsafe fn level_pos(level: u32) -> (f32, f32) {
    let at = G + LEVEL_POS + level as u64 * 16;
    (rf32(at), rf32(at + 4))
}

/// Is the point inside the rect of a slot? An unordered comparison counts as inside, as the original branches do.
unsafe fn contains(entry: u64, (x, y): (f32, f32)) -> bool {
    !(x < rf32(entry + 8)) && !(x > rf32(entry + 0x10)) && !(y < rf32(entry + 0x14)) && !(y > rf32(entry + 0xc))
}

/// The two names that the script state switches on and off.
unsafe fn hidden_by_script(c: *mut Cpu, name: u64) -> bool {
    let intact = call(c, STRCMP, &[name, G + INTACT_NAME]).0 as u32 == 0;
    if !intact && call(c, STRCMP, &[name, G + DESTROYED_NAME]).0 as u32 != 0 {
        return false;
    }
    let flag = r32(got(DESTROYED_FLAG));
    if flag == 0 {
        return false;
    }
    let destroyed = r32(r64(got(SCRIPT_SPACE)).wrapping_add(flag as u64)) == 1;
    destroyed == intact
}

// Initialise
effect!(G_3a761c, |c, a| {
    let global = got(POOL);
    if r64(global) != 0 {
        return;
    }
    let pool = call(c, NEW, &[0x18]).0;
    w64(pool, call(c, NEW_ARRAY, &[0x348]).0);
    let flags = call(c, NEW_ARRAY, &[0xf]).0;
    w64(pool + 8, flags);
    w64(global, pool);
    w8(flags, 0xf);
    w64(flags + 1, 0x8080_8080_8080_8080);
    w64(pool + 0x10, 0x1_0000_000f); // size 15, last slot 1
    w64(flags + 7, 0x8080_8080_8080_8080);
    let slot = call(c, ADD_SLOT, &[G + GENERIC]).0;
    (*c).x[0] = slot;
});

// AddColSlot(name)
effect!(G_3a76c4, |c, a| {
    let entry = pool_new(r64(got(POOL)), DEF);
    w64(entry + 0x30, 0);
    core::ptr::write_bytes((entry + 0x10) as *mut u8, 0, 0x20);
    core::ptr::write_bytes(entry as *mut u8, 0, 0x10);
    w8(entry + 4, 0);
    w32(entry, 0);
    // an empty rect, grown later: left and bottom at +1e6, top and right at -1e6
    w32(entry + 8, 0x4974_2400);
    w32(entry + 0xc, 0xc974_2400);
    w32(entry + 0x10, 0xc974_2400);
    w32(entry + 0x14, 0x4974_2400);
    w32(entry + 0x2c, 0x8000_7fff); // first model 32767, last -32768
    call(c, STRCPY_CHK, &[entry + 0x18, a.x[0], 0x14]);
    let entries = r64(r64(got(POOL)));
    let index = ((entry.wrapping_sub(entries) >> 3) as u32).wrapping_mul(0xb6db_6db7);
    (*c).set_w(0, index);
});

// Shutdown
effect!(G_3a77c0, |c, a| {
    let global = got(POOL);
    let mut pool = r64(global);
    let mut at = pool;
    for i in 1..15u64 {
        let mut flags = r64(at + 8);
        if ri8(flags + i) < 0 {
            at = pool;
            continue;
        }
        let mut entries = r64(at);
        let loaded = i * DEF + 4;
        if entries.wrapping_add(loaded) == 4 {
            at = pool;
            continue;
        }
        let mut entry = entries.wrapping_add(loaded - 4);
        if r8(entries.wrapping_add(loaded)) != 0 {
            call(c, REMOVE_COL, &[i]);
            at = r64(global);
            flags = r64(at + 8);
            let free = ri8(flags + i) < 0;
            entries = r64(at);
            entry = if free { 0 } else { entries.wrapping_add(loaded - 4) };
        }
        let index = slot_index(entry, entries);
        let byte = flags.wrapping_add(sx(index));
        w8(byte, r8(byte) | 0x80);
        let last = ri32(at + 0x14);
        pool = r64(global);
        if last > index as i32 {
            w32(at + 0x14, index);
        }
        at = pool;
    }
    if pool == 0 {
        return;
    }
    if ri32(pool + 0x10) >= 1 {
        let entries = r64(pool);
        if entries != 0 {
            call(c, DELETE_ARRAY, &[entries]);
        }
        let flags = r64(pool + 8);
        if flags != 0 {
            call(c, DELETE_ARRAY, &[flags]);
        }
        core::ptr::write_bytes(pool as *mut u8, 0, 0x18);
    }
    call(c, DELETE, &[pool]);
});

// RemoveColSlot(slot)
effect!(G_3a78f8, |c, a| {
    let i = a.w(0);
    let global = got(POOL);
    let mut pool = r64(global);
    let used = i != 0 && ri8(r64(pool + 8).wrapping_add(sx(i))) >= 0;
    let entry = if used { r64(pool).wrapping_add(sx(i).wrapping_mul(DEF)) } else { 0 };
    if r8(entry.wrapping_add(4)) != 0 {
        call(c, REMOVE_COL, &[i as u64]);
        pool = r64(global);
    }
    let flags = r64(pool + 8);
    let used = i != 0 && ri8(flags.wrapping_add(sx(i))) >= 0;
    let entry = if used { r64(pool).wrapping_add(sx(i).wrapping_mul(DEF)) } else { 0 };
    let index = slot_index(entry, r64(pool));
    free_slot(pool, flags, index);
});

// RemoveCol(slot): drop the collision volumes of every model of the file
effect!(G_3a79d0, |c, a| {
    let i = a.w(0);
    let entry = slot(POOL, DEF, i);
    let count = got(NUM_MODELS);
    let models = got(MODELS);
    w8(entry.wrapping_add(4), 0);
    for k in 0..0x1324u64 {
        if (k as i64) >= ri32(count) as i64 {
            continue;
        }
        let info = r64(r64(models) + 8 * k);
        if info == 0 || r64(info + 0x30) == 0 {
            continue;
        }
        let col = call(c, GET_COL_MODEL, &[info]).0;
        if r8(col + 0x38) as u32 == i {
            call(c, REMOVE_VOLUMES, &[col]);
        }
    }
    if r8(got(CHUNK_FILES)) == 0 {
        return;
    }
    let empty = got(NULL_COLLISION);
    for k in 0..0x1324u64 {
        if (k as i64) >= ri32(count) as i64 {
            continue;
        }
        let info = r64(r64(models) + 8 * k);
        if info == 0 || r64(info + 0x30) == 0 {
            continue;
        }
        let col = call(c, GET_COL_MODEL, &[info]).0;
        if r8(col + 0x38) as u32 != i {
            continue;
        }
        let info = if (k as i64) < ri32(count) as i64 { r64(r64(models) + 8 * k) } else { 0 };
        w64(info + 0x30, empty);
        w8(info + 0x2a, 0);
        call(c, UNREGISTER_POINTER, &[info + 0x30, 1]);
    }
    let data = entry.wrapping_add(0x30);
    if r64(data) != 0 {
        call(c, UNREGISTER_POINTER, &[data, 1]);
        let chunk = r64(data);
        call(c, FREE, &[got(SMALL_HEAP), chunk]);
        w64(data, 0);
    }
});

// GetColName(slot)
change!(G_3a7b50, G_3a7b50_orig, X0, |a| [], |c| {
    let entry = slot(POOL, DEF, c.w(0));
    c.x[0] = entry.wrapping_add(0x18);
});

// FindColSlot(name)
change!(G_3a7b90, G_3a7b90_orig, W0, |a| [], |c| {
    let name = c.x[0];
    let pool = r64(got(POOL));
    let size = ri32(pool + 0x10);
    let mut found = u32::MAX;
    if size >= 1 {
        for i in 1..size as u64 {
            if ri8(r64(pool + 8) + i) < 0 {
                continue;
            }
            let at = r64(pool).wrapping_add(0x18 + i * DEF);
            if at == 0x18 {
                continue;
            }
            if call(c, STRCASECMP, &[name, at]).0 as u32 == 0 {
                found = i as u32;
                break;
            }
        }
    }
    c.set_w(0, found);
});

// LoadCol(slot, file name)
effect!(G_3a7c28, |c, a| {
    let i = a.w(0);
    let entry = slot(POOL, DEF, i);
    let result = call(c, LOAD_FILE_NAME, &[a.x[1], i as u64]).0;
    w64(entry.wrapping_add(0x30), 0);
    w8(entry.wrapping_add(4), 1);
    (*c).x[0] = result;
});

// LoadColCHK(slot, model table of the chunk, chunk)
effect!(G_3a7c90, |c, a| {
    if crate::porttest_stream_faked(0x3a7c90, c) != 0 {
        return;
    }
    let entry = slot(POOL, DEF, a.w(0));
    let data = entry.wrapping_add(0x30);
    w64(data, a.x[2]);
    call(c, REGISTER_POINTER, &[data, 1, 1]);
    // records of 16 bytes: i32 model index (-1 ends), +8 collision model
    let mut record = a.x[1];
    let mut id = r32(record);
    if id != u32::MAX {
        let count = got(NUM_MODELS);
        let models = got(MODELS);
        loop {
            let info = if (id as i32) >= 0 && ri32(count) > id as i32 { r64(r64(models) + 8 * id as u64) } else { 0 };
            let col = r64(record + 8);
            w64(info + 0x30, col);
            w8(info + 0x2a, 1);
            call(c, REGISTER_POINTER, &[info + 0x30, 1, 1]);
            record += 0x10;
            id = r32(record);
            if id == u32::MAX {
                break;
            }
        }
    }
    w8(entry.wrapping_add(4), 1);
});

// LoadCol(slot, data, size)
effect!(G_3a7d74, |c, a| {
    if crate::porttest_stream_faked(0x3a7d74, c) != 0 {
        return;
    }
    let i = a.w(0);
    let entry = slot(POOL, DEF, i);
    let first = ri16(entry.wrapping_add(0x2c));
    let last = ri16(entry.wrapping_add(0x2e));
    w64(entry.wrapping_add(0x30), 0);
    // no model included yet: this is the first time the file is read
    let load = if first > last { LOAD_FILE_FIRST } else { LOAD_FILE };
    let done = call(c, load, &[a.x[1], a.w(2) as u64, i as u64]).0 & 1 != 0;
    if done {
        w8(entry + 4, 1);
    }
    (*c).set_w(0, done as u32);
});

// GetBoundingBox(slot)
change!(G_3a7e04, G_3a7e04_orig, X0, |a| [], |c| {
    let entry = slot(POOL, DEF, c.w(0));
    c.x[0] = entry.wrapping_add(8);
});

// IncludeModelIndex(slot, model)
change!(G_3a7e44, G_3a7e44_orig, None, |a| [(slot(POOL, DEF, a.w(0)).wrapping_add(0x2c), 4)], |c| {
    let entry = slot(POOL, DEF, c.w(0));
    let model = c.w(1) as i32;
    if (ri16(entry.wrapping_add(0x2c)) as i32) > model {
        w16(entry.wrapping_add(0x2c), model as u16);
    }
    if (ri16(entry.wrapping_add(0x2e)) as i32) < model {
        w16(entry.wrapping_add(0x2e), model as u16);
    }
});

// AddCollisionNeededAtPosn, EnsureCollisionIsInMemory
change!(G_3a7f34, G_3a7f34_orig, None, |a| [], |c| {});
change!(G_3a8500, G_3a8500_orig, None, |a| [], |c| {});

// LoadCollision(position, level): stream the collision files of the area in and the others out
effect!(G_3a7f38, |c, a| {
    if r8(got(DISABLE_STREAMING)) != 0 {
        return;
    }
    let mut level = a.w(1);
    if level == 0 {
        level = call(c, LEVEL_OF, &[a.x[0]]).0 as u32;
    }
    let allowed = got(ALLOWED);
    let (first, second) = (r32(allowed), r32(allowed + 4));
    let other = if level == first { second } else { first };
    let only = level != 1 && other != 0;
    let global = got(POOL);
    let mut requested = false;
    for i in 1..15u64 {
        let pool = r64(global);
        if ri8(r64(pool + 8) + i) < 0 {
            continue;
        }
        let entry = r64(pool).wrapping_add(i * DEF);
        if entry == 0 {
            continue;
        }
        if hidden_by_script(c, entry + 0x18) {
            continue;
        }
        let wanted = if call(c, STRCASECMP, &[entry + 0x18, G + ALWAYS_NAME]).0 as u32 == 0 {
            if only {
                other == 1
            } else {
                level == 1
            }
        } else {
            level_positions(c);
            if contains(entry, level_pos(level)) {
                true
            } else if other == 0 {
                false
            } else {
                let pool = r64(global);
                let used = ri8(r64(pool + 8) + i) >= 0;
                let entry = if used { r64(pool).wrapping_add(i * DEF) } else { 0 };
                level_positions(c);
                contains(entry, level_pos(other))
            }
        };
        if !wanted {
            call(c, REMOVE_MODEL, &[COL_MODEL_ID + i]);
        } else if r8(r64(got(STREAMING)).wrapping_add(0x2fa98 + i * 0x20)) != 1 {
            call(c, REQUEST_MODEL, &[COL_MODEL_ID + i, 8]);
            requested = true;
        }
    }
    if requested {
        call(c, TIMER_SUSPEND, &[]);
        call(c, LOAD_ALL_REQUESTED, &[0]);
        call(c, SETUP_GARAGES, &[]);
        call(c, TIMER_RESUME, &[]);
    }
});

// DoScriptsWantThisIn(slot)
change!(G_3a8420, G_3a8420_orig, W0, |a| [], |c| {
    let entry = slot(POOL, DEF, c.w(0));
    let wanted = entry != 0 && !hidden_by_script(c, entry + 0x18);
    c.set_w(0, wanted as u32);
});

// RequestCollision(position): request the files well around the level's position
effect!(G_3a8504, |c, a| {
    let global = got(POOL);
    for i in 1..15u64 {
        let pool = r64(global);
        if ri8(r64(pool + 8) + i) < 0 {
            continue;
        }
        let entry = r64(pool).wrapping_add(i * DEF);
        let name = entry.wrapping_add(0x18);
        if name == 0x18 || hidden_by_script(c, name) {
            continue;
        }
        let level = call(c, LEVEL_OF, &[a.x[0]]).0 as u32;
        level_positions(c);
        let (x, y) = level_pos(level);
        if x < rf32(entry + 8) + 115.0
            || x > rf32(entry + 0x10) + -115.0
            || y < rf32(entry + 0x14) + 115.0
            || y > rf32(entry + 0xc) + -115.0
        {
            continue;
        }
        call(c, REQUEST_MODEL, &[COL_MODEL_ID + i, 8]);
    }
});

// HasCollisionLoaded(position)
effect!(G_3a8710, |c, a| {
    let level = call(c, LEVEL_OF, &[a.x[0]]).0 as u32;
    let loaded = call(c, HAS_LOADED, &[level as u64]).0;
    (*c).x[0] = loaded;
});

// HasCollisionLoaded(level)
effect!(G_3a8724, |c, a| {
    let level = a.w(0);
    level_positions(c);
    let at = level_pos(level);
    let pool = r64(got(POOL));
    let flags = r64(pool + 8);
    let mut loaded = 1;
    for i in 1..15u64 {
        if ri8(flags + i) < 0 {
            continue;
        }
        let entry = r64(pool).wrapping_add(i * DEF);
        if entry == 0 || hidden_by_script(c, entry + 0x18) {
            continue;
        }
        let relevant = if call(c, STRCASECMP, &[entry + 0x18, G + ALWAYS_NAME]).0 as u32 == 0 {
            level == 1
        } else {
            contains(entry, at)
        };
        if relevant && r8(entry + 4) == 0 {
            loaded = 0;
            break;
        }
    }
    (*c).set_w(0, loaded);
});

/// Call `f` with the streaming index of every used slot.
unsafe fn each_slot(f: &mut dyn FnMut(u64)) {
    let global = got(POOL);
    let mut pool = r64(global);
    for i in 1..15u64 {
        if ri8(r64(pool + 8) + i) < 0 || r64(pool).wrapping_add(i * DEF) == 0 {
            continue;
        }
        f(i);
        pool = r64(global);
    }
}

// RemoveAllCollision: all files that nothing holds on to
effect!(G_3a892c, |c, a| {
    let global = got(POOL);
    let mut pool = r64(global);
    for i in 1..15u64 {
        if ri8(r64(pool + 8) + i) < 0 || r64(pool).wrapping_add(i * DEF) == 0 {
            continue;
        }
        if r8(r64(got(STREAMING)).wrapping_add(0x2fab9 + (i - 1) * 0x20)) & 0x83 != 0 {
            continue;
        }
        call(c, REMOVE_MODEL, &[COL_MODEL_ID + i]);
        pool = r64(global);
    }
});

// LoadAllBoundingBoxes: load every file once, keeping only the boxes
effect!(G_3a89cc, |c, a| {
    let only_bb = got(ONLY_BB);
    w8(only_bb, 1);
    each_slot(&mut |i| {
        call(c, REQUEST_MODEL, &[COL_MODEL_ID + i, 8]);
    });
    call(c, LOAD_ALL_REQUESTED, &[0]);
    each_slot(&mut |i| {
        call(c, REMOVE_MODEL, &[COL_MODEL_ID + i]);
    });
    w8(only_bb, 0);
});

// LoadAllCollision
effect!(G_3a8ab0, |c, a| {
    each_slot(&mut |i| {
        call(c, REQUEST_MODEL, &[COL_MODEL_ID + i, 0]);
    });
    call(c, LOAD_ALL_REQUESTED, &[0]);
});

// Load(only boxes, pool)
change!(G_3a8b2c, G_3a8b2c_orig, None, |a| [(got(POOL), 8), (got(ONLY_BB), 1)], |c| {
    w64(got(POOL), c.x[1]);
    w8(got(ONLY_BB), c.x[0] as u8);
});

// Write(writer): returns the flag and the pool in x0, x1
effect!(G_3a8b48, |c, a| {
    let global = got(POOL);
    call(c, POOL_WRITE, &[r64(global), a.x[0], 0]);
    (*c).x[1] = r64(global);
    (*c).x[0] = r8(got(ONLY_BB)) as u64;
});
