//! Small CEntity and CObject functions (libGame.so 2.4.379).

use crate::cpu::Cpu;
use crate::guest::{call, call_f, call_ptr, fma};
use crate::mem::*;

const MODEL_COUNT: u64 = 0x7f8fa0; // GOT
const MODELS: u64 = 0x7f8fb0; // GOT
const SPECIAL_MODELS: u64 = 0x7f9608; // GOT: pointer to the indices of special models
const CAMERA: u64 = 0x7f9190; // GOT: TheCamera
const OBJECT_POOL: u64 = 0x7f9a40; // GOT
const SCORCHED: u64 = 0x7fa2e8; // GOT: the lights are replaced
const OBJECT_SIZE: u64 = 0x270;

const COL_MODEL: u64 = 0x7cbfe0;
const MATRIX_TIMES_VECTOR: u64 = 0x7caa00;
const SPHERE_VISIBLE: u64 = 0x7cc980;
const ON_SCREEN_COMPLEX: u64 = 0x7cce90;
const HAS_PRERENDER_EFFECTS: u64 = 0x7ccc10;
const ASK_GLASS: u64 = 0x7cce00;
const ADD_REF: u64 = 0x7ccc50;
const REGISTER_REFERENCE: u64 = 0x7ca0d0;
const ADD_TO_MOVING_LIST: u64 = 0x7cee00;
const POSITION_ATTACHED: u64 = 0x7d0550;
const WORLD_REMOVE: u64 = 0x7ca1e0;
const WORLD_ADD: u64 = 0x7ca310;
const UPDATE_RSL_NODE: u64 = 0x7cc0d0;
const SET_AMBIENT: u64 = 0x7cf9b0;
const DEACTIVATE_DIRECTIONAL: u64 = 0x7cf9a0;
const SCORCHED_LIGHTS: u64 = 0x7cfae0;
const FULL_AMBIENT: u64 = 0x7cfaf0;
const ACTIVATE_DIRECTIONAL: u64 = 0x7cfb00;
const AMBIENT_FOR_OBJECTS: u64 = 0x7cfb10;

#[inline]
unsafe fn model(index: u64) -> u64 {
    r64(r64(got(MODELS)).wrapping_add(index.wrapping_mul(8)))
}

/// Is the bounding sphere of the model in view?
unsafe fn sphere_on_screen(c: *mut Cpu, this: u64) -> u64 {
    let index = || unsafe { ri16(this + 0x7c) as i64 as u64 };
    let col = call(c, COL_MODEL, &[model(index())]).0;
    let centre: [u32; 3] = [r32(col), r32(col + 4), r32(col + 8)];
    let mut world = [0u32; 4];
    (*c).x[8] = world.as_mut_ptr() as u64;
    call(c, MATRIX_TIMES_VECTOR, &[this + 0x10, centre.as_ptr() as u64]);
    let col = call(c, COL_MODEL, &[model(index())]).0;
    let radius = rf32(col + 0xc);
    call_f(c, SPHERE_VISIBLE, &[got(CAMERA), world.as_ptr() as u64], &[radius]).0 & 1
}

/// bool CEntity::GetIsOnScreen
#[no_mangle]
pub unsafe extern "C" fn G_331cc0(c: *mut Cpu) {
    if crate::porttest_hook(0x331cc0, c) {
        return;
    }
    (*c).x[0] = sphere_on_screen(c, (*c).x[0]);
}

/// bool CEntity::IsVisibleComplex
#[no_mangle]
pub unsafe extern "C" fn G_331d78(c: *mut Cpu) {
    let this = (*c).x[0];
    (*c).x[0] = if r64(this + 0x70) != 0 && r8(this + 0x5a) & 8 != 0 { call(c, ON_SCREEN_COMPLEX, &[this]).0 } else { 0 };
}

/// float CEntity::GetDistanceFromCentreOfMassToBaseOfModel
#[no_mangle]
pub unsafe extern "C" fn G_3326f0(c: *mut Cpu) {
    let col = call(c, COL_MODEL, &[model(ri16((*c).x[0] + 0x7c) as i64 as u64)]).0;
    (*c).set_s(0, -rf32(col + 0x18));
}

/// Stores the model index and sets the flags that depend on it.
unsafe fn model_index_flags(c: *mut Cpu) {
    let (this, index) = ((*c).x[0], (*c).x[1] as u32);
    let special = r64(got(SPECIAL_MODELS));
    w16(this + 0x7c, index as u16);
    let id = index as u16 as i16 as i32;
    let is = |at: u64| unsafe { r16(special + at) as i32 == id };
    let flags = r64(this + 0x58);
    let flags = if (0x20..=0x3a).step_by(2).any(is) { flags | 0x0001_0020_0000_0000 } else { flags & !(1 << 48) };
    w64(this + 0x58, flags);
    let effects = call(c, HAS_PRERENDER_EFFECTS, &[this]).0 & 1;
    w64(this + 0x58, r64(this + 0x58) & !(1 << 47) | effects << 47);
}

/// void CEntity::SetModelIndex(unsigned): then the virtual CreateRslObject
#[no_mangle]
pub unsafe extern "C" fn G_32fdc4(c: *mut Cpu) {
    if crate::porttest_hook(0x32fdc4, c) {
        return;
    }
    let this = (*c).x[0];
    model_index_flags(c);
    (*c).x[0] = call_ptr(c, r64(r64(this) + 0x38), &[this]).0;
}

/// void CEntity::SetModelIndexNoCreate(unsigned)
#[no_mangle]
pub unsafe extern "C" fn G_3300cc(c: *mut Cpu) {
    model_index_flags(c);
}

/// void CEntity::PreRenderForGlassWindow
#[no_mangle]
pub unsafe extern "C" fn G_3313f4(c: *mut Cpu) {
    let this = (*c).x[0];
    let id = ri16(this + 0x7c) as i32;
    let info = if id >= 0 && ri32(got(MODEL_COUNT)) > id { model(id as u64) } else { 0 };
    if r16(info + 0x56) & 0x4000 == 0 {
        call(c, ASK_GLASS, &[this]);
        w64(this + 0x58, r64(this + 0x58) & !0x80000);
    }
}

/// bool CEntity::UpdatesInCutscene
#[no_mangle]
pub unsafe extern "C" fn G_32fc18(c: *mut Cpu) {
    (*c).x[0] = 0;
}

/// void CEntity::ProcessControl, ProcessCollision, ProcessShift, Teleport, FlagToDestroyWhenNextProcessed,
/// RemoveLighting: nothing to do.
#[no_mangle]
pub unsafe extern "C" fn G_32fc20(_c: *mut Cpu) {}
#[no_mangle]
pub unsafe extern "C" fn G_32fc24(_c: *mut Cpu) {}
#[no_mangle]
pub unsafe extern "C" fn G_32fc28(_c: *mut Cpu) {}
#[no_mangle]
pub unsafe extern "C" fn G_32fc2c(_c: *mut Cpu) {}
#[no_mangle]
pub unsafe extern "C" fn G_32fc30(_c: *mut Cpu) {}
#[no_mangle]
pub unsafe extern "C" fn G_35fa40(_c: *mut Cpu) {}

/// bool CEntity::SetupLighting
#[no_mangle]
pub unsafe extern "C" fn G_35fa38(c: *mut Cpu) {
    (*c).x[0] = 0;
}

/// bool CObject::SetupLighting
#[no_mangle]
pub unsafe extern "C" fn G_35fa44(c: *mut Cpu) {
    let this = (*c).x[0];
    let scorched = got(SCORCHED);
    let flags = r8(this + 0x5a);
    w8(scorched, 0);
    let mut changed = true;
    if flags & 0x20 != 0 {
        call_f(c, SCORCHED_LIGHTS, &[], &[f32::from_bits(0x3dcc_cccd)]);
        w8(scorched, 1);
    } else {
        let kind = r16(this + 0x1f5);
        if kind & 1 != 0 {
            call(c, FULL_AMBIENT, &[]);
        } else if kind & 0x100 != 0 {
            call(c, ACTIVATE_DIRECTIONAL, &[]);
            call(c, AMBIENT_FOR_OBJECTS, &[]);
        } else {
            changed = false;
        }
    }
    (*c).x[0] = changed as u64;
}

/// void CObject::RemoveLighting(bool)
#[no_mangle]
pub unsafe extern "C" fn G_35fab8(c: *mut Cpu) {
    if (*c).x[1] & 1 != 0 {
        call(c, SET_AMBIENT, &[]);
        call(c, DEACTIVATE_DIRECTIONAL, &[]);
    }
    w8(got(SCORCHED), 0);
}

/// void CObject::DettachObjectFromEntity
#[no_mangle]
pub unsafe extern "C" fn G_40ea38(c: *mut Cpu) {
    let at = (*c).x[0] + 0x218;
    w64(at, 0);
    w64(at + 8, 0);
}

/// void CObject::RefModelInfo(int)
#[no_mangle]
pub unsafe extern "C" fn G_40ea48(c: *mut Cpu) {
    let (this, id) = ((*c).x[0], (*c).x[1] as u32);
    w16(this + 0x20c, id as u16);
    let info = if id as i32 >= 0 && ri32(got(MODEL_COUNT)) > id as i32 { model(id as u64) } else { 0 };
    (*c).x[0] = call(c, ADD_REF, &[info]).0;
}

/// void CObject::AttachObjectToEntity(CEntity *, CVector)
#[no_mangle]
pub unsafe extern "C" fn G_40e7b8(c: *mut Cpu) {
    let (this, parent, offset) = ((*c).x[0], (*c).x[1], (*c).x[2]);
    if parent != 0 {
        w64(this + 0x220, parent);
        call(c, REGISTER_REFERENCE, &[parent, this + 0x220]);
        let x = r32(offset);
        let flags = r64(this + 0x58);
        w32(this + 0x228, x);
        w32(this + 0x22c, r32(offset + 4));
        w32(this + 0x230, r32(offset + 8));
        let w = r32(offset + 0xc);
        w64(this + 0x218, parent);
        w32(this + 0x234, w);
        if flags & 0x800 != 0 {
            w64(this + 0x58, flags & !0x800);
            call(c, ADD_TO_MOVING_LIST, &[this]);
        }
        call(c, POSITION_ATTACHED, &[this]);
    }
    (*c).x[0] = parent;
}

/// void CObject::Teleport(CVector)
#[no_mangle]
pub unsafe extern "C" fn G_40ea80(c: *mut Cpu) {
    let (this, to) = ((*c).x[0], (*c).x[1]);
    call(c, WORLD_REMOVE, &[this]);
    let (xy, z) = (r64(to), r32(to + 8));
    let matrix = r64(this + 0x50);
    w64(this + 0x40, xy);
    w32(this + 0x48, z);
    if matrix != 0 {
        for row in 0..4 {
            for i in 0..3 {
                let at = 0x10 * row + 4 * i;
                w32(r64(this + 0x50) + at, r32(this + 0x10 + at));
            }
        }
    }
    call(c, UPDATE_RSL_NODE, &[this]);
    (*c).x[0] = call(c, WORLD_ADD, &[this]).0;
}

/// Removes from the world and destroys every object of the pool (slot 0 aside) that `wanted` picks.
unsafe fn delete_objects(c: *mut Cpu, wanted: impl Fn(u64) -> bool) {
    let pool = r64(got(OBJECT_POOL));
    let size = ri32(pool + 0x10);
    for i in 1..size.max(1) as i64 {
        if ri8(r64(pool + 8).wrapping_add(i as u64)) < 0 {
            continue;
        }
        let object = r64(pool).wrapping_add(i as u64 * OBJECT_SIZE);
        if object == 0 || !wanted(object) {
            continue;
        }
        call(c, WORLD_REMOVE, &[object]);
        call_ptr(c, r64(r64(object) + 0x18), &[object]);
    }
}

/// void CObject::DeleteAllTempObjects
#[no_mangle]
pub unsafe extern "C" fn G_40eb54(c: *mut Cpu) {
    delete_objects(c, |o| unsafe { r8(o + 0x1f4) } == 3);
}

/// void CObject::DeleteAllMissionObjects
#[no_mangle]
pub unsafe extern "C" fn G_40ebf8(c: *mut Cpu) {
    delete_objects(c, |o| unsafe { r8(o + 0x1f4) } == 2);
}

/// void CObject::DeleteAllTempObjectsInArea(CVector, float)
#[no_mangle]
pub unsafe extern "C" fn G_40ec9c(c: *mut Cpu) {
    let (at, radius) = ((*c).x[0], (*c).s(0));
    let limit = radius * radius;
    delete_objects(c, |o| unsafe {
        if r8(o + 0x1f4) != 3 {
            return false;
        }
        let dy = rf32(at + 4) - rf32(o + 0x44);
        let dx = rf32(at) - rf32(o + 0x40);
        let dz = rf32(at + 8) - rf32(o + 0x48);
        fma(dz, dz, fma(dx, dx, dy * dy)) < limit
    });
}

/// void CObject::operator delete(void *)
#[no_mangle]
pub unsafe extern "C" fn G_40c0a0(c: *mut Cpu) {
    let object = (*c).x[0];
    let pool = r64(got(OBJECT_POOL));
    let index = ((object.wrapping_sub(r64(pool)) as i64 >> 4) as u64).wrapping_mul(0x6f96_f96f_96f9_6f97) as i32;
    let flag = r64(pool + 8).wrapping_add(index as i64 as u64);
    w8(flag, r8(flag) | 0x80);
    if ri32(pool + 0x14) > index {
        w32(pool + 0x14, index as u32);
    }
}

/// void *CObject::operator new(size_t, int): the slot of a saved handle.
#[no_mangle]
pub unsafe extern "C" fn G_40c1a8(c: *mut Cpu) {
    let handle = (*c).x[1] as u32;
    let pool = r64(got(OBJECT_POOL));
    let slot = ((handle as i32) >> 8) as i64 as u64;
    let flag = || unsafe { r64(pool + 8).wrapping_add(slot) };
    let entries = r64(pool);
    let at = flag();
    w8(at, r8(at) & 0x7f);
    let at = flag();
    w8(at, (r8(at) & 0x80) | (handle & 0x7f) as u8);
    let flags = r64(pool + 8);
    let mut i = 0i32;
    loop {
        w32(pool + 0x14, i as u32);
        let used = ri8(flags.wrapping_add(i as i64 as u64));
        i = i.wrapping_add(1);
        if used < 0 {
            break;
        }
    }
    (*c).x[0] = entries.wrapping_add(slot.wrapping_mul(OBJECT_SIZE));
}
