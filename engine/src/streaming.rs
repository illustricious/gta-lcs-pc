//! CStreaming (libGame.so 2.4.379): requesting, removing and releasing models.
//!
//! `CStreaming::mspInst` points to one 0x20-byte record per streaming id: +0x8 next and +0x10 previous of the list
//! it is on, +0x18 u8 state (0 not loaded, 1 loaded, 2 requested, 3 being read), +0x19 u8 flags, +0x20 u32 size in
//! the CD image. The heads of the loaded and requested lists follow the records, at 0x30478.. and 0x304b8..; a list
//! node is the address of a record's +0x8. The same structure starts with the streaming memory in use (u32).
//! Ids below 0x1324 are models, the next 0x4b0 are texture lists, then 15 collision files, then animation blocks.

use crate::cpu::Cpu;
use crate::guest::{call, call_ptr};
use crate::mem::*;

// globals, as GOT slots
const STREAMING: u64 = 0x7f9060; // CStreaming::mspInst
const CHUNK_FILES: u64 = 0x7f9000; // gUseChunkFiles
const WORLD_STREAM: u64 = 0x7f9a30; // cWorldStream instance pointer
const NUM_MODELS: u64 = 0x7f8fa0; // CModelInfo::msNumModelInfos
const MODELS: u64 = 0x7f8fb0; // CModelInfo::ms_modelInfoPtrs
const NUM_REQUESTED: u64 = 0x7fa2f8; // CStreaming::ms_numModelsRequested
const NUM_PRIORITY: u64 = 0x7fc5e8; // CStreaming::ms_numPriorityRequests
const CHANNEL: u64 = 0x7fc5d0; // CStreaming::ms_channel: two of 0x28 bytes, +0 first id, +0x10 state
const CHANNEL_ERROR: u64 = 0x7fc5c0; // CStreaming::ms_channelError
const DO_LOAD: u64 = 0x7fc5f8; // dvDoLoadRequestedModels
const RESOURCE_MODELS: u64 = 0x7fa928; // gResourceModels
const LAST_VEHICLE_DELETED: u64 = 0x7fc600; // CStreaming::ms_lastVehicleDeleted

const PDYNAMIC: u64 = 0x3a1420; // cWorldStream::pDynamic
const REMOVE_TEX_LIST: u64 = 0x4bb58c;
const REMOVE_COL: u64 = 0x3a79d0;
const ANIMS_USED: u64 = 0x4abb78;
const REMOVE_ANIM_BLOCK: u64 = 0x2ebb5c;
const REMOVE_MODEL: u64 = 0x4a981c;
const REQUEST_MODEL: u64 = 0x4aa318;
const REQUEST_SPECIAL_MODEL: u64 = 0x4af920;
const REQUEST_MODEL_STREAM: u64 = 0x4af0e8;
const PROCESS_CHANNEL: u64 = 0x4a9ad0;
const CD_STREAM_SYNC: u64 = 0x5253fc;
const REMOVE_LOADED_VEHICLE: u64 = 0x4abda8;
const REMOVE_BIG_BUILDINGS: u64 = 0x4ab5e4;
const REMOVE_ISLANDS: u64 = 0x4ab6d8;
const REMOVE_BUILDINGS: u64 = 0x4aafe4;

const TEX_LISTS: u32 = 0x1324;
const NUM_TEX_LISTS: u32 = 0x4b0;
const COLLISION: u32 = 0x17d4;
const ANIMS: u32 = 0x17e3;
const LOADED_HEAD: u64 = 0x30478;
const LOADED_TAIL: u64 = 0x30498;
const REQUEST_HEAD: u64 = 0x304b8;
const REQUEST_TAIL: u64 = 0x304d8;

const VEHICLE_MODEL: u8 = 6;

extern "C" {
    /// game/porttest_fx.c: a port test that replaces one of these ports with a recorder. 0 outside the tests.
    fn porttest_faked(address: u32, c: *mut Cpu) -> i32;
}

#[inline]
unsafe fn streaming() -> u64 {
    r64(got(STREAMING))
}

#[inline]
fn record(s: u64, id: u32) -> u64 {
    s.wrapping_add((id as i32 as i64 as u64).wrapping_mul(0x20))
}

/// `CModelInfo::ms_modelInfoPtrs[id]`, null outside the table.
unsafe fn model_info(id: u32) -> u64 {
    if (id as i32) < 0 || ri32(got(NUM_MODELS)) <= id as i32 {
        return 0;
    }
    r64(r64(got(MODELS)).wrapping_add(8 * id as u64))
}

unsafe fn link_after(head: u64, node: u64) {
    let first = r64(head);
    w64(node, first);
    w64(node + 8, head);
    w64(head, node);
    w64(first + 8, node);
}

unsafe fn unlink(node: u64) {
    let (next, prev) = (r64(node), r64(node + 8));
    w64(next + 8, prev);
    w64(prev, next);
    w64(node, 0);
    w64(node + 8, 0);
}

unsafe fn request(c: *mut Cpu, id: u32, flags: u32) {
    call(c, REQUEST_MODEL, &[id as u64, flags as u64]);
}

unsafe fn remove(c: *mut Cpu, id: u32) {
    call(c, REMOVE_MODEL, &[id as u64]);
}

// RemoveModel(id)
effect!(G_4a981c, |c, a| {
    if porttest_faked(0x4a981c, c) != 0 {
        return;
    }
    let id = a.w(0);
    let mut s = streaming();
    let mut e = record(s, id);
    let state = r8(e + 0x18);
    if state == 0 || r8(e + 0x19) & 0x40 != 0 {
        return;
    }
    if state == 1 {
        if (id as i32) < TEX_LISTS as i32 {
            let info = model_info(id);
            call_ptr(c, r64(r64(info) + 0x18), &[info]);
        } else if id >> 2 <= 0x5f4 {
            call(c, REMOVE_TEX_LIST, &[id.wrapping_sub(TEX_LISTS) as u64, 0]);
        } else if id <= COLLISION + 14 {
            call(c, REMOVE_COL, &[id.wrapping_sub(COLLISION) as u64]);
        } else {
            let block = id.wrapping_sub(ANIMS) as u64;
            if call(c, ANIMS_USED, &[block]).0 & 1 != 0 {
                return;
            }
            call(c, REMOVE_ANIM_BLOCK, &[block]);
        }
        // give the memory back; a texture list that is not a chunk file counts 8 times as much
        let chunk_files = r8(got(CHUNK_FILES));
        s = streaming();
        e = record(s, id);
        let large = chunk_files == 0 && id.wrapping_sub(TEX_LISTS) < NUM_TEX_LISTS;
        let unit: u32 = if large { 0x4000 } else { 0x800 };
        w32(s, r32(s).wrapping_sub(r32(e + 0x20).wrapping_mul(unit)));
        s = streaming();
        e = record(s, id);
    }
    let state = r8(e + 0x18);
    if r64(e + 8) != 0 {
        if state == 2 {
            let requested = got(NUM_REQUESTED);
            w32(requested, r32(requested).wrapping_sub(1));
            let flags = r8(e + 0x19);
            if flags & 8 != 0 {
                w8(e + 0x19, flags & !8);
                let priority = got(NUM_PRIORITY);
                w32(priority, r32(priority).wrapping_sub(1));
                s = streaming();
                e = record(s, id);
            }
        }
        unlink(e + 8);
        s = streaming();
        e = record(s, id);
    } else if state == 3 {
        let channel = got(CHANNEL);
        for first in [channel, channel + 0x28] {
            if r32(first) == id {
                w32(first, u32::MAX);
            }
        }
    }
    w8(e + 0x18, 0);
});

// RequestModel(id, flags)
effect!(G_4aa318, |c, a| {
    if porttest_faked(0x4aa318, c) != 0 {
        return;
    }
    let id = a.w(0);
    let mut flags = a.w(1);
    if (id as i32) < TEX_LISTS as i32 {
        let ws = r64(got(WORLD_STREAM));
        if ws == 0 {
            // the world stream does not exist yet: the original creates it
            extern "C" {
                fn G_4aa318_orig(c: *mut Cpu);
            }
            G_4aa318_orig(c);
            return;
        }
        if r64(ws + 0x18) != 0 && call(c, PDYNAMIC, &[ws, id as u64, 0]).0 != 0 {
            return;
        }
    }
    let mut s = streaming();
    let mut e = record(s, id);
    let state = r8(e + 0x18);
    if state == 2 {
        if flags & 8 != 0 && r8(e + 0x19) & 8 == 0 {
            let priority = got(NUM_PRIORITY);
            w32(priority, r32(priority).wrapping_add(1));
            w8(e + 0x19, r8(e + 0x19) | 8);
            s = streaming();
            e = record(s, id);
        }
    } else if state != 0 {
        flags &= !8;
    }
    w8(e + 0x19, r8(e + 0x19) | flags as u8);
    s = streaming();
    e = record(s, id);
    let state = r8(e + 0x18);
    if state == 2 || state == 3 {
        return;
    }
    if state == 1 {
        // already loaded: to the front of the loaded list, unless it must stay off it
        if (id as i32) < TEX_LISTS as i32 && r8(e + 0x19) & 0x10 != 0 {
            let info = model_info(id);
            if matches!(r8(info + 0x28), 1 | 3 | 4) {
                w8(info + 0x55, 0xff);
            }
        }
        if r64(e + 8) == 0 {
            return;
        }
        unlink(e + 8);
        s = streaming();
        e = record(s, id);
        if r8(e + 0x19) & 0x83 == 0 {
            link_after(s + LOADED_HEAD, e + 8);
        }
        return;
    }
    if state == 0 {
        if (id as i32) < TEX_LISTS as i32 {
            let info = model_info(id);
            request(c, (ri16(info + 0x3e) as i32 as u32).wrapping_add(TEX_LISTS), flags);
            let anim = call_ptr(c, r64(r64(info) + 0x48), &[info]).0 as u32;
            if anim != u32::MAX {
                request(c, anim.wrapping_add(ANIMS), 4);
            }
        }
        s = streaming();
        e = record(s, id);
        let requested = got(NUM_REQUESTED);
        let count = r32(requested);
        link_after(s + REQUEST_HEAD, e + 8);
        w32(requested, count.wrapping_add(1));
        if flags & 8 != 0 {
            let priority = got(NUM_PRIORITY);
            w32(priority, r32(priority).wrapping_add(1));
        }
    }
    w8(record(streaming(), id) + 0x18, 2);
    w8(record(streaming(), id) + 0x19, flags as u8);
});

/// The three "not needed by ... any more" calls: clear `bit`; when nothing in `keep` holds the model, a loaded one
/// goes onto the loaded list (where it can be thrown out later) and any other is removed now.
unsafe fn release(c: *mut Cpu, id: u32, bit: u8, keep: u8) {
    let s = streaming();
    let e = record(s, id);
    w8(e + 0x19, r8(e + 0x19) & !bit);
    if id.wrapping_sub(TEX_LISTS) >= NUM_TEX_LISTS && r8(model_info(id) + 0x28) == VEHICLE_MODEL {
        return;
    }
    release_kept(c, id, keep);
}

unsafe fn release_kept(c: *mut Cpu, id: u32, keep: u8) {
    let s = streaming();
    let e = record(s, id);
    if r8(e + 0x19) & keep != 0 {
        return;
    }
    if r8(e + 0x18) != 1 {
        remove(c, id);
    } else if r64(e + 8) == 0 {
        link_after(s + LOADED_HEAD, e + 8);
    }
}

// SetModelIsDeletable(id)
effect!(G_4ad86c, |c, a| {
    if porttest_faked(0x4ad86c, c) != 0 {
        return;
    }
    release(c, a.w(0), 0x01, 0x82);
});

// SetMissionDoesntRequireModel(id)
effect!(G_4a6c10, |c, a| {
    release(c, a.w(0), 0x02, 0x81);
});

// SetAmbientMissionDoesntRequireModel(id)
effect!(G_4a6ccc, |c, a| {
    release(c, a.w(0), 0x80, 0x03);
});

// SetSpecialCharIsDeletable(n)
effect!(G_4b0164, |c, a| {
    release(c, a.w(0).wrapping_add(0x6d), 0x01, 0x82);
});

// SetMissionDoesntRequireSpecialChar(n)
effect!(G_4b022c, |c, a| {
    release(c, a.w(0).wrapping_add(0x6d), 0x02, 0x81);
});

// SetAmbientMissionDoesntRequireSpecialChar(n)
effect!(G_4b02f0, |c, a| {
    release(c, a.w(0).wrapping_add(0x6d), 0x80, 0x03);
});

// SetModelTexListIsDeletable(model id)
effect!(G_4ad92c, |c, a| {
    let list = ri16(model_info(a.w(0)) + 0x3e) as i32;
    let id = (list as u32).wrapping_add(TEX_LISTS);
    let s = streaming();
    let e = record(s, id);
    w8(e + 0x19, r8(e + 0x19) & !0x01);
    if list as u32 >= NUM_TEX_LISTS {
        // not a texture list after all: the model rules apply to whatever id that is
        let info = if (list as i16 as i32) < -(TEX_LISTS as i32) { 0 } else { model_info_unchecked_low(id) };
        if r8(info + 0x28) == VEHICLE_MODEL {
            return;
        }
    }
    release_kept(c, id, 0x82);
});

unsafe fn model_info_unchecked_low(id: u32) -> u64 {
    if ri32(got(NUM_MODELS)) <= id as i32 {
        return 0;
    }
    r64(r64(got(MODELS)).wrapping_add(8 * id as u64))
}

// RequestSpecialChar(n, name, flags)
effect!(G_4b0134, |c, a| {
    call(c, REQUEST_SPECIAL_MODEL, &[a.w(0).wrapping_add(0x6d) as u64, a.x[1], a.x[2]]);
});

// HasSpecialCharLoaded(n)
change!(G_4b013c, G_4b013c_orig, W0, |a| [], |c| {
    let e = record(streaming(), c.w(0).wrapping_add(0x6d));
    c.set_w(0, (r8(e + 0x18) == 1) as u32);
});

// IsObjectInCdImage(id)
change!(G_4aa858, G_4aa858_orig, W0, |a| [], |c| {
    let e = record(streaming(), c.w(0));
    c.set_w(0, (r32(e + 0x20) != 0) as u32);
});

// ResetLists(): both lists empty
change!(G_4b09c4, G_4b09c4_orig, None, |a| [(streaming() + LOADED_HEAD, 0x70)], |c| {
    let s = streaming();
    for (head, tail) in [(LOADED_HEAD, LOADED_TAIL), (REQUEST_HEAD, REQUEST_TAIL)] {
        w64(s + head, s + tail);
        w64(s + head + 8, 0);
        w64(s + tail, 0);
        w64(s + tail + 8, s + head);
    }
});

// MemoryCardSave(buffer, size): the flags of the first 300 models, 0xff for those not loaded
change!(G_4b03fc, G_4b03fc_orig, None, |a| [(a.x[0], 300), (a.x[1], 4)], |c| {
    let (buffer, size) = (c.x[0], c.x[1]);
    w32(size, 300);
    for id in 0..300u32 {
        let e = record(streaming(), id);
        w8(buffer + id as u64, if r8(e + 0x18) == 1 { r8(e + 0x19) } else { 0xff });
    }
});

// MemoryCardLoad(buffer, size)
change!(G_4b0450, G_4b0450_orig, None, |a| [(streaming(), 0x20 * 300)], |c| {
    let (buffer, size) = (c.x[0], c.w(1));
    for i in 0..size {
        let e = record(streaming(), i);
        if r8(e + 0x18) != 1 {
            continue;
        }
        let flags = r8(buffer.wrapping_add(i as i32 as i64 as u64));
        if flags != 0xff {
            w8(e + 0x19, flags);
        }
    }
});

unsafe fn flush_channels(c: *mut Cpu) {
    let channel = got(CHANNEL);
    for n in 0..2u64 {
        if r32(channel + 0x10 + 0x28 * n) == 1 {
            call(c, CD_STREAM_SYNC, &[n]);
            call(c, PROCESS_CHANNEL, &[n]);
        }
    }
}

// FlushChannels()
effect!(G_4af558, |c, a| {
    flush_channels(c);
});

// FlushRequestList(): drop every request, then finish what is being read
effect!(G_4a695c, |c, a| {
    if porttest_faked(0x4a695c, c) != 0 {
        return;
    }
    let mut s = streaming();
    let mut node = r64(s + REQUEST_HEAD);
    while node != s + REQUEST_TAIL {
        let next = r64(node);
        remove(c, (node.wrapping_sub(s).wrapping_sub(8) >> 5) as u32);
        s = streaming();
        node = next;
    }
    flush_channels(c);
});

// LoadRequestedModels()
effect!(G_4a97ac, |c, a| {
    if r8(got(DO_LOAD) + 0x3d) == 0 {
        return;
    }
    let channel = got(CHANNEL);
    if r32(channel + 0x10) == 1 {
        call(c, PROCESS_CHANNEL, &[0]);
    }
    if r32(got(CHANNEL_ERROR)) == u32::MAX && r32(channel + 0x10) == 0 {
        call(c, REQUEST_MODEL_STREAM, &[0]);
    }
});

// RemoveUnusedBigBuildings(level): everything of the other levels
effect!(G_4aa980, |c, a| {
    let level = a.w(0);
    for other in (1..=4u32).filter(|&l| l != level) {
        call(c, REMOVE_BIG_BUILDINGS, &[other as u64]);
    }
    call(c, REMOVE_ISLANDS, &[level as u64]);
});

// RemoveUnusedBuildings(level)
effect!(G_4aa9f8, |c, a| {
    let level = a.w(0);
    for other in (1..=4u32).filter(|&l| l != level) {
        call(c, REMOVE_BUILDINGS, &[other as u64]);
    }
});

// RemoveAllUnusedModels()
effect!(G_4a6d88, |c, a| {
    for _ in 0..20 {
        call(c, REMOVE_LOADED_VEHICLE, &[]);
    }
    for id in 300..TEX_LISTS {
        if r8(record(streaming(), id) + 0x18) != 1 || r16(model_info(id) + 0x3c) != 0 {
            continue;
        }
        remove(c, id);
        w8(record(streaming(), id) + 0x19, 0);
    }
});

// RemoveAllUnusedPeds()
effect!(G_4abd04, |c, a| {
    for id in 0..0x82u32 {
        if r8(record(streaming(), id) + 0x18) == 1 && ri16(model_info(id) + 0x3c) <= 0 {
            remove(c, id);
        }
    }
});

// LoadInitialVehicles()
effect!(G_4b03b4, |c, a| {
    w32(streaming() + 0x30458, 0);
    w32(got(LAST_VEHICLE_DELETED), 0);
    if r8(got(RESOURCE_MODELS)) == 0 {
        request(c, 0x9d, 1);
    }
});

// LoadInitialPeds()
effect!(G_4afcd8, |c, a| {
    request(c, 7, 1);
    request(c, 1, 1);
    if r8(got(RESOURCE_MODELS)) == 0 {
        request(c, 9, 1);
    }
});

// LoadInitialWeapons()
effect!(G_4afd20, |c, a| {
    if r8(got(RESOURCE_MODELS)) == 0 {
        for id in [0x106, 0x124, 0x111] {
            request(c, id, 1);
        }
    }
});
