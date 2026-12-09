//! cWorldGeom::SetLodDistance and IsVisible (libGame 0x3891fc, 0x38b9b8), rewritten from libGame.so 2.4.379.
//!
//! Sector geometry (buildings and roads) is described by `cWorldGeom::sModelInstance` records. SetLodDistance fills the record's visible range `[near, far)` (floats at +0x1c / +0x20) from the model info of
//! the instance:
//!   cWorldGeom +0x47e58  std::map<int, sModel *> (+0x47e60 = root node; node key i32 at +0x20, value at +0x28)
//!   sModelInstance +0x18 u32 LOD level, +0x32 u16 map key (model id)
//!   sModel +0x20 i32 index into the model info table (count at GOT 0x7f8fa0, table at GOT 0x7f8fb0)
//! A level's range is `max(lodDistance * scale + 70, 100)`; its near edge is the previous level's far edge (0 for level 0).
//! A big-building LOD model (flag 0x10) starts at its near distance instead.
//!
//! Behaviour unchanged. Every caller is in the world builder (`cWorldGeom::Build`, `BuildCell`, `AddInstance`, `Save`,
//! `Write`, 0x389054..0x38f948), which only runs from a script command, not while the city is drawn: at run time the
//! city is drawn from sectors whose near/far choice was baked (see recomp/LOD_PLAN.md).

use crate::cpu::Cpu;
use crate::guest::{fma, fmax};
use crate::lod::{lod_distance, lod_mult};
use crate::mem::*;
use crate::verify::{self, Ret};

const GOT_MODEL_COUNT: u64 = 0x7f8fa0; // int *
const GOT_MODEL_TABLE: u64 = 0x7f8fb0; // CBaseModelInfo ***
const MAP_ROOT: u64 = 0x47e60;
const FLAG_BIG_BUILDING: u16 = 0x10;

extern "C" {
    fn G_3891fc_orig(c: *mut Cpu);
    fn G_38b9b8_orig(c: *mut Cpu);
}

/// The model info of an instance, or None where the original would have to insert into the map.
unsafe fn model_info(this: u64, inst: u64) -> Option<u64> {
    let key = r16(inst + 0x32) as i32;
    let mut node = r64(this + MAP_ROOT);
    while node != 0 {
        let k = ri32(node + 0x20);
        if k > key {
            node = r64(node);
        } else if k < key {
            node = r64(node + 8);
        } else {
            let model = r64(node + 0x28);
            if model == 0 {
                return None;
            }
            let index = ri32(model + 0x20);
            if index < 0 || ri32(got(GOT_MODEL_COUNT)) <= index {
                return None;
            }
            let mi = r64(r64(got(GOT_MODEL_TABLE)) + ((index as u32 as u64) << 3));
            return if mi == 0 { None } else { Some(mi) };
        }
    }
    None
}

/// max(distance * scale + 70, 100)
#[inline]
fn range_edge(distance: f32, scale: f32) -> f32 {
    fmax(fma(distance, scale, 70.0), 100.0)
}

/// Fill the visible range of `inst`. Returns false (nothing written) when the original has to run.
unsafe fn set_lod_distance(this: u64, inst: u64, scale: f32) -> bool {
    let mi = match model_info(this, inst) {
        Some(mi) => mi,
        None => return false,
    };
    let level = r32(inst + 0x18);
    let (near, far_level);
    if r16(mi + 0x56) & FLAG_BIG_BUILDING == 0 {
        if level == 0 {
            near = 0.0f32;
            far_level = 0u32;
        } else {
            near = range_edge(lod_distance(mi, (level - 1) as i32 as i64 as u64), scale);
            far_level = level;
        }
    } else {
        near = range_edge(rf32(mi + 0x50) * lod_mult(), scale);
        far_level = 0;
    }
    let far_distance = lod_distance(mi, far_level as i32 as i64 as u64);
    let far = range_edge(far_distance, scale);
    w32f(inst + 0x1c, near);
    w32f(inst + 0x20, far);
    true
}

/// void cWorldGeom::SetLodDistance(sModelInstance &, float scale)
#[no_mangle]
pub unsafe extern "C" fn G_3891fc(c: *mut Cpu) {
    let inst = (*c).x[1];
    verify::port_regions(c, G_3891fc_orig, Ret::None, &[(inst + 0x1c, 8), (0, 0), (0, 0), (0, 0)], |c| unsafe {
        if !set_lod_distance(c.x[0], c.x[1], c.s(0)) {
            G_3891fc_orig(c);
        }
    })
}

/// bool cWorldGeom::IsVisible(sModelInstance &, float distance, float scale)
#[no_mangle]
pub unsafe extern "C" fn G_38b9b8(c: *mut Cpu) {
    let inst = (*c).x[1];
    verify::port_regions(c, G_38b9b8_orig, Ret::W0, &[(inst + 0x1c, 8), (0, 0), (0, 0), (0, 0)], |c| unsafe {
        let (inst, distance, scale) = (c.x[1], c.s(0), c.s(1));
        let mut tmp = *c;
        tmp.set_s(0, scale);
        G_3891fc(&mut tmp);
        let (near, far) = (rf32(inst + 0x1c), rf32(inst + 0x20));
        c.set_w(0, (near <= distance && far > distance) as u32);
    })
}
