//! Doors, drawing, pedestrian dodging, pool trimming, blow-ups and destructors of vehicles (libGame.so 2.4.379).

use crate::cpu::Cpu;
use crate::guest::{call, call_ptr, fma, sqrt};
use crate::mem::*;

const VEHICLE_DTOR: u64 = 0x7d6f70;
const VEHICLE_DELETE: u64 = 0x7cbec0;
const MATRIX_DESTROY: u64 = 0x7caa70;
const ENTITY_RENDER: u64 = 0x7ccbf0;
const SET_VEHICLE_COLOUR: u64 = 0x7d4060;
const CAN_BE_DELETED: u64 = 0x7d06f0;
const CRANE_TARGET: u64 = 0x7d2010;
const WORLD_REMOVE: u64 = 0x7ca1e0;
const COL_MODEL: u64 = 0x7cbfe0;
const TRANSFORM: u64 = 0x7caa00;
const SLOW_FOR_CAR: u64 = 0x7d2100;
const WEAVE_FOR_PED: u64 = 0x7d21a0;
const FIND_PLAYER_PED: u64 = 0x7c9de0;
const LIMIT_ANGLE: u64 = 0x7cbf70;
const ATAN2: u64 = 0x7c9280;
const POW: u64 = 0x7c91c0;
const APPLY_MOVE_FORCE: u64 = 0x7cee20;
const APPLY_TURN_FORCE: u64 = 0x7cee30;
const MULTIPLY_VECTOR_MATRIX: u64 = 0x7d0610;
const MULTIPLY_MATRIX_VECTOR: u64 = 0x7cc400;

const AUTOMOBILE_HELI_VTABLE: u64 = 0x7fcc98; // GOT
const BIKE_VTABLE: u64 = 0x7fcb78; // GOT
const MODEL_COUNT: u64 = 0x7f8fa0; // GOT
const MODELS: u64 = 0x7f8fb0; // GOT
const CAMERA: u64 = 0x7f9190; // GOT
const TIME_MS: u64 = 0x7f9208; // GOT
const TIME_STEP: u64 = 0x7f91e8; // GOT
const NO_BOAT_DRAW: u64 = 0x7f9b58; // GOT
const LIGHTING_FLAG: u64 = 0x7fa2e8; // GOT
const FRAME: u64 = 0x7f96c0; // GOT
const VEHICLE_POOL: u64 = 0x7f9720; // GOT
const SECTORS: u64 = 0x7f9838; // GOT
const SCAN_CODE: u64 = 0x7f9e10; // GOT
const INTERESTING: u64 = 0x7faf00; // GOT

/// A call with float arguments in s0..
unsafe fn floats(c: *mut Cpu, function: u64, args: &[u64], values: &[f32]) -> f32 {
    for (i, v) in values.iter().enumerate() {
        (*c).set_s(i, *v);
    }
    call(c, function, args).1
}

/// Runs `body` with 32 bytes of guest stack.
unsafe fn with_stack<R>(c: *mut Cpu, body: impl FnOnce(u64) -> R) -> R {
    let old = (*c).x[31];
    (*c).x[31] = old - 32;
    let result = body(old - 32);
    (*c).x[31] = old;
    result
}

unsafe fn model_info(this: u64) -> u64 {
    let index = r16(this + 0x7c) as i16 as i32;
    if index >= 0 && (r32(got(MODEL_COUNT)) as i32) > index {
        r64(r64(got(MODELS)) + index as u64 * 8)
    } else {
        0
    }
}

unsafe fn set_colour(c: *mut Cpu, this: u64) {
    let info = model_info(this);
    call(c, SET_VEHICLE_COLOUR, &[info, r8(this + 0x240) as u64, r8(this + 0x241) as u64]);
}

// void CBike::Render
effect!(G_4e2254, |c, a| {
    let this = a.x[0];
    let info = model_info(this);
    let (p, s) = (r8(this + 0x240) as u64, r8(this + 0x241) as u64);
    w32(this + 0x2f0, r32(got(TIME_MS)).wrapping_add(3000));
    call(c, SET_VEHICLE_COLOUR, &[info, p, s]);
    call(c, ENTITY_RENDER, &[this]);
});

// void CBoat::Render
effect!(G_4e3d7c, |c, a| {
    let this = a.x[0];
    set_colour(c, this);
    w32(this + 0x2f0, r32(got(TIME_MS)).wrapping_add(3000));
    if r8(got(NO_BOAT_DRAW)) == 0 {
        call(c, ENTITY_RENDER, &[this]);
    }
});

// void CTrain::Render
effect!(G_4f407c, |c, a| {
    call(c, ENTITY_RENDER, &[a.x[0]]);
});

// bool CVehicle::SetupLighting
effect!(G_35fc10, |c, a| {
    let this = a.x[0];
    call(c, 0x7cfb00, &[]); // ActivateDirectional
    call(c, 0x7cfb10, &[]); // SetAmbientColoursForPedsCarsAndObjects
    let flag = got(LIGHTING_FLAG);
    let scorched = r8(this + 0x5a) & 0x20 != 0;
    w8(flag, 0);
    let mut result = 0;
    if scorched {
        floats(c, 0x7cfae0, &[], &[f32::from_bits(0x3dcc_cccd)]);
        w8(flag, 1);
    } else {
        let light = with_stack(c, |v| unsafe {
            w64(v, r64(this + 0x40));
            w64(v + 8, r64(this + 0x48));
            call(c, 0x7cfb40, &[v]).1 // GenerateLightsAffectingObject
        });
        if light != 1.0 {
            floats(c, 0x7cfb50, &[], &[light]);
            result = 1;
        }
    }
    (*c).x[0] = result;
});

// bool CVehicle::CanPedExitCar(bool)
change!(G_4f9598, G_4f9598_orig, W0, |a| [], |c| {
    let this = c.x[0];
    let up = rf32(this + 0x38);
    let on_side = up >= f32::from_bits(0xbdcc_cccd) && up <= f32::from_bits(0x3dcc_cccd);
    let square = |v: f32| v * v;
    let speed = fma(rf32(this + 0x98), rf32(this + 0x98), fma(rf32(this + 0x90), rf32(this + 0x90), square(rf32(this + 0x94))));
    let limit = f32::from_bits(0x3ba3_d70a);
    let turn = f32::from_bits(0x3c23_d70a);
    let magnitude = |o: u64| {
        let v = rf32(this + o);
        if v < 0.0 { -v } else { v }
    };
    let still = |o: u64| magnitude(o) < turn;
    let result = if on_side {
        speed < limit && still(0xa0) && still(0xa4) && still(0xa8)
    } else if r32(this + 0x3a8) == 1 {
        true
    } else {
        (!(speed > limit) || c.x[1] & 1 != 0)
            && !(magnitude(0xa0) > turn)
            && !(magnitude(0xa4) > turn)
            && !(magnitude(0xa8) > turn)
    };
    c.x[0] = result as u64;
});

/// The 48 bit door flags of a ped.
unsafe fn ped_flags(ped: u64) -> u64 {
    r32(ped + 0x1c8) as u64 | (r16(ped + 0x1cc) as u64) << 32
}

// bool CVehicle::ShufflePassengersToMakeSpace
effect!(G_4f9bbc, |c, a| {
    let this = a.x[0];
    (*c).x[0] = shuffle(c, this) as u64;
});

unsafe fn shuffle(c: *mut Cpu, this: u64) -> bool {
    if r8(this + 0x290) >= r8(this + 0x294) {
        return false;
    }
    let (driver, left, right) = (this + 0x250, this + 0x258, this + 0x260);
    let flag = |o: u64, bit: u8| r8(this + o) & bit != 0;
    let free = |c: *mut Cpu, door: u64| call_ptr(c, r64(r64(this) + 0x130), &[this, door, 0]).0 & 1 != 0;
    let moved = |to: u64, from: u64, door: u16| {
        let ped = r64(from);
        w64(from, 0);
        w64(to, ped);
        w16(ped + 0x5d4, door);
        true
    };
    // The driver seat takes the ped from `from`.
    let to_driver = |from: u64| {
        if r64(driver) != 0 {
            return false;
        }
        let ped = r64(from);
        if ped_flags(ped) & (1 << 41) != 0 || flag(0x292, 4) {
            return false;
        }
        moved(driver, from, 0xb)
    };
    if r64(left) != 0 && !flag(0x292, 2) && !flag(0x293, 2) && free(c, 0x10) {
        return if r64(right) != 0 || flag(0x292, 8) { to_driver(left) } else { moved(right, left, 0xc) };
    }
    if r64(right) != 0 && !flag(0x292, 8) && !flag(0x293, 8) && free(c, 0xc) {
        return if r64(left) != 0 || flag(0x292, 2) { to_driver(right) } else { moved(left, right, 0x10) };
    }
    let ped = r64(driver);
    if ped == 0 || ped_flags(ped) & (1 << 42) != 0 || flag(0x292, 4) || flag(0x293, 4) || !free(c, 0xb) {
        return false;
    }
    if r64(left) == 0 && !flag(0x292, 2) {
        moved(left, driver, 0x10)
    } else if r64(right) == 0 && !flag(0x292, 8) {
        moved(right, driver, 0xc)
    } else {
        false
    }
}

// void CAutomobile::ProcessAutoBusDoors
effect!(G_4cd2c4, |c, a| {
    let this = a.x[0];
    let timer = this + 0x6b4;
    let now = got(TIME_MS);
    let method = |c: *mut Cpu, slot: u64, args: &[u64]| call_ptr(c, r64(r64(this) + slot), args).0;
    let set_door = |c: *mut Cpu, component: u64, door: u64, ratio: f32| {
        (*c).set_s(0, ratio);
        call_ptr(c, r64(r64(this) + 0xd8), &[this, component, door]);
    };
    let usable = |c: *mut Cpu, door: u64, bit: u8| method(c, 0x100, &[this, door]) & 1 == 0 && r8(this + 0x292) & bit == 0;
    if r32(timer) > r32(now) {
        if r32(now) <= r32(timer).wrapping_sub(500) {
            return;
        }
        for (component, door, bit) in [(0xf, 2, 1), (0xb, 3, 4)] {
            if usable(c, door, bit) {
                let shut = method(c, 0xf8, &[this, door]) & 1 != 0;
                let time = r32(now);
                let ratio = if shut {
                    w32(timer, time);
                    0.0
                } else {
                    time.wrapping_sub(r32(timer)).wrapping_add(500) as f32 / -500.0 + 1.0
                };
                set_door(c, component, door, ratio);
            }
        }
    } else if r32(this + 0x6b8) != 0 {
        for (component, door, bit) in [(0xf, 2, 1), (0xb, 3, 4)] {
            if usable(c, door, bit) {
                set_door(c, component, door, 0.0);
            }
        }
        w64(timer, 0);
    }
});

// bool CAutomobile::RcbanditCheckHitWheels
effect!(G_4cd570, |c, a| {
    let this = a.x[0];
    let (x, y) = (rf32(this + 0x40), rf32(this + 0x44));
    let cell = |v: f32| (v / 50.0 + 50.0) as i32;
    let x_high = cell(x + 2.0).min(99);
    let y_low = cell(y + -2.0).max(0);
    let y_high = cell(y + 2.0).min(99);
    let scan = got(SCAN_CODE);
    let code = r16(scan);
    let next = if code == 0xffff {
        call(c, 0x7cee70, &[]); // CWorld::ClearScanCodes
        1
    } else {
        code + 1
    };
    w16(scan, next);
    let mut hit = false;
    if y_low <= y_high {
        let x_low = cell(x + -2.0).max(0);
        'rows: for row in y_low..=y_high {
            let row = row.min(99);
            for column in x_low..=x_high {
                let index = (column.min(99) + row * 100) as i64 as u64;
                for offset in [0x28, 0x30] {
                    let list = r64(got(SECTORS)).wrapping_add(index.wrapping_mul(0x58)) + offset;
                    if call(c, 0x7d71e0, &[this, list]).0 & 0xffff != 0 {
                        hit = true;
                        break 'rows;
                    }
                }
            }
        }
    }
    (*c).x[0] = hit as u64;
});

// CPed *CAutomobile::KnockPedOutCar(eWeaponType, uint16, CPed *)
effect!(G_4c7a48, |c, a| {
    let (this, weapon, ped) = (a.x[0], a.x[1] as u32, a.x[3]);
    if ped != 0 {
        w16(ped + 0x5d4, a.x[2] as u16);
        if r32(ped + 0x3dc) == 0xb {
            let target = r64(ped + 0x448);
            if target != 0 {
                call(c, 0x7ca1c0, &[target, ped + 0x448]); // CleanUpOldReference
                w64(ped + 0x448, 0);
            }
            call(c, 0x7cd8f0, &[ped]); // ClearFollowPath
        }
        w32(ped + 0x3dc, 1);
        floats(c, 0x7c9b80, &[r64(ped + 0x70), r32(ped + 0x370) as u64, 3], &[100.0]); // BlendAnimation
        call(c, 0x7d4b50, &[0, ped]); // PedSetOutCarCB
        call(c, 0x7cd8e0, &[ped, 1]); // SetMoveState
        let (fx, fy, up) = (rf32(this + 0x20), rf32(this + 0x24), rf32(this + 0x38));
        let flat = fx == 0.0 && fy == 0.0;
        let pi = f32::from_bits(0x4049_0fdb);
        let heading = if up < 0.0 {
            let angle = if flat { pi } else { floats(c, ATAN2, &[], &[-fx, fy]) + pi };
            floats(c, LIMIT_ANGLE, &[], &[angle])
        } else if flat {
            0.0
        } else {
            floats(c, ATAN2, &[], &[-fx, fy])
        };
        floats(c, 0x7cf080, &[ped + 0x10], &[heading]); // SetHeading
        let copy_speed = || {
            for o in [0x90, 0x94, 0x98, 0x9c] {
                w32(ped + o, r32(this + o));
            }
        };
        let mut animation = 0xd;
        let mut falls = true;
        if weapon <= 0x2d {
            let bit = 1u64 << weapon;
            if bit & 0x1080_0000_0040 != 0 {
                copy_speed();
                let push = |o: u64| rf32(this + 0x10 + o) * 8.0 + rf32(this + 0x30 + o) * 4.0;
                let force = [push(0), push(4), push(8)];
                floats(c, APPLY_MOVE_FORCE, &[ped], &force);
                animation = 0x17;
            } else if bit & 0x2000_0000_0001 != 0 {
                copy_speed();
                w64(ped + 0x690, this);
                falls = weapon != 0;
                animation = 0xa9;
            }
        }
        if falls {
            call(c, 0x7d04c0, &[ped, 1000, animation, 0]); // SetFall
            w32(ped + 0x5d0, 0);
            w64(ped + 0x1c0, r64(ped + 0x1c0) & !1);
        }
        w64(ped + 0x610, 0);
    }
    (*c).x[0] = ped;
});

// void CCarCtrl::RemoveCarsIfThePoolGetsFull
effect!(G_3b52e0, |c, _a| {
    if r32(got(FRAME)) & 7 != 2 {
        return;
    }
    let pool = r64(got(VEHICLE_POOL));
    let size = r32(pool + 0x10) as i32;
    let used = (0..size.max(0) as u64).filter(|&i| r8(r64(pool + 8) + i) & 0x80 == 0).count() as i32;
    if size.wrapping_sub(used) > 7 || size == 0 {
        return;
    }
    let mut farthest = 0;
    let mut best = 0.0f32;
    let mut i = size.wrapping_sub(1);
    while i != 0 {
        let index = i as i64 as u64;
        i = i.wrapping_sub(1);
        if r8(r64(pool + 8).wrapping_add(index)) & 0x80 != 0 {
            continue;
        }
        let car = r64(pool).wrapping_add(index.wrapping_mul(0x7b0));
        let interesting = got(INTERESTING);
        if car == 0 || r64(interesting) == car || r64(interesting + 8) == car || r8(car + 0x2cd) & 8 != 0 {
            continue;
        }
        if call(c, CAN_BE_DELETED, &[car]).0 & 0xff == 0 || call(c, CRANE_TARGET, &[car]).0 & 1 != 0 {
            continue;
        }
        let camera = got(CAMERA);
        let dy = rf32(camera + 0x34) - rf32(car + 0x44);
        let dx = rf32(camera + 0x30) - rf32(car + 0x40);
        let dz = rf32(camera + 0x38) - rf32(car + 0x48);
        let distance = sqrt(fma(dz, dz, fma(dx, dx, dy * dy)));
        if distance > best {
            best = distance;
            farthest = car;
        }
    }
    if farthest != 0 {
        call(c, WORLD_REMOVE, &[farthest]);
        call_ptr(c, r64(r64(farthest) + 0x18), &[farthest]);
    }
});

/// a * b + c in one rounding, double precision.
fn fma64(a: f64, b: f64, c: f64) -> f64 {
    #[target_feature(enable = "fma")]
    unsafe fn inner(a: f64, b: f64, c: f64) -> f64 {
        use core::arch::x86_64::*;
        _mm_cvtsd_f64(_mm_fmadd_sd(_mm_set_sd(a), _mm_set_sd(b), _mm_set_sd(c)))
    }
    unsafe { inner(a, b, c) }
}

/// |a - b| as the original computes it.
fn gap(a: f32, b: f32) -> f32 {
    let d = a - b;
    if d < 0.0 { -d } else { d }
}

// void CCarCtrl::SlowCarDownForCarsSectorList(CPtrList &, CVehicle *, float, float, float, float, float *, float)
effect!(G_3b6660, |c, a| {
    let (list, car, speed) = (a.x[0], a.x[1], a.x[2]);
    let [min_x, min_y, max_x, max_y, limit] = [a.s(0), a.s(1), a.s(2), a.s(3), a.s(4)];
    let mut node = r64(list);
    while node != 0 {
        let ent = r64(node);
        node = r64(node + 0x10);
        if ent == car {
            continue;
        }
        let scan = r16(got(SCAN_CODE));
        if r16(ent + 0x78) == scan || r8(ent + 0x59) & 2 == 0 {
            continue;
        }
        let index = r16(ent + 0x7c) as i16 as i64 as u64;
        w16(ent + 0x78, scan);
        let col = call(c, COL_MODEL, &[r64(r64(got(MODELS)).wrapping_add(index.wrapping_mul(8)))]).0;
        let (x, y, z) = with_stack(c, |out| unsafe {
            w64(out + 16, r64(col));
            w32(out + 24, r32(col + 8));
            (*c).x[8] = out;
            call(c, TRANSFORM, &[ent + 0x10, out + 16]);
            (rf32(out), rf32(out + 4), rf32(out + 8))
        });
        if x > min_x && x < max_x && y > min_y && y < max_y && gap(z, rf32(car + 0x48)) < 5.0 {
            floats(c, SLOW_FOR_CAR, &[ent, car, speed], &[limit]);
        }
    }
});

// void CCarCtrl::WeaveThroughPedsSectorList
effect!(G_3b7e70, |c, a| {
    let (list, car, skip, left, right) = (a.x[0], a.x[1], a.x[2], a.x[3], a.x[4]);
    let [min_x, min_y, max_x, max_y] = [a.s(0), a.s(1), a.s(2), a.s(3)];
    let mut node = r64(list);
    while node != 0 {
        let ped = r64(node);
        node = r64(node + 0x10);
        let scan = r16(got(SCAN_CODE));
        if r16(ped + 0x78) == scan || r8(ped + 0x59) & 2 == 0 || ped == skip {
            continue;
        }
        let x = rf32(ped + 0x40);
        w16(ped + 0x78, scan);
        if !(x > min_x && x < max_x) {
            continue;
        }
        let y = rf32(ped + 0x44);
        if y > min_y && y < max_y && gap(rf32(ped + 0x48), rf32(car + 0x48)) < 4.0 && r64(ped + 0x5f0) != car && r64(ped + 0x8a8) != car {
            call(c, WEAVE_FOR_PED, &[ped, car, left, right]);
        }
    }
});

// void CCarCtrl::WeaveForPed(CEntity *, CVehicle *, float *, float *)
effect!(G_3b8300, |c, a| {
    let (ped, car, left, right) = (a.x[0], a.x[1], a.x[2], a.x[3]);
    if r8(car + 0x1c6) == 3 && call(c, FIND_PLAYER_PED, &[]).0 == ped {
        return;
    }
    let dx = rf32(ped + 0x40) - rf32(car + 0x40);
    let dy = rf32(ped + 0x44) - rf32(car + 0x44);
    let mut angle = floats(c, ATAN2, &[], &[dy, dx]);
    let distance = sqrt(fma(dx, dx, dy * dy));
    if angle < 0.0 {
        angle += f32::from_bits(0x40c9_0fdb);
    }
    let index = r16(car + 0x7c) as i16 as i64 as u64;
    let col = call(c, COL_MODEL, &[r64(r64(got(MODELS)).wrapping_add(index.wrapping_mul(8)))]).0;
    let width = fma(rf32(col + 0x20), f32::from_bits(0x4019_999a), f32::from_bits(0x3f4c_cccd)) / distance;
    let half = width * 0.5;
    let offset = floats(c, LIMIT_ANGLE, &[], &[angle - rf32(left)]);
    if gap(offset, 0.0) < half {
        let v = floats(c, LIMIT_ANGLE, &[], &[fma(width, -0.5, angle)]);
        wf32(left, v);
    }
    let offset = floats(c, LIMIT_ANGLE, &[], &[angle - rf32(right)]);
    if gap(offset, 0.0) < half {
        let v = floats(c, LIMIT_ANGLE, &[], &[fma(width, 0.5, angle)]);
        wf32(right, v);
    }
});

// void CBike::BlowUpCar(CEntity *)
effect!(G_4e291c, |c, a| {
    let (this, by) = (a.x[0], a.x[1]);
    if r8(this + 0x2cf) & 0x40 == 0 {
        return;
    }
    let flags = r64(this + 0x58);
    if flags & 0x1f0 == 0x50 {
        return;
    }
    let lift = rf32(this + 0x98) + f32::from_bits(0x3e05_1eb8);
    let handling = r16(this + 0x604);
    w32(this + 0x2e0, 0);
    let (x, y, z) = (rf32(this + 0x40), rf32(this + 0x44), rf32(this + 0x48));
    w16(this + 0x2fe, 0);
    w16(this + 0x604, handling & !0x100);
    wf32(this + 0x98, lift);
    w64(this + 0x58, (flags & 0xffff_ffff_ffff_fe1f) | 0x20_0050);
    floats(c, 0x7cc660, &[got(CAMERA)], &[f32::from_bits(0x3f33_3333), x, y, z]); // CamShake
    call(c, 0x7d7270, &[this, by]); // KillPedsInVehicle
    w32(this + 0x2cd, r32(this + 0x2cd) & !0x50);
    call(c, 0x7d1f30, &[this, 0]); // ChangeLawEnforcerState
    let tenth = f32::from_bits(0x3dcc_cccd);
    let random = |c: *mut Cpu| call(c, 0x7c92d0, &[]).1;
    let first = random(c);
    let forward = fma(first, tenth, tenth);
    let second = random(c);
    let side = fma(second, tenth, tenth);
    let dx = if random(c) <= 0.5 { fma(-first, tenth, -tenth) } else { forward };
    let dy = if random(c) <= 0.5 { fma(-second, tenth, -tenth) } else { side };
    with_stack(c, |v| unsafe {
        wf32(v, rf32(this + 0x40) + dx);
        wf32(v + 4, rf32(this + 0x44) + dy);
        wf32(v + 8, rf32(this + 0x48) + 0.0);
        wf32(v + 12, 1.0);
        call(c, 0x7d2d60, &[this, by, 3, v, 0, 1, 1, 0]); // AddExplosion
    });
    call(c, 0x7d2420, &[this]); // RegisterCarBlownUpByPlayer
});

// void CBoat::ApplyWaterResistance
effect!(G_4e6378, |c, a| {
    let this = a.x[0];
    let (matrix, speed) = (this + 0x10, this + 0x90);
    let factor = rf32(r64(this + 0x188) + 0xb4);
    let immersion = rf32(this + 0x46c);
    let drag = r64(this + 0x428);
    let k = immersion * (factor * f32::from_bits(0x3a83_126f) * immersion);
    let along = fma(rf32(this + 0x98), rf32(this + 0x28), fma(rf32(speed), rf32(this + 0x20), rf32(this + 0x94) * rf32(this + 0x24)));
    let scaled = rf32(this + 0xf0) * k * fma(along, along, f32::from_bits(0x3d4c_cccd)) + 1.0;
    let inverse = 1.0 / gap(scaled, 0.0);
    let step = rf32(got(TIME_STEP)) * 0.5;
    let p1 = floats(c, POW, &[], &[rf32(drag + 0x24) * inverse, step]);
    let p2 = floats(c, POW, &[], &[rf32(drag + 0x28) * inverse, step]);
    let p3 = floats(c, POW, &[], &[rf32(drag + 0x2c) * inverse, step]);
    with_stack(c, |out| unsafe {
        (*c).x[8] = out;
        call(c, MULTIPLY_VECTOR_MATRIX, &[speed, matrix]);
        let y = p2 * rf32(out + 4);
        let x = rf32(out) * p1;
        let z = p3 * rf32(out + 8);
        let w = r32(out + 12);
        wf32(speed, x);
        wf32(this + 0x98, z);
        w32(this + 0x9c, w);
        let lost = (p2 + -1.0) * y;
        wf32(this + 0x94, y);
        (*c).x[8] = out;
        call(c, MULTIPLY_MATRIX_VECTOR, &[matrix, speed]);
        let torque = lost * rf32(this + 0xf0);
        let force = [
            rf32(this + 0x20) * torque,
            torque * rf32(this + 0x24),
            torque * rf32(this + 0x28),
            -rf32(this + 0x30),
            -rf32(this + 0x34),
            -rf32(this + 0x38),
        ];
        let (low, high) = (r64(out), r64(out + 8));
        w64(speed, low);
        w64(speed + 8, high);
        floats(c, APPLY_TURN_FORCE, &[this], &force);
    });
    let z = rf32(this + 0x98);
    let damped = (fma64((1.0 - p3) as f64, 0.5, p3 as f64) * z as f64) as f32;
    wf32(this + 0x98, if z > 0.0 { p3 * z } else { damped });
});

unsafe fn destroy(c: *mut Cpu, this: u64, delete: bool) {
    call(c, VEHICLE_DTOR, &[this]);
    if delete {
        call(c, VEHICLE_DELETE, &[this]);
    }
}

unsafe fn destroy_heli(c: *mut Cpu, this: u64, delete: bool) {
    w64(this, got(AUTOMOBILE_HELI_VTABLE) + 0x10);
    destroy(c, this, delete);
}

unsafe fn destroy_bike(c: *mut Cpu, this: u64, delete: bool) {
    w64(this, got(BIKE_VTABLE) + 0x10);
    if r8(this + 0x448) & 1 != 0 {
        let matrix = r64(this + 0x440);
        if matrix != 0 {
            call(c, MATRIX_DESTROY, &[matrix]);
        }
    }
    destroy(c, this, delete);
}

effect!(G_4ee2a4, |c, a| { destroy_heli(c, a.x[0], false) }); // CHeli
effect!(G_4ee2b8, |c, a| { destroy_heli(c, a.x[0], true) });
effect!(G_4d983c, |c, a| { destroy_bike(c, a.x[0], false) }); // CBike
effect!(G_4d9884, |c, a| { destroy_bike(c, a.x[0], true) });
effect!(G_4f3c60, |c, a| { destroy(c, a.x[0], false) }); // CTrain
effect!(G_4f3c64, |c, a| { destroy(c, a.x[0], true) });
effect!(G_4e3af0, |c, a| { destroy(c, a.x[0], false) }); // CBoat
effect!(G_4e3af4, |c, a| { destroy(c, a.x[0], true) });
effect!(G_4c4b10, |c, a| { destroy(c, a.x[0], false) }); // CAutomobile
effect!(G_4c4b14, |c, a| { destroy(c, a.x[0], true) });

// void CAutomobile::HideAllComps
change!(G_4c5e7c, G_4c5e7c_orig, None, |a| [], |c| {});
