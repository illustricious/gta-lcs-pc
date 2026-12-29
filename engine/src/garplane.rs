//! The smaller functions of CGarages, CPlane and CPopulation (libGame.so 2.4.379).
//!
//! Garages are 0xe0 bytes: +0x10 target car, +0xa4 door position, +0xa8 door height, +0xc4 timer, +0xc8 type,
//! +0xc9 state, +0xd4 door rotates, +0xd7 gubbins made, +0xd9 locked.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, call_ptr, fma, sqrt};
use crate::mem::*;

const GARAGE_COUNT: u64 = 0x7f9260; // GOT
const GARAGES: u64 = 0x7f9268; // GOT
const TIME_MS: u64 = 0x7f9208; // GOT
const CAMERA_OUTSIDE: u64 = 0x7fb0b8; // GOT
const GARAGE_AUDIO: u64 = 0x8146b4;
const DMAUDIO: u64 = 0x7f9098; // GOT
const PLANE_VTABLE: u64 = 0x7fcce0; // GOT
const PLANES: u64 = 0x7f9298; // GOT: address of the array pointer
const PLANE_HIDDEN: u64 = 0x7f9010; // GOT
const OBJECT_POOL: u64 = 0x7f9a40; // GOT
const RATE_A: u64 = 0x7f9230; // GOT
const RATE_B: u64 = 0x7fb580; // GOT
const CIVILIANS: u64 = 0x7fa8a8; // GOT
const CIVILIAN_NEXT: u64 = 0x8b7848;
const PED_COUNTERS: u64 = 0x7eeba0;

const DESTROY_ENTITY: u64 = 0x7cb6f0;
const UPDATE_DOORS: u64 = 0x7d2770;
const FIND_PLAYER_PED: u64 = 0x7c9de0;
const WEAPON_INFO: u64 = 0x7c9e00;
const GIVE_WEAPON: u64 = 0x7c9df0;
const REGISTER_REFERENCE: u64 = 0x7ca0d0;
const ENTITY_INSIDE: u64 = 0x7d2680;
const MATRIX_DESTROY: u64 = 0x7caa70;
const ELEMENT_DESTROY: u64 = 0x7cccc0;
const NODE_DESTROY: u64 = 0x7cccd0;
const ENTITY_DELETE_RSL: u64 = 0x7ccbe0;
const VEHICLE_DTOR: u64 = 0x7d6f70;
const VEHICLE_DELETE: u64 = 0x7cbec0;
const VEHICLE_SET_MODEL: u64 = 0x7d6f90;
const ENTITY_RENDER: u64 = 0x7ccbf0;
const DELETE_ARRAY: u64 = 0x7c90b0;
const FIND_PLAYER_VEHICLE: u64 = 0x7ca670;
const CAN_BE_DELETED: u64 = 0x7d3ec0;
const TO_DUMMY: u64 = 0x7cf3c0;
const RANDOM: u64 = 0x7c9330;
const PLANE_DTOR: u64 = 0x7d7590;

#[inline]
unsafe fn garage(n: u64) -> u64 {
    r64(G + GARAGES).wrapping_add((n as u16 as i16 as i64 * 0xe0) as u64)
}

/// void CGarages::Shutdown
#[no_mangle]
pub unsafe extern "C" fn G_3c1150(c: *mut Cpu) {
    w32(r64(G + GARAGE_COUNT), 0);
    let id = r32(G + GARAGE_AUDIO);
    if (id as i32) >= 0 {
        call(c, DESTROY_ENTITY, &[r64(G + DMAUDIO), id as u64]);
        w32(G + GARAGE_AUDIO, -5i32 as u32);
    }
}

/// void CGarages::LockGarage(short, bool)
#[no_mangle]
pub unsafe extern "C" fn G_3c5350(c: *mut Cpu) {
    let (g, lock) = (garage((*c).x[0]), (*c).x[1]);
    w8(g + 0xd9, lock as u8);
    if lock & 1 == 0 {
        w8(g + 0xc9, 3);
        return;
    }
    w32(g + 0xa4, 0);
    w8(g + 0xc9, 0);
    w32(g + 0xc4, r32(r64(G + TIME_MS)).wrapping_add(2000));
    call(c, UPDATE_DOORS, &[g]);
}

/// void CGarages::GivePlayerDetonator
#[no_mangle]
pub unsafe extern "C" fn G_3c5f30(c: *mut Cpu) {
    let ped = call(c, FIND_PLAYER_PED, &[]).0;
    let slot = r32(call(c, WEAPON_INFO, &[0x22]).0 + 0x60) as i32 as i64;
    call(c, GIVE_WEAPON, &[ped, 0x22, 1, 1]);
    w32(ped.wrapping_add((slot * 0x1c) as u64) + 0x6ac, 0);
    let current = r32(ped + 0x7c0);
    w8(ped + 0xc38, slot as u8);
    if current != 0x2d {
        w32(ped + 0x7c0, 0x22);
    }
}

/// void CGarages::SetTargetCarForMissionGarage(short, CAutomobile *)
#[no_mangle]
pub unsafe extern "C" fn G_3c7ed4(c: *mut Cpu) {
    let (g, car) = (garage((*c).x[0]), (*c).x[1]);
    if car == 0 {
        w64(g + 0x10, 0);
        return;
    }
    w64(g + 0x10, car);
    call(c, REGISTER_REFERENCE, &[car, g + 0x10]);
    if r8(g + 0xc9) == 5 {
        w8(g + 0xc9, 0);
    }
}

/// void CGarages::SetGarageDoorToRotate(short)
#[no_mangle]
pub unsafe extern "C" fn G_3c8684(c: *mut Cpu) {
    let g = garage((*c).x[0]);
    if r8(g + 0xd4) != 0 {
        return;
    }
    let (position, height) = (rf32(g + 0xa4), rf32(g + 0xa8));
    let turned = height * 0.5 + f32::from_bits(0xbdcc_cccd);
    w8(g + 0xd4, 1);
    wf32(g + 0xa8, turned);
    wf32(g + 0xa4, if turned < position { turned } else { position });
    call(c, UPDATE_DOORS, &[g]);
}

/// bool CGarages::IsThisCarWithinGarageArea(short, CEntity *)
#[no_mangle]
pub unsafe extern "C" fn G_3c86e8(c: *mut Cpu) {
    let (g, entity) = (garage((*c).x[0]), (*c).x[1]);
    (*c).x[0] = call_f(c, ENTITY_INSIDE, &[g, entity], &[0.0]).0;
}

// bool CGarages::CameraShouldBeOutside
change!(G_3c8cdc, G_3c8cdc_orig, W0, |a| [], |c| { c.x[0] = r8(r64(G + CAMERA_OUTSIDE)) as u64 });

/// Frees the plane's atomic and matrix, then the entity's own object.
unsafe fn delete_object(c: *mut Cpu, this: u64) {
    let mut object = r64(this + 0x70);
    if object != 0 && r8(object) == 1 {
        if r64(this + 0x50) != 0 && r8(this + 0x58) & 1 != 0 {
            call(c, MATRIX_DESTROY, &[r64(this + 0x50)]);
            object = r64(this + 0x70);
        }
        w64(this + 0x50, 0); // cleared whether or not it was destroyed
        if r8(object) == 1 {
            let node = r64(object + 8);
            call(c, ELEMENT_DESTROY, &[object]);
            call(c, NODE_DESTROY, &[node]);
        }
        w64(this + 0x70, 0);
    }
    call(c, ENTITY_DELETE_RSL, &[this]);
}

/// CPlane::~CPlane
#[no_mangle]
pub unsafe extern "C" fn G_4f19b0(c: *mut Cpu) {
    let this = (*c).x[0];
    w64(this, r64(G + PLANE_VTABLE) + 0x10);
    delete_object(c, this);
    call(c, VEHICLE_DTOR, &[this]);
}

/// CPlane::~CPlane, deleting
#[no_mangle]
pub unsafe extern "C" fn G_4f1a50(c: *mut Cpu) {
    let this = (*c).x[0];
    call(c, PLANE_DTOR, &[this]);
    call(c, VEHICLE_DELETE, &[this]);
}

/// void CPlane::SetModelIndex(unsigned)
#[no_mangle]
pub unsafe extern "C" fn G_4f1a74(c: *mut Cpu) {
    let (this, model) = ((*c).x[0], (*c).x[1]);
    call(c, VEHICLE_SET_MODEL, &[this, model]);
}

/// void CPlane::DeleteRslObject
#[no_mangle]
pub unsafe extern "C" fn G_4f1a78(c: *mut Cpu) {
    let this = (*c).x[0];
    delete_object(c, this);
}

/// void CPlane::Render
#[no_mangle]
pub unsafe extern "C" fn G_4f1e48(c: *mut Cpu) {
    let this = (*c).x[0];
    w8(this + 0x3bd, 1);
    if r8(r64(G + PLANE_HIDDEN)) == 0 {
        call(c, ENTITY_RENDER, &[this]);
    }
}

/// void CPlane::RenderAllRemaning
#[no_mangle]
pub unsafe extern "C" fn G_4f1e68(c: *mut Cpu) {
    let planes = r64(G + PLANES);
    for i in 0..3 {
        let mut plane = r64(r64(planes) + i * 8);
        if plane == 0 {
            continue;
        }
        if r8(plane + 0x3bd) == 0 {
            call_ptr(c, r64(r64(plane) + 0x78), &[plane]);
            plane = r64(r64(planes) + i * 8);
        }
        w8(plane + 0x3bd, 0);
    }
}

/// void CPlane::Shutdown
#[no_mangle]
pub unsafe extern "C" fn G_4f2660(c: *mut Cpu) {
    let planes = r64(G + PLANES);
    let data = r64(r64(planes) + 0x50);
    if data != 0 {
        call(c, DELETE_ARRAY, &[data]);
    }
    w64(r64(planes) + 0x50, 0);
}

// void CPlane::FlagToDestroyWhenNextProcessed
change!(G_4f3ae8, G_4f3ae8_orig, None, |a| [(a.x[0] + 0x58, 8)], |c| { w64(c.x[0] + 0x58, r64(c.x[0] + 0x58) | 1 << 32) });

// CPopulation::Shutdown, IsSunbather, AddExistingPedInCar, CanJeerAtStripper
change!(G_4627c4, G_4627c4_orig, None, |a| [], |c| {});
change!(G_465b90, G_465b90_orig, W0, |a| [], |c| { c.x[0] = 0 });
change!(G_466880, G_466880_orig, None, |a| [], |c| {});
change!(G_466914, G_466914_orig, W0, |a| [], |c| { c.x[0] = 0 });

/// float CPopulation::PedCreationDistMultiplier: 1 to 1.5 with the speed of the player's vehicle.
#[no_mangle]
pub unsafe extern "C" fn G_4645f4(c: *mut Cpu) {
    let mut result = 1.0f32;
    if call(c, FIND_PLAYER_VEHICLE, &[]).0 != 0 {
        // the original asks for the vehicle again for every number it reads
        let mut v = [0.0f32; 4];
        for (i, offset) in [0x90u64, 0x90, 0x94, 0x94].iter().enumerate() {
            v[i] = rf32(call(c, FIND_PLAYER_VEHICLE, &[]).0 + offset);
        }
        let speed = sqrt(fma(v[0], v[1], v[2] * v[3]));
        result = crate::guest::fmax(speed + f32::from_bits(0xbdcc_cccd) + 1.0, 1.0);
        if result > 1.5 {
            result = 1.5;
        }
    }
    (*c).set_s(0, result);
}

/// void CPopulation::ConvertAllObjectsToDummyObjects (slot 0 is left alone, as in the original)
#[no_mangle]
pub unsafe extern "C" fn G_464ad4(c: *mut Cpu) {
    let pool = r64(G + OBJECT_POOL);
    let size = r32(r64(pool) + 0x10);
    if size < 2 {
        return;
    }
    let mut i = size - 1;
    while i != 0 {
        let p = r64(pool);
        let slot = i as i32 as i64;
        if (r8(r64(p + 8).wrapping_add(slot as u64)) as i8) >= 0 {
            let object = r64(p).wrapping_add((slot * 0x270) as u64);
            if object != 0 && call(c, CAN_BE_DELETED, &[object]).0 & 0xff != 0 {
                call(c, TO_DUMMY, &[object]);
            }
        }
        i -= 1;
    }
}

/// int CPopulation::ChoosePolicePedOccupation
#[no_mangle]
pub unsafe extern "C" fn G_465060(c: *mut Cpu) {
    call(c, RANDOM, &[]);
    (*c).x[0] = 0;
}

/// The occupation table has 16 entries of 4 bytes for each kind.
#[inline]
unsafe fn occupation(kind: u64, n: u32) -> u64 {
    let table = r64(r64(G + CIVILIANS));
    r32(table.wrapping_add((kind as u32 as i32 as i64 * 64) as u64).wrapping_add((n as i32 as i64 * 4) as u64)) as u64
}

/// int CPopulation::ChooseCivilianOccupation(int)
#[no_mangle]
pub unsafe extern "C" fn G_4652d0(c: *mut Cpu) {
    let kind = (*c).x[0];
    // both branches of the original's test of the two rates read the same table
    let _ = (RATE_A, RATE_B);
    let n = (call(c, RANDOM, &[]).0 as u32) >> 27;
    w32(G + CIVILIAN_NEXT, n);
    (*c).x[0] = occupation(kind, n);
}

// int CPopulation::ChooseNextCivilianOccupation(int)
change!(G_4661a4, G_4661a4_orig, W0, |a| [(G + CIVILIAN_NEXT, 4)], |c| {
    let last = r32(G + CIVILIAN_NEXT) as i32;
    let next = if last.wrapping_add(1) > 15 { 0 } else { last.wrapping_add(1) };
    w32(G + CIVILIAN_NEXT, next as u32);
    c.x[0] = occupation(c.x[0], next as u32);
});

/// void CPopulation::UpdatePedCount(ePedType, unsigned char remove)
#[no_mangle]
pub unsafe extern "C" fn G_466884(c: *mut Cpu) {
    let (kind, remove) = (((*c).x[0] as u32).wrapping_sub(4), (*c).x[1] as u8 != 0);
    if kind >= 0x13 || (0x5_7fffu32 >> kind) & 1 == 0 {
        return;
    }
    let counter = r64(G + PED_COUNTERS + kind as u64 * 8);
    w32(counter, r32(counter).wrapping_add(if remove { -1i32 as u32 } else { 1 }));
}

// bool CPopulation::CanSolicitPlayerOnFoot(int), CanSolicitPlayerInCar(int)
change!(G_4668e8, G_4668e8_orig, W0, |a| [], |c| {
    let i = c.x[0] as u32;
    c.x[0] = (i.wrapping_sub(0x11) < 3 || i == 0x2f) as u64;
});
change!(G_466904, G_466904_orig, W0, |a| [], |c| { c.x[0] = ((c.x[0] as u32 & !1) == 0x16) as u64 });
