//! CTexListStore (libGame.so 2.4.379).
//!
//! `CTexListStore::ms_pTexListPool` is a `CPool<TexListDef>` (layout as in colstore.rs) of 1200 slots. `TexListDef`
//! is 0x20 bytes: +0 RslTexList*, +8 u16 references, +0xa u16 references held by the GPU, +0xc name. The texture
//! list of slot i is streaming model 0x1324 + i.

use crate::colstore::{pool_new, slot, sx};
use crate::cpu::Cpu;
use crate::guest::call;
use crate::mem::*;

// globals, as GOT slots
const POOL: u64 = 0x7f99d8; // CTexListStore::ms_pTexListPool
const STORED: u64 = 0x7fc9d8; // CTexListStore::ms_pStoredTexList
const CURRENT_NAME: u64 = 0x7fa1e0; // gCurrentTexListName
const MAKE_RESOURCES: u64 = 0x7f9040; // gMakeResources
const CHUNK_FILES: u64 = 0x7f9000; // gUseChunkFiles
const DESTROY_DISP_LIST: u64 = 0x7fc9d0; // RslTextureDestroyDispList
const SMALL_HEAP: u64 = 0x7f8fd8; // cSmallHeap::msInstance

// static data of libGame
const COPY_FORMAT: u64 = 0x1dcb39; // format that writes the list's name
const PATH_FORMAT: u64 = 0x1d9f0f; // file name of a list
const TXD_DIRECTORY: u64 = 0x1ce44d;
const ROOT_DIRECTORY: u64 = 0x22277d;
const SPLASH_PREFIX: u64 = 0x228cc8; // 5 characters; other lists start with no references

const NEW: u64 = 0x2e1c9c;
const NEW_ARRAY: u64 = 0x2e1d20;
const FREE: u64 = 0x2e131c;
const SPRINTF: u64 = 0x4bb98c; // (buffer, size, format, ...)
const LOAD_FILE: u64 = 0x4bb70c; // LoadTexList(int, char const*)
const POOL_WRITE: u64 = 0x4bbe80;
const FOR_ALL_TEXTURES: u64 = 0x5182c0;
const TEXLIST_DESTROY: u64 = 0x518874;
const TEXLIST_CREATE: u64 = 0x518820;
const SET_CURRENT: u64 = 0x5182b4;
const GET_CURRENT: u64 = 0x5182a8;
const STREAM_READ: u64 = 0x518e10;
const STREAM_OPEN: u64 = 0x51acc4;
const STREAM_CLOSE: u64 = 0x51adac;
const FIND_CHUNK: u64 = 0x51b17c;
const SET_DIRECTORY: u64 = 0x51ac80;
const REGISTER_POINTER: u64 = 0x4b0c50;
const UNREGISTER_POINTER: u64 = 0x4b0c58;
const REMOVE_MODEL: u64 = 0x4a981c;
// imports (PLT)
const STRCPY: u64 = 0x7c9d60;
const STRCASECMP: u64 = 0x7c92f0;
const STRNCASECMP: u64 = 0x7d67c0;

const DEF: u64 = 0x20;
const SIZE: u64 = 0x4b0;

unsafe fn entry_of(i: u32) -> u64 {
    slot(POOL, DEF, i)
}

/// Destroy the texture list of a slot: from a chunk file it lives in the small heap.
unsafe fn destroy(c: *mut Cpu, entry: u64, list: u64, chunk: bool) {
    if chunk {
        call(c, FOR_ALL_TEXTURES, &[list, got(DESTROY_DISP_LIST), 0]);
        call(c, UNREGISTER_POINTER, &[entry, 3]);
        let list = r64(entry);
        call(c, FREE, &[got(SMALL_HEAP), list.wrapping_sub(0x20)]);
    } else {
        call(c, TEXLIST_DESTROY, &[list]);
    }
}

/// Copy the slot's name into the list that was just made.
unsafe fn name_list(c: *mut Cpu, list: u64, entry: u64) {
    call(c, SPRINTF, &[list + 0x30, u64::MAX, G + COPY_FORMAT, entry + 0xc]);
}

/// Read the texture list from an open stream into a slot.
unsafe fn read_list(c: *mut Cpu, stream: u64, entry: u64) -> bool {
    if call(c, FIND_CHUNK, &[stream, 0x16, 0, 0]).0 & 1 == 0 {
        return false;
    }
    let list = call(c, STREAM_READ, &[stream]).0;
    w64(entry, list);
    if list == 0 {
        return false;
    }
    name_list(c, list, entry);
    r64(entry) != 0
}

// Initialise
effect!(G_4bb2e4, |c, a| {
    let global = got(POOL);
    if r8(got(MAKE_RESOURCES)) == 0 || r64(global) != 0 {
        return;
    }
    let pool = call(c, NEW, &[0x18]).0;
    w64(pool, call(c, NEW_ARRAY, &[SIZE * DEF]).0);
    let flags = call(c, NEW_ARRAY, &[SIZE]).0;
    w64(pool + 8, flags);
    w64(pool + 0x10, 0xffff_ffff_0000_04b0); // size 1200, last slot -1
    for i in 1..SIZE {
        let at = r64(pool + 8) + i;
        w8(at, r8(at) | 0x80);
        let at = r64(pool + 8) + i;
        w8(at, r8(at) & 0x80);
    }
    // slot 0 is taken for good
    let at = r64(pool + 8);
    w8(at, r8(at) & 0x7f);
    let at = r64(pool + 8);
    w8(at, (r8(at) & 0x80) | 0x30);
    w32(pool + 0x14, 1);
    w64(global, pool);
});

// AddTexListSlot(name)
effect!(G_4bb3c0, |c, a| {
    let global = got(POOL);
    let entry = pool_new(r64(global), DEF);
    core::ptr::write_bytes(entry as *mut u8, 0, DEF as usize);
    w64(entry, 0);
    w32(entry + 8, 0);
    call(c, STRCPY, &[entry + 0xc, a.x[0]]);
    let entries = r64(r64(global));
    (*c).x[0] = entry.wrapping_sub(entries) >> 5;
});

// RemoveTexListSlot(slot)
effect!(G_4bb488, |c, a| {
    let i = a.w(0);
    let global = got(POOL);
    let entry = entry_of(i);
    let list = r64(entry);
    if list != 0 {
        destroy(c, entry, list, r8(got(CHUNK_FILES)) != 0);
    }
    w64(entry, 0);
    let pool = r64(global);
    w32(entry + 8, 0);
    let flags = r64(pool + 8);
    let used = i != 0 && ri8(flags.wrapping_add(sx(i))) >= 0;
    let entry = if used { r64(pool).wrapping_add(sx(i).wrapping_mul(DEF)) } else { 0 };
    let offset = entry.wrapping_sub(r64(pool));
    let at = flags.wrapping_add(sx((offset >> 5) as u32));
    w8(at, r8(at) | 0x80);
    let index = (offset >> 5) as u32;
    if ri32(pool + 0x14) > index as i32 {
        w32(pool + 0x14, index);
    }
});

// RemoveTexList(slot, keep the chunk)
effect!(G_4bb58c, |c, a| {
    let entry = entry_of(a.w(0));
    let list = r64(entry);
    if list != 0 {
        destroy(c, entry, list, r8(got(CHUNK_FILES)) != 0 && a.w(1) & 1 == 0);
    }
    w64(entry, 0);
    w32(entry + 8, 0);
});

// GetTexListName(slot)
change!(G_4bb638, G_4bb638_orig, X0, |a| [], |c| {
    let entry = entry_of(c.w(0));
    c.x[0] = entry.wrapping_add(0xc);
});

// FindTexListSlot(name)
change!(G_4bb674, G_4bb674_orig, W0, |a| [], |c| {
    let name = c.x[0];
    let pool = r64(got(POOL));
    let size = ri32(pool + 0x10);
    let mut found = u32::MAX;
    if size >= 1 {
        for i in 1..size as u64 {
            if ri8(r64(pool + 8) + i) < 0 {
                continue;
            }
            let at = r64(pool).wrapping_add(0xc + i * DEF);
            if at == 0xc {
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

// LoadTexList(slot, file name)
effect!(G_4bb70c, |c, a| {
    let stream = loop {
        let stream = call(c, STREAM_OPEN, &[2, 1, a.x[1]]).0;
        if stream != 0 {
            break stream;
        }
    };
    let entry = entry_of(a.w(0));
    let done = read_list(c, stream, entry);
    call(c, STREAM_CLOSE, &[stream, 0]);
    (*c).set_w(0, done as u32);
});

// LoadTexList(slot, stream)
effect!(G_4bb7e0, |c, a| {
    if crate::porttest_stream_faked(0x4bb7e0, c) != 0 {
        return;
    }
    let entry = entry_of(a.w(0));
    let stream = a.x[1];
    let done = if stream == 0 {
        // the file name is built in the original's stack frame
        (*c).x[31] = a.x[31] - 0x150;
        let path = a.x[31] - 0x150 + 8;
        call(c, SET_DIRECTORY, &[G + TXD_DIRECTORY]);
        call(c, SPRINTF, &[path, 0x100, G + PATH_FORMAT, entry.wrapping_add(0xc)]);
        let done = call(c, LOAD_FILE, &[a.w(0) as u64, path]).0 as u32;
        call(c, SET_DIRECTORY, &[G + ROOT_DIRECTORY]);
        (*c).x[31] = a.x[31];
        done
    } else {
        read_list(c, stream, entry) as u32
    };
    (*c).set_w(0, done & 1);
});

// LoadTexList(slot, list in a chunk, chunk)
effect!(G_4bb908, |c, a| {
    if crate::porttest_stream_faked(0x4bb908, c) != 0 {
        return;
    }
    let entry = entry_of(a.w(0));
    w64(entry, a.x[1]);
    if call(c, STRNCASECMP, &[entry.wrapping_add(0xc), G + SPLASH_PREFIX, 5]).0 as u32 != 0 {
        w32(entry + 8, 0);
    }
    call(c, REGISTER_POINTER, &[entry, 3, 1]);
    let done = r64(entry) != 0;
    (*c).set_w(0, done as u32);
});

// Create(slot)
effect!(G_4bba30, |c, a| {
    let entry = entry_of(a.w(0));
    let list = call(c, TEXLIST_CREATE, &[]).0;
    w64(entry, list);
    if list != 0 {
        name_list(c, list, entry);
    }
    w32(entry + 8, 0);
});

// RemoveTexListChunk(slot)
effect!(G_4bbaa0, |c, a| {
    let entry = entry_of(a.w(0));
    let list = r64(entry);
    if list != 0 {
        destroy(c, entry, list, true);
    }
    w64(entry, 0);
    w32(entry + 8, 0);
});

// SetCurrentTexList(slot)
effect!(G_4bbb30, |c, a| {
    if crate::porttest_stream_faked(0x4bbb30, c) != 0 {
        return;
    }
    let entry = entry_of(a.w(0));
    w64(got(CURRENT_NAME), entry.wrapping_add(0xc));
    let result = call(c, SET_CURRENT, &[r64(entry)]).0;
    (*c).x[0] = result;
});

// PushCurrentTexList
effect!(G_4bbb78, |c, a| {
    w64(got(CURRENT_NAME), 0);
    let current = call(c, GET_CURRENT, &[]).0;
    w64(got(STORED), current);
    (*c).x[0] = current;
});

// PopCurrentTexList
effect!(G_4bbba4, |c, a| {
    let stored = got(STORED);
    let result = call(c, SET_CURRENT, &[r64(stored)]).0;
    w64(stored, 0);
    (*c).x[0] = result;
});

/// The reference counts of a slot.
unsafe fn refs(i: u32) -> (u64, usize) {
    (entry_of(i).wrapping_add(8), 4)
}
unsafe fn add(at: u64, n: u16) {
    w16(at, r16(at).wrapping_add(n));
}

// AddRef, AddRefEvenIfNotInMemory
change!(G_4bbbd0, G_4bbbd0_orig, None, |a| [refs(a.w(0))], |c| {
    add(refs(c.w(0)).0, 1);
});
change!(G_4bbc10, G_4bbc10_orig, None, |a| [refs(a.w(0))], |c| {
    add(refs(c.w(0)).0, 1);
});
// AddRefGu
change!(G_4bbc50, G_4bbc50_orig, None, |a| [refs(a.w(0))], |c| {
    let at = refs(c.w(0)).0;
    let (count, gpu) = (r16(at), r16(at + 2));
    w16(at, count.wrapping_add(1));
    w16(at + 2, gpu.wrapping_add(1));
});

// RemoveRef(slot): the last reference unloads the list
effect!(G_4bbc9c, |c, a| {
    let i = a.w(0);
    if i == 0 {
        return;
    }
    let pool = r64(got(POOL));
    if ri8(r64(pool + 8).wrapping_add(sx(i))) < 0 {
        return;
    }
    let entry = r64(pool).wrapping_add(sx(i).wrapping_mul(DEF));
    if entry == 0 || r64(entry) == 0 {
        return;
    }
    let count = r16(entry + 8).wrapping_sub(1);
    w16(entry + 8, count);
    if (count as i16) <= 0 {
        call(c, REMOVE_MODEL, &[i.wrapping_add(0x1324) as u64]);
    }
});

// RemoveRefGu
change!(G_4bbcfc, G_4bbcfc_orig, None, |a| [refs(a.w(0))], |c| {
    let at = refs(c.w(0)).0;
    let count = r16(at);
    let chunk = r8(got(CHUNK_FILES)) != 0;
    w16(at, count.wrapping_sub(1));
    if chunk {
        add(at + 2, u16::MAX);
    }
});

// RemoveRefWithoutDelete
change!(G_4bbd58, G_4bbd58_orig, None, |a| [refs(a.w(0))], |c| {
    add(refs(c.w(0)).0, u16::MAX);
});

// validateRefs
change!(G_4bbd98, G_4bbd98_orig, None, |a| [], |c| {});

// GetNumRefs
change!(G_4bbd9c, G_4bbd9c_orig, W0, |a| [], |c| {
    let count = ri16(refs(c.w(0)).0);
    c.set_w(0, count as i32 as u32);
});

// Load(stored list, pool): a saved game keeps one reference per loaded list
change!(G_4bbdd8, G_4bbdd8_orig, None,
    |a| [(got(POOL), 8), (got(STORED), 8), (r64(a.x[1]), (SIZE * DEF) as usize)], |c| {
    let (stored, pool) = (c.x[0], c.x[1]);
    w64(got(POOL), pool);
    w64(got(STORED), stored);
    for i in 1..SIZE {
        if ri8(r64(pool + 8) + i) < 0 {
            continue;
        }
        let entry = r64(pool).wrapping_add(i * DEF);
        if entry == 0 {
            continue;
        }
        let loaded = r64(entry) != 0;
        w16(entry + 8, loaded as u16);
    }
});

// Write(writer): returns the stored list and the pool in x0, x1
effect!(G_4bbe40, |c, a| {
    let global = got(POOL);
    call(c, POOL_WRITE, &[r64(global), a.x[0], 0]);
    (*c).x[1] = r64(global);
    (*c).x[0] = r64(got(STORED));
});
