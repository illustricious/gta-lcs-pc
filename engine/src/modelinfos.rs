//! The model info classes (libGame.so 2.4.379): CBaseModelInfo, CElementGroupModelInfo, CSimpleModelInfo,
//! CTimeModelInfo, CMloModelInfo, CPedModelInfo, CWeaponModelInfo and CXtraCompsModelInfo. CVehicleModelInfo and the
//! CModelInfo tables (modelinfo.rs) are not here.
//!
//! CBaseModelInfo: +0 vtable, +0x18 name key, +0x20 name (without chunk files) or chunk data, +0x28 u8 type,
//! +0x29 u8 number of 2d effects, +0x2a u8 owns the collision model, +0x30 collision model, +0x38 i16 first effect,
//! +0x3c i16 references, +0x3e i16 texture list. CElementGroupModelInfo adds +0x40 the element group and +0x48 the
//! animation file name, later its block index. CSimpleModelInfo adds +0x40 the element array (3), +0x48 three LOD
//! distances, +0x54 u8 number of elements, +0x56 u16 flags, +0x58 the related model. CPedModelInfo: +0x60 the hit
//! collision model; CWeaponModelInfo: +0x58 the weapon type, +0x60 the animation file.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, call_ptr};
use crate::mem::*;
use crate::pathfind::push;

// GOT slots
const USE_CHUNK_FILES: u64 = 0x7f9000; // gUseChunkFiles
const NUM_MODELS: u64 = 0x7f8fa0; // CModelInfo::msNumModelInfos
const MODELS: u64 = 0x7f8fb0; // CModelInfo::ms_modelInfoPtrs
const IDE_DATA: u64 = 0x7f9980; // m_sTempIdeData: 800 entries of 0x1a bytes, +3 name, +0x18 i16 model
const CAMERA: u64 = 0x7f9190; // TheCamera
const SMALL_HEAP: u64 = 0x7f8fd8; // cSmallHeap::msInstance
const EFFECTS: u64 = 0x7fb4f8; // gp2dEffects
const TEMP_COL_MODELS: u64 = 0x7f9348; // gpTempColModels
const CUT_COL_MODEL: u64 = 0x7f91a8; // the first of five adjacent temporary collision models
/// The other temporary collision models that are not written out with their model info.
const SHARED_COL_MODELS: [u64; 10] =
    [0x7fae18, 0x7fae10, 0x7f9358, 0x7fae08, 0x7fae00, 0x7fadf8, 0x7fadf0, 0x7fade8, 0x7fade0, 0x7fadd8];
const BASE_VTABLE: u64 = 0x7fb8e8;
const PED_VTABLE: u64 = 0x7fbfd0;
const PED_IDS: u64 = 0x7fc1c8; // CPedModelInfo::m_pPedIds
const PED_RENDER_CB: u64 = 0x7fc1d0; // CVisibilityComponents::RenderPedCB
const COL_NODES: u64 = 0x7fc1d8; // CPedModelInfo::m_pColNodeInfos: 10 entries of 0x20 bytes
// function pointers
const SET_RENDERER_CB: u64 = 0x7fba08;
const FIND_NAME_CB: u64 = 0x7fba10;
const FIND_NAME_NO_ID_CB: u64 = 0x7fba18;
const FIND_ID_CB: u64 = 0x7fba20;
const FILL_NODES_CB: u64 = 0x7fba28;
/// Not a symbol: the callback that hands the animation hierarchy to every skinned element.
const SET_HIERARCHY_CB: u64 = 0x46bd64;

const OPERATOR_NEW: u64 = 0x2e1c9c;
const NEW_ARRAY: u64 = 0x2e1d20;
const DELETE: u64 = 0x2e1da4;
const DELETE_ARRAY: u64 = 0x2e1e24;
const HEAP_FREE: u64 = 0x2e131c;
const COL_CTOR: u64 = 0x3a68b8;
const COL_DTOR: u64 = 0x3a6964;
const COL_WRITE: u64 = 0x3a7254;
const SPHERE_SET: u64 = 0x3a74c4;
const BOX_SET: u64 = 0x3a647c;
const UPPERCASE_KEY: u64 = 0x383ca8;
const ALLOCATE: u64 = 0x2d2eb8;
const ADD_PATCH: u64 = 0x2d2ddc;
const WRITE_CLASS: u64 = 0x2d30f4;
const SAVE_GROUP: u64 = 0x383460;
const SAVE_ELEMENT: u64 = 0x38339c;
const LOAD_GROUP: u64 = 0x3838a0;
const LOAD_ELEMENT: u64 = 0x3837f8;
const REGISTER_POINTER: u64 = 0x4b0c50;
const UNREGISTER_POINTER: u64 = 0x4b0c58;
const REGISTER_GROUP: u64 = 0x4b0c88;
const UNREGISTER_GROUP: u64 = 0x4b0c98;
const REGISTER_GROUP_INSTANCE: u64 = 0x4b0c5c;
const REGISTER_ELEMENT_INSTANCE: u64 = 0x4b0c4c;
const REGISTER_ELEMENT: u64 = 0x4b0c80;
const UNREGISTER_ELEMENT: u64 = 0x4b0c84;
const TEXLIST_NUM_REFS: u64 = 0x4bbd9c;
const TEXLIST_ADD_REF: u64 = 0x4bbbd0;
const TEXLIST_ADD_REF_GU: u64 = 0x4bbc50;
const TEXLIST_REMOVE_REF: u64 = 0x4bbc9c;
const TEXLIST_REMOVE_REF_GU: u64 = 0x4bbcfc;
const ADD_ANIM_REF: u64 = 0x2ebd0c;
const REMOVE_ANIM_REF: u64 = 0x2ebd38;
const ANIM_BLOCK_INDEX: u64 = 0x2ea61c;
const ADD_TEX_REF: u64 = 0x469fb8;
const REMOVE_TEX_REF: u64 = 0x469fc8;
const BASE_WRITE: u64 = 0x46a060;
const GROUP_DELETE_OBJECT: u64 = 0x46bc28;
const GROUP_SET: u64 = 0x46bcc8;
const SET_NODE_IDS: u64 = 0x46c10c;
const GROUP_WRITE: u64 = 0x46c1d0;
const GROUP_WRITE_MODEL: u64 = 0x46c21c;
const GROUP_LOAD: u64 = 0x46c248;
const CREATE_HIT_COL: u64 = 0x48f404;
// RenderWare / librsl
const GROUP_DESTROY: u64 = 0x51c5b0;
const GROUP_DUPLICATE: u64 = 0x51c7d4;
const FOR_ALL_ELEMENTS: u64 = 0x51c63c;
const FOR_ALL_CHILDREN: u64 = 0x519bdc;
const ELEMENT_DUPLICATE: u64 = 0x51e22c;
const ELEMENT_DESTROY: u64 = 0x51eb54;
const ELEMENT_SET_NODE: u64 = 0x51e164;
const NODE_CREATE: u64 = 0x519c4c;
const NODE_DESTROY: u64 = 0x519f7c;
const NODE_NAME: u64 = 0x4bb1c4;
const IS_SKINNED: u64 = 0x4b92f8;
const ANIM_TREE: u64 = 0x4b945c;
const SKIN_ANIM_TREE: u64 = 0x4b93d8;
const ANIM_FOR_TREE: u64 = 0x4b936c;
const SET_CURRENT_ANIM: u64 = 0x51f20c;
const BONE_INDEX: u64 = 0x51ef9c;
const MATRIX_ARRAY: u64 = 0x51ef94;
const MATRIX_INVERT: u64 = 0x51bd40;
const MATRIX_TRANSFORM: u64 = 0x51baf0;
const TRANSFORM_POINTS: u64 = 0x515eac;
const SET_GROUP_MODEL_INFO: u64 = 0x4bdc68;
const SET_RENDER_CALLBACK: u64 = 0x4bd918;
const GET_NODE_TREE_ID: u64 = 0x4bdb80;
const SET_NODE_TREE_ID: u64 = 0x4bdb78;
const BONE_TAG: u64 = 0x2ebff4;

unsafe fn chunk_files() -> bool {
    r8(got(USE_CHUNK_FILES)) != 0
}
unsafe fn virtual_call(c: *mut Cpu, object: u64, offset: u64, args: &[u64]) -> u64 {
    call_ptr(c, r64(r64(object) + offset), args).0
}
/// The texture list of a model, sign extended like the original.
unsafe fn texlist(model: u64) -> u64 {
    ri16(model + 0x3e) as i64 as u64
}
/// ~CColModel and operator delete.
unsafe fn destroy_col(c: *mut Cpu, col: u64) {
    call(c, COL_DTOR, &[col]);
    call(c, DELETE, &[col]);
}

unsafe fn strlen(mut s: u64) -> u64 {
    let start = s;
    while r8(s) != 0 {
        s += 1;
    }
    s - start
}
unsafe fn strcpy(to: u64, from: u64) {
    for i in 0..=strlen(from) {
        w8(to + i, r8(from + i));
    }
}
unsafe fn same_text(mut a: u64, mut b: u64, ignore_case: bool) -> bool {
    loop {
        let (mut x, mut y) = (r8(a), r8(b));
        if ignore_case {
            (x, y) = (x.to_ascii_lowercase(), y.to_ascii_lowercase());
        }
        if x != y {
            return false;
        }
        if x == 0 {
            return true;
        }
        a += 1;
        b += 1;
    }
}

// ---- CBaseModelInfo -------------------------------------------------------------------------------------------------

// CBaseModelInfo(ModelInfoType)
effect!(G_469dd8, |c, a| {
    let this = a.x[0];
    w64(this + 0x20, 0);
    w8(this + 0x28, a.w(1) as u8);
    w16(this + 0x29, 0);
    w64(this + 0x30, 0);
    w64(this + 8, 0);
    w64(this + 0x10, 0);
    w64(this + 0x38, 0xffff_0000_ffff_ffff);
    w64(this, got(BASE_VTABLE).wrapping_add(0x10));
    w32(this + 0x18, 0);
    let name = call(c, NEW_ARRAY, &[0x18]).0;
    w64(this + 0x20, name);
    w8(name, 0);
    (*c).x[0] = name;
});
// Shutdown
effect!(G_469e44, |c, a| {
    let this = a.x[0];
    if !chunk_files() {
        let col = r64(this + 0x30);
        if col != 0 && r8(this + 0x2a) != 0 {
            destroy_col(c, col);
        }
    }
    w64(this + 0x30, 0);
    virtual_call(c, this, 0x18, &[this]);
    virtual_call(c, this, 0x58, &[this]);
    w8(this + 0x29, 0);
    w16(this + 0x38, 0xffff);
    w16(this + 0x3e, 0xffff);
});
// DeleteCollisionModel
effect!(G_469ec4, |c, a| {
    let this = a.x[0];
    if !chunk_files() {
        let col = r64(this + 0x30);
        if col != 0 && r8(this + 0x2a) != 0 {
            destroy_col(c, col);
        }
    }
    w64(this + 0x30, 0);
});
// Add2dEffect(C2dEffect *)
change!(G_469f24, G_469f24_orig, None, |a| [(a.x[0] + 0x28, 0x18)], |c| {
    let this = c.x[0];
    if ri16(this + 0x38) >= 0 {
        w8(this + 0x29, r8(this + 0x29).wrapping_add(1));
    } else {
        let first = r32(got(EFFECTS));
        w8(this + 0x29, 1);
        w16(this + 0x38, (c.w(1).wrapping_sub(first) >> 6) as u16);
    }
});
// ClearTexList
change!(G_469fa4, G_469fa4_orig, None, |a| [(a.x[0] + 0x3e, 2)], |c| { w16(c.x[0] + 0x3e, 0xffff) });
// GetNumTexListRefs, AddTexListRef, AddTexListRefGu, RemoveTexListRef, RemoveTexListRefGu
effect!(G_469fb0, |c, a| { (*c).x[0] = call(c, TEXLIST_NUM_REFS, &[texlist(a.x[0])]).0 });
effect!(G_469fb8, |c, a| { call(c, TEXLIST_ADD_REF, &[texlist(a.x[0])]) ; });
effect!(G_469fc0, |c, a| { call(c, TEXLIST_ADD_REF_GU, &[texlist(a.x[0])]) ; });
effect!(G_469fc8, |c, a| { call(c, TEXLIST_REMOVE_REF, &[texlist(a.x[0])]) ; });
effect!(G_469fd0, |c, a| { call(c, TEXLIST_REMOVE_REF_GU, &[texlist(a.x[0])]) ; });
// SetModelName(const char *)
effect!(G_46a010, |c, a| {
    let (this, name) = (a.x[0], a.x[1]);
    w32(this + 0x18, call(c, UPPERCASE_KEY, &[name]).0 as u32);
    if !chunk_files() {
        strcpy(r64(this + 0x20), name);
    }
});
// Write(cRelocatableChunkWriter &)
effect!(G_46a060, |c, a| {
    let (this, writer) = (a.x[0], a.x[1]);
    w64(this + 0x20, 0);
    virtual_call(c, this, 0x70, &[this, writer]);
    let col = r64(this + 0x30);
    if col != 0 {
        let mut shared = false;
        if r8(this + 0x2a) == 0 {
            let cut = got(CUT_COL_MODEL);
            let temp = r64(got(TEMP_COL_MODELS));
            shared = (0..5).any(|i| col == cut.wrapping_add(i * 0x80))
                || SHARED_COL_MODELS.iter().any(|&m| col == got(m))
                || (0..3).any(|i| col == temp.wrapping_add(i * 0x80));
        }
        if !shared {
            call(c, COL_WRITE, &[col, writer, 1]);
        }
        call(c, ADD_PATCH, &[writer, this + 0x30]);
    }
});
// WriteModel
change!(G_46a1dc, G_46a1dc_orig, X0, |a| [], |c| { c.x[0] = 0 });
// DeleteChunk
effect!(G_46a1e4, |c, a| {
    let chunk = a.x[0] + 0x20;
    if r64(chunk) != 0 {
        call(c, UNREGISTER_POINTER, &[chunk, 2]);
        call(c, HEAP_FREE, &[got(SMALL_HEAP), r64(chunk)]);
        w64(chunk, 0);
    }
});
// ~CBaseModelInfo
change!(G_46a228, G_46a228_orig, None, |a| [(a.x[0], 8)], |c| { w64(c.x[0], got(BASE_VTABLE).wrapping_add(0x10)) });
// SetAnimFile, ConvertAnimFileIndex, GetAnimFileIndex
change!(G_46a240, G_46a240_orig, None, |a| [], |c| {});
change!(G_46a244, G_46a244_orig, None, |a| [], |c| {});
change!(G_46a248, G_46a248_orig, X0, |a| [], |c| { c.x[0] = u64::MAX });

// ---- writing and deleting, the same for every class -----------------------------------------------------------------

/// RcWriteThis / RcWriteEmpty: reserve the object in the chunk and note its class.
unsafe fn write_object(c: *mut Cpu, this: u64, writer: u64, size: u64, class_info: u64) {
    call(c, ALLOCATE, &[writer, this, size, 8, 0, 1]);
    call(c, WRITE_CLASS, &[writer, this, got(class_info)]);
}
macro_rules! rc_write {
    ($($name:ident: $size:expr, $class:expr;)*) => {
        $(effect!($name, |c, a| { write_object(c, a.x[0], a.x[1], $size, $class) });)*
    };
}
rc_write! {
    G_46bb64: 0x50, 0x7fba00; G_46bbb0: 0x50, 0x7fba00; // element group
    G_486eb4: 0x60, 0x7fbf70; G_486f00: 0x60, 0x7fbf70; // MLO
    G_486fc8: 0x70, 0x7fbf88; G_487014: 0x70, 0x7fbf88; // time
    G_48f2e8: 0x70, 0x7fc1c0; G_48f334: 0x70, 0x7fc1c0; // ped
    G_496b98: 0x60, 0x7fc320; G_496be4: 0x60, 0x7fc320; // simple
    G_4b579c: 0x68, 0x7fc778; G_4b57e8: 0x68, 0x7fc778; // weapon
    G_4b7a78: 0x58, 0x7fc888; G_4b7ac4: 0x58, 0x7fc888; // extra components
}
// the deleting destructors that only free the object: element group, MLO, time, simple, weapon, extra components
effect!(G_46c29c, |c, a| { call(c, DELETE, &[a.x[0]]) ; });
effect!(G_486f50, |c, a| { call(c, DELETE, &[a.x[0]]) ; });
effect!(G_487060, |c, a| { call(c, DELETE, &[a.x[0]]) ; });
effect!(G_497694, |c, a| { call(c, DELETE, &[a.x[0]]) ; });
effect!(G_4b5908, |c, a| { call(c, DELETE, &[a.x[0]]) ; });
effect!(G_4b7b1c, |c, a| { call(c, DELETE, &[a.x[0]]) ; });
// CMloModelInfo::ConstructElementGroup
change!(G_486f4c, G_486f4c_orig, None, |a| [], |c| {});

// ---- CElementGroupModelInfo -----------------------------------------------------------------------------------------

// DeleteRslObject
effect!(G_46bc28, |c, a| {
    let this = a.x[0];
    let slot = this + 0x40;
    let group = r64(slot);
    if group == 0 {
        return;
    }
    if chunk_files() {
        call(c, UNREGISTER_GROUP, &[group]);
        call(c, UNREGISTER_POINTER, &[slot, 2]);
        virtual_call(c, this, 0x58, &[this]);
    } else {
        call(c, GROUP_DESTROY, &[group]);
    }
    w64(this + 0x40, 0);
    call(c, REMOVE_TEX_REF, &[this]);
    if virtual_call(c, this, 0x48, &[this]) != u64::MAX {
        let block = virtual_call(c, this, 0x48, &[this]);
        call(c, REMOVE_ANIM_REF, &[block]);
    }
});

/// Give every element of a skinned group the animation tree of the group, and reset the tree's flags.
unsafe fn skin(c: *mut Cpu, group: u64) -> u64 {
    let tree = call(c, ANIM_TREE, &[group]).0;
    call(c, FOR_ALL_ELEMENTS, &[group, G + SET_HIERARCHY_CB, tree]);
    tree
}

// SetElementGroup(RslElementGroup *)
effect!(G_46bcc8, |c, a| {
    let (this, group) = (a.x[0], a.x[1]);
    w64(this + 0x40, group);
    call(c, SET_GROUP_MODEL_INFO, &[group, this]);
    call(c, ADD_TEX_REF, &[this]);
    if virtual_call(c, this, 0x48, &[this]) != u64::MAX {
        let block = virtual_call(c, this, 0x48, &[this]);
        call(c, ADD_ANIM_REF, &[block]);
    }
    if call(c, IS_SKINNED, &[group]).0 & 1 != 0 {
        let tree = skin(c, group);
        w32(tree, 0x3000);
    }
    (*c).x[0] = 1;
});
// CreateInstance(RslMatrix *)
effect!(G_46bd7c, |c, a| {
    let (this, matrix) = (a.x[0], a.x[1]);
    let mut instance = 0;
    if r64(this + 0x40) != 0 {
        instance = virtual_call(c, this, 0x20, &[this]);
        let frame = r64(instance + 8);
        let copy: [u8; 0x40] = core::ptr::read_unaligned(matrix as *const [u8; 0x40]);
        core::ptr::write_unaligned((frame + 0x20) as *mut [u8; 0x40], copy);
        call(c, REGISTER_GROUP_INSTANCE, &[instance]);
    }
    (*c).x[0] = instance;
});
// CreateInstance()
effect!(G_46bdd4, |c, a| {
    let group = r64(a.x[0] + 0x40);
    let mut instance = 0;
    if group != 0 {
        instance = call(c, GROUP_DUPLICATE, &[group]).0;
        if call(c, IS_SKINNED, &[instance]).0 & 1 != 0 {
            let tree = skin(c, instance);
            let anim = call(c, ANIM_FOR_TREE, &[tree]).0;
            call(c, SET_CURRENT_ANIM, &[tree, anim]);
            w32(tree, 0x3000);
        }
    }
    (*c).x[0] = instance;
});

/// SetAnimFile(const char *): keep the file name in `field` until ConvertAnimFileIndex.
unsafe fn set_anim_file(c: *mut Cpu, field: u64, name: u64) {
    if !same_text(name, G + 0x1d6db3, true) {
        let copy = call(c, NEW_ARRAY, &[strlen(name) + 1]).0;
        w64(field, copy);
        strcpy(copy, name);
    }
}
/// ConvertAnimFileIndex: replace the file name in `field` by the index of its animation block.
unsafe fn convert_anim_file(c: *mut Cpu, field: u64) {
    let name = r64(field);
    if name == u64::MAX {
        return;
    }
    let index = call(c, ANIM_BLOCK_INDEX, &[name]).0;
    let old = r64(field);
    if old != 0 {
        call(c, DELETE_ARRAY, &[old]);
    }
    w64(field, index);
}
effect!(G_46be4c, |c, a| { set_anim_file(c, a.x[0] + 0x48, a.x[1]) });
effect!(G_46bea4, |c, a| { convert_anim_file(c, a.x[0] + 0x48) });
// SetElementRendererCB(RslElement *, void *)
effect!(G_46bee8, |c, a| {
    call(c, SET_RENDER_CALLBACK, &[a.x[0], a.x[1]]);
    (*c).x[0] = a.x[0];
});

// The node searches. `data` is { wanted (name pointer or id), RslNode *found }; returning 0 stops the walk.

/// Walk the children with the same callback; go on (return the node) while nothing is found.
unsafe fn search_children(c: *mut Cpu, node: u64, data: u64, callback: u64) -> u64 {
    call(c, FOR_ALL_CHILDREN, &[node, got(callback), data]);
    if r64(data + 8) == 0 { node } else { 0 }
}
unsafe fn name_matches(c: *mut Cpu, node: u64, data: u64) -> bool {
    let wanted = r64(data);
    let name = call(c, NODE_NAME, &[node]).0;
    same_text(wanted, name, true)
}
unsafe fn found(node: u64, data: u64) -> u64 {
    w64(data + 8, node);
    0
}

// FindFrameFromNameCB
effect!(G_46bf0c, |c, a| {
    let (node, data) = (a.x[0], a.x[1]);
    (*c).x[0] = if name_matches(c, node, data) { found(node, data) } else { search_children(c, node, data, FIND_NAME_CB) };
});
// FindFrameFromNameWithoutIdCB
effect!(G_46bf78, |c, a| {
    let (node, data) = (a.x[0], a.x[1]);
    (*c).x[0] = if call(c, GET_NODE_TREE_ID, &[node]).0 == 0 && name_matches(c, node, data) {
        found(node, data)
    } else {
        search_children(c, node, data, FIND_NAME_NO_ID_CB)
    };
});
// FindFrameFromIdCB
effect!(G_46bff0, |c, a| {
    let (node, data) = (a.x[0], a.x[1]);
    let wanted = ri32(data) as i64 as u64;
    (*c).x[0] = if call(c, GET_NODE_TREE_ID, &[node]).0 == wanted {
        found(node, data)
    } else {
        search_children(c, node, data, FIND_ID_CB)
    };
});
// FillNodeArrayCB(RslNode *, RslNode **)
effect!(G_46c054, |c, a| {
    let (node, array) = (a.x[0], a.x[1]);
    let id = call(c, GET_NODE_TREE_ID, &[node]).0;
    if id != 0 {
        w64(array.wrapping_add(id.wrapping_mul(8)), node);
    }
    call(c, FOR_ALL_CHILDREN, &[node, got(FILL_NODES_CB), array]);
    (*c).x[0] = node;
});
// GetNodeFromId(RslElementGroup *, int)
effect!(G_46c098, |c, a| {
    let (sp, old) = push(c, 0x20);
    let data = sp + 8;
    w32(data, a.w(1));
    w64(data + 8, 0);
    call(c, FOR_ALL_CHILDREN, &[r64(a.x[0] + 8), got(FIND_ID_CB), data]);
    (*c).x[31] = old;
    (*c).x[0] = r64(data + 8);
});
// SetNodeIds(RslObjectNameIdAssocation *): entries of 16 bytes { name, i32 id, u8 flags }, ended by a null name
effect!(G_46c10c, |c, a| {
    let (this, table) = (a.x[0], a.x[1]);
    let (sp, old) = push(c, 0x20);
    let data = sp + 8;
    let mut entry = table;
    while r64(entry) != 0 {
        if r8(entry + 0xc) & 1 == 0 {
            let group = r64(this + 0x40);
            w64(data, r64(entry));
            w64(data + 8, 0);
            call(c, FOR_ALL_CHILDREN, &[r64(group + 8), got(FIND_NAME_NO_ID_CB), data]);
            let node = r64(data + 8);
            if node != 0 {
                call(c, SET_NODE_TREE_ID, &[node, ri32(entry + 8) as i64 as u64]);
            }
        }
        entry += 16;
    }
    (*c).x[31] = old;
});
// Write(cRelocatableChunkWriter &)
effect!(G_46c1d0, |c, a| {
    let (this, writer) = (a.x[0], a.x[1]);
    call(c, BASE_WRITE, &[this, writer]);
    let slot = this + 0x40;
    if r64(slot) != 0 {
        call(c, ADD_PATCH, &[writer, slot]);
        call(c, SAVE_GROUP, &[r64(slot), writer]);
    }
});
// WriteModel(cRelocatableChunkWriter &)
effect!(G_46c21c, |c, a| {
    let (this, writer) = (a.x[0], a.x[1]);
    let mut group = r64(this + 0x40);
    if group != 0 {
        call(c, SAVE_GROUP, &[group, writer]);
        group = r64(this + 0x40);
    }
    (*c).x[0] = group;
});
// LoadModel(void *group, const void *name)
effect!(G_46c248, |c, a| {
    let (this, group, name) = (a.x[0], a.x[1], a.x[2]);
    let (chunk, slot) = (this + 0x20, this + 0x40);
    w64(chunk, name);
    w64(slot, group);
    call(c, LOAD_GROUP, &[group]);
    call(c, REGISTER_POINTER, &[chunk, 2, 1]);
    call(c, REGISTER_GROUP, &[r64(slot)]);
    call(c, REGISTER_POINTER, &[slot, 2, 1]);
});
// GetRslObject, GetAnimFileIndex
change!(G_46c2a0, G_46c2a0_orig, X0, |a| [], |c| { c.x[0] = r64(c.x[0] + 0x40) });
change!(G_46c2a8, G_46c2a8_orig, X0, |a| [], |c| { c.x[0] = r64(c.x[0] + 0x48) });

// ---- CSimpleModelInfo -----------------------------------------------------------------------------------------------

// GetRslObject
change!(G_487064, G_487064_orig, X0, |a| [], |c| {
    let elements = r64(c.x[0] + 0x40);
    c.x[0] = if elements != 0 { r64(elements) } else { 0 };
});
// SetElement(int, RslElement *)
effect!(G_496c30, |c, a| {
    let (this, index, element) = (a.x[0], a.w(1) as i32 as i64, a.x[2]);
    let mut elements = r64(this + 0x40);
    if elements == 0 {
        elements = call(c, NEW_ARRAY, &[0x18]).0;
        w64(this + 0x40, elements);
        w64(elements, 0);
        w64(elements + 8, 0);
        w64(elements + 0x10, 0);
    }
    w64(elements.wrapping_add((index as u64).wrapping_mul(8)), element);
    call(c, ADD_TEX_REF, &[this]);
    if virtual_call(c, this, 0x48, &[this]) != u64::MAX {
        let block = virtual_call(c, this, 0x48, &[this]);
        call(c, ADD_ANIM_REF, &[block]);
    }
    if r16(this + 0x56) & 0x200 != 0 {
        let geometry = r64(element + 0x28);
        w8(geometry + 2, r8(geometry + 2) & !0x20);
    }
});
// GetLodElement(int)
change!(G_496e08, G_496e08_orig, X0, |a| [], |c| {
    let (this, index) = (c.x[0], c.w(1) as i32);
    let elements = r64(this + 0x40);
    c.x[0] = if elements != 0 && (r8(this + 0x54) as i32) > index {
        r64(elements.wrapping_add((index as i64 as u64).wrapping_mul(8)))
    } else {
        0
    };
});
// SetLodDistances(float *)
change!(G_496e98, G_496e98_orig, None, |a| [(a.x[0] + 0x48, 12)], |c| {
    for k in [0u64, 4, 8] {
        w32(c.x[0] + 0x48 + k, r32(c.x[1] + k));
    }
});

/// A copy of the model's first element on a new node, placed by `matrix` if there is one.
unsafe fn create_element(c: *mut Cpu, this: u64, matrix: u64) -> u64 {
    let elements = r64(this + 0x40);
    if elements == 0 || r64(elements) == 0 {
        return 0;
    }
    let element = call(c, ELEMENT_DUPLICATE, &[r64(elements)]).0;
    let node = call(c, NODE_CREATE, &[]).0;
    if matrix != 0 {
        let copy: [u8; 0x40] = core::ptr::read_unaligned(matrix as *const [u8; 0x40]);
        core::ptr::write_unaligned((node + 0x20) as *mut [u8; 0x40], copy);
    }
    call(c, ELEMENT_SET_NODE, &[element, node]);
    call(c, REGISTER_ELEMENT_INSTANCE, &[element, 0]);
    element
}
// CreateInstance(RslMatrix *), CreateInstance()
effect!(G_496eb4, |c, a| { (*c).x[0] = create_element(c, a.x[0], a.x[1]) });
effect!(G_496f20, |c, a| { (*c).x[0] = create_element(c, a.x[0], 0) });

/// The related model of `this`: the other model in the IDE data of this load with the same name.
unsafe fn related_model(this: u64) -> Option<RelatedSearch> {
    let count = ri32(got(NUM_MODELS));
    let data = got(IDE_DATA);
    let models = r64(got(MODELS));
    let model_of = |entry: u64| {
        let id = ri16(entry + 0x18) as i32;
        if id >= 0 && count > id { r64(models + 8 * id as u64) } else { 0 }
    };
    // the name of this model: its own entry
    let mut own = None;
    for i in 0..800u64 {
        let entry = data + i * 0x1a;
        if ri16(entry + 0x18) == -1 {
            break;
        }
        if model_of(entry) == this {
            own = Some(entry + 3);
            break;
        }
    }
    for i in 0..800u64 {
        let entry = data + i * 0x1a;
        if ri16(entry + 0x18) == -1 {
            return Some(RelatedSearch::End);
        }
        let other = model_of(entry);
        if other == this || other == 0 {
            continue;
        }
        if let Some(name) = own {
            if same_text(name, entry + 3, false) {
                return Some(RelatedSearch::Found(other));
            }
        }
    }
    Some(RelatedSearch::End)
}
enum RelatedSearch {
    Found(u64),
    End,
}

// SetupBigBuilding
effect!(G_496f78, |c, a| {
    let this = a.x[0];
    let lod = rf32(this + 0x48);
    // ARM64 b.pl / b.ls: NaN is not negative and goes on
    if lod < 0.0 {
        w32(this + 0x48, lod.to_bits() ^ 0x8000_0000);
        return;
    }
    if lod <= 300.0 || r64(this + 0x58) != 0 {
        return;
    }
    let flags = r16(this + 0x56);
    w16(this + 0x56, flags | 0x10);
    let Some(RelatedSearch::Found(other)) = related_model(this) else {
        wf32(this + 0x50, 100.0);
        return;
    };
    w64(this + 0x58, other);
    let other_flags = r16(other + 0x56) as u32;
    let kind = other_flags & 3;
    let index = if kind == 0 || other_flags & 8 != 0 {
        (r8(other + 0x54) as u64).wrapping_sub(1)
    } else {
        (kind - 1) as u64
    };
    let scale = rf32(got(CAMERA) + 0xf0);
    let distance = rf32(other.wrapping_add(index.wrapping_mul(4)).wrapping_add(0x48));
    wf32(this + 0x50, distance * scale / scale);
    if flags & 0x40 != 0 {
        w16(this + 0x56, (flags | 0x10) & !0x40);
    }
});
// FindRelatedModel
effect!(G_497114, |c, a| {
    if let Some(RelatedSearch::Found(other)) = related_model(a.x[0]) {
        w64(a.x[0] + 0x58, other);
    }
});
// CTimeModelInfo::FindOtherTimeModel(const char *): "x_nt" and "x_dy" are the night and day halves of a pair
effect!(G_497214, |c, a| {
    let (this, name) = (a.x[0], a.x[1]);
    let (sp, old) = push(c, 0x20);
    strcpy(sp, name);
    let find = |suffix: &[u8; 3]| (0..strlen(sp).saturating_sub(2)).map(|i| sp + i).find(|&p| (0..3).all(|k| r8(p + k) == suffix[k as usize]));
    let swapped = match (find(b"_nt"), find(b"_dy")) {
        (Some(at), _) => Some((at, b"_dy\0")),
        (None, Some(at)) => Some((at, b"_nt\0")),
        _ => None,
    };
    let mut result = 0;
    if let Some((at, suffix)) = swapped {
        for (k, &byte) in suffix.iter().enumerate() {
            w8(at + k as u64, byte);
        }
        let key = call(c, UPPERCASE_KEY, &[sp]).0 as u32;
        let count = ri32(got(NUM_MODELS)) as i64;
        let models = r64(got(MODELS));
        for i in 0..0x1324i64 {
            if i >= count {
                continue;
            }
            let model = r64(models + 8 * i as u64);
            if model != 0 && r8(model + 0x28) == 3 && r32(model + 0x18) == key {
                w32(this + 0x68, i as u32);
                result = model;
                break;
            }
        }
    }
    (*c).x[31] = old;
    (*c).x[0] = result;
});
// Write(cRelocatableChunkWriter &)
effect!(G_497314, |c, a| {
    let (this, writer) = (a.x[0], a.x[1]);
    call(c, BASE_WRITE, &[this, writer]);
    let slot = this + 0x40;
    if virtual_call(c, this, 0x68, &[this, writer]) != 0 {
        call(c, ADD_PATCH, &[writer, slot]);
    } else {
        w64(slot, 0);
    }
    if r16(this + 0x56) & 0x10 != 0 {
        call(c, ADD_PATCH, &[writer, this + 0x58]);
    }
});
// WriteModel(cRelocatableChunkWriter &): close the gaps in the element array, then write it
effect!(G_497394, |c, a| {
    let (this, writer) = (a.x[0], a.x[1]);
    let elements = r64(this + 0x40);
    if elements == 0 || r64(elements) == 0 {
        (*c).x[0] = 0;
        return;
    }
    let mut old = r8(this + 0x54) as u32;
    let mut kept = 0u32;
    if old != 0 {
        let mut element = r64(elements);
        let mut i = 1u32;
        loop {
            if element != 0 {
                w64(elements + 8 * kept as u64, element);
                old = r8(this + 0x54) as u32;
                kept += 1;
            }
            if i >= (old & 0xff) {
                break;
            }
            element = r64(r64(this + 0x40) + 8 * i as u64);
            i += 1;
        }
    }
    let flags = r16(this + 0x56) as u32;
    let kind = flags & 3;
    if kind != 0 {
        let kind = kind.wrapping_add(kept.wrapping_sub(old));
        let value = kind | (flags & 0xfffc);
        w16(this + 0x56, value as u16);
        if kept <= (kind & 3) {
            w16(this + 0x56, (value & 0xfffc) as u16);
        }
    }
    let array = r64(this + 0x40);
    w8(this + 0x54, kept as u8);
    call(c, ALLOCATE, &[writer, array, ((kept & 0xff) << 3) as u64, 8, 0, 1]);
    let mut i = 0u64;
    while i < r8(this + 0x54) as u64 {
        call(c, ADD_PATCH, &[writer, r64(this + 0x40) + i * 8]);
        call(c, SAVE_ELEMENT, &[r64(r64(this + 0x40) + i * 8), writer]);
        i += 1;
    }
    (*c).x[0] = r64(this + 0x40);
});
// LoadModel(void *elements, const void *name)
effect!(G_4974b8, |c, a| {
    let (this, elements, name) = (a.x[0], a.x[1], a.x[2]);
    let (chunk, slot) = (this + 0x20, this + 0x40);
    w64(chunk, name);
    w64(slot, elements);
    call(c, REGISTER_POINTER, &[chunk, 2, 1]);
    call(c, REGISTER_POINTER, &[slot, 2, 1]);
    if r8(this + 0x54) != 0 {
        let mut i = 0u64;
        loop {
            call(c, LOAD_ELEMENT, &[r64(r64(slot) + i * 8)]);
            call(c, REGISTER_ELEMENT, &[r64(r64(slot) + i * 8), 0]);
            i += 1;
            if i >= r8(this + 0x54) as u64 {
                break;
            }
        }
    }
});
// DeleteRslObject
effect!(G_497548, |c, a| {
    let this = a.x[0];
    let slot = this + 0x40;
    let elements = r64(slot);
    if elements == 0 {
        return;
    }
    let remove_anim_ref = |c: *mut Cpu| {
        if virtual_call(c, this, 0x48, &[this]) != u64::MAX {
            let block = virtual_call(c, this, 0x48, &[this]);
            call(c, REMOVE_ANIM_REF, &[block]);
        }
    };
    if chunk_files() {
        if r64(this + 0x20) == 0 {
            return;
        }
        call(c, UNREGISTER_POINTER, &[slot, 2]);
        let mut i = 0u64;
        while i < r8(this + 0x54) as u64 {
            call(c, UNREGISTER_ELEMENT, &[r64(r64(this + 0x40) + i * 8), 0]);
            i += 1;
        }
        virtual_call(c, this, 0x58, &[this]);
        call(c, REMOVE_TEX_REF, &[this]);
        remove_anim_ref(c);
    } else if r8(this + 0x54) != 0 {
        let mut i = 0u64;
        let mut element = r64(elements);
        loop {
            if element != 0 {
                let node = r64(element + 8);
                call(c, ELEMENT_DESTROY, &[element]);
                call(c, NODE_DESTROY, &[node]);
                w64(r64(this + 0x40) + i * 8, 0);
                call(c, REMOVE_TEX_REF, &[this]);
                remove_anim_ref(c);
            }
            i += 1;
            if i >= r8(this + 0x54) as u64 {
                break;
            }
            element = r64(r64(slot) + i * 8);
        }
    }
    w64(slot, 0);
});

// ---- CPedModelInfo --------------------------------------------------------------------------------------------------

/// The destructor body: the hit collision model, then the base class vtable.
unsafe fn destroy_ped(c: *mut Cpu, this: u64) {
    w64(this, got(PED_VTABLE).wrapping_add(0x10));
    let col = r64(this + 0x60);
    if col != 0 {
        destroy_col(c, col);
    }
}
// ~CPedModelInfo, deleting destructor
effect!(G_48f294, |c, a| {
    destroy_ped(c, a.x[0]);
    w64(a.x[0], got(BASE_VTABLE).wrapping_add(0x10));
});
effect!(G_48fb80, |c, a| {
    destroy_ped(c, a.x[0]);
    call(c, DELETE, &[a.x[0]]);
});
// SetElementGroup(RslElementGroup *): only skinned groups
effect!(G_48f380, |c, a| {
    let (this, group) = (a.x[0], a.x[1]);
    let mut result = 0;
    if call(c, IS_SKINNED, &[group]).0 & 1 != 0 {
        call(c, GROUP_SET, &[this, group]);
        call(c, SET_NODE_IDS, &[this, got(PED_IDS)]);
        if r64(this + 0x60) == 0 {
            call(c, CREATE_HIT_COL, &[this, group]);
        }
        let walked = call(c, FOR_ALL_ELEMENTS, &[r64(this + 0x40), got(SET_RENDERER_CB), got(PED_RENDER_CB)]).0;
        result = (walked != 0) as u64;
    }
    (*c).x[0] = result;
});
/// (0, 0, 0, 1), the centre of an untransformed bone sphere.
unsafe fn origin(at: u64) {
    w64(at, 0);
    w64(at + 8, 0x3f80_0000_0000_0000);
}
// CreateHitColModelSkinned(RslElementGroup *): a collision model of ten spheres, one per node of the table
effect!(G_48f404, |c, a| {
    let (this, group) = (a.x[0], a.x[1]);
    call(c, SKIN_ANIM_TREE, &[group]);
    let col = call(c, OPERATOR_NEW, &[0x80]).0;
    call(c, COL_CTOR, &[col]);
    let spheres = call(c, NEW_ARRAY, &[0x140]).0;
    let nodes = got(COL_NODES);
    for i in 0..10u64 {
        let (sphere, node) = (spheres + i * 0x20, nodes + i * 0x20);
        w64(sphere, 0);
        w32(sphere + 8, 0);
        w32(sphere + 0xc, r32(node + 0x18));
        w8(sphere + 0x10, 0x11);
        w8(sphere + 0x11, r8(node + 0xc));
    }
    w64(col + 0x40, spheres);
    w16(col + 0x30, 10);
    let (sp, old) = push(c, 0x40);
    let (high, low) = (sp, sp + 0x10);
    origin(low);
    call_f(c, SPHERE_SET, &[col, low], &[2.0]);
    for (at, z) in [(high, 1.2f32), (low, -1.2)] {
        let xy = if z > 0.0 { 0.5 } else { -0.5 };
        for (k, v) in [xy, xy, z, 1.0].into_iter().enumerate() {
            wf32(at + 4 * k as u64, v);
        }
    }
    call(c, BOX_SET, &[col + 0x10, low, high]);
    w8(col + 0x38, 0);
    w64(this + 0x60, col);
    (*c).x[31] = old;
    (*c).x[0] = 1;
});

/// Move sphere `i` of the hit model to its node: the transformed point plus the node's offset (x and z only).
unsafe fn place_sphere(this: u64, i: u64, point: u64) {
    let node = got(COL_NODES) + i * 0x20;
    let col = r64(this + 0x60);
    let x = rf32(point) + rf32(node + 0x10);
    let y = rf32(point + 4) + 0.0;
    let z = rf32(node + 0x14) + rf32(point + 8);
    let sphere = r64(col + 0x40) + i * 0x20;
    wf32(sphere, x);
    wf32(sphere + 4, y);
    wf32(sphere + 8, z);
}
/// The bone matrix of node `i` in the animation tree.
unsafe fn bone_matrix(c: *mut Cpu, tree: u64, i: u64) -> u64 {
    let id = r32(got(COL_NODES) + i * 0x20 + 8);
    let tag = call(c, BONE_TAG, &[id as u64]).0;
    let index = call(c, BONE_INDEX, &[tree, tag]).0 as i32;
    let matrices = call(c, MATRIX_ARRAY, &[tree]).0;
    matrices.wrapping_add((index as i64 as u64) << 6)
}
// AnimatePedColModelSkinned(RslElementGroup *): the spheres relative to the group
effect!(G_48f7b0, |c, a| {
    let (this, group) = (a.x[0], a.x[1]);
    if r64(this + 0x60) == 0 {
        call(c, CREATE_HIT_COL, &[this, group]);
    } else {
        let tree = call(c, SKIN_ANIM_TREE, &[group]).0;
        let (sp, old) = push(c, 0xc0);
        let (point, matrix, inverse) = (sp, sp + 0x10, sp + 0x50);
        call(c, MATRIX_INVERT, &[inverse, r64(group + 8) + 0x20]);
        for i in 0..10 {
            origin(point);
            core::ptr::copy_nonoverlapping(inverse as *const u8, matrix as *mut u8, 0x40);
            let bone = bone_matrix(c, tree, i);
            call(c, MATRIX_TRANSFORM, &[matrix, bone, 1]);
            call(c, TRANSFORM_POINTS, &[point, point, 1, matrix]);
            place_sphere(this, i, point);
        }
        (*c).x[31] = old;
    }
    (*c).x[0] = r64(this + 0x60);
});
// AnimatePedColModelSkinnedWorld(RslElementGroup *): the spheres in world coordinates
effect!(G_48f904, |c, a| {
    let (this, group) = (a.x[0], a.x[1]);
    if r64(this + 0x60) == 0 {
        call(c, CREATE_HIT_COL, &[this, group]);
    }
    let tree = call(c, SKIN_ANIM_TREE, &[group]).0;
    let (sp, old) = push(c, 0x20);
    for i in 0..10 {
        origin(sp);
        let bone = bone_matrix(c, tree, i);
        call(c, TRANSFORM_POINTS, &[sp, sp, 1, bone]);
        place_sphere(this, i, sp);
    }
    (*c).x[31] = old;
    (*c).x[0] = r64(this + 0x60);
});
// DeleteRslObject
effect!(G_48f60c, |c, a| {
    let this = a.x[0];
    let slot = this + 0x60;
    call(c, UNREGISTER_POINTER, &[slot, 2]);
    call(c, GROUP_DELETE_OBJECT, &[this]);
    if !chunk_files() {
        let col = r64(slot);
        if col != 0 {
            destroy_col(c, col);
        }
    }
    // cleared with chunk files too
    w64(slot, 0);
});
// AddXtraElements, SetFaceTexture
change!(G_48f778, G_48f778_orig, None, |a| [], |c| {});
change!(G_48f77c, G_48f77c_orig, None, |a| [], |c| {});
// Write(cRelocatableChunkWriter &): the shared hit model is written in place of an own one
effect!(G_48fa24, |c, a| {
    let (this, writer) = (a.x[0], a.x[1]);
    let shared = r64(got(TEMP_COL_MODELS)).wrapping_add(0x80);
    w8(this + 0x2a, 0);
    w64(this + 0x30, shared);
    call(c, GROUP_WRITE, &[this, writer]);
    let slot = this + 0x60;
    if r64(slot) != 0 {
        call(c, ADD_PATCH, &[writer, slot]);
        call(c, COL_WRITE, &[r64(slot), writer, 1]);
    }
});
// WriteModel(cRelocatableChunkWriter &): { hit collision model, element group }
effect!(G_48fa8c, |c, a| {
    let (this, writer) = (a.x[0], a.x[1]);
    let record = call(c, OPERATOR_NEW, &[0x10]).0;
    w64(record, 0);
    w64(record + 8, 0);
    call(c, ALLOCATE, &[writer, record, 0x10, 4, 0, 1]);
    let group = call(c, GROUP_WRITE_MODEL, &[this, writer]).0;
    w64(record + 8, group);
    if group != 0 {
        call(c, ADD_PATCH, &[writer, record + 8]);
    }
    let col = r64(this + 0x60);
    w64(record, col);
    if col != 0 {
        call(c, ADD_PATCH, &[writer, record]);
        call(c, COL_WRITE, &[r64(record), writer, 1]);
    }
    (*c).x[0] = record;
});
// LoadModel(void *record, const void *name)
effect!(G_48fb34, |c, a| {
    let (this, record, name) = (a.x[0], a.x[1], a.x[2]);
    let slot = this + 0x60;
    w64(slot, r64(record));
    call(c, REGISTER_POINTER, &[slot, 2, 1]);
    call(c, GROUP_LOAD, &[this, r64(record + 8), name]);
});

// ---- CWeaponModelInfo and CXtraCompsModelInfo -----------------------------------------------------------------------

// SetWeaponInfo(eWeaponType)
change!(G_4b5858, G_4b5858_orig, None, |a| [(a.x[0] + 0x58, 8)], |c| { w64(c.x[0] + 0x58, c.w(1) as u64) });
effect!(G_4b586c, |c, a| { set_anim_file(c, a.x[0] + 0x60, a.x[1]) });
effect!(G_4b58c4, |c, a| { convert_anim_file(c, a.x[0] + 0x60) });
change!(G_4b590c, G_4b590c_orig, X0, |a| [], |c| { c.x[0] = r64(c.x[0] + 0x60) });
// CXtraCompsModelInfo::SetElementGroup, Shutdown, CreateInstance
change!(G_4b7b10, G_4b7b10_orig, X0, |a| [], |c| { c.x[0] = 1 });
change!(G_4b7b18, G_4b7b18_orig, None, |a| [], |c| {});
change!(G_4b7b20, G_4b7b20_orig, X0, |a| [], |c| { c.x[0] = 0 });
