//! CStreaming (libGame.so 2.4.379): requesting, removing and releasing models.
//!
//! `CStreaming::mspInst` points to one 0x20-byte record per streaming id: +0x8 next and +0x10 previous of the list
//! it is on, +0x18 u8 state (0 not loaded, 1 loaded, 2 requested, 3 being read), +0x19 u8 flags, +0x20 u32 size in
//! the CD image. The heads of the loaded and requested lists follow the records, at 0x30478.. and 0x304b8..; a list
//! node is the address of a record's +0x8. The same structure starts with the streaming memory in use (u32).
//! Ids below 0x1324 are models, the next 0x4b0 are texture lists, then 15 collision files, then animation blocks.

use crate::cpu::Cpu;
use crate::guest::{call, call_ptr, fma, fmax};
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
const TEX_LIST_REFS: u64 = 0x4bbd9c; // CTexListStore::GetNumRefs
const ANIM_BLOCK_REFS: u64 = 0x2ebda4; // CAnimManager::GetNumRefsToAnimBlock
const VEHICLE_SLOT: u64 = 0x4aec0c;
const ADD_VEHICLE: u64 = 0x3b4c64; // CCarCtrl::AddToLoadedVehicleArray(model, class, frequency)
const DROP_VEHICLE: u64 = 0x3b4ccc; // CCarCtrl::RemoveFromLoadedVehicleArray(model, class)
const FOR_ALL_ELEMENTS: u64 = 0x51c63c; // RslElementGroupForAllElements
const PUSH_MEM_ID: u64 = 0x51f240;
const POP_MEM_ID: u64 = 0x51f244;
const PRINT_REQUEST_LIST: u64 = 0x4b04ac;

const TEX_LIST_POOL: u64 = 0x7f99d8; // CTexListStore::ms_pTexListPool
const PED_GROUPS: u64 = 0x7fa8a8; // CPopulation::ms_pPedGroups: 16 model ids per group
const BUILDING_POOL: u64 = 0x7f9ee8;
const TREADABLE_POOL: u64 = 0x7f9ef0;
const DUMMY_POOL: u64 = 0x7f9830;
const OBJECT_POOL: u64 = 0x7f9a40;
const MAIN_HEAP: u64 = 0x7f9858; // gMainHeap
const UNREGISTER_INSTANCE: u64 = 0x7f9868;

// in the streaming structure, after the lists
const VEHICLE_SLOTS: u64 = 0x303f8; // 20 loaded vehicle models, -1 free
const ZONE_MODELS_LOADED: u64 = 0x30448; // one byte per ped group entry
const NUM_VEHICLES: u64 = 0x30458;
const NUM_ZONE_MODELS: u64 = 0x3045c;
const ZONE_GROUP: u64 = 0x30460;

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

const GET_NEXT_FILE: u64 = 0x4aedb0;
const CONVERT_BUFFER: u64 = 0x4ae100;
const CONVERT_MODEL_CHUNK: u64 = 0x4adbd8;
const ADD_TO_VEHICLES: u64 = 0x4ae9f8;
const CD_READ: u64 = 0x525288; // CdStreamRead(channel, buffer, sector, sectors): 0 when it started
const CD_STATUS: u64 = 0x52537c; // 0 done, 0xfa/0xff still busy, others errors
const CD_LAST_POSITION: u64 = 0x5253f0;
const HEAP_MALLOC: u64 = 0x2e12b8; // base::cMemoryManager (cSmallHeap)
const HEAP_FREE: u64 = 0x2e131c;
const STOP_PAD_SHAKING: u64 = 0x3452c4;
const STREAM_OPEN: u64 = 0x51acc4;
const STREAM_CLOSE: u64 = 0x51adac;
const CHUNK_HEADER: u64 = 0x381d6c; // base::cRelocatableChunk(data, type, 0, 0)
const LOAD_ELEMENT_FILE: u64 = 0x335d30;
const LOAD_ELEMENT_GROUP_FILE: u64 = 0x335dc8;
const ADD_TEX_REF: u64 = 0x4bbbd0;
const REMOVE_TEX_REF: u64 = 0x4bbd58;
const SET_CURRENT_TEX_LIST: u64 = 0x4bbb30;
const TEX_LIST_NAME: u64 = 0x4bb638;
const LOAD_TEX_LIST_STREAM: u64 = 0x4bb7e0;
const LOAD_TEX_LIST_CHUNK: u64 = 0x4bb908;
const ADD_ANIM_REF: u64 = 0x2ebd0c;
const REMOVE_ANIM_REF: u64 = 0x2ebd78;
const LOAD_ANIM_FILE: u64 = 0x2eae9c;
const LOAD_ANIM_BLOCK: u64 = 0x2ebef4;
const CREATE_ANIM_GROUPS: u64 = 0x2eabe8;
const LOAD_COL: u64 = 0x3a7d74;
const LOAD_COL_CHUNK: u64 = 0x3a7c90;
const COL_NAME: u64 = 0x3a7b50;
const NUM_TEX_LIST_REFS: u64 = 0x469fb0; // CBaseModelInfo
const ADD_TEX_LIST_REF: u64 = 0x469fb8;
const ELEMENT_CALLBACK: u64 = 0x4ade1c; // given to RslElementGroupForAllElements with the model id

const LAST_IMAGE_READ: u64 = 0x7fc5f0; // CStreaming::ms_lastImageRead
const SMALL_HEAP: u64 = 0x7f8fd8; // cSmallHeap::msInstance
const ANIM_MANAGER: u64 = 0x7f8fc0;
const CUTSCENE_PROCESSING: u64 = 0x7f9030; // CCutsceneMgr::ms_cutsceneProcessing
const MAKE_RESOURCES: u64 = 0x7f9040; // gMakeResources
const LOADING_ALL: u64 = 0x9bbfe0; // a static of LoadAllRequestedModels
const CHANNEL_READING: u64 = 0x232da8; // {state 1, retries...} stored over the channel's state
const CHANNEL_REREADING: u64 = 0x232980;

const IMAGE_START: u64 = 0x303e8; // first sector of each image, after the lists
const IMAGE_SIZE: u64 = 0x303f0;

const MAGIC_MODEL: u32 = 0x006d646c; // "mdl"
const MAGIC_TEX: u32 = 0x00746578; // "tex"
const MAGIC_ANIM: u32 = 0x616e696d; // "anim"
const MAGIC_COL: u32 = 0x636f6c32; // "col2"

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
    if porttest_faked(0x4a6d88, c) != 0 {
        return;
    }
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

// ---- what is still wanted --------------------------------------------------------------------------------------------

/// The model ids that are requested or being read, in the order the game looks at them.
unsafe fn waiting(mut f: impl FnMut(u32) -> bool) -> bool {
    let mut s = streaming();
    let mut node = r64(s + REQUEST_HEAD);
    while node != s + REQUEST_TAIL {
        let id = (node.wrapping_sub(s).wrapping_sub(8) >> 5) as u32;
        if id as i32 <= TEX_LISTS as i32 - 1 {
            if f(id) {
                return true;
            }
            s = streaming();
        }
        node = r64(node);
    }
    let channel = got(CHANNEL);
    for first in [channel, channel + 0x28] {
        let id = r32(first);
        if id != u32::MAX && id as i32 <= TEX_LISTS as i32 - 1 && f(id) {
            return true;
        }
    }
    false
}

/// A requested model uses animation block `block`.
unsafe fn anims_used(c: *mut Cpu, block: u32) -> bool {
    let block = block as i32 as i64 as u64;
    waiting(|id| {
        let info = model_info(id);
        call_ptr(c, r64(r64(info) + 0x48), &[info]).0 == block
    })
}

/// A requested model uses texture list `list`.
unsafe fn tex_list_used(list: u32) -> bool {
    waiting(|id| ri16(model_info(id) + 0x3e) as i32 == list as i32)
}

// AreAnimsUsedByRequestedModels(block)
effect!(G_4abb78, |c, a| {
    if porttest_faked(0x4abb78, c) != 0 {
        return;
    }
    let used = anims_used(c, a.w(0));
    (*c).set_w(0, used as u32);
});

// IsTexListUsedByRequestedModels(list)
change!(G_4abf18, G_4abf18_orig, W0, |a| [], |c| {
    let used = tex_list_used(c.w(0));
    c.set_w(0, used as u32);
});

// ---- throwing models out --------------------------------------------------------------------------------------------

/// The next position in the ring of 20 loaded vehicles.
fn next_slot(i: u32) -> u32 {
    if i.wrapping_add(1) == 20 {
        0
    } else {
        i.wrapping_add(1)
    }
}

unsafe fn vehicle_slot(s: u64, i: u32) -> u64 {
    s.wrapping_add(VEHICLE_SLOTS).wrapping_add((i as i32 as i64 * 4) as u64)
}

unsafe fn throwable(s: u64, id: u32) -> bool {
    r8(record(s, id) + 0x19) & 0x83 == 0
}

unsafe fn vehicle_class(info: u64) -> i32 {
    r8(info + 0x69) as i8 as i32
}

// RemoveLoadedVehicle(): the oldest vehicle model nothing needs; false when there is none
effect!(G_4abda8, |c, a| {
    if porttest_faked(0x4abda8, c) != 0 {
        return;
    }
    let last = got(LAST_VEHICLE_DELETED);
    let mut i = next_slot(r32(last));
    w32(last, i);
    let s = streaming();
    for _ in 0..20 {
        let id = r32(vehicle_slot(s, i));
        if id != u32::MAX
            && throwable(s, id)
            && ri16(model_info(id) + 0x3c) <= 0
            && r8(record(s, id) + 0x18) == 1
        {
            remove(c, id);
            let s = streaming();
            let count = r32(s + NUM_VEHICLES);
            w32(s + NUM_VEHICLES, count.wrapping_sub(1));
            w32(vehicle_slot(s, r32(last)), u32::MAX);
            let class = vehicle_class(model_info(id));
            if class != -1 {
                call(c, DROP_VEHICLE, &[id as u64, class as u32 as u64]);
            }
            (*c).set_w(0, 1);
            return;
        }
        i = next_slot(i);
        w32(last, i);
    }
    (*c).set_w(0, 0);
});

// RemoveLeastUsedModel(flags to keep)
effect!(G_4ac02c, |c, a| {
    let keep = a.w(0) as u8;
    let mut s = streaming();
    let mut node = r64(s + LOADED_TAIL + 8);
    while node != s + LOADED_HEAD {
        if r8(node + 0x11) & keep == 0 {
            let id = (node.wrapping_sub(s).wrapping_sub(8) >> 5) as u32;
            let unused = if id as i32 <= TEX_LISTS as i32 - 1 {
                ri16(model_info(id) + 0x3c) < 1
            } else if id >> 2 <= 0x5f4 {
                let list = id.wrapping_sub(TEX_LISTS);
                call(c, TEX_LIST_REFS, &[list as u64]).0 as i32 <= 0 && !tex_list_used(list)
            } else if id >= ANIMS {
                let block = id - ANIMS;
                call(c, ANIM_BLOCK_REFS, &[block as u64]).0 as i32 <= 0
                    && call(c, ANIMS_USED, &[block as u64]).0 & 1 == 0
            } else {
                false
            };
            if unused {
                remove(c, id);
                (*c).set_w(0, 1);
                return;
            }
        }
        s = streaming();
        node = r64(node + 8);
    }
    if ri32(s + NUM_VEHICLES) >= 5 {
        if call(c, REMOVE_LOADED_VEHICLE, &[]).0 & 1 != 0 {
            (*c).set_w(0, 1);
            return;
        }
        s = streaming();
    }
    // every loaded model, also those that are not on the list
    for id in (1..TEX_LISTS).rev() {
        let e = record(s, id);
        if r8(e + 0x18) == 1 && r8(e + 0x19) & keep == 0 && r16(model_info(id) + 0x3c) == 0 {
            remove(c, id);
            (*c).set_w(0, 1);
            return;
        }
    }
    (*c).set_w(0, 0);
});

// RemoveUnusedModelsInLoadedList()
effect!(G_4aaa70, |c, a| {
    for _ in 0..20 {
        call(c, REMOVE_LOADED_VEHICLE, &[]);
    }
    let mut s = streaming();
    let mut node = r64(s + LOADED_TAIL + 8);
    while node != s + LOADED_HEAD {
        let id = (node.wrapping_sub(s).wrapping_sub(8) >> 5) as u32;
        node = r64(node + 8);
        if id as i32 <= TEX_LISTS as i32 - 1 {
            if r16(model_info(id) + 0x3c) == 0 {
                remove(c, id);
                node = r64(streaming() + LOADED_TAIL + 8); // start again: more may have become unused
            }
        } else if id >> 2 <= 0x5f4 {
            let list = id.wrapping_sub(TEX_LISTS);
            if call(c, TEX_LIST_REFS, &[list as u64]).0 as u32 == 0 && !tex_list_used(list) {
                remove(c, id);
            }
        }
        s = streaming();
    }
});

// RemoveReferencedTexLists(all): unreferenced texture lists on the loaded list; returns 1 only when it stops after one
effect!(G_4ad6a0, |c, a| {
    let all = a.w(0) != 0;
    let mut s = streaming();
    let mut node = r64(s + LOADED_TAIL + 8);
    while node != s + LOADED_HEAD {
        let list = ((node.wrapping_sub(s).wrapping_sub(8) >> 5) as u32).wrapping_sub(TEX_LISTS);
        let next = r64(node + 8);
        if list < NUM_TEX_LISTS
            && r8(node + 0x11) & 0x20 == 0
            && call(c, TEX_LIST_REFS, &[list as u64]).0 as u32 == 0
            && !tex_list_used(list)
        {
            remove(c, list + TEX_LISTS);
            if !all {
                (*c).set_w(0, 1);
                return;
            }
        }
        s = streaming();
        node = next;
    }
    (*c).set_w(0, 0);
});

// RemoveNonReferencedTexLists(all): the same over the whole texture list pool
effect!(G_4ada1c, |c, a| {
    let all = a.w(0) != 0;
    for list in 1..NUM_TEX_LISTS {
        let pool = r64(got(TEX_LIST_POOL));
        if (r8(r64(pool + 8) + list as u64) as i8) < 0 {
            continue;
        }
        let entry = r64(pool).wrapping_add(0x20 * list as u64);
        if entry == 0 || r64(entry) == 0 {
            continue;
        }
        if call(c, TEX_LIST_REFS, &[list as u64]).0 as u32 != 0 || tex_list_used(list) {
            continue;
        }
        remove(c, list + TEX_LISTS);
        if !all {
            (*c).set_w(0, 1);
            return;
        }
    }
    (*c).set_w(0, 0);
});

// RemoveLoadedZoneModel(): one ped model of the current zone's group
effect!(G_4ad4a0, |c, a| {
    let s = streaming();
    let group = ri32(s + ZONE_GROUP);
    if group != -1 {
        let models = r64(got(PED_GROUPS)).wrapping_add((group as i64 * 0x40) as u64);
        for i in 0..16u64 {
            let id = r32(models + 4 * i);
            if id == u32::MAX
                || r8(s + ZONE_MODELS_LOADED + i) == 0
                || r8(record(s, id) + 0x18) != 1
                || !throwable(s, id)
                || r16(model_info(id) + 0x3c) != 0
            {
                continue;
            }
            remove(c, id);
            w8(streaming() + ZONE_MODELS_LOADED + i, 0);
            let s = streaming();
            w32(s + NUM_ZONE_MODELS, r32(s + NUM_ZONE_MODELS).wrapping_sub(1));
            (*c).set_w(0, 1);
            return;
        }
    }
    (*c).set_w(0, 0);
});

// ---- loaded vehicles -------------------------------------------------------------------------------------------------

unsafe fn free_vehicle_slot(s: u64) -> u32 {
    (0..20).find(|&i| r32(vehicle_slot(s, i)) == u32::MAX).unwrap_or(u32::MAX)
}

// GetAvailableVehicleSlot()
change!(G_4aec0c, G_4aec0c_orig, W0, |a| [], |c| {
    let slot = free_vehicle_slot(streaming());
    c.set_w(0, slot);
});

// AddToLoadedVehiclesList(model)
effect!(G_4ae9f8, |c, a| {
    let model = a.w(0);
    let s = streaming();
    let count = r32(s + NUM_VEHICLES);
    let last = got(LAST_VEHICLE_DELETED);
    let mut i = r32(last);
    let mut new_count = Some(count.wrapping_add(1));
    if count as i32 <= 11 {
        for _ in 0..20 {
            if r32(vehicle_slot(s, i)) == u32::MAX {
                break;
            }
            i = next_slot(i);
            w32(last, i);
        }
    } else {
        // full: replace one that nothing needs
        let mut found = false;
        for _ in 0..21 {
            let id = r32(vehicle_slot(s, i));
            if id != u32::MAX && throwable(s, id) && r16(model_info(id) + 0x3c) == 0 {
                remove(c, id);
                let class = vehicle_class(model_info(id));
                if class != -1 {
                    call(c, DROP_VEHICLE, &[id as u64, class as u32 as u64]);
                }
                new_count = None;
                found = true;
                break;
            }
            i = next_slot(i);
            w32(last, i);
        }
        if !found {
            let slot = call(c, VEHICLE_SLOT, &[]).0 as u32;
            if slot == u32::MAX {
                (*c).set_w(0, 0);
                return;
            }
            w32(last, slot);
        }
    }
    if let Some(n) = new_count {
        w32(s + NUM_VEHICLES, n);
    }
    w32(vehicle_slot(streaming(), r32(last)), model);
    w32(last, next_slot(r32(last)));
    let info = model_info(model);
    let class = vehicle_class(info);
    if class != -1 {
        let frequency = ri16(info + 0x6c) as i32 as u32;
        call(c, ADD_VEHICLE, &[model as u64, class as u32 as u64, frequency as u64]);
    }
    (*c).set_w(0, 1);
});

// ---- the rest --------------------------------------------------------------------------------------------------------

// RequestAllModels(): every building, treadable and dummy (slot 0 of each pool is left out)
effect!(G_4aba30, |c, a| {
    let pools = [BUILDING_POOL, TREADABLE_POOL, DUMMY_POOL].map(|slot| r64(got(slot)));
    for pool in pools {
        for i in (1..r32(pool + 0x10) as u64).rev() {
            if (r8(r64(pool + 8) + i) as i8) < 0 {
                continue;
            }
            let entity = r64(pool).wrapping_add(0x90 * i);
            if entity != 0 {
                request(c, ri16(entity + 0x7c) as i32 as u32, 0);
            }
        }
    }
});

// DeleteRslObjectsInSectorList(list)
effect!(G_4a7cbc, |c, a| {
    let mut node = r64(a.x[0]);
    while node != 0 {
        let entity = r64(node);
        node = r64(node + 0x10);
        if r64(entity + 0x58) & 0x4_8000_0000 == 0 {
            call_ptr(c, r64(r64(entity) + 0x40), &[entity]);
        }
    }
});

// UnregisterInstance(element group)
effect!(G_4b0c6c, |c, a| {
    let result = call(c, FOR_ALL_ELEMENTS, &[a.x[0], got(UNREGISTER_INSTANCE), 0]).0;
    (*c).x[0] = result;
});

// ImGonnaUseStreamingMemory()
effect!(G_4aebf0, |c, a| {
    call(c, PUSH_MEM_ID, &[got(MAIN_HEAP), 6]);
});

// IHaveUsedStreamingMemory()
effect!(G_4aec00, |c, a| {
    call(c, POP_MEM_ID, &[got(MAIN_HEAP)]);
});

// PrintStreamingBufferState()
effect!(G_4b04a8, |c, a| {
    call(c, PRINT_REQUEST_LIST, &[]);
});

// UpdateMemoryUsed, RequestBigBuildings (both), RequestIslands, _MoveMemory, RemoveModelsNotVisibleFromCullzone (and
// InSectorList), MakeSpaceFor, CheckLoadedVehicles, PrintStreamingBufferStateToConsole, UnregisterInstance,
// FixupAfterDefrag: empty in this build
macro_rules! empty {
    ($($name:ident $orig:ident),*) => { $( change!($name, $orig, None, |a| [], |c| {}); )* };
}
empty!(G_4a8050 G_4a8050_orig, G_4aa87c G_4aa87c_orig, G_4aa880 G_4aa880_orig, G_4aa950 G_4aa950_orig,
    G_4ad3ac G_4ad3ac_orig, G_4adbd0 G_4adbd0_orig, G_4adbd4 G_4adbd4_orig, G_4aebec G_4aebec_orig,
    G_4b03f8 G_4b03f8_orig, G_4b07c0 G_4b07c0_orig, G_4b0c54 G_4b0c54_orig, G_4b0c7c G_4b0c7c_orig);

// ---- reading from the disc -------------------------------------------------------------------------------------------

/// The first sector of the image that holds disc position `position`.
unsafe fn image_start(position: u32) -> u32 {
    let s = streaming();
    let last = got(LAST_IMAGE_READ);
    let current = r32(s + IMAGE_START + 4 * r32(last) as u64);
    if current < position && r32(s + IMAGE_SIZE).wrapping_add(current) >= position {
        return current;
    }
    let first = r32(s + IMAGE_START);
    let index: i32 = if first == u32::MAX {
        -1
    } else {
        let distance = if first >= position {
            first - position
        } else {
            position.wrapping_sub(first.wrapping_add(r32(s + IMAGE_SIZE)))
        };
        if distance == 0x7fff_ffff {
            -1
        } else {
            0
        }
    };
    w32(last, index as u32);
    r32(s.wrapping_add(IMAGE_START).wrapping_add((index as i64 * 4) as u64))
}

// GetCdImageOffset(position)
change!(G_4af05c, G_4af05c_orig, W0, |a| [(got(LAST_IMAGE_READ), 4)], |c| {
    let start = image_start(c.w(0));
    c.set_w(0, start);
});

unsafe fn state(s: u64, id: u32) -> u8 {
    r8(record(s, id) + 0x18)
}

/// Loaded or being read.
unsafe fn arriving(s: u64, id: u32) -> bool {
    state(s, id) & !2 == 1
}

// GetNextFileOnCd(position, priority requests only): the requested id to read next, -1 for none
effect!(G_4aedb0, |c, a| {
    let position = a.w(0);
    let mut priority_only = a.w(1);
    loop {
        let mut s = streaming();
        let mut next = r64(s + REQUEST_HEAD);
        let mut after = u32::MAX; // the closest one at or after `position`
        let mut after_sector = u32::MAX;
        let mut lowest = u32::MAX; // the one nearest the start of the disc
        let mut lowest_sector = u32::MAX;
        let mut more = next != s + REQUEST_TAIL;
        while more {
            let node = next;
            next = r64(node);
            'one: {
                if r32(got(NUM_PRIORITY)) != 0 && priority_only & 1 != 0 && r8(node + 0x11) & 8 == 0 {
                    break 'one;
                }
                let offset = node.wrapping_sub(s).wrapping_sub(8);
                let id = (offset >> 5) as u32;
                let signed_id = (offset >> 5) as i32 as i64 as u64;
                if id as i32 <= TEX_LISTS as i32 - 1 {
                    // a model waits for its texture list and animations: request those that are missing
                    let info = model_info(id);
                    let mut missing = (ri16(info + 0x3e) as i64 + TEX_LISTS as i64) as u32;
                    if arriving(s, missing) {
                        let anim = call_ptr(c, r64(r64(info) + 0x48), &[info]).0 as u32;
                        if anim == u32::MAX {
                            missing = u32::MAX;
                        } else {
                            missing = anim.wrapping_add(ANIMS);
                            s = streaming();
                            if arriving(s, missing) {
                                missing = u32::MAX;
                            }
                        }
                    }
                    if missing != u32::MAX {
                        let flags = r8(s.wrapping_add(signed_id.wrapping_mul(0x20)) + 0x19);
                        request(c, missing, flags as u32);
                        break 'one;
                    }
                    s = streaming();
                } else if id >= ANIMS {
                    // animation blocks wait while a cutscene plays or the player model is not there
                    if r8(got(CUTSCENE_PROCESSING)) != 0 || r8(s + 0xf8) != 1 {
                        break 'one;
                    }
                }
                let e = s.wrapping_add(signed_id.wrapping_mul(0x20));
                if r32(e + 0x20) != 0 {
                    let sector = r32(e + 0x1c);
                    if sector < lowest_sector {
                        lowest_sector = sector;
                        lowest = id;
                    }
                    if !(sector >= after_sector || sector < position) {
                        after_sector = sector;
                        after = id;
                    }
                } else {
                    // nothing to read: it counts as loaded
                    let requested = got(NUM_REQUESTED);
                    w32(requested, r32(requested).wrapping_sub(1));
                    let flags = r8(e + 0x19);
                    if flags & 8 != 0 {
                        w8(e + 0x19, flags & !8);
                        let priority = got(NUM_PRIORITY);
                        w32(priority, r32(priority).wrapping_sub(1));
                    }
                    unlink(node);
                    s = streaming();
                    w8(node + 0x10, 1);
                }
            }
            s = streaming();
            more = next != s + REQUEST_TAIL;
        }
        if after != u32::MAX {
            (*c).set_w(0, after);
            return;
        }
        let priority = got(NUM_PRIORITY);
        if lowest != u32::MAX || r32(priority) == 0 {
            (*c).set_w(0, lowest);
            return;
        }
        // only priority requests were looked at and none can be read: look at all of them
        priority_only = 0;
        w32(priority, 0);
    }
});

// RequestModelStream(channel): choose the next file and start reading it
effect!(G_4af0e8, |c, a| {
    if porttest_faked(0x4af0e8, c) != 0 {
        return;
    }
    let channel_index = a.w(0);
    let position = call(c, CD_LAST_POSITION, &[]).0 as u32;
    let start = image_start(position);
    let mut id = call(c, GET_NEXT_FILE, &[position.wrapping_sub(start) as u64, 1]).0 as u32;
    if id == u32::MAX {
        return;
    }
    let (mut sector, mut size) = (0u32, 0u32);
    // skip what nothing needs any more
    loop {
        let s = streaming();
        let needed = if r8(record(s, id) + 0x19) & 0x87 != 0 {
            true
        } else {
            let list = id.wrapping_sub(TEX_LISTS);
            if list < NUM_TEX_LISTS && !tex_list_used(list) {
                false
            } else if (id as i32) < ANIMS as i32 {
                true
            } else {
                call(c, ANIMS_USED, &[id.wrapping_sub(ANIMS) as u64]).0 & 1 != 0
            }
        };
        if needed {
            break;
        }
        remove(c, id);
        let e = record(streaming(), id);
        if r32(e + 0x20) != 0 {
            sector = r32(e + 0x1c);
            size = r32(e + 0x20);
        }
        id = call(c, GET_NEXT_FILE, &[size.wrapping_add(sector) as u64, 1]).0 as u32;
        if id == u32::MAX {
            return;
        }
    }
    let s = streaming();
    let e = record(s, id);
    if r32(e + 0x20) != 0 {
        sector = r32(e + 0x1c);
        size = r32(e + 0x20);
    }
    let channel = got(CHANNEL).wrapping_add((channel_index as i32 as i64 * 0x28) as u64);
    let go = r8(e + 0x18) == 2 && (r32(got(NUM_PRIORITY)) == 0 || r8(e + 0x19) & 8 != 0) && {
        if id as i32 <= TEX_LISTS as i32 - 1 {
            let info = model_info(id);
            let list = (ri16(info + 0x3e) as i64 + TEX_LISTS as i64) as u32;
            arriving(s, list) && {
                let anim = call_ptr(c, r64(r64(info) + 0x48), &[info]).0 as u32;
                anim == u32::MAX || arriving(streaming(), anim.wrapping_add(ANIMS))
            }
        } else if id < ANIMS {
            true
        } else {
            r8(got(CUTSCENE_PROCESSING)) == 0 && r8(s + 0xf8) == 1
        }
    };
    if go {
        w32(channel, id);
        let heap = got(SMALL_HEAP);
        call(c, HEAP_FREE, &[heap, r64(channel + 8)]);
        let buffer = call(c, HEAP_MALLOC, &[heap, size.wrapping_shl(11) as u64]).0;
        let e = record(streaming(), id);
        w64(channel + 8, buffer);
        w8(e + 0x18, 3);
        let (next, prev) = (r64(e + 8), r64(e + 0x10));
        w64(next + 8, prev);
        w64(prev, next);
        let requested = got(NUM_REQUESTED);
        let count = r32(requested);
        w64(e + 8, 0);
        w64(e + 0x10, 0);
        let e = record(streaming(), id);
        w32(requested, count.wrapping_sub(1));
        let flags = r8(e + 0x19);
        if flags & 8 != 0 {
            w8(e + 0x19, flags & !8);
            let priority = got(NUM_PRIORITY);
            w32(priority, r32(priority).wrapping_sub(1));
        }
    } else {
        size = 0;
        w32(channel, u32::MAX);
    }
    let from = sector.wrapping_add(start);
    call(c, CD_READ, &[channel_index as u64, r64(channel + 8), from as u64, size as u64]);
    w64(channel + 0x10, r64(crate::mem::G + CHANNEL_READING));
    w32(channel + 0x18, from);
    w32(channel + 0x1c, size);
    w32(channel + 0x20, 0);
});

// ProcessLoadingChannel(channel): use what has been read; true when the channel is not busy any more
effect!(G_4a9ad0, |c, a| {
    if porttest_faked(0x4a9ad0, c) != 0 {
        return;
    }
    let n = a.w(0);
    let status = call(c, CD_STATUS, &[n as u64]).0 as u32;
    let channel = got(CHANNEL).wrapping_add((n as i32 as i64 * 0x28) as u64);
    if status != 0 {
        if status != 0xfa && status != 0xff {
            w32(got(CHANNEL_ERROR), n);
            w32(channel + 0x10, 2);
            w32(channel + 0x24, status);
        }
        (*c).set_w(0, 0);
        return;
    }
    let id = r32(channel);
    w32(channel + 0x10, 0);
    if id != u32::MAX {
        // a vehicle that does not fit is thrown away again, unless something needs it and there is a slot
        let mut keep = true;
        if id as i32 <= TEX_LISTS as i32 - 1
            && r8(model_info(id) + 0x28) == VEHICLE_MODEL
            && ri32(streaming() + NUM_VEHICLES) >= 12
            && call(c, REMOVE_LOADED_VEHICLE, &[]).0 & 1 == 0
        {
            keep = !throwable(streaming(), id) && call(c, VEHICLE_SLOT, &[]).0 as u32 != u32::MAX;
        }
        if keep {
            if call(c, CONVERT_BUFFER, &[r64(channel + 8), id as u64]).0 & 1 == 0 {
                call(c, HEAP_FREE, &[got(SMALL_HEAP), r64(channel + 8)]);
            }
            w64(channel + 8, 0);
            w32(channel, u32::MAX);
        } else {
            let list = ri16(model_info(id) + 0x3e) as i32 as u32;
            remove(c, id);
            let flags = r8(record(streaming(), id) + 0x19);
            if flags & 0x83 != 0 {
                request(c, id, flags as u32);
            } else if call(c, TEX_LIST_REFS, &[list as u64]).0 as u32 == 0 {
                remove(c, list.wrapping_add(TEX_LISTS));
            }
        }
    }
    (*c).set_w(0, 1);
});

// LoadAllRequestedModels(priority requests only): read and convert everything requested, waiting for the disc
effect!(G_4aacc0, |c, a| {
    if porttest_faked(0x4aacc0, c) != 0 {
        return;
    }
    let busy = crate::mem::G + LOADING_ALL;
    if r8(busy) & 1 != 0 {
        (*c).set_w(0, 1);
        return;
    }
    let channel = got(CHANNEL);
    w8(busy, 1);
    for n in 0..2u64 {
        if r32(channel + 0x10 + 0x28 * n) == 1 {
            call(c, CD_STREAM_SYNC, &[n]);
            call(c, PROCESS_CHANNEL, &[n]);
        }
    }
    let position = call(c, CD_LAST_POSITION, &[]).0 as u32;
    let start = image_start(position);
    let priority_only = a.w(0) & 1;
    let s = streaming();
    let mut more = r64(s + REQUEST_TAIL + 8) != s + REQUEST_HEAD;
    while more {
        let id = call(c, GET_NEXT_FILE, &[0, priority_only as u64]).0 as u32;
        if id == u32::MAX {
            break;
        }
        let s = streaming();
        let e = record(s, id);
        let (next, prev) = (r64(e + 8), r64(e + 0x10));
        w64(next + 8, prev);
        let (next, prev) = (r64(e + 8), r64(e + 0x10));
        w64(prev, next);
        let requested = got(NUM_REQUESTED);
        let count = r32(requested);
        w64(e + 8, 0);
        w64(e + 0x10, 0);
        let e2 = record(streaming(), id);
        w32(channel, id);
        w32(requested, count.wrapping_sub(1));
        let flags = r8(e2 + 0x19);
        if flags & 8 != 0 {
            w8(e2 + 0x19, flags & !8);
            let priority = got(NUM_PRIORITY);
            w32(priority, r32(priority).wrapping_sub(1));
        }
        let size = r32(record(streaming(), id) + 0x20);
        if size == 0 {
            w8(e + 0x18, 1);
        } else {
            let sector = r32(record(streaming(), id) + 0x1c);
            let heap = got(SMALL_HEAP);
            call(c, HEAP_FREE, &[heap, r64(channel + 8)]);
            let mut buffer = call(c, HEAP_MALLOC, &[heap, size.wrapping_shl(11) as u64]).0;
            w64(channel + 8, buffer);
            let from = sector.wrapping_add(start) as u64;
            while call(c, CD_READ, &[0, buffer, from, size as u64]).0 as u32 != 0 {
                buffer = r64(channel + 8);
            }
            while call(c, CD_STREAM_SYNC, &[0]).0 as u32 != 0 {}
            w8(e + 0x18, 3);
            if call(c, CONVERT_BUFFER, &[r64(channel + 8), id as u64]).0 & 1 == 0 {
                call(c, HEAP_FREE, &[got(SMALL_HEAP), r64(channel + 8)]);
                if r8(got(MAKE_RESOURCES)) != 0 {
                    w64(channel + 8, 0);
                    w8(busy, 0);
                    (*c).set_w(0, 0);
                    return;
                }
            }
            w64(channel + 8, 0);
            if id as i32 <= TEX_LISTS as i32 - 1 {
                let info = model_info(id);
                if matches!(r8(info + 0x28), 1 | 3 | 4) {
                    w8(info + 0x55, 0xff);
                }
            }
        }
        let s = streaming();
        more = r64(s + REQUEST_TAIL + 8) != s + REQUEST_HEAD;
    }
    w32(channel + 0x38, 0);
    w32(channel + 0x28, u32::MAX);
    w8(busy, 0);
    (*c).set_w(0, 1);
});

// RetryLoadFile(channel): after a disc error
effect!(G_4a8318, |c, a| {
    let n = a.w(0);
    call(c, STOP_PAD_SHAKING, &[]);
    let channel = got(CHANNEL).wrapping_add((n as i32 as i64 * 0x28) as u64);
    match r32(channel + 0x10) {
        0 => {}
        1 => {
            if call(c, PROCESS_CHANNEL, &[n as u64]).0 & 1 != 0 {
                w32(got(CHANNEL_ERROR), u32::MAX);
            }
            return;
        }
        2 => {
            w32(channel + 0x20, r32(channel + 0x20).wrapping_add(1));
            let status = call(c, CD_STATUS, &[n as u64]).0 as u32;
            if status == 0xfa || status == 0xff && call(c, CD_STATUS, &[n as u64]).0 as u32 == 0xff {
                return;
            }
        }
        _ => return,
    }
    let (sector, size) = (r32(channel + 0x18), r32(channel + 0x1c));
    call(c, CD_READ, &[n as u64, r64(channel + 8), sector as u64, size as u64]);
    w64(channel + 0x10, r64(crate::mem::G + CHANNEL_REREADING));
});

// ---- turning a buffer into an object ---------------------------------------------------------------------------------

/// The sizes in a chunk header fit the file's size in the image.
unsafe fn chunk_fits(data: u64, id: u32, with_table: bool) -> bool {
    let limit = r32(record(streaming(), id) + 0x20).wrapping_shl(11);
    let table = r32(data + 0x10);
    r32(data + 8) <= limit
        && table <= limit
        && (!with_table || table.wrapping_add(r32(data + 0x14).wrapping_shl(2)) <= limit)
}

/// `base::cRelocatableChunk(data, magic)`: relocates the chunk and returns where its contents start.
unsafe fn open_chunk(c: *mut Cpu, data: u64, magic: u32) -> u64 {
    let mut header = [0u64; 4];
    call(c, CHUNK_HEADER, &[header.as_mut_ptr() as u64, data, magic as u64, 0, 0]);
    core::ptr::read_volatile(header.as_ptr().add(1))
}

unsafe fn virtual_call(c: *mut Cpu, object: u64, slot: u64, args: &[u64]) -> u64 {
    call_ptr(c, r64(r64(object) + slot), args).0
}

unsafe fn convert_model_chunk(c: *mut Cpu, data: u64, id: u32) -> bool {
    let info = model_info(id);
    if r32(data) != MAGIC_MODEL || !chunk_fits(data, id, true) {
        return false;
    }
    let contents = open_chunk(c, data, MAGIC_MODEL);
    virtual_call(c, info, 0x50, &[info, contents, data]);
    let object = virtual_call(c, info, 0x30, &[info]);
    let kind = r8(object);
    let object = virtual_call(c, info, 0x30, &[info]);
    if kind == 2 {
        call(c, FOR_ALL_ELEMENTS, &[object, crate::mem::G + ELEMENT_CALLBACK, id as i32 as i64 as u64]);
    } else if r8(object) == 1 {
        let element = virtual_call(c, info, 0x30, &[info]);
        if ri16(element + 0x50) == -1 {
            w16(element + 0x50, id as u16);
        }
    }
    virtual_call(c, info, 0x30, &[info]);
    call(c, NUM_TEX_LIST_REFS, &[info]);
    call(c, NUM_TEX_LIST_REFS, &[info]);
    call(c, ADD_TEX_LIST_REF, &[info]);
    if virtual_call(c, info, 0x48, &[info]) != u64::MAX {
        let anim = virtual_call(c, info, 0x48, &[info]);
        call(c, ADD_ANIM_REF, &[anim]);
    }
    // zero every pointer of the fix-up table that does not point into the chunk
    if r32(data + 0x14) != 0 {
        let table = data + r32(data + 0x10) as u64;
        let mut at = table;
        loop {
            let value = r32(at);
            let length = r32(data + 0xc);
            let inside = value >= 0x20 && value < length && {
                // the original compares the 32-bit word itself with the 64-bit limits
                let target = r32(data + value as u64) as u64;
                target >= data + 0x20 && target < data + length as u64
            };
            if !inside {
                w32(at, 0);
            }
            at += 4;
            if at == table + 4 * r32(data + 0x14) as u64 {
                break;
            }
        }
    }
    true
}

// ConvertModelBufferChunk(data, id)
effect!(G_4adbd8, |c, a| {
    if porttest_faked(0x4adbd8, c) != 0 {
        return;
    }
    let done = convert_model_chunk(c, a.x[0], a.w(1));
    (*c).set_w(0, done as u32);
});

// ConvertTextureBufferChunk(data, id, id is a streaming id)
effect!(G_4ade34, |c, a| {
    let (data, id, streaming_id) = (a.x[0], a.w(1), a.w(2) & 1 != 0);
    let mut done = !streaming_id || chunk_fits(data, id, true);
    done = done && r32(data) == MAGIC_TEX && r32(data + 0x10) <= r32(data + 8);
    if done {
        let contents = open_chunk(c, data, MAGIC_TEX);
        let list = if streaming_id { id.wrapping_sub(TEX_LISTS) } else { id };
        call(c, LOAD_TEX_LIST_CHUNK, &[list as u64, contents, data]);
    }
    (*c).set_w(0, done as u32);
});

// ConvertAnimBufferChunk(data, id)
effect!(G_4adf38, |c, a| {
    let (data, id) = (a.x[0], a.w(1));
    let done = r32(data) == MAGIC_ANIM && chunk_fits(data, id, true);
    if done {
        let contents = open_chunk(c, data, MAGIC_ANIM);
        call(c, LOAD_ANIM_BLOCK, &[id.wrapping_sub(ANIMS) as u64, contents, data]);
    }
    (*c).set_w(0, done as u32);
});

// ConvertCollisionBufferChunk(data, id)
effect!(G_4ae01c, |c, a| {
    let (data, id) = (a.x[0], a.w(1));
    let done = r32(data) == MAGIC_COL && chunk_fits(data, id, true);
    if done {
        let contents = open_chunk(c, data, MAGIC_COL);
        call(c, LOAD_COL_CHUNK, &[id.wrapping_sub(COLLISION) as u64, contents, data]);
    }
    (*c).set_w(0, done as u32);
});

/// What `RslStreamOpen` reads from memory.
#[repr(C)]
struct Memory {
    data: u64,
    length: u32,
}

/// Throw the file away and ask for it again.
unsafe fn again(c: *mut Cpu, id: u32) {
    remove(c, id);
    let flags = r8(record(streaming(), id) + 0x19);
    request(c, id, flags as u32);
}

unsafe fn chunk_files() -> bool {
    r8(got(CHUNK_FILES)) != 0
}

/// `ConvertBufferToObject` up to the point where the stream is closed: false when the file was not used.
unsafe fn convert(c: *mut Cpu, data: u64, id: u32, size: u32, stream: u64, desc: u64) -> bool {
    let close = |c: *mut Cpu| {
        call(c, STREAM_CLOSE, &[stream, desc]);
    };
    let close_open = |c: *mut Cpu| {
        if stream != 0 {
            close(c);
        }
    };
    let heap = got(MAIN_HEAP);
    let index = id.wrapping_sub(TEX_LISTS);
    if id as i32 <= TEX_LISTS as i32 - 1 {
        let info = model_info(id);
        let anim = virtual_call(c, info, 0x48, &[info]) as u32;
        let list = ri16(info + 0x3e) as i64 as u64;
        let pool = r64(got(TEX_LIST_POOL));
        let definition = || {
            if list != 0 && (r8(r64(pool + 8).wrapping_add(list)) as i8) >= 0 {
                r64(pool).wrapping_add(list.wrapping_mul(0x20))
            } else {
                0
            }
        };
        let ready = r64(definition()) != 0
            && (anim == u32::MAX || {
                let blocks = r64(r64(got(ANIM_MANAGER)) + 8);
                r8(blocks.wrapping_add((anim as i32 as i64 * 0x28) as u64) + 0x14) != 0
            });
        if !ready {
            // the texture list or the animations are not there yet
            if r64(definition()) == 0 {
                call(c, TEX_LIST_NAME, &[list]);
            }
            again(c, id);
            close(c);
            return false;
        }
        call(c, ADD_TEX_REF, &[list]);
        if anim != u32::MAX {
            call(c, ADD_ANIM_REF, &[anim as u64]);
        }
        call(c, PUSH_MEM_ID, &[heap, 7]);
        call(c, SET_CURRENT_TEX_LIST, &[ri16(info + 0x3e) as i64 as u64]);
        let simple = matches!(r8(info + 0x28), 1 | 3 | 4);
        let mut done = if chunk_files() {
            call(c, CONVERT_MODEL_CHUNK, &[data, id as u64]).0 as u32
        } else {
            let load = if simple { LOAD_ELEMENT_FILE } else { LOAD_ELEMENT_GROUP_FILE };
            call(c, load, &[stream, id as u64]).0 as u32
        };
        if !simple && done & 1 != 0 {
            done = if r8(info + 0x28) == VEHICLE_MODEL { call(c, ADD_TO_VEHICLES, &[id as u64]).0 as u32 } else { 1 };
        } else if !simple {
            done = 0;
        }
        call(c, POP_MEM_ID, &[heap]);
        call(c, REMOVE_TEX_REF, &[ri16(info + 0x3e) as i64 as u64]);
        if anim != u32::MAX {
            call(c, REMOVE_ANIM_REF, &[anim as u64]);
        }
        if done & 1 == 0 {
            again(c, id);
            close(c);
            return false;
        }
    } else if id >> 2 <= 0x5f4 {
        if r8(record(streaming(), id) + 0x19) & 0x87 == 0 && !tex_list_used(index) {
            remove(c, id);
            close_open(c);
            return false;
        }
        call(c, PUSH_MEM_ID, &[heap, 9]);
        let loaded = if chunk_files() {
            let fits = chunk_fits(data, id, true)
                && r32(data) == MAGIC_TEX
                && r32(data + 0x10) <= r32(data + 8);
            if fits {
                let contents = open_chunk(c, data, MAGIC_TEX);
                call(c, LOAD_TEX_LIST_CHUNK, &[index as u64, contents, data]);
            }
            call(c, POP_MEM_ID, &[heap]);
            fits
        } else {
            let done = call(c, LOAD_TEX_LIST_STREAM, &[index as u64, stream]).0;
            call(c, POP_MEM_ID, &[heap]);
            done & 1 != 0
        };
        if !loaded {
            call(c, TEX_LIST_NAME, &[index as u64]);
            again(c, id);
            close(c);
            return false;
        }
    } else if id <= ANIMS - 1 {
        let col = id.wrapping_sub(COLLISION);
        call(c, PUSH_MEM_ID, &[heap, 10]);
        let loaded = if chunk_files() {
            let fits = r32(data) == MAGIC_COL && chunk_fits(data, id, true);
            if fits {
                let contents = open_chunk(c, data, MAGIC_COL);
                call(c, LOAD_COL_CHUNK, &[col as u64, contents, data]);
            }
            call(c, POP_MEM_ID, &[heap]);
            fits
        } else {
            let done = call(c, LOAD_COL, &[col as u64, data, size as u64]).0;
            call(c, POP_MEM_ID, &[heap]);
            done & 1 != 0
        };
        if !loaded {
            call(c, COL_NAME, &[col as u64]);
            again(c, id);
            close(c);
            return false;
        }
    } else {
        let block = id.wrapping_sub(ANIMS) as u64;
        if r8(record(streaming(), id) + 0x19) & 0x87 == 0 && call(c, ANIMS_USED, &[block]).0 & 1 == 0 {
            remove(c, id);
            close(c);
            return false;
        }
        call(c, PUSH_MEM_ID, &[heap, 11]);
        if !chunk_files() {
            call(c, LOAD_ANIM_FILE, &[stream, 1, 0]);
        } else if r32(data) == MAGIC_ANIM && chunk_fits(data, id, true) {
            let contents = open_chunk(c, data, MAGIC_ANIM);
            call(c, LOAD_ANIM_BLOCK, &[block, contents, data]);
        }
        call(c, CREATE_ANIM_GROUPS, &[]);
        call(c, POP_MEM_ID, &[heap]);
    }
    true
}

// ConvertBufferToObject(data, id): false when the file was not used (the caller then frees the buffer)
effect!(G_4ae100, |c, a| {
    if porttest_faked(0x4ae100, c) != 0 {
        return;
    }
    let (data, id) = (a.x[0], a.w(1));
    let entry = record(streaming(), id);
    let size = r32(entry + 0x20).wrapping_shl(11);
    let memory = Memory { data, length: size };
    let desc = &memory as *const Memory as u64;
    let stream = if chunk_files() {
        w32(data + 4, id);
        0
    } else {
        call(c, STREAM_OPEN, &[3, 1, desc]).0
    };
    if !convert(c, data, id, size, stream, desc) {
        (*c).set_w(0, 0);
        return;
    }
    if stream != 0 {
        call(c, STREAM_CLOSE, &[stream, desc]);
    }
    // where the loaded model goes: on the loaded list unless something holds it
    let listed = if id as i32 <= TEX_LISTS as i32 - 1 {
        let info = model_info(id);
        let kind = r8(info + 0x28);
        if matches!(kind, 1 | 3 | 4) && r16(info + 0x56) & 0x10 == 0 {
            let flags = r8(record(streaming(), id) + 0x19);
            w8(info + 0x55, if flags & 0x10 != 0 { 0xff } else { 0 });
        }
        !matches!(kind, 6 | 7) && r8(entry + 0x19) & 0x83 == 0
    } else {
        (id >> 2 <= 0x5f4 || id >= ANIMS) && r8(entry + 0x19) & 1 == 0
    };
    if listed {
        link_after(streaming() + LOADED_HEAD, entry + 8);
    }
    w8(entry + 0x18, 1);
    let s = streaming();
    let large = !chunk_files() && id.wrapping_sub(TEX_LISTS) < NUM_TEX_LISTS;
    let bytes = r32(record(s, id) + 0x20).wrapping_shl(if large { 14 } else { 11 });
    w32(s, r32(s).wrapping_add(bytes));
    if !chunk_files() {
        call(c, HEAP_FREE, &[got(SMALL_HEAP), data]);
    }
    (*c).set_w(0, 1);
});

// ---- throwing out buildings and objects, and loading what is around a position ----

const SECTORS: u64 = 0x7f9838; // CWorld::ms_aSectors: 100 x 100 of 0x58 bytes, entity lists
const SCAN_CODE: u64 = 0x7f9e10; // CWorld::ms_nCurrentScanCode
const DISABLE_STREAMING: u64 = 0x7f9178; // CStreaming::ms_disableStreaming
const FLUSH_REQUESTS: u64 = 0x4a695c;
const DELETE_ALL_OBJECTS: u64 = 0x4a6a20;
const REMOVE_UNUSED_MODELS: u64 = 0x4a6d88;
const FIND_PLAYER_PED: u64 = 0x354150;
const IS_VISIBLE: u64 = 0x331bf0; // CEntity::IsVisible
const TIME_IN_RANGE: u64 = 0x32ea2c; // CClock::GetIsTimeInRange(on, off)
const LARGEST_LOD: u64 = 0x496d80; // CSimpleModelInfo::GetLargestLodDistance
const INSTANCE_SECTOR: u64 = 0x4aa76c;

const KEPT: u64 = 0x4_8000_0000; // entity flags (+0x58) of what the world never throws out
const BUILDING_SIZE: u64 = 0x90; // a pool slot of buildings, treadables and dummies
const OBJECT_SIZE: u64 = 0x270;

/// The used slots of an entity pool, from the last one down. Slot 0 is never visited.
unsafe fn each_slot(pool_slot: u64, size: u64, mut body: impl FnMut(u64)) {
    let pool = r64(got(pool_slot));
    let n = r32(pool + 0x10);
    if n < 2 {
        return;
    }
    for i in (1..n as i32).rev() {
        if (r8(r64(pool + 8).wrapping_add(i as i64 as u64)) as i8) < 0 {
            continue;
        }
        let entity = r64(pool).wrapping_add((i as i64 as u64).wrapping_mul(size));
        if entity != 0 {
            body(entity);
        }
    }
}

#[inline]
unsafe fn model_of(entity: u64) -> u32 {
    ri16(entity + 0x7c) as i32 as u32
}

/// The entity's virtual DeleteRwObject.
unsafe fn delete_object(c: *mut Cpu, entity: u64) {
    call_ptr(c, r64(r64(entity) + 0x40), &[entity]);
}

/// Delete the entity's object, and remove its model when nothing else refers to it.
unsafe fn throw_out(c: *mut Cpu, entity: u64) {
    let info = model_info(model_of(entity));
    delete_object(c, entity);
    if r16(info + 0x3c) == 0 {
        remove(c, model_of(entity));
    }
}

// RemoveBigBuildings(level)
effect!(G_4ab5e4, |c, a| {
    if porttest_faked(0x4ab5e4, c) != 0 {
        return;
    }
    let level = a.w(0);
    each_slot(BUILDING_POOL, BUILDING_SIZE, |e| {
        let flags = r64(e + 0x58);
        if flags & 0x80_0000 != 0 && r8(e + 0x7e) as u32 == level && flags & 0x4_0000_0000 == 0 {
            throw_out(c, e);
        }
    });
});

// RemoveBuildings(level)
effect!(G_4aafe4, |c, a| {
    if porttest_faked(0x4aafe4, c) != 0 {
        return;
    }
    let level = a.w(0);
    let ours = |e: u64| r8(e + 0x7e) as u32 == level && r8(e + 0x5c) & 4 == 0;
    for pool in [BUILDING_POOL, TREADABLE_POOL] {
        each_slot(pool, BUILDING_SIZE, |e| {
            if ours(e) {
                throw_out(c, e);
            }
        });
    }
    each_slot(OBJECT_POOL, OBJECT_SIZE, |e| {
        if ours(e) && r8(e + 0x1f4) == 1 {
            throw_out(c, e);
        }
    });
    each_slot(DUMMY_POOL, BUILDING_SIZE, |e| {
        if ours(e) {
            throw_out(c, e);
        }
    });
});

// RemoveBuildingsNotInArea(area): the objects only, their models stay
effect!(G_4ab328, |c, a| {
    let area = a.w(0);
    let elsewhere = |e: u64| {
        let own = r8(e + 0x7f) as u32;
        r64(e + 0x70) != 0 && own != 13 && own != area
    };
    for pool in [BUILDING_POOL, TREADABLE_POOL] {
        each_slot(pool, BUILDING_SIZE, |e| {
            if !elsewhere(e) {
                return;
            }
            let mut flags = r64(e + 0x58);
            if flags & 0x180_0000 == 0x80_0000 {
                return;
            }
            if flags & 0x80_0000 != 0 {
                request(c, model_of(e), 0);
                flags = r64(e + 0x58);
            }
            if flags & 0x4_0000_0000 == 0 {
                delete_object(c, e);
            }
        });
    }
    each_slot(OBJECT_POOL, OBJECT_SIZE, |e| {
        if elsewhere(e) && r8(e + 0x5c) & 4 == 0 && r8(e + 0x1f4) == 1 {
            delete_object(c, e);
        }
    });
    each_slot(DUMMY_POOL, BUILDING_SIZE, |e| {
        if elsewhere(e) && r8(e + 0x5c) & 4 == 0 {
            delete_object(c, e);
        }
    });
});

// RemoveIslandsNotUsed(level): the island models (five LODs and seas) that this level does not show
effect!(G_4ab6d8, |c, a| {
    if porttest_faked(0x4ab6d8, c) != 0 {
        return;
    }
    const IDS: u64 = 0x304f8; // five model ids, then the five buildings that use them
    const FOUND: u64 = 0x30510;
    let s = streaming();
    let mut first = r64(s + FOUND);
    if first == 0 {
        each_slot(BUILDING_POOL, BUILDING_SIZE, |e| {
            let id = ri16(e + 0x7c) as i32 as u32;
            if let Some(k) = (0..5).find(|&k| r32(s + IDS + 4 * k) == id) {
                w64(s + FOUND + 8 * k, e);
                if k == 0 {
                    first = e;
                }
            }
        });
    }
    let list: &[u64] = match a.w(0) {
        1 => &[0, 2, 4],
        2 => &[1, 2, 3],
        3 => &[3, 4, 1],
        _ => &[0, 1, 2, 3, 4],
    };
    for &k in list {
        let e = if k == 0 { first } else { r64(streaming() + FOUND + 8 * k) };
        if e != 0 && r8(e + 0x5c) & 4 == 0 {
            delete_object(c, e);
            remove(c, model_of(e));
        }
    }
});

/// Delete the objects of everything on one entity list that the world may throw out.
unsafe fn delete_list(c: *mut Cpu, mut node: u64) {
    while node != 0 {
        let entity = r64(node);
        node = r64(node + 0x10);
        if r64(entity + 0x58) & KEPT == 0 {
            delete_object(c, entity);
        }
    }
}

/// The building, treadable, object and dummy lists of one sector.
unsafe fn delete_sector(c: *mut Cpu, sector: u64) {
    for list in [0, 8, 0x18, 0x20, 0x48, 0x50] {
        delete_list(c, r64(r64(got(SECTORS)) + sector * 0x58 + list));
    }
}

// DeleteAllRslObjects()
effect!(G_4a6a20, |c, a| {
    if porttest_faked(0x4a6a20, c) != 0 {
        return;
    }
    for y in 0..100u64 {
        for x in 0..100u64 {
            delete_sector(c, x * 100 + y);
        }
    }
});

/// The sector coordinate of a world coordinate: 40 m squares, the origin at 50.
#[inline]
fn sector_of(v: f32) -> i32 {
    (v / 40.0 + 50.0) as i32
}

// DeleteRslObjectsAfterDeath(position): everything more than three sectors away
effect!(G_4a7df8, |c, a| {
    if porttest_faked(0x4a7df8, c) != 0 {
        return;
    }
    let (px, py) = (sector_of(rf32(a.x[0])), sector_of(rf32(a.x[0] + 4)));
    let near = |d: i32| (d as f32).abs() <= 3.0;
    for i in 0..100i32 {
        for j in 0..100i32 {
            if !near(px.wrapping_sub(i)) && !near(py.wrapping_sub(j)) {
                delete_sector(c, (j * 100 + i) as u64);
            }
        }
    }
});

// DeleteRslObjectsInOverlapSectorList(list, x, y): what stands two or more sectors away from (x, y)
effect!(G_4a7d10, |c, a| {
    let (x, y) = (a.w(1) as i32, a.w(2) as i32);
    let mut node = r64(a.x[0]);
    while node != 0 {
        let entity = r64(node);
        node = r64(node + 0x10);
        if r64(entity + 0x70) == 0 || r64(entity + 0x58) & KEPT != 0 {
            continue;
        }
        if sector_of(rf32(entity + 0x40)).wrapping_sub(x).wrapping_abs() >= 2 {
            delete_object(c, entity);
            return; // as the original does: far in x ends the walk, far in y does not
        }
        if sector_of(rf32(entity + 0x44)).wrapping_sub(y).wrapping_abs() >= 2 {
            delete_object(c, entity);
        }
    }
});

/// Is the model of this entity loaded?
unsafe fn loaded(entity: u64) -> bool {
    r64(record(streaming(), model_of(entity)) + 8) != 0
}

/// The two memory savers: throw out the objects of a list that `unwanted` picks. With `all` 0 the first model removed
/// ends the walk, and the result is 1.
unsafe fn save_memory(c: *mut Cpu, list: u64, all: u32, mut unwanted: impl FnMut(u64) -> bool) -> u64 {
    let mut node = r64(list);
    while node != 0 {
        let entity = r64(node);
        node = r64(node + 0x10);
        if r64(entity + 0x58) & KEPT != 0 || r64(entity + 0x70) == 0 || !unwanted(entity) {
            continue;
        }
        let id = model_of(entity);
        delete_object(c, entity);
        if r16(model_info(id) + 0x3c) == 0 {
            remove(c, id);
            if all == 0 {
                return 1;
            }
        }
    }
    0
}

// DeleteRslObjectsBehindCameraInSectorList(list, all)
effect!(G_4ad3b0, |c, a| {
    let result = save_memory(c, a.x[0], a.w(1), |e| loaded(e) && r64(call(c, FIND_PLAYER_PED, &[]).0 + 0x5f0) != e);
    (*c).x[0] = result;
});

// DeleteRslObjectsNotInFrustumInSectorList(list, all)
effect!(G_4ad5ac, |c, a| {
    let result = save_memory(c, a.x[0], a.w(1), |e| {
        (call(c, IS_VISIBLE, &[e]).0 & 1 == 0 || r8(e + 0x5d) & 8 != 0) && loaded(e)
    });
    (*c).x[0] = result;
});

/// Create the objects of a list's entities whose model the world stream does not draw itself.
unsafe fn instance_list(c: *mut Cpu, list: u64) {
    let mut node = r64(list);
    while node != 0 {
        let entity = r64(node);
        node = r64(node + 0x10);
        if r64(entity + 0x70) != 0 {
            continue;
        }
        let ws = r64(got(WORLD_STREAM));
        if r64(ws + 0x18) != 0 && call(c, PDYNAMIC, &[ws, model_of(entity) as u64, 0]).0 != 0 {
            continue;
        }
        call_ptr(c, r64(r64(entity) + 0x38), &[entity]);
    }
}

// InstanceLoadedModelsInSectorList(list)
effect!(G_4aa76c, |c, a| {
    if porttest_faked(0x4aa76c, c) != 0 {
        return;
    }
    if r64(got(WORLD_STREAM)) == 0 {
        // the world stream does not exist yet: the original creates it
        extern "C" {
            fn G_4aa76c_orig(c: *mut Cpu);
        }
        G_4aa76c_orig(c);
        return;
    }
    instance_list(c, a.x[0]);
});

// InstanceLoadedModels(position): the sectors up to 80 m around
effect!(G_4aa624, |c, a| {
    let (x, y) = (rf32(a.x[0]), rf32(a.x[0] + 4));
    let (x0, x1) = (sector_of(x + -80.0).max(0), sector_of(x + 80.0).min(99));
    let (y0, y1) = (sector_of(y + -80.0).max(0), sector_of(y + 80.0).min(99));
    if y0 > y1 {
        return;
    }
    for row in y0..=y1 {
        for column in x0..=x1 {
            let sector = (row as u32).min(99) as u64 * 100 + (column as u32).min(99) as u64;
            for list in [0x18, 0x48] {
                call(c, INSTANCE_SECTOR, &[r64(got(SECTORS)) + sector * 0x58 + list]);
            }
        }
    }
});

/// The next entity of a list that has not been seen in this scan and can be instanced, with its model info.
unsafe fn next_wanted(c: *mut Cpu, node: &mut u64) -> Option<(u64, u64)> {
    while *node != 0 {
        let entity = r64(*node);
        let scan = r16(got(SCAN_CODE));
        *node = r64(*node + 0x10);
        if r16(entity + 0x78) == scan {
            continue;
        }
        let flags = r64(entity + 0x58);
        w16(entity + 0x78, scan);
        if flags & 0x2010_8008_0000 != 0x8_0000 {
            continue;
        }
        let info = model_info(model_of(entity));
        // a model shown only at some hours
        if r8(info + 0x28) == 3 && call(c, TIME_IN_RANGE, &[r32(info + 0x60) as u64, r32(info + 0x64) as u64]).0 & 1 == 0 {
            continue;
        }
        return Some((entity, info));
    }
    None
}

// ProcessEntitiesInSectorList(list, flags): request every model
effect!(G_4aa0d8, |c, a| {
    let mut node = r64(a.x[0]);
    while let Some((entity, _)) = next_wanted(c, &mut node) {
        request(c, model_of(entity), a.w(1));
    }
});

// ProcessEntitiesInSectorList(list, flags, x, y, min x, min y, max x, max y): request the models that are in the
// rectangle and near enough to be seen
effect!(G_4aa1b0, |c, a| {
    let (x, y, min_x, min_y, max_x, max_y) = (a.s(0), a.s(1), a.s(2), a.s(3), a.s(4), a.s(5));
    let mut node = r64(a.x[0]);
    while let Some((entity, info)) = next_wanted(c, &mut node) {
        let distance = call(c, LARGEST_LOD, &[info]).1;
        let ex = rf32(entity + 0x40);
        if !(ex > min_x && ex < max_x) {
            continue;
        }
        let ey = rf32(entity + 0x44);
        if !(ey > min_y && ey < max_y) {
            continue;
        }
        let (dx, dy) = (x - ex, y - ey);
        if fma(dx, dx, dy * dy) < fmax(distance * distance, 6400.0) {
            request(c, model_of(entity), a.w(1));
        }
    }
});

// ReInit()
effect!(G_4a67a0, |c, a| {
    call(c, FLUSH_REQUESTS, &[]);
    call(c, DELETE_ALL_OBJECTS, &[]);
    for id in 0..TEX_LISTS {
        if model_info(id) == 0 {
            continue;
        }
        let flags = record(streaming(), id) + 0x19;
        w8(flags, r8(flags) & !2);
        // twice: drop the "needed by" bits 0x80 and 1, then 2 and 1 (already clear), and let go of what is left free
        for (pass, held) in [0x81u8, 3].into_iter().enumerate() {
            let ped = r8(model_info(id) + 0x28) == 6;
            if !ped {
                let s = streaming();
                let e = record(s, id);
                if r8(e + 0x19) & held == 0 {
                    if r8(e + 0x18) != 1 {
                        remove(c, id);
                    } else if r64(e + 8) == 0 {
                        link_after(s + LOADED_HEAD, e + 8);
                    }
                }
            }
            if pass == 0 {
                let flags = record(streaming(), id) + 0x19;
                w8(flags, r8(flags) & 0x7f);
            }
        }
    }
    call(c, REMOVE_UNUSED_MODELS, &[]);
    w8(got(DISABLE_STREAMING), 0);
});
