//! Small functions of CVehicle, CAutomobile, CBike, CBoat, CHeli and CTrain (libGame.so 2.4.379).

use crate::cpu::Cpu;
use crate::guest::{call, call_ptr};
use crate::mem::*;

const ELEMENT_ALPHA_CALLBACK: u64 = 0x7fcda0; // GOT
const OBJECT_CALLBACK: u64 = 0x7fcaa8; // GOT
const LIGHTING_FLAG: u64 = 0x7fa2e8; // GOT
const TIME_STEP: u64 = 0x7f91e8; // GOT
const AUDIO: u64 = 0x7f9098; // GOT
const CAMERA: u64 = 0x7f9190; // GOT
const TIME_MS: u64 = 0x7f9208; // GOT
const PLAYER_STORE: u64 = 0x7f9060; // GOT
const MODEL_COUNT: u64 = 0x7f8fa0; // GOT
const MODELS: u64 = 0x7f8fb0; // GOT
const HELI_TIMER: u64 = 0x7fcca0; // GOT
const HELIS: u64 = 0x7fcca8; // GOT
const HELI_ACTIVE: u64 = 0x7fccb0; // GOT
const HELI_BYTE: u64 = 0x7fccb8; // GOT
const HELI_WORD: u64 = 0x7fccc0; // GOT
const HELI_MODEL_DATA: u64 = 0x7f9348; // GOT
const SWAT_X: u64 = 0x235ca0;
const SWAT_Y: u64 = 0x235830;

const REMOVE_LIGHTS: u64 = 0x7cfb20;
const RESET_COLOURS: u64 = 0x7cfb30;
const SET_AMBIENT: u64 = 0x7cf9b0;
const DEACTIVATE_DIRECTIONAL: u64 = 0x7cf9a0;
const FOR_ALL_MATERIALS: u64 = 0x7ccee0;
const GET_GROUP_ALPHA: u64 = 0x7cfa10;
const SET_GROUP_ALPHA: u64 = 0x7d1f40;
const PLAY_ONE_SHOT: u64 = 0x7cb710;
const FIND_PLAYER_PED: u64 = 0x7c9de0;
const WANTS_WEAPON: u64 = 0x7d2ea0;
const GIVE_WEAPON: u64 = 0x7c9df0;
const GRANT_AMMO: u64 = 0x7d2e80;
const SET_DELETABLE: u64 = 0x7c9e30;
const GET_PAD: u64 = 0x7c9f00;
const CAR_GUN_FIRED: u64 = 0x7cc330;
const FIRE_GUNS: u64 = 0x7d2280;
const SINCOSF: u64 = 0x7c9270;
const ATAN2F: u64 = 0x7c9280;
const DOOR_CLOSED: u64 = 0x7d6fa0;
const DOOR_STATUS: u64 = 0x7caa60;
const DOOR_OPEN_ANGLE: u64 = 0x7d7220;
const SPAWN_COMPONENT: u64 = 0x7d7050;
const FOR_ALL_OBJECTS: u64 = 0x7d5310;
const SET_DOOR_STATUS: u64 = 0x7d3f00;
const VEHICLE_SET_MODEL: u64 = 0x7d6f90;
const ENTITY_SET_MODEL: u64 = 0x7ccbc0;
const FILL_NODE_ARRAY: u64 = 0x7d5a10;
const NODE_LTM: u64 = 0x7d0ed0;
const WORLD_REMOVE: u64 = 0x7ca1e0;
const WORLD_ADD: u64 = 0x7ca310;
const PLAYER_COORS: u64 = 0x7c9e40;
const DUST: u64 = 0x7d3d80;
const STORE_SHADOW: u64 = 0x7d6470;
const PRE_RENDER_ALWAYS: u64 = 0x7d7510;

const PI: f32 = f32::from_bits(0x4049_0fdb);
const TAU: f32 = f32::from_bits(0x40c9_0fdb);

fn fma64(a: f64, b: f64, c: f64) -> f64 {
    #[target_feature(enable = "fma")]
    unsafe fn inner(a: f64, b: f64, c: f64) -> f64 {
        use core::arch::x86_64::*;
        _mm_cvtsd_f64(_mm_fmadd_sd(_mm_set_sd(a), _mm_set_sd(b), _mm_set_sd(c)))
    }
    unsafe { inner(a, b, c) }
}

// void CVehicle::RemoveLighting(bool)
effect!(G_35fcc4, |c, a| {
    if r8(a.x[0] + 0x5a) & 0x20 == 0 {
        call(c, REMOVE_LIGHTS, &[a.x[0]]);
        if a.x[1] & 1 != 0 {
            call(c, RESET_COLOURS, &[]);
        }
    }
    w8(got(LIGHTING_FLAG), 0);
    call(c, SET_AMBIENT, &[]);
    call(c, DEACTIVATE_DIRECTIONAL, &[]);
});

// void CVehicle::SetComponentElementAlpha(RslElement *, int)
effect!(G_4fbea4, |c, a| {
    let geometry = r64(a.x[1] + 0x28);
    w8(geometry + 2, r8(geometry + 2) | 0x40);
    call(c, FOR_ALL_MATERIALS, &[geometry, got(ELEMENT_ALPHA_CALLBACK), a.w(2) as i32 as i64 as u64]);
});

// void CVehicle::UpdateElementGroupAlpha
effect!(G_4fbec8, |c, a| {
    let this = a.x[0];
    let alpha = call(c, GET_GROUP_ALPHA, &[r64(this + 0x70)]).0 as u32 as i32;
    let value = if r8(this + 0x2cf) & 8 == 0 {
        if alpha > 0xfe { alpha } else { alpha.min(0xef) + 0x10 }
    } else {
        alpha.wrapping_sub(8).max(0)
    };
    call(c, SET_GROUP_ALPHA, &[r64(this + 0x70), value as u32 as u64]);
});

// void CVehicle::ProcessDelayedExplosion
effect!(G_4f8844, |c, a| {
    let this = a.x[0];
    let old = r16(this + 0x2fe) as u32;
    if old == 0 {
        return;
    }
    let step = crate::guest::fcvtzu(rf32(got(TIME_STEP)) * f32::from_bits(0x4185_5555));
    let kind = r32(this + 0x3a8);
    let mut left = if old > step { old - step } else { 0 };
    w16(this + 0x2fe, left as u16);
    if kind == 0 && r16(this + 0x6a5) & 7 == 4 && (left ^ old) & 0xffff >= 0x200 {
        (*c).set_s(0, 0.0);
        call(c, PLAY_ONE_SHOT, &[got(AUDIO), r32(this + 0x84) as u64, 0x1d]);
        left = r16(this + 0x2fe) as u32;
    }
    if left & 0xffff == 0 {
        call_ptr(c, r64(r64(this) + 0x118), &[this, r64(this + 0x300)]);
    }
});

// void CVehicle::RemovePassenger(CPed *)
extern "C" {
    fn G_4f8b24_orig(c: *mut crate::cpu::Cpu);
}
// not change!: a test that records this call has to skip the verify run too
#[no_mangle]
pub unsafe extern "C" fn G_4f8b24(c: *mut crate::cpu::Cpu) {
    if crate::porttest_hook(0x4f8b24, c) {
        return;
    }
    let this = (*c).x[0];
    let regions: &[(u64, usize)] = &[(this + 0x250, 0x41)];
    crate::verify::port_regions(c, G_4f8b24_orig, crate::verify::Ret::None, regions, |c| unsafe {
        let (this, ped) = (c.x[0], c.x[1]);
        let seats = if r32(this + 0x3a8) == 2 { 8 } else { r8(this + 0x294) as u64 };
        for i in 0..seats {
            if r64(this + 0x250 + i * 8) == ped {
                w64(this + 0x250 + i * 8, 0);
                w8(this + 0x290, r8(this + 0x290).wrapping_sub(1));
                break;
            }
        }
    });
}

// void CVehicle::RemoveDriver
effect!(G_4f8ddc, |c, a| {
    let this = a.x[0];
    let flags = r64(this + 0x58);
    let driver = r64(this + 0x248);
    w8(this + 0x2d1, 0xff);
    w64(this + 0x58, flags & !0x1f0 | 0x40);
    if driver == call(c, FIND_PLAYER_PED, &[]).0 && r16(this + 0x7c) == 0x9d && r8(r64(got(PLAYER_STORE)) + 0x22b8) == 1 {
        if r8(this + 0x2cd) & 0x80 != 0 {
            let wants = call(c, WANTS_WEAPON, &[r64(this + 0x248), 0x13, 1]).0;
            if wants & 1 != 0 {
                call(c, GIVE_WEAPON, &[r64(this + 0x248), 0x13, 5, 1]);
            } else {
                call(c, GRANT_AMMO, &[r64(this + 0x248), 0x13, 5]);
            }
            w32(this + 0x2cd, r32(this + 0x2cd) & !0x80);
        }
        call(c, SET_DELETABLE, &[0x115]);
    }
    w64(this + 0x248, 0);
});

// void CVehicle::DoFixedMachineGuns
effect!(G_513fa8, |c, a| {
    let this = a.x[0];
    let camera = got(CAMERA);
    let mode = r32(camera + r8(camera + 0x8f) as u64 * 0x298 + 0x1d8);
    if mode != 3 {
        return;
    }
    let pad = call(c, GET_PAD, &[0]).0;
    if call(c, CAR_GUN_FIRED, &[pad]).0 & 1 != 0 && r16(this + 0x2d2) & 2 == 0 {
        call(c, FIRE_GUNS, &[this]);
    } else if r32(got(TIME_MS)) > r32(this + 0x2f4).wrapping_add(0x578) {
        w8(this + 0x2d5, 0x14);
    }
});

/// CAutomobile::SetComponentRotation and CBike's: turns a node about z, keeping its position.
unsafe fn set_rotation(c: *mut Cpu, nodes: u64) {
    let (this, id, rotation) = ((*c).x[0], (*c).w(1) as i32 as i64, (*c).x[2]);
    let angle = rf32(rotation + 8) * PI / 180.0;
    let node = r64(this.wrapping_add((id * 8) as u64).wrapping_add(nodes));
    let (mut sin, mut cos) = (0.0f32, 0.0f32);
    (*c).set_s(0, angle);
    call(c, SINCOSF, &[core::ptr::addr_of_mut!(sin) as u64, core::ptr::addr_of_mut!(cos) as u64]);
    let (sin, cos) = (core::ptr::read_volatile(&sin), core::ptr::read_volatile(&cos));
    let m = node.wrapping_add(0x20);
    if m == 0 {
        return;
    }
    let (x, y, z) = (rf32(node + 0x50), rf32(node + 0x54), rf32(node + 0x58));
    w32(node + 0x28, 0);
    wf32(node + 0x20, cos);
    wf32(node + 0x24, sin);
    w32(node + 0x38, 0);
    w64(node + 0x40, 0);
    wf32(node + 0x30, -sin);
    wf32(node + 0x34, cos);
    wf32(node + 0x48, 1.0);
    wf32(node + 0x50, x + 0.0);
    wf32(node + 0x54, y + 0.0);
    wf32(node + 0x58, z + 0.0);
}
// void CAutomobile::SetComponentRotation(int, CVector), void CBike::SetComponentRotation(int, CVector)
effect!(G_4c5a1c, |c, a| { set_rotation(c, 0x4c0) });
effect!(G_4d9974, |c, a| { set_rotation(c, 0x3b0) });

// bool CAutomobile::IsDoorClosed(eDoors)
effect!(G_4c64a4, |c, a| {
    (*c).x[0] = call(c, DOOR_CLOSED, &[a.x[0] + a.w(1) as u64 * 0x28 + 0x3cc]).0;
});

/// The common part of TellHeliToGoToCoors and TellPlaneToGoToCoors. Returns the new orientation, if unset.
unsafe fn go_to(c: *mut Cpu, mission: u8) -> Option<f32> {
    let this = (*c).x[0];
    let (x, y, z) = ((*c).s(0), (*c).s(1), (*c).s(2));
    let flags = r64(this + 0x58);
    wf32(this + 0x1dc, x);
    let old = rf32(this + 0x6e8);
    wf32(this + 0x1e0, y);
    w8(this + 0x1c6, mission);
    wf32(this + 0x1e4, z);
    w8(this + 0x1d0, (*c).w(1) as u8);
    w64(this + 0x58, flags & !0x1f0 | 0x30);
    if old != 0.0 {
        return None;
    }
    (*c).set_s(0, rf32(this + 0x24));
    (*c).set_s(1, rf32(this + 0x20));
    let r = call(c, ATAN2F, &[]).1;
    Some(if r < 0.0 { r + TAU } else { r })
}
// void CAutomobile::TellHeliToGoToCoors(float, float, float, unsigned char)
effect!(G_4c7c54, |c, a| {
    if let Some(angle) = go_to(c, 0x14) {
        let mut angle = angle + PI;
        while angle > TAU {
            angle += -TAU;
        }
        wf32(a.x[0] + 0x6e8, angle);
    }
});
// void CAutomobile::TellPlaneToGoToCoors(float, float, float, unsigned char)
effect!(G_4c7d18, |c, a| {
    if let Some(angle) = go_to(c, 0x16) {
        wf32(a.x[0] + 0x6e8, angle);
    }
});

// void CAutomobile::SetHeliOrientation(float), void CAutomobile::ClearHeliOrientation
change!(G_4c7d04, G_4c7d04_orig, None, |a| [(a.x[0] + 0x788, 4)], |c| { w32(c.x[0] + 0x788, c.v[0][0] as u32) });
change!(G_4c7d0c, G_4c7d0c_orig, None, |a| [(a.x[0] + 0x788, 4)], |c| { wf32(c.x[0] + 0x788, -1.0) });

// CObject *CAutomobile::RemoveBonnetInPedCollision
effect!(G_4cf0dc, |c, a| {
    let this = a.x[0];
    let mut result = 0;
    if call(c, DOOR_STATUS, &[this + 0x3b0, 0]).0 as u32 == 2 {
        let angle = rf32(this + 0x3d8);
        if angle > call(c, DOOR_OPEN_ANGLE, &[this + 0x3cc]).1 * f32::from_bits(0x3ecc_cccd) {
            result = call(c, SPAWN_COMPONENT, &[this, 0x11, 2]).0;
            w32(this + 0x2cd, r32(this + 0x2cd) | 0x20000);
            call(c, FOR_ALL_OBJECTS, &[r64(this + 0x548), got(OBJECT_CALLBACK), 0]);
            call(c, SET_DOOR_STATUS, &[this + 0x3b0, 0, 3]);
        }
    }
    (*c).x[0] = result;
});

// float CAutomobile::GetHeightAboveRoad, float CBike::GetHeightAboveRoad
change!(G_4d8dd0, G_4d8dd0_orig, S0, |a| [], |c| { c.set_s(0, rf32(c.x[0] + 0x6dc)) });
change!(G_4e37d0, G_4e37d0_orig, S0, |a| [], |c| { c.set_s(0, rf32(c.x[0] + 0x5d0)) });

// void CBike::PlayHornIfNecessary
effect!(G_4deeec, |c, a| {
    if r8(a.x[0] + 0x1d8) & 3 != 0 {
        call_ptr(c, r64(r64(a.x[0]) + 0x148), &[a.x[0]]);
    }
});

// CBike::IsDoorReady, IsDoorFullyOpen, IsDoorClosed, IsDoorMissing; CBoat::IsComponentPresent
change!(G_4e37a8, G_4e37a8_orig, W0, |a| [], |c| { c.x[0] = 1 });
change!(G_4e37b0, G_4e37b0_orig, W0, |a| [], |c| { c.x[0] = 0 });
change!(G_4e37b8, G_4e37b8_orig, W0, |a| [], |c| { c.x[0] = 0 });
change!(G_4e37c0, G_4e37c0_orig, W0, |a| [], |c| { c.x[0] = 1 });
change!(G_4e3ba0, G_4e3ba0_orig, W0, |a| [], |c| { c.x[0] = 1 });

/// SetModelIndex of boats, helicopters and trains: the old nodes are forgotten and looked up again.
unsafe fn set_model(c: *mut Cpu, base: u64, nodes: u64, bytes: usize) {
    let (this, model) = ((*c).x[0], (*c).x[1]);
    call(c, base, &[this, model]);
    let group = r64(this + 0x70);
    core::ptr::write_bytes((this + nodes) as *mut u8, 0, bytes);
    call(c, FILL_NODE_ARRAY, &[group, this + nodes]);
}
effect!(G_4e3b18, |c, a| { set_model(c, VEHICLE_SET_MODEL, 0x3c0, 0x40) }); // CBoat
effect!(G_4ee2ec, |c, a| { set_model(c, ENTITY_SET_MODEL, 0x3b0, 0x40) }); // CHeli
effect!(G_4f3c88, |c, a| { set_model(c, VEHICLE_SET_MODEL, 0x400, 0x18) }); // CTrain

// void CBoat::GetComponentWorldPosition(int, CVector &)
effect!(G_4e3b68, |c, a| {
    let node = r64(a.x[0].wrapping_add((a.w(1) as i32 as i64 * 8) as u64) + 0x3c0);
    let matrix = call(c, NODE_LTM, &[node]).0;
    let (xy, z) = (r64(matrix + 0x30), r32(matrix + 0x38));
    w64(a.x[2], xy);
    w32(a.x[2] + 8, z);
});

// void CBoat::PruneWakeTrail
change!(G_4e6200, G_4e6200_orig, None, |a| [(a.x[0] + 0x486, 2), (a.x[0] + 0x588, 0x80)], |c| {
    let this = c.x[0];
    let step = got(TIME_STEP);
    for i in 0..32 {
        let age = rf32(this + 0x588 + i * 4);
        if !(age > 0.0) {
            w16(this + 0x486, i as u16);
            break;
        }
        let step = rf32(step);
        if age > step {
            wf32(this + 0x588 + i * 4, age - step);
        } else {
            w32(this + 0x588 + i * 4, 0);
            w16(this + 0x486, i as u16);
            break;
        }
    }
});

// void CBoat::Teleport(CVector)
effect!(G_4e6574, |c, a| {
    call(c, WORLD_REMOVE, &[a.x[0]]);
    crate::playerveh::place(a.x[0], a.x[1]);
    call(c, WORLD_ADD, &[a.x[0]]);
});

// void CHeli::PreRender
effect!(G_4ee320, |c, a| {
    let this = a.x[0];
    let height = rf32(this + 0x48);
    let mut coors = [0.0f32; 4];
    let out = core::ptr::addr_of_mut!(coors) as u64;
    (*c).x[8] = out;
    call(c, PLAYER_COORS, &[]);
    let above = height - rf32(out + 8) + -1.0 + -10.0;
    let strength = fma64(above as f64, f64::from_bits(0x3fd3_3333_3333_3333), 10.0) as f32;
    (*c).x[8] = out;
    call(c, PLAYER_COORS, &[]);
    let count = crate::guest::fma(rf32(got(TIME_STEP)), -4.0, 16.0);
    let count = if count.is_nan() { count } else { count.max(2.0) };
    (*c).set_s(0, strength);
    (*c).set_s(1, rf32(out + 8));
    call(c, DUST, &[this, count as i32 as u32 as u64]);
    call(c, STORE_SHADOW, &[this, 2]);
});

// CVector CHeli::FindSwatPositionRelativeToHeli(int)
change!(G_4f0068, G_4f0068_orig, None, |a| [(a.x[8], 16)], |c| {
    let i = c.w(0);
    let (x, y, z) = if i <= 3 {
        (rf32(G + SWAT_X + i as u64 * 4), rf32(G + SWAT_Y + i as u64 * 4), -0.5)
    } else {
        (0.0, 0.0, 0.0)
    };
    for (k, v) in [x, y, z, 1.0].iter().enumerate() {
        wf32(c.x[8] + k as u64 * 4, *v);
    }
});

// void CHeli::InitHelis
effect!(G_4f00b4, |c, a| {
    w16(got(HELI_TIMER), 0);
    core::ptr::write_bytes(got(HELIS) as *mut u8, 0, 32);
    w8(got(HELI_ACTIVE), 0);
    w8(got(HELI_BYTE), 0);
    w32(got(HELI_WORD), 0);
    if (r32(got(MODEL_COUNT)) as i32) < 200 {
        return;
    }
    let model = r64(r64(got(MODELS)) + 199 * 8);
    if model != 0 && r8(model + 0x28) == 6 && r32(model + 0x5c) == 3 {
        w8(model + 0x2a, 0);
        w64(model + 0x30, r64(got(HELI_MODEL_DATA)).wrapping_add(0x80));
    }
});

// void CHeli::ActivateHeli(bool)
change!(G_4f0f14, G_4f0f14_orig, None, |a| [(got(HELI_ACTIVE), 1)], |c| { w8(got(HELI_ACTIVE), c.x[0] as u8) });

// void CHeli::SpecialHeliPreRender
effect!(G_4f1848, |c, a| {
    let helis = got(HELIS);
    for i in 0..4 {
        let heli = r64(helis + i * 8);
        if heli != 0 {
            call(c, PRE_RENDER_ALWAYS, &[heli]);
        }
    }
});

// void CTrain::TrainHitStuff(CPtrList &)
effect!(G_4f6318, |c, a| {
    let this = a.x[0];
    let mut node = r64(a.x[1]);
    while node != 0 {
        let entity = r64(node);
        node = r64(node + 0x10);
        if entity == this || !((rf32(this + 0x48) - rf32(entity + 0x48)).abs() < 1.5) {
            continue;
        }
        let health = r16(entity + 0x182);
        w8(entity + 0x129, 0);
        let flags = r64(entity + 0x58);
        w16(entity + 0x182, health | 0x40);
        w64(entity + 0x58, flags | 0x10000);
    }
});

// void CTrain::AddPassenger(CPed *)
extern "C" {
    fn G_4f6374_orig(c: *mut crate::cpu::Cpu);
}
// not change!: a test that records this call has to skip the verify run too
#[no_mangle]
pub unsafe extern "C" fn G_4f6374(c: *mut crate::cpu::Cpu) {
    if crate::porttest_hook(0x4f6374, c) {
        return;
    }
    let this = (*c).x[0];
    let regions: &[(u64, usize)] = &[(this + 0x250, 0x41)];
    crate::verify::port_regions(c, G_4f6374_orig, crate::verify::Ret::None, regions, |c| unsafe {
        let (this, ped) = (c.x[0], c.x[1]);
        let seat = r16(ped + 0x5d4) as u64;
        let free = if (seat as u32).wrapping_sub(2) <= 2 && r64(this + 0x250 + seat * 8) == 0 {
            Some(seat)
        } else {
            (0..5).find(|i| r64(this + 0x250 + i * 8) == 0)
        };
        if let Some(i) = free {
            w64(this + 0x250 + i * 8, ped);
            w8(this + 0x290, r8(this + 0x290).wrapping_add(1));
        }
    });
}
