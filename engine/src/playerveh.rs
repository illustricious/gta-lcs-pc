//! Small and medium functions of CPlayerPed, CEntity, CAutomobile and CBike (libGame.so 2.4.379).

use crate::cpu::Cpu;
use crate::guest::{call, call_ptr};
use crate::mem::*;

const PLAYER_INFOS: u64 = 0x7f9120; // GOT
const MODEL_COUNT: u64 = 0x7f8fa0; // GOT
const MODELS: u64 = 0x7f8fb0; // GOT
const PAUSED_ANIMS: u64 = 0x7f9498; // GOT
const OBJECT_CALLBACK: u64 = 0x7fcaa8; // GOT
const MOVE_ANIMS: u64 = 0x23cdf0; // 5 animation ids
const DOOR_MASKS: u64 = 0x233ea0; // of doors 2..5
const UP_RIGHT: u64 = 0x2326f8; // the identity matrix's rows used by Teleport
const UP_FORWARD: u64 = 0x2328e8;
const TURN_RESET: u64 = 0x235bc0;
const WORLD_REMOVE: u64 = 0x7ca1e0;
const WORLD_ADD: u64 = 0x7ca310;
const GET_ASSOCIATION: u64 = 0x7ca4c0;
const ANIM_ASSOCIATION: u64 = 0x7c9b50;
const STRCMP: u64 = 0x7c8fc0;
const ADD_ANIMATION: u64 = 0x7c9b70;
const GET_PAD: u64 = 0x7c9f00;
const WEAPON_INFO: u64 = 0x7c9e00;
const FRENZY_ON: u64 = 0x7d23f0;
const REMOVE_REF: u64 = 0x7ccc80;
const MATRIX_DESTROY: u64 = 0x7caa70;
const VEHICLE_SET_MODEL: u64 = 0x7d6f90;
const FILL_NODE_ARRAY: u64 = 0x7d5a10;
const NODE_LTM: u64 = 0x7d0ed0;
const DOOR_CLOSED: u64 = 0x7d6fa0;
const DOOR_OPEN: u64 = 0x7d6fe0;
const DOOR_STATUS: u64 = 0x7caa60;
const PANEL_STATUS: u64 = 0x7d7030;
const SPAWN_COMPONENT: u64 = 0x7d7050;
const FOR_ALL_OBJECTS: u64 = 0x7d5310;
const STOPPED_AT_LIGHT: u64 = 0x7d2c70;
const SET_DOOR_STATUS: u64 = 0x7d3f00;
const GET_FIRST_FLAGGED: u64 = 0x7ca4d0;
const GET_NEXT_FLAGGED: u64 = 0x7ca4f0;
const IS_SKINNED: u64 = 0x7c9660;
const ANIM_TREE: u64 = 0x7ca100;
const UPDATE_MATRICES: u64 = 0x7ccd10;

#[inline]
unsafe fn vcall(c: *mut Cpu, this: u64, offset: u64, args: &[u64]) -> u64 {
    call_ptr(c, r64(r64(this) + offset), args).0
}

/// void CPlayerPed::RemovePlayerPed(int)
#[no_mangle]
pub unsafe extern "C" fn G_45aa38(c: *mut Cpu) {
    let slot = r64(G + PLAYER_INFOS).wrapping_add(((*c).x[0] as u32 as i32 as i64 * 0x1a0) as u64);
    if r64(slot) == 0 {
        return;
    }
    call(c, WORLD_REMOVE, &[r64(slot)]);
    let ped = r64(slot);
    if ped != 0 {
        vcall(c, ped, 0x18, &[ped]);
    }
    w64(slot, 0);
}

/// void CPlayerPed::ReApplyMoveAnims: swaps the walking animations for those of the current group.
#[no_mangle]
pub unsafe extern "C" fn G_45f57c(c: *mut Cpu) {
    let this = (*c).x[0];
    for i in 0..5 {
        let id = r32(G + MOVE_ANIMS + i * 4) as u64;
        let old = call(c, GET_ASSOCIATION, &[r64(this + 0x70), id]).0;
        if old == 0 {
            continue;
        }
        let wanted = call(c, ANIM_ASSOCIATION, &[r32(this + 0x370) as u64, id]).0;
        if wanted != 0 && call(c, STRCMP, &[r64(old + 0x30) + 8, r64(wanted + 0x30) + 8]).0 as u32 == 0 {
            continue;
        }
        let new = call(c, ADD_ANIMATION, &[r64(this + 0x70), r32(this + 0x370) as u64, id]).0;
        if new != 0 {
            w32(new + 0x38, r32(old + 0x38));
            w32(new + 0x18, r32(old + 0x18));
        }
        let flags = r16(old + 0x10);
        wf32(old + 0x38, -1000.0);
        w16(old + 0x10, flags | 4);
    }
}

/// bool CPlayerPed::DoesPlayerWantNewWeapon(eWeaponType, bool)
#[no_mangle]
pub unsafe extern "C" fn G_45fba8(c: *mut Cpu) {
    let (this, kind, only_if_free) = ((*c).x[0], (*c).x[1] as u32, (*c).x[2]);
    call(c, GET_PAD, &[0]);
    let slot = r32(call(c, WEAPON_INFO, &[kind as u64]).0 + 0x60) as i32 as i64;
    let held = r32(this.wrapping_add((slot * 0x1c) as u64) + 0x6a8);
    let result = if held == kind || held == 0 {
        true
    } else if only_if_free & 1 != 0 {
        false
    } else {
        let state = r32(this + 0x3dc);
        !((state == 0x16 || state == 0x10) && slot == r8(this + 0x7cc) as i8 as i64)
    };
    (*c).x[0] = result as u64;
}

/// bool CPlayerPed::HasUberPickup
#[no_mangle]
pub unsafe extern "C" fn G_4618ac(c: *mut Cpu) {
    let this = (*c).x[0];
    let result = r8(this + 0xda0) & 7 != 0 || call(c, FRENZY_ON, &[]).0 & 1 != 0 || r8(this + 0xda0) & 0x10 != 0;
    (*c).x[0] = result as u64;
}

/// void CEntity::DetachFromRslObject
#[no_mangle]
pub unsafe extern "C" fn G_330484(c: *mut Cpu) {
    let this = (*c).x[0];
    if r64(this + 0x70) != 0 {
        let id = r16(this + 0x7c) as i16 as i32;
        let mut model = 0;
        if id >= 0 && r32(r64(G + MODEL_COUNT)) as i32 > id {
            model = r64(r64(r64(G + MODELS)) + id as u64 * 8);
        }
        call(c, REMOVE_REF, &[model]); // also with no model, as the original does
    }
    let matrix = r64(this + 0x50);
    w64(this + 0x70, 0);
    if matrix != 0 && r8(this + 0x58) & 1 != 0 {
        call(c, MATRIX_DESTROY, &[matrix]);
    }
    w64(this + 0x50, 0); // cleared whether or not it was destroyed
}

/// void CEntity::UpdateRslTAnim
#[no_mangle]
pub unsafe extern "C" fn G_3308e0(c: *mut Cpu) {
    let this = (*c).x[0];
    if r8(r64(G + PAUSED_ANIMS)) != 0 || call(c, IS_SKINNED, &[r64(this + 0x70)]).0 & 1 == 0 {
        return;
    }
    let tree = call(c, ANIM_TREE, &[r64(this + 0x70)]).0;
    call(c, UPDATE_MATRICES, &[tree]);
}

/// Forgets the nodes of the old model and looks them up again.
unsafe fn set_model(c: *mut Cpu, nodes: u64, bytes: usize) {
    let (this, model) = ((*c).x[0], (*c).x[1]);
    call(c, VEHICLE_SET_MODEL, &[this, model]);
    let group = r64(this + 0x70);
    core::ptr::write_bytes((this + nodes) as *mut u8, 0, bytes);
    call(c, FILL_NODE_ARRAY, &[group, this + nodes]);
}

/// void CAutomobile::SetModelIndex(unsigned), void CBike::SetModelIndex(unsigned)
#[no_mangle]
pub unsafe extern "C" fn G_4c4b38(c: *mut Cpu) {
    set_model(c, 0x4c0, 0xa0);
}
#[no_mangle]
pub unsafe extern "C" fn G_4d98d4(c: *mut Cpu) {
    set_model(c, 0x3b0, 0x40);
}

unsafe fn component_position(c: *mut Cpu, nodes: u64) {
    let (this, id, out) = ((*c).x[0], (*c).x[1] as u32 as i32 as i64, (*c).x[2]);
    let node = r64(this.wrapping_add((id * 8) as u64) + nodes);
    if node != 0 {
        let matrix = call(c, NODE_LTM, &[node]).0;
        let (xy, z) = (r64(matrix + 0x30), r32(matrix + 0x38));
        w64(out, xy);
        w32(out + 8, z);
    }
}

/// void CAutomobile::GetComponentWorldPosition(int, CVector &), and CBike's
#[no_mangle]
pub unsafe extern "C" fn G_4c59cc(c: *mut Cpu) {
    component_position(c, 0x4c0);
}
#[no_mangle]
pub unsafe extern "C" fn G_4d9924(c: *mut Cpu) {
    component_position(c, 0x3b0);
}

/// bool CAutomobile::IsDoorReady(eDoors)
#[no_mangle]
pub unsafe extern "C" fn G_4c63d0(c: *mut Cpu) {
    let (this, door) = ((*c).x[0], (*c).x[1] as u32);
    let part = this + 0x3cc + door as u64 * 0x28;
    if call(c, DOOR_CLOSED, &[part]).0 & 1 != 0 || vcall(c, this, 0x100, &[this, door as u64]) & 1 != 0 {
        (*c).x[0] = 1;
        return;
    }
    let mask = if door.wrapping_sub(2) <= 3 { r32(G + DOOR_MASKS + (door - 2) as u64 * 4) } else { 0 };
    (*c).x[0] = (mask & r8(this + 0x292) as u32 == 0) as u64;
}

/// bool CAutomobile::IsDoorFullyOpen(eDoors)
#[no_mangle]
pub unsafe extern "C" fn G_4c6450(c: *mut Cpu) {
    let (this, door) = ((*c).x[0], (*c).x[1] as u32);
    let part = this + 0x3cc + door as u64 * 0x28;
    (*c).x[0] = if call(c, DOOR_OPEN, &[part]).0 & 1 != 0 { 1 } else { vcall(c, this, 0x100, &[this, door as u64]) };
}

/// bool CAutomobile::IsDoorMissing(eDoors)
#[no_mangle]
pub unsafe extern "C" fn G_4c64b4(c: *mut Cpu) {
    let (this, door) = ((*c).x[0], (*c).x[1]);
    let status = call(c, DOOR_STATUS, &[this + 0x3b0, door]).0;
    (*c).x[0] = (status & 0xff == 3) as u64;
}

/// void CAutomobile::SetBumperDamage(int, ePanels, bool)
#[no_mangle]
pub unsafe extern "C" fn G_4c770c(c: *mut Cpu) {
    let (this, component, panel, keep) = ((*c).x[0], (*c).x[1] as u32 as i32 as i64, (*c).x[2], (*c).x[3]);
    let status = call(c, PANEL_STATUS, &[this + 0x3b0, panel]).0 & 0xff;
    let slot = this.wrapping_add((component * 8) as u64) + 0x4c0;
    let mut node = r64(slot);
    if node == 0 || (status != 3 && status != 1) {
        return;
    }
    let mut data = 2;
    if status == 3 {
        data = 0;
        if keep & 1 == 0 {
            call(c, SPAWN_COMPONENT, &[this, component as u32 as u64, 0]);
            node = r64(slot);
        }
    }
    w32(this + 0x2cd, r32(this + 0x2cd) | 0x20000);
    call(c, FOR_ALL_OBJECTS, &[node, r64(G + OBJECT_CALLBACK), data]);
}

/// void CAutomobile::PlayHornIfNecessary
#[no_mangle]
pub unsafe extern "C" fn G_4cd928(c: *mut Cpu) {
    let this = (*c).x[0];
    if r8(this + 0x1d8) & 3 != 0 && call(c, STOPPED_AT_LIGHT, &[this]).0 & 1 == 0 {
        vcall(c, this, 0x148, &[this]);
    }
}

/// The part of Teleport shared by cars and bikes: an upright matrix at `position`, not moving.
pub(crate) unsafe fn place(this: u64, position: u64) {
    let (x, y, z) = (rf32(position), rf32(position + 4), rf32(position + 8));
    w32(this + 0x28, 0);
    w64(this + 0x10, r64(G + UP_RIGHT));
    w32(this + 0x18, 0x8000_0000);
    w64(this + 0x20, r64(G + UP_FORWARD));
    w64(this + 0x30, 0);
    w32(this + 0x38, 1.0f32.to_bits());
    wf32(this + 0x40, x + 0.0);
    wf32(this + 0x44, y + 0.0);
    wf32(this + 0x48, z + 0.0);
    let (a, b) = (r64(G + TURN_RESET), r64(G + TURN_RESET + 8));
    for at in [this + 0x90, this + 0xa0] {
        w64(at, a);
        w64(at + 8, b);
    }
}

/// void CAutomobile::Teleport(CVector)
#[no_mangle]
pub unsafe extern "C" fn G_4ceff4(c: *mut Cpu) {
    let (this, position) = ((*c).x[0], (*c).x[1]);
    call(c, WORLD_REMOVE, &[this]);
    place(this, position);
    let one = 1.0f32.to_bits();
    w32(this + 0x620, one);
    w32(this + 0x640, 0);
    w32(this + 0x674, 0);
    w64(this + 0x624, 0x3f80_0000_3f80_0000);
    w64(this + 0x678, 0);
    w32(this + 0x62c, one);
    w32(this + 0x64c, 0);
    w32(this + 0x680, 0);
    w64(this + 0x644, 0);
    w64(this + 0x79c, 0);
    w64(this + 0x7a4, 0);
    call(c, WORLD_ADD, &[this]);
}

/// void CBike::Teleport(CVector)
#[no_mangle]
pub unsafe extern "C" fn G_4def08(c: *mut Cpu) {
    let (this, position) = ((*c).x[0], (*c).x[1]);
    call(c, WORLD_REMOVE, &[this]);
    place(this, position);
    w64(this + 0x590, 0);
    w64(this + 0x698, 0);
    for i in 0..4 {
        w32(this + 0x550 + i * 4, 1.0f32.to_bits());
        w32(this + 0x570 + i * 4, 0);
    }
    call(c, WORLD_ADD, &[this]);
}

/// void CBike::SetRemoveAnimFlags(CPed *)
#[no_mangle]
pub unsafe extern "C" fn G_4dae04(c: *mut Cpu) {
    let ped = (*c).x[1];
    if r64(ped + 0x58) & 0xe != 6 {
        return;
    }
    let mut a = call(c, GET_FIRST_FLAGGED, &[r64(ped + 0x70), 0x2000]).0;
    while a != 0 {
        w16(a + 0x10, r16(a + 0x10) | 4);
        a = call(c, GET_NEXT_FLAGGED, &[a, 0x2000]).0;
    }
}

// CAutomobile::RemoveRefsToVehicle and CBike's: drop the pointers to an entity that is going away.
change!(G_4d6ab0, G_4d6ab0_orig, None, |a| [(a.x[0] + 0x710, 0x20)], |c| {
    for i in 0..4 {
        if r64(c.x[0] + 0x710 + i * 8) == c.x[1] {
            w64(c.x[0] + 0x710 + i * 8, 0);
        }
    }
});
change!(G_4e2ac4, G_4e2ac4_orig, None, |a| [(a.x[0] + 0x628, 0x20)], |c| {
    for i in 0..4 {
        if r64(c.x[0] + 0x628 + i * 8) == c.x[1] {
            w64(c.x[0] + 0x628 + i * 8, 0);
        }
    }
});

/// void CAutomobile::PopBootUsingPhysics
#[no_mangle]
pub unsafe extern "C" fn G_4d899c(c: *mut Cpu) {
    let this = (*c).x[0];
    if call(c, DOOR_STATUS, &[this + 0x3b0, 1]).0 as u32 <= 1 {
        call(c, SET_DOOR_STATUS, &[this + 0x3b0, 1, 2]);
    }
    w32(this + 0x408, 0xc000_0000); // -2.0
}
