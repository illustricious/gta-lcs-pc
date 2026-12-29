//! Traffic speed and dodging, boat and car steering, horns, boat controls and occupant reactions (libGame.so 2.4.379).

use crate::cpu::Cpu;
use crate::guest::{call, call_ptr, fma, fmax, fmin, sqrt};
use crate::mem::*;

const COL_MODEL: u64 = 0x7cbfe0;
const TRANSFORM: u64 = 0x7caa00;
const ATAN2: u64 = 0x7c9280;
const SINCOS: u64 = 0x7c9270;
const LIMIT_ANGLE: u64 = 0x7cbf70;
const FIND_PLAYER_PED: u64 = 0x7c9de0;
const FIND_PLAYER_VEHICLE: u64 = 0x7ca670;
const FIND_PLAYER_COORS: u64 = 0x7c9e40;
const FIND_PLAYER_SPEED: u64 = 0x7cc800;
const FIND_PLAYER_ENTITY: u64 = 0x7cc880;
const RANDOM: u64 = 0x7c9330;
const RANDOM_REAL: u64 = 0x7c92d0;
const SAY: u64 = 0x7d1db0;
const SET_OBJECTIVE: u64 = 0x7ce8c0;
const SET_WANTED: u64 = 0x7cd060;
const IS_PLAYER: u64 = 0x7cabf0;
const CLEAR_SCAN_CODES: u64 = 0x7cee70;
const SLOW_FOR_CARS: u64 = 0x7d20e0;
const SLOW_FOR_PEDS: u64 = 0x7d20f0;
const WEAVE_FOR_CAR: u64 = 0x7d21c0;
const GET_PAD: u64 = 0x7c9f00;
const BRAKE: u64 = 0x7ca9f0;
const ACCELERATE: u64 = 0x7ca9e0;
const STEERING: u64 = 0x7cc320;

const MODELS: u64 = 0x7f8fb0; // GOT
const PLAYER_IN_FOCUS: u64 = 0x7f9118; // GOT
const PLAYERS: u64 = 0x7f9120; // GOT
const TIME_MS: u64 = 0x7f9208; // GOT
const TIME_STEP: u64 = 0x7f91e8; // GOT
const OBJECT_MODELS: u64 = 0x7f9608; // GOT
const VEHICLE_POOL: u64 = 0x7f9720; // GOT
const SECTORS: u64 = 0x7f9838; // GOT
const SCAN_CODE: u64 = 0x7f9e10; // GOT
const CARS_OFF: u64 = 0x7f9010; // GOT
const EMERGENCY_TIME: u64 = 0x7f9e68; // GOT
const CAR_COUNT: u64 = 0x7f9ef8; // GOT
const DEVICE_SETTINGS: u64 = 0x7fae88; // GOT
const START_DELAY: u64 = 0x7fae90; // GOT
const FILL_DELAY: u64 = 0x7fae98; // GOT
const COL_POINT_INIT: u64 = 0x235bc0;

const TWO_PI: u32 = 0x40c9_0fdb;

unsafe fn floats(c: *mut Cpu, function: u64, args: &[u64], values: &[f32]) -> f32 {
    for (i, v) in values.iter().enumerate() {
        (*c).set_s(i, *v);
    }
    call(c, function, args).1
}

/// Runs `body` with `size` bytes (a multiple of 16) of guest stack.
unsafe fn with_stack<R>(c: *mut Cpu, size: u64, body: impl FnOnce(u64) -> R) -> R {
    let old = (*c).x[31];
    (*c).x[31] = old - size;
    let result = body(old - size);
    (*c).x[31] = old;
    result
}

unsafe fn player_coors(c: *mut Cpu) -> [f32; 3] {
    with_stack(c, 16, |out| unsafe {
        (*c).x[8] = out;
        call(c, FIND_PLAYER_COORS, &[]);
        [rf32(out), rf32(out + 4), rf32(out + 8)]
    })
}

unsafe fn col_model(c: *mut Cpu, entity: u64) -> u64 {
    let index = r16(entity + 0x7c) as i16 as i64 as u64;
    call(c, COL_MODEL, &[r64(r64(got(MODELS)).wrapping_add(index.wrapping_mul(8)))]).0
}

fn abs(v: f32) -> f32 {
    if v < 0.0 { -v } else { v }
}

/// atan2 moved to 0..2π.
unsafe fn angle(c: *mut Cpu, y: f32, x: f32) -> f32 {
    let a = floats(c, ATAN2, &[], &[y, x]);
    if a < 0.0 { a + f32::from_bits(TWO_PI) } else { a }
}

/// Narrows the free steering range around an obstacle at `direction` that is `width` radians wide.
unsafe fn avoid(c: *mut Cpu, direction: f32, width: f32, left: u64, right: u64) {
    let half = width * 0.5;
    let offset = floats(c, LIMIT_ANGLE, &[], &[direction - rf32(left)]);
    if abs(offset) < half {
        let v = floats(c, LIMIT_ANGLE, &[], &[fma(width, -0.5, direction)]);
        wf32(left, v);
    }
    let offset = floats(c, LIMIT_ANGLE, &[], &[direction - rf32(right)]);
    if abs(offset) < half {
        let v = floats(c, LIMIT_ANGLE, &[], &[fma(width, 0.5, direction)]);
        wf32(right, v);
    }
}

// CVehicle::operator delete through the deleting destructor
effect!(G_4f6fd0, |c, a| {
    let this = a.x[0];
    call(c, 0x7d6f70, &[this]); // ~CVehicle
    let pool = r64(got(VEHICLE_POOL));
    let index = ((this.wrapping_sub(r64(pool)) as i64 >> 4) as u64).wrapping_mul(0x2fde_b2fd_eb2f_deb3) as i32;
    let flag = r64(pool + 8).wrapping_add(index as i64 as u64);
    w8(flag, r8(flag) | 0x80);
    if r32(pool + 0x14) as i32 > index {
        w32(pool + 0x14, index as u32);
    }
});

// CPed *CVehicle::SetUpDriver
effect!(G_4f8ea0, |c, a| {
    let this = a.x[0];
    let seat = this + 0x248;
    let mut result = r64(seat);
    if result == 0 && r8(this + 0x2cc) == 1 {
        let ped = call(c, 0x7d3ca0, &[this, 1]).0; // CPopulation::AddPedInCar
        w64(seat, ped);
        w64(ped + 0x610, this);
        call(c, 0x7ca0d0, &[this, r64(seat) + 0x610]); // RegisterReference
        w8(r64(seat) + 0x618, 1);
        let ped = r64(seat);
        if r32(ped + 0x3dc) == 0xb {
            let target = r64(ped + 0x448);
            if target != 0 {
                call(c, 0x7ca1c0, &[target, ped + 0x448]); // CleanUpOldReference
                w64(ped + 0x448, 0);
            }
            call(c, 0x7cd8f0, &[ped]); // ClearFollowPath
        }
        w32(ped + 0x3dc, 0x32);
        if r8(this + 0x2ce) & 2 != 0 {
            let p = r64(seat);
            w64(p + 0x1c0, r64(p + 0x1c0) & !0x4_0000);
        }
        result = r64(seat);
    }
    (*c).x[0] = result;
});

// bool CVehicle::IsClearToDriveAway
effect!(G_4fbf1c, |c, a| {
    let this = a.x[0];
    let col = col_model(c, this);
    let reach = fma(rf32(col + 0x24) - rf32(col + 0x14), 0.5, 3.0);
    let result = with_stack(c, 0xa0, |sp| unsafe {
        let (point, hit, col_point) = (sp + 0x28, sp + 0x38, sp + 0x40);
        wf32(point, rf32(this + 0x20) * reach + rf32(this + 0x40));
        wf32(point + 4, rf32(this + 0x24) * reach + rf32(this + 0x44));
        wf32(point + 8, fma(reach, rf32(this + 0x28), rf32(this + 0x48)));
        wf32(point + 12, 1.0);
        w64(hit, 0);
        for o in [0, 0x14] {
            w64(col_point + o, got(COL_POINT_INIT));
            w64(col_point + o + 8, got(COL_POINT_INIT + 8));
        }
        for (i, v) in [0u8, 1, 1, 0, 0].iter().enumerate() {
            w8(sp + 8 * i as u64, *v);
        }
        let blocked = call(c, 0x7cb610, &[point, this + 0x40, col_point, hit, 1, 1, 0, 0]).0 & 1 != 0; // ProcessLineOfSight
        !blocked || r64(hit) == this
    });
    (*c).x[0] = result as u64;
});

// void CAutomobile::ScanForCrimes
effect!(G_4cd4ac, |c, a| {
    let this = a.x[0];
    if call(c, FIND_PLAYER_VEHICLE, &[]).0 == 0 {
        return;
    }
    if r32(call(c, FIND_PLAYER_VEHICLE, &[]).0 + 0x3a8) != 0 {
        return;
    }
    let v = call(c, FIND_PLAYER_VEHICLE, &[]).0;
    let alarm = r16(v + 0x244);
    if alarm == 0 || alarm == 0xffff || r64(v + 0x58) & 0x1f0 == 0x50 {
        return;
    }
    let v = call(c, FIND_PLAYER_VEHICLE, &[]).0;
    let dy = rf32(v + 0x44) - rf32(this + 0x44);
    let dx = rf32(v + 0x40) - rf32(this + 0x40);
    let dz = rf32(v + 0x48) - rf32(this + 0x48);
    if fma(dz, dz, fma(dx, dx, dy * dy)) < 400.0 {
        let player = r8(got(PLAYER_IN_FOCUS)) as u64;
        call(c, SET_WANTED, &[r64(got(PLAYERS) + player * 0x1a0), 1]);
    }
});

/// The horn of an empty or wrecked vehicle with an alarm, and the driver shouting with it.
unsafe fn horn(c: *mut Cpu, this: u64, car: bool) {
    let alarm = r16(this + 0x244);
    if alarm != 0 && alarm != 0xffff && r64(this + 0x58) & 0x1f0 != 0x50 {
        return;
    }
    if car && call(c, FIND_PLAYER_VEHICLE, &[]).0 == this {
        let player = r8(got(PLAYER_IN_FOCUS)) as u64;
        if r64(got(PLAYERS) + player * 0x1a0 + 8) != 0 {
            return;
        }
    }
    if r32(this + 0x32c) != 0 {
        return;
    }
    let wait = r8(this + 0x332);
    if wait != 0 {
        w8(this + 0x332, wait - 1);
        return;
    }
    let next = (call(c, RANDOM, &[]).0 as u32 & 0x7f).wrapping_sub(0x6a);
    let kind = next & 7;
    w8(this + 0x332, next as u8);
    if kind > 1 {
        let driver = r64(this + 0x248);
        if driver != 0 {
            call(c, SAY, &[driver, 0x92]);
        }
        if kind > 3 {
            return;
        }
    }
    w32(this + 0x32c, 45);
}

// void CAutomobile::PlayCarHorn
effect!(G_4d762c, |c, a| { horn(c, a.x[0], true) });
// void CBike::PlayCarHorn
effect!(G_4e2f58, |c, a| { horn(c, a.x[0], false) });

// void CBoat::ProcessControlInputs(uint8)
effect!(G_4e4074, |c, a| {
    let this = a.x[0];
    let pad = a.x[1] as u8 as u64;
    w8(this + 0x464, if pad < 3 { a.x[1] as u8 } else { 3 });
    let ask = |c: *mut Cpu, function: u64| {
        let p = call(c, GET_PAD, &[pad]).0;
        call(c, function, &[p]).0 as u16
    };
    if ask(c, BRAKE) != 0 && ask(c, ACCELERATE) != 0 {
        w64(this + 0x458, 0);
    } else {
        let pressed = ask(c, BRAKE) as i16 as f32 / 255.0;
        let old = rf32(this + 0x45c);
        let mut brake = fma(pressed - old, f32::from_bits(0x3dcc_cccd), old);
        brake = if brake > 0.0 { brake } else { 0.0 };
        brake = if brake < 1.0 { brake } else { 1.0 };
        wf32(this + 0x45c, brake);
        let gas = if brake < f32::from_bits(0x3d4c_cccd) {
            w32(this + 0x45c, 0);
            ask(c, ACCELERATE) as i16 as f32 / 255.0
        } else {
            brake * f32::from_bits(0xbe99_999a)
        };
        wf32(this + 0x458, gas);
    }
    let stick = ask(c, STEERING) as i16 as i32;
    let target = (0 - stick) as f32 * (1.0 / 128.0);
    let old = rf32(this + 0x460);
    let mut steer = fma(target - old, f32::from_bits(0x3e4c_cccd), old);
    steer = if steer > -1.0 { steer } else { -1.0 };
    steer = if steer < 1.0 { steer } else { 1.0 };
    wf32(this + 0x460, steer);
    let lock = rf32(r64(this + 0x188) + 0xa4) * f32::from_bits(0x4049_0fdb) / 180.0;
    let value = lock * (steer * abs(steer));
    w32(this + 0x2c4, r32(this + 0x458));
    wf32(this + 0x2c0, value);
});

// void CCarCtrl::GenerateRandomCars
effect!(G_3b2508, |c, _a| {
    if r8(got(CARS_OFF)) != 0 {
        w8(got(START_DELAY), 2);
        return;
    } else {
        let count = r32(got(CAR_COUNT));
        let settings = call(c, 0x7d1e80, &[got(DEVICE_SETTINGS)]).0; // GetLODSettings
        if count < r32(settings + 0x28) {
            let delay = got(START_DELAY);
            let left = r8(delay);
            if left == 0 {
                call(c, 0x7d1ea0, &[]); // GenerateOneRandomCar
            } else {
                w8(delay, left - 1);
                if left == 1 {
                    for _ in 0..100 {
                        call(c, 0x7d1ea0, &[]);
                    }
                    w8(got(FILL_DELAY), 0x14);
                }
            }
        }
    }
    if r32(got(EMERGENCY_TIME)) ^ r32(got(TIME_MS)) >= 0x1000 {
        call(c, 0x7d1eb0, &[]); // GenerateEmergencyServicesCar
    }
});

/// Calls `body` with each map sector in `reach` of the vehicle, after starting a new scan.
/// Returns [min x, min y, max x, max y].
unsafe fn sectors(c: *mut Cpu, this: u64, reach: f32, mut body: impl FnMut(u64, [f32; 4])) {
    let (x, y) = (rf32(this + 0x40), rf32(this + 0x44));
    let area = [x + -reach, y + -reach, x + reach, y + reach];
    let cell = |v: f32| (v / 40.0 + 50.0) as i32;
    let (x_high, y_high) = (cell(area[2]).min(99), cell(area[3]).min(99));
    let y_low = cell(area[1]).max(0);
    let scan = got(SCAN_CODE);
    let code = r16(scan);
    let next = if code == 0xffff {
        call(c, CLEAR_SCAN_CODES, &[]);
        1
    } else {
        code + 1
    };
    w16(scan, next);
    let x_low = cell(area[0]).max(0);
    if y_low > y_high {
        return;
    }
    for row in y_low..=y_high {
        let row = row.min(99);
        for column in x_low..=x_high {
            let index = (column.min(99) + row * 100) as i64 as u64;
            body(r64(got(SECTORS)).wrapping_add(index.wrapping_mul(0x58)), area);
        }
    }
}

/// The speed the vehicle wants: its cruise speed times its handling factor.
unsafe fn cruise(this: u64) -> f32 {
    rf32(this + 0x1d4) * (r8(this + 0x1d0) as i8 as f32)
}

// float CCarCtrl::FindMaximumSpeedForThisCarInTraffic(CVehicle *)
effect!(G_3b6348, |c, a| {
    let this = a.x[0];
    let mode = r8(this + 0x1c5);
    if mode & 0xfe == 2 {
        (*c).set_s(0, cruise(this));
        return;
    }
    let result = with_stack(c, 16, |speed| unsafe {
        wf32(speed, cruise(this));
        sectors(c, this, 14.0, |sector, area| unsafe {
            let [min_x, min_y, max_x, max_y] = area;
            for (offset, function) in [(0x28, SLOW_FOR_CARS), (0x30, SLOW_FOR_CARS), (0x10, SLOW_FOR_CARS), (0x38, SLOW_FOR_PEDS), (0x40, SLOW_FOR_PEDS)] {
                let limit = if offset == 0x10 { r8(this + 0x1d0) as i8 as f32 } else { cruise(this) };
                floats(c, function, &[sector + offset, this, speed], &[min_x, min_y, max_x, max_y, limit]);
            }
        });
        w32(this + 0x2cd, r32(this + 0x2cd) | 0x2000);
        if r8(this + 0x1c5) | 4 != 4 {
            fma(r8(this + 0x1d0) as i8 as f32, rf32(this + 0x1d4), rf32(speed)) * 0.5
        } else {
            rf32(speed)
        }
    });
    (*c).set_s(0, result);
});

// void CCarCtrl::ScanForPedDanger(CVehicle *)
effect!(G_3b6d38, |c, a| {
    let this = a.x[0];
    let saved = r8(this + 0x1d8);
    with_stack(c, 16, |speed| unsafe {
        wf32(speed, r8(this + 0x1d0) as i8 as f32);
        sectors(c, this, 11.0, |sector, area| unsafe {
            let [min_x, min_y, max_x, max_y] = area;
            for offset in [0x38, 0x40] {
                let limit = r8(this + 0x1d0) as i8 as f32;
                floats(c, SLOW_FOR_PEDS, &[sector + offset, this, speed], &[min_x, min_y, max_x, max_y, limit]);
            }
        });
    });
    w8(this + 0x1d8, (r8(this + 0x1d8) & !2) | (saved & 2));
    w32(this + 0x2cd, r32(this + 0x2cd) | 0x2000);
});

// void CCarCtrl::WeaveThroughCarsSectorList
effect!(G_3b7c44, |c, a| {
    let (list, car, skip, left, right) = (a.x[0], a.x[1], a.x[2], a.x[3], a.x[4]);
    let [min_x, min_y, max_x, max_y] = [a.s(0), a.s(1), a.s(2), a.s(3)];
    let mut node = r64(list);
    while node != 0 {
        let other = r64(node);
        node = r64(node + 0x10);
        let scan = r16(got(SCAN_CODE));
        if r16(other + 0x78) == scan || r8(other + 0x59) & 2 == 0 || other == skip {
            continue;
        }
        w16(other + 0x78, scan);
        let centre = |c: *mut Cpu| {
            let col = col_model(c, other);
            with_stack(c, 32, |out| unsafe {
                w64(out + 16, r64(col));
                w32(out + 24, r32(col + 8));
                (*c).x[8] = out;
                call(c, TRANSFORM, &[other + 0x10, out + 16]);
                (rf32(out), rf32(out + 4))
            })
        };
        if !(centre(c).0 > min_x) || !(centre(c).0 < max_x) || !(centre(c).1 > min_y) || !(centre(c).1 < max_y) {
            continue;
        }
        if !(abs(rf32(other + 0x48) - rf32(car + 0x48)) < 4.0) || other == car {
            continue;
        }
        if r16(car + 0x2d2) & 0x20 != 0 && r16(other + 0x2d2) & 0x20 != 0 {
            continue;
        }
        call(c, WEAVE_FOR_CAR, &[other, car, left, right]);
    }
});

// void CCarCtrl::WeaveForOtherCar(CEntity *, CVehicle *, float *, float *)
effect!(G_3b80a0, |c, a| {
    let (other, car, left, right) = (a.x[0], a.x[1], a.x[2], a.x[3]);
    if r8(car + 0x1c6) == 3 && call(c, FIND_PLAYER_VEHICLE, &[]).0 == other {
        return;
    }
    if r8(car + 0x1c6) == 0x10 && r64(car + 0x238) == other {
        return;
    }
    let dx = rf32(other + 0x40) - rf32(car + 0x40);
    let dy = rf32(other + 0x44) - rf32(car + 0x44);
    let direction = angle(c, dy, dx);
    let distance = sqrt(fma(dx, dx, dy * dy));
    if distance < 1.0 {
        return;
    }
    let closing = fma(dx, rf32(car + 0x90) - rf32(other + 0x90), dy * (rf32(car + 0x94) - rf32(other + 0x94)));
    let col = col_model(c, other);
    let ahead = fma(closing, 110.0, -rf32(col + 0xc));
    let col = col_model(c, car);
    if distance > ahead - rf32(col + 0xc) {
        return;
    }
    let (mut fx, mut fy) = (rf32(car + 0x20), rf32(car + 0x24));
    let length = sqrt(fma(fx, fx, fy * fy));
    if length == 0.0 {
        fx = 1.0;
    } else {
        fx /= length;
        fy /= length;
    }
    let heading = angle(c, fy, fx);
    let (sine, cosine) = with_stack(c, 16, |out| unsafe {
        floats(c, SINCOS, &[out + 4, out], &[direction - heading]);
        (rf32(out + 4), rf32(out))
    });
    let col = col_model(c, other);
    let wide = abs(cosine * rf32(col + 0x20));
    let col = col_model(c, other);
    let long = abs(sine * rf32(col + 0x24));
    let size = wide + long;
    let col = col_model(c, car);
    let width = fma(rf32(col + 0x20), f32::from_bits(0x4019_999a), size + size) / distance;
    avoid(c, direction, width, left, right);
});

// void CCarCtrl::WeaveForObject(CEntity *, CVehicle *, float *, float *)
effect!(G_3b843c, |c, a| {
    let (object, car, left, right) = (a.x[0], a.x[1], a.x[2], a.x[3]);
    let table = r64(got(OBJECT_MODELS));
    let model = r16(object + 0x7c) as i16 as i32;
    let is = |o: u64| model == r16(table + o) as i32;
    // How far along the object's right and forward axes its middle is.
    let (along_right, along_forward) = if is(0) {
        (0x403d_3f7d, 0x3e16_872b)
    } else if is(0x10) {
        (0x3f3e_76c9, 0)
    } else if is(0x12) {
        (0x3d30_20c5, 0)
    } else if is(0x14) {
        (0x3f92_4dd3, 0x3e14_7ae1)
    } else if is(0x16) {
        (0, 0xbd44_9ba6)
    } else if [0x28, 0x20, 0x22, 0x2a, 0x2c, 0x24, 0x2e, 0x26, 0x30, 0x32, 0x34, 0x36, 0x38, 0x3a].iter().any(|&o| is(o)) {
        (0, 0)
    } else {
        return;
    };
    let (s1, s0) = (f32::from_bits(along_right), f32::from_bits(along_forward));
    let x = fma(s0, rf32(object + 0x20), s1 * rf32(object + 0x10));
    let y = fma(s0, rf32(object + 0x24), s1 * rf32(object + 0x14));
    let dx = (rf32(object + 0x40) + x) - rf32(car + 0x40);
    let dy = (rf32(object + 0x44) + y) - rf32(car + 0x44);
    let direction = angle(c, dy, dx);
    let distance = sqrt(fma(dx, dx, dy * dy));
    let col = col_model(c, car);
    let width = fma(rf32(col + 0x20), f32::from_bits(0x4019_999a), f32::from_bits(0x3e99_999a)) / distance;
    avoid(c, direction, width, left, right);
});

/// The turn from the vehicle's heading to the target point.
unsafe fn turn_to(c: *mut Cpu, this: u64, tx: f32, ty: f32, forward: (f32, f32)) -> f32 {
    let wanted = angle(c, ty - rf32(this + 0x44), tx - rf32(this + 0x40));
    let heading = angle(c, forward.1, forward.0);
    floats(c, LIMIT_ANGLE, &[], &[wanted - heading])
}

unsafe fn flat_forward(this: u64) -> (f32, f32) {
    let (x, y) = (rf32(this + 0x20), rf32(this + 0x24));
    let length = sqrt(fma(x, x, y * y));
    if length == 0.0 { (1.0, y) } else { (x / length, y / length) }
}

unsafe fn flat_speed(this: u64) -> f32 {
    sqrt(fma(rf32(this + 0x90), rf32(this + 0x90), rf32(this + 0x94) * rf32(this + 0x94)) + 0.0)
}

// void CCarCtrl::SteerAIBoatWithPhysicsHeadingForTarget(CVehicle *, float, float, float *steer, float *gas, float *brake)
effect!(G_3bc160, |c, a| {
    let (this, steer, gas, brake) = (a.x[0], a.x[1], a.x[2], a.x[3]);
    let (tx, ty) = (a.s(0), a.s(1));
    let forward = flat_forward(this);
    let mut turn = turn_to(c, this, tx, ty, forward);
    turn = fmin(fmax(turn, -0.5), 0.5);
    let cruise = r8(this + 0x1d0) as i8 as f32;
    let spare = cruise + flat_speed(this) * -60.0;
    if spare <= 0.0 {
        turn = -turn;
        wf32(gas, f32::from_bits(if spare < -5.0 { 0xbe4c_cccd } else { 0xbdcc_cccd }));
    } else {
        let part = spare / cruise;
        wf32(gas, if !(part > 0.25) { fma(0.25 - part, -4.0, 1.0) } else { 1.0 });
    }
    w32(brake, 0);
    wf32(steer, turn);
});

// void CCarCtrl::SteerAIBoatWithPhysicsAttackingPlayer(CVehicle *, float *steer, float *gas, float *brake, bool *handbrake)
effect!(G_3bc2c0, |c, a| {
    let (this, steer, gas, brake, handbrake) = (a.x[0], a.x[1], a.x[2], a.x[3], a.x[4]);
    let [px, py, pz] = player_coors(c);
    let dy = py - rf32(this + 0x44);
    let dx = px - rf32(this + 0x40);
    let dz = pz - rf32(this + 0x48);
    let distance = sqrt(fma(dz, dz, fma(dx, dx, dy * dy)));
    let near = distance / 20.0;
    let lead = if near < 2.0 { near } else { 2.0 };
    let forward = flat_forward(this);
    let x = player_coors(c)[0];
    let speed = call(c, FIND_PLAYER_SPEED, &[]).0;
    let tx = fma(lead * rf32(speed), 60.0, x);
    let y = player_coors(c)[1];
    let speed = call(c, FIND_PLAYER_SPEED, &[]).0;
    let ty = fma(lead * rf32(speed + 4), 60.0, y);
    let turn = turn_to(c, this, tx, ty, forward);
    let cruise = r8(this + 0x1d0) as i8 as f32;
    let spare = cruise - flat_speed(this) * 60.0;
    let value = if spare <= 0.0 {
        f32::from_bits(if spare < -5.0 { 0xbe4c_cccd } else { 0xbdcc_cccd })
    } else {
        let part = spare / cruise;
        if part > 0.25 { 1.0 } else { fma(0.25 - part, -4.0, 1.0) }
    };
    wf32(gas, value);
    w32(brake, 0);
    wf32(steer, turn);
    w8(handbrake, 0);
    if r16(this + 0x7c) == 0xc4 && distance < 40.0 && turn < f32::from_bits(0x3e19_999a) {
        call(c, 0x7d2280, &[this]); // FireFixedMachineGuns
    }
});

// void CCarCtrl::SteerAICarBlockingPlayerForwardAndBack(CVehicle *, float *steer, float *gas, float *brake, bool *handbrake)
effect!(G_3bc500, |c, a| {
    let (this, steer, gas, brake, handbrake) = (a.x[0], a.x[1], a.x[2], a.x[3], a.x[4]);
    w32(steer, 0);
    w8(handbrake, 0);
    let speed = call(c, FIND_PLAYER_SPEED, &[]).0;
    let (mut vx, mut vy) = (rf32(speed), rf32(speed + 4));
    let player = call(c, FIND_PLAYER_ENTITY, &[]).0;
    let (mut rx, mut ry) = (rf32(this + 0x10), rf32(this + 0x14));
    let right_squared = fma(rx, rx, ry * ry) + 0.0;
    let tenth = f32::from_bits(0x3dcc_cccd);
    let (ax, ay) = (rf32(player + 0x20) * tenth, rf32(player + 0x24) * tenth);
    let rz;
    if right_squared <= 0.0 {
        rz = 0.0;
        rx = 1.0;
    } else {
        let k = 1.0 / sqrt(right_squared);
        rz = k * 0.0;
        rx *= k;
        ry *= k;
    }
    let (mut fx, mut fy) = (rf32(this + 0x20), rf32(this + 0x24));
    vx += ax;
    vy += ay;
    let forward_squared = fma(fx, fx, fy * fy) + 0.0;
    let mut fz = 0.0;
    if forward_squared <= 0.0 {
        fx = 1.0;
    } else {
        let k = 1.0 / sqrt(forward_squared);
        fx *= k;
        fy *= k;
        fz = k * 0.0;
    }
    let [px, py, pz] = player_coors(c);
    let dy = py - rf32(this + 0x44);
    let dx = px - rf32(this + 0x40);
    let mut closing = fma(rz, 0.0, fma(vx, rx, vy * ry));
    let dz = pz - rf32(this + 0x48);
    if closing == 0.0 {
        closing = f32::from_bits(0x3c23_d70a);
    }
    let across = fma(dx, rx, ry * dy);
    let time = fma(-dz, rz, -across) / closing;
    if time < 0.0 {
        w32(gas, 0);
        w32(brake, 0);
        return;
    }
    let [px, py, pz] = player_coors(c);
    let dy = py - rf32(this + 0x44);
    let dx = px - rf32(this + 0x40);
    let dz = pz - rf32(this + 0x48);
    let theirs = fma(fz, 0.0, fma(vx, fx, vy * fy));
    let gap_now = fma(dz, fz, fma(dx, fx, fy * dy));
    let gap_then = fma(time, theirs, gap_now);
    let own = fma(rf32(this + 0x98), fz, fma(rf32(this + 0x90), fx, fy * rf32(this + 0x94)));
    let lead = fma(-own, time, gap_then);
    if lead > 0.0 {
        wf32(gas, fmin(lead * tenth, 1.0));
        w32(brake, 0);
    } else if own > 0.0 {
        w32(gas, 0);
        let value = fmin(lead * -tenth, 1.0);
        wf32(brake, value);
        if value > f32::from_bits(0x3f73_3333) {
            w8(handbrake, 1);
        }
    } else {
        wf32(gas, fmax(lead * tenth, -1.0));
        w32(brake, 0);
    }
});

// void CCarCtrl::SlowCarOnRailsDownForTrafficAndLights(CVehicle *)
effect!(G_3b5a98, |c, a| {
    let this = a.x[0];
    let stop = call(c, 0x7d2030, &[this, 0]).0 & 0xff != 0 // ShouldCarStopForLight
        || call(c, 0x7d1d90, &[this]).0 & 1 != 0; // ShouldCarStopForBridge
    let target = if stop {
        call(c, 0x7d1dd0, &[this]); // CarHasReasonToStop
        0.0
    } else {
        call(c, 0x7d2090, &[this]).1
    };
    let now = rf32(this + 0x1cc);
    let step = |k: u32| fma(rf32(got(TIME_STEP)), f32::from_bits(k), now);
    let speed = if target < now {
        if now == 0.0 {
            return;
        }
        if now < f32::from_bits(0x3dcc_cccd) {
            0.0
        } else {
            let slower = step(0xbf33_3333);
            if slower > target { slower } else { target }
        }
    } else {
        if !(target > now) {
            return;
        }
        let faster = step(0x3d4c_cccd);
        if faster < target { faster } else { target }
    };
    floats(c, 0x7d1cd0, &[this + 0x198], &[speed]); // CAutoPilot::ModifySpeed
});

unsafe fn objective(c: *mut Cpu, ped: u64, what: u64, target: u64) {
    call(c, SET_OBJECTIVE, &[ped, what, target]);
}

// void CVehicle::OccupantsReactToDamage(CEntity *)
effect!(G_4f8564, |c, a| {
    let (this, by) = (a.x[0], a.x[1]);
    if r8(this + 0x2cc) != 1 || r32(this + 0x3a8) == 1 || r64(this + 0x58) & 0x1e0 != 0x20 {
        return;
    }
    let police = r8(this + 0x2cd) & 1 != 0 || {
        let k = (r16(this + 0x7c) as u32).wrapping_sub(0x9d);
        k <= 0x2a && (1u64 << k) & 0x480_0000_0003 != 0
    };
    if police && call(c, FIND_PLAYER_PED, &[]).0 == by {
        let player = call(c, FIND_PLAYER_PED, &[]).0;
        call(c, SET_WANTED, &[player, 1]);
        return;
    }
    let seat = this + 0x248;
    let status = |this: u64| w64(this + 0x58, (r64(this + 0x58) & 0xffff_ffff_ffff_fe0f) | 0x40);
    let driver = r64(seat);
    let angry = driver != 0
        && r8(driver + 0x1d8) != 2
        && r32(driver + 0x650).wrapping_sub(7) <= 8
        && call(c, FIND_PLAYER_PED, &[]).0 == by;
    if angry {
        status(this);
        objective(c, r64(seat), 8, by);
        let mut delay = 200u32;
        let mut i = 0u64;
        while i < r8(this + 0x294) as u64 {
            let slot = this + 0x250 + i * 8;
            let ped = r64(slot);
            if ped != 0 && r32(ped + 0x270) != 8 && r8(ped + 0x1d8) != 2 {
                objective(c, ped, 8, by);
                w32(r64(slot) + 0x82c, r32(got(TIME_MS)).wrapping_add(delay));
                delay += 200;
            }
            i += 1;
        }
        return;
    }
    let mut speed_up = r8(this + 0x1c5) == 3;
    if !speed_up {
        let chance = call(c, RANDOM_REAL, &[]).1 + 0.0;
        speed_up = !(chance <= 0.5) && r8(this + 0x1c6) == 1;
    }
    if speed_up {
        let driver = r64(seat);
        if driver == 0 || r32(driver + 0x270) == 0x10 {
            return;
        }
        if r8(this + 0x1c5) != 3 {
            let faster = (r8(this + 0x1d0) as i8 as f32 * 1.5) as i32;
            w8(this + 0x1d0, faster.min(127).max(-128) as u8);
        }
        w8(this + 0x1c5, 3);
        return;
    }
    let driver = r64(seat);
    if driver != 0 && r8(driver + 0x1d8) != 2 {
        status(this);
        w64(driver + 0x1c0, r64(driver + 0x1c0) | 1 << 39);
        objective(c, driver, 0x10, this);
        call(c, SAY, &[driver, 0x78]);
    }
    let mut delay = 200u32;
    let mut i = 0u64;
    while i < r8(this + 0x294) as u64 {
        let slot = this + 0x250 + i * 8;
        let ped = r64(slot);
        if ped != 0 && r32(ped + 0x270) != 0x10 && r8(ped + 0x1d8) != 2 {
            w64(ped + 0x1c0, r64(ped + 0x1c0) | 1 << 39);
            objective(c, r64(slot), 0x10, this);
            w32(r64(slot) + 0x82c, r32(got(TIME_MS)).wrapping_add(delay));
            call(c, SAY, &[r64(slot), 0x78]);
            delay += 200;
        }
        i += 1;
    }
});

// void CVehicle::MakeNonDraggedPedsLeaveVehicle(CPed *, CPed *, CPlayerPed *&, CCopPed *&)
effect!(G_4fc028, |c, a| {
    let (this, dragged, dragger, player_out, cop_out) = (a.x[0], a.x[1], a.x[2], a.x[3], a.x[4]);
    w64(player_out, 0);
    w64(cop_out, 0);
    let arrests = |c: *mut Cpu, ped: u64| {
        call(c, IS_PLAYER, &[ped]).0 & 1 != 0 && r32(dragger + 0x650) == 6 && r32(ped + 0x948) as i32 >= 1 && r64(dragger + 0x278) == ped
    };
    let found = |ped: u64| {
        w64(player_out, ped);
        w64(cop_out, dragger);
    };
    if arrests(c, dragged) {
        found(dragged);
        return;
    }
    let seats = r8(this + 0x294) as usize;
    if seats == 0 {
        return;
    }
    let free = |ped: u64| ped != 0 && ped != dragged && r32(ped + 0x1c8) & (1 << 24) == 0;
    // Everyone who leaves, and those who may also be told to flee (not the first seat unless the driver is dragged).
    let mut leaving = [0u64; 256];
    let mut fleeing = [0u64; 256];
    let (mut n_leaving, mut n_fleeing) = (0, 0);
    let first = r64(this + 0x250);
    fleeing[0] = first;
    if free(first) {
        leaving[0] = first;
        n_leaving = 1;
        if r64(this + 0x248) == dragged {
            n_fleeing = 1;
        }
    }
    for i in 1..seats {
        let ped = r64(this + 0x250 + i as u64 * 8);
        if free(ped) {
            leaving[n_leaving] = ped;
            n_leaving += 1;
            fleeing[n_fleeing] = ped;
            n_fleeing += 1;
        }
    }
    for &ped in &leaving[..n_leaving] {
        if arrests(c, ped) {
            found(ped);
            return;
        }
    }
    let mut delay = 0x708u32;
    for &ped in &leaving[..n_leaving] {
        w32(ped + 0x810, r32(got(TIME_MS)).wrapping_add(delay));
        objective(c, ped, 0x10, this);
        let r = call(c, RANDOM, &[]).0 as u32 as u64;
        delay = delay.wrapping_add((r * 300 >> 31) as u32).wrapping_add(300);
    }
    if r32(this + 0x3a8) != 0 || n_fleeing == 0 || (call(c, RANDOM, &[]).0 as u32) >> 30 != 0 {
        return;
    }
    for &ped in &fleeing[..n_fleeing] {
        let kind = r32(ped + 0x650);
        if kind == 5 || kind == 0x14 || (call(c, RANDOM, &[]).0 as u32) >> 30 == 0 {
            let bit = (r16(ped + 0x1d0) & 2) as u32;
            let time = r32(got(TIME_MS)).wrapping_add(10000);
            let flags = r64(ped + 0x1c0) | 1 << 39;
            let more = r32(ped + 0x1c8) | bit << 18;
            w32(ped + 0x810, time);
            w64(ped + 0x1c0, flags);
            w32(ped + 0x1c8, more);
        }
    }
});
