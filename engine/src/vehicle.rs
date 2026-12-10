//! CVehicle, CAutomobile and CBike state queries, rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! CVehicle (see physics.rs for the CEntity / CPhysical part): +0x188 handling data, +0x242/+0x243 u8 roof state,
//! +0x244 u16 alarm timer (ms), +0x248 driver, +0x250..+0x288 eight passengers, +0x290 u8, +0x294 u8 passenger limit,
//! +0x310 u32 door lock, +0x32c u32 horn timer, +0x3a8 u32 vehicle type (5: bike).

use crate::cpu::Cpu;
use crate::guest::{call, fcvtzu, fma};
use crate::mem::*;
use crate::verify::{self, Ret};

const GET_COL_MODEL: u64 = 0x469e34;
const GOT_MODEL_INFO: u64 = 0x7f8fb0; // CModelInfo::ms_modelInfoPtrs
const GOT_MODEL_COUNT: u64 = 0x7f8fa0;
const GOT_TIME_STEP: u64 = 0x7f91e8; // CTimer::ms_fTimeStep
const APPEARANCE_TABLE: u64 = 0x23e8e8;

const BIKE: u32 = 5;

unsafe fn passenger(v: u64, i: u64) -> u64 {
    r64(v + 0x250 + 8 * i)
}

unsafe fn speed_sq(p: u64) -> f32 {
    let (x, y, z) = (rf32(p), rf32(p + 4), rf32(p + 8));
    fma(z, z, fma(x, x, y * y))
}

unsafe fn model_info(index: i64) -> u64 {
    r64(r64(got(GOT_MODEL_INFO)).wrapping_add((index * 8) as u64))
}

unsafe fn col_model(c: *mut Cpu, v: u64) -> u64 {
    call(c, GET_COL_MODEL, &[model_info(ri16(v + 0x7c) as i64)]).0
}

/// Whether `model - first` is one of the bits set in `mask`.
unsafe fn model_in(v: u64, first: i32, mask: u64) -> bool {
    let i = (ri16(v + 0x7c) as i32 - first) as u32;
    i < 64 && mask >> i & 1 != 0
}

unsafe fn appearance(v: u64) -> u32 {
    let kind = (r16(r64(v + 0x188) + 0xce) & 0xf) as u64;
    if kind <= 8 { r32(G + APPEARANCE_TABLE + 4 * kind) } else { 0 }
}

/// Which wheel (0..3) is closest to a world point; bikes only have front (0) and rear (2).
unsafe fn nearest_tyre(v: u64, x: f32, y: f32) -> u32 {
    let (dx, dy) = (x - rf32(v + 0x40), y - rf32(v + 0x44));
    let dot = |row: u64| unsafe { fma(rf32(v + row + 8), 0.0, fma(dx, rf32(v + row), dy * rf32(v + row + 4))) };
    let behind = !(dot(0x20) > 0.0);
    if r32(v + 0x3a8) == BIKE {
        return (behind as u32) << 1;
    }
    let right = dot(0x10) > 0.0;
    if behind { 2 + right as u32 } else { right as u32 }
}

unsafe fn is_passenger_model(v: u64, model: i32) -> bool {
    (0..8).any(|i| {
        let p = unsafe { passenger(v, i) };
        p != 0 && unsafe { ri16(p + 0x7c) } as i32 == model
    })
}

unsafe fn can_enter(v: u64) -> bool {
    let up = rf32(v + 0x38);
    if r32(v + 0x3a8) != BIKE && up <= f32::from_bits(0x3dcc_cccd) && up >= f32::from_bits(0xbdcc_cccd) {
        return false; // lying on its side
    }
    let still = f32::from_bits(0x3d23_d70b);
    !(speed_sq(v + 0x90) > still) && !(speed_sq(v + 0xa0) > still)
}

unsafe fn sphere_touching(c: *mut Cpu, v: u64, x: f32, y: f32, z: f32, radius: f32) -> bool {
    let (dx, dy, dz) = (x - rf32(v + 0x40), y - rf32(v + 0x44), z - rf32(v + 0x48));
    // the point along each matrix axis, against the collision box (min +0x10, max +0x20)
    for axis in 0..3u64 {
        let row = v + 0x10 + 0x10 * axis;
        let along = fma(dz, rf32(row + 8), fma(dx, rf32(row), dy * rf32(row + 4)));
        if along < rf32(col_model(c, v) + 0x10 + 4 * axis) - radius {
            return false;
        }
        if along > rf32(col_model(c, v) + 0x20 + 4 * axis) + radius {
            return false;
        }
    }
    true
}

unsafe fn is_normal(v: u64) -> bool {
    if r64(v + 0x248) == 0 || r8(v + 0x290) != 0 || r64(v + 0x58) & 0x1f0 == 0x50 {
        return false;
    }
    let index = ri16(v + 0x7c) as i32;
    let info = if index >= 0 && index < ri32(got(GOT_MODEL_COUNT)) { model_info(index as i64) } else { 0 };
    r8(info + 0x69) != 0xff
}

unsafe fn process_alarm(v: u64) {
    let left = r16(v + 0x244) as u32;
    if left == 0 || left == 0xffff {
        return;
    }
    let step = fcvtzu(rf32(got(GOT_TIME_STEP)) / 50.0 * 1000.0);
    if step <= left {
        w16(v + 0x244, (left - step) as u16);
    } else {
        w16(v + 0x244, 0);
        w32(v + 0x32c, 0);
    }
}

unsafe fn count_down_horn(v: u64) {
    let left = r32(v + 0x32c);
    if left != 0 {
        w32(v + 0x32c, left - 1);
    }
}

/// A function that only reads and returns a value in w0.
macro_rules! query {
    ($name:ident, $orig:ident, |$c:ident| $body:expr) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            verify::port(c, $orig, Ret::W0, |$c| unsafe {
                let value: u32 = $body;
                $c.set_w(0, value);
            });
        }
    };
}

// CVehicle::GetVehicleAppearance
query!(G_4f71a0, G_4f71a0_orig, |c| appearance(c.x[0]));
// CVehicle::FindTyreNearestPoint
query!(G_4f80d8, G_4f80d8_orig, |c| nearest_tyre(c.x[0], c.s(0), c.s(1)));
// CVehicle::IsPassenger(CPed*), IsPassenger(int)
query!(G_4f9104, G_4f9104_orig, |c| (c.x[1] != 0 && (0..8).any(|i| passenger(c.x[0], i) == c.x[1])) as u32);
query!(G_4f917c, G_4f917c_orig, |c| is_passenger_model(c.x[0], c.w(1) as i32) as u32);
// CVehicle::IsDriver(CPed*), IsDriver(int)
query!(G_4f9264, G_4f9264_orig, |c| (c.x[1] != 0 && r64(c.x[0] + 0x248) == c.x[1]) as u32);
query!(G_4f9280, G_4f9280_orig, |c| {
    let driver = r64(c.x[0] + 0x248);
    (driver != 0 && ri16(driver + 0x7c) as i32 == c.w(1) as i32) as u32
});
// CVehicle::AreThereAnyPassengers
query!(G_4f93a0, G_4f93a0_orig, |c| (0..r8(c.x[0] + 0x294) as u64).any(|i| passenger(c.x[0], i) != 0) as u32);
// CVehicle::UsesSiren, PedsShouldScreamOnDisembarking, IsLawEnforcementVehicle
query!(G_4f93f4, G_4f93f4_orig, |c| model_in(c.x[0], 0x8a, 0x0400_0000_0019_0601) as u32);
query!(G_4f9430, G_4f9430_orig, |c| !model_in(c.x[0], 0x93, 0x8_0011) as u32);
query!(G_4f9b84, G_4f9b84_orig, |c| model_in(c.x[0], 0x94, 0x0001_0000_0000_c601) as u32);
// CVehicle::IsUpsideDown, IsOnItsSide
query!(G_4f9468, G_4f9468_orig, |c| (rf32(c.x[0] + 0x38) <= f32::from_bits(0xbf66_6666)) as u32);
query!(G_4f9484, G_4f9484_orig, |c| {
    let side = rf32(c.x[0] + 0x18);
    (side >= f32::from_bits(0x3f4c_cccd) || side <= f32::from_bits(0xbf4c_cccd)) as u32
});
// CVehicle::CanPedOpenLocks: the original returns the shifted table itself, only bit 0 matters
query!(G_4f94b8, G_4f94b8_orig, |c| {
    let i = r32(c.x[0] + 0x310).wrapping_sub(2);
    if i < 8 { (0x0001_0101_0000_0100u64 >> (8 * i)) as u32 } else { 1 }
});
// CVehicle::CanDoorsBeDamaged
query!(G_4f94e0, G_4f94e0_orig, |c| {
    let lock = r32(c.x[0] + 0x310);
    (lock <= 9 && 0x203u32 >> lock & 1 != 0) as u32
});
// CVehicle::CanPedEnterCar, CanPedJumpOffBike, CanPedJumpOutCar
query!(G_4f950c, G_4f950c_orig, |c| can_enter(c.x[0]) as u32);
query!(G_4f9728, G_4f9728_orig, |c| {
    (r64(c.x[0] + 0x250) == 0 && !(speed_sq(c.x[0] + 0x90) < f32::from_bits(0x3d8f_5c29))) as u32
});
query!(G_4f9764, G_4f9764_orig, |c| {
    let v = c.x[0];
    let upright = !(rf32(v + 0x38) < f32::from_bits(0x3e99_999a));
    let sq = speed_sq(v + 0x90);
    (upright && !(sq < f32::from_bits(0x3dcc_cccd)) && !(sq > 0.5)) as u32
});
// CVehicle::IsSphereTouchingVehicle(x, y, z, radius)
query!(G_4f9820, G_4f9820_orig, |c| {
    let (v, x, y, z, r) = (c.x[0], c.s(0), c.s(1), c.s(2), c.s(3));
    sphere_touching(c, v, x, y, z, r) as u32
});
// CVehicle::IsVehicleNormal
query!(G_4f9ad4, G_4f9ad4_orig, |c| is_normal(c.x[0]) as u32);
// CVehicle::CarHasRoof
query!(G_4f9dfc, G_4f9dfc_orig, |c| {
    let v = c.x[0];
    let removable = r8(r64(v + 0x188) + 0xcd) & 0x20 != 0 && r8(v + 0x242) != 0;
    (!removable || r8(v + 0x243) == 0) as u32
});
// CAutomobile::IsComponentPresent, IsOpenTopCar, GetAllWheelsOffGround
query!(G_4c5a08, G_4c5a08_orig, |c| (r64(c.x[0].wrapping_add((c.w(1) as i32 as i64 * 8) as u64) + 0x4c0) != 0) as u32);
query!(G_4c64d8, G_4c64d8_orig, |c| {
    let v = c.x[0];
    let model = r16(v + 0x7c);
    (model == 0x85 || (model == 0xa7 && r8(v + 0x242) != 0 && r8(v + 0x243) != 0)) as u32
});
query!(G_4d65c4, G_4d65c4_orig, |c| (r8(c.x[0] + 0x795) == 0) as u32);
// CBike::IsComponentPresent, GetAllWheelsOffGround
query!(G_4d9960, G_4d9960_orig, |c| (r64(c.x[0].wrapping_add((c.w(1) as i32 as i64 * 8) as u64) + 0x3b0) != 0) as u32);
query!(G_4e2908, G_4e2908_orig, |c| (r8(c.x[0] + 0x692) == 0) as u32);

extern "C" {
    fn G_4e7178_orig(c: *mut Cpu);
    fn G_4f97c0_orig(c: *mut Cpu);
    fn G_4c8354_orig(c: *mut Cpu);
    fn G_4dae74_orig(c: *mut Cpu);
}

/// CVehicle::GetHeightAboveRoad: how far the collision box reaches below the origin.
#[no_mangle]
pub unsafe extern "C" fn G_4e7178(c: *mut Cpu) {
    verify::port(c, G_4e7178_orig, Ret::S0, |c| unsafe {
        let v = c.x[0];
        let bottom = rf32(col_model(c, v) + 0x18);
        c.set_s(0, -bottom);
    });
}

/// CVehicle::ProcessCarAlarm
#[no_mangle]
pub unsafe extern "C" fn G_4f97c0(c: *mut Cpu) {
    let v = (*c).x[0];
    let regions = [(v + 0x244, 2), (v + 0x32c, 4)];
    verify::port_regions(c, G_4f97c0_orig, Ret::None, &regions, |c| unsafe { process_alarm(c.x[0]) });
}

/// CAutomobile::ReduceHornCounter, CBike::ReduceHornCounter
#[no_mangle]
pub unsafe extern "C" fn G_4c8354(c: *mut Cpu) {
    let v = (*c).x[0];
    verify::port_regions(c, G_4c8354_orig, Ret::None, &[(v + 0x32c, 4)], |c| unsafe { count_down_horn(c.x[0]) });
}

#[no_mangle]
pub unsafe extern "C" fn G_4dae74(c: *mut Cpu) {
    let v = (*c).x[0];
    verify::port_regions(c, G_4dae74_orig, Ret::None, &[(v + 0x32c, 4)], |c| unsafe { count_down_horn(c.x[0]) });
}
