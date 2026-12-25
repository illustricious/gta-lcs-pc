//! Pure helpers of CCarCtrl, rewritten from libGame.so 2.4.379 (behaviour unchanged):
//! FindMaxSteerAngle (0x3bc788), FindSpeedMultiplier (0x3ba214) and FindPathDirection (0x3b9bf8), plus the small bookkeeping around
//! them: a mission-vehicle id test (0x3ba1e4), the two-slot recent vehicle list (0x3bc7a8, 0x3bc824, 0x3bc854) and a lane
//! state helper (0x3bc864).

use crate::cpu::Cpu;
use crate::guest::{call, call_f, fcvtzu, fma, fmax, fmin, sqrt};
use crate::math::limit_radian;
use crate::mem::*;
use crate::verify::{self, Ret};

const GOT_RECENT: u64 = 0x7faf00; // two vehicle pointers
const GOT_RECENT_TIME: u64 = 0x7faf10; // two u32 timestamps
const GOT_TIMER_MS: u64 = 0x7f9208; // CTimer::m_snTimeInMilliseconds
const GOT_PLAYER_INFO: u64 = 0x7f9608; // -> pointer to a struct with two u16 ids at 0x106 and 0x10a
const GOT_PATH_NODES: u64 = 0x7f9338; // -> -> pointer to the path nodes (0x14 bytes each)

extern "C" {
    fn G_3bc788_orig(c: *mut Cpu);
    fn G_3ba214_orig(c: *mut Cpu);
    fn G_3b9bf8_orig(c: *mut Cpu);
    fn G_3ba1e4_orig(c: *mut Cpu);
    fn G_3bc7a8_orig(c: *mut Cpu);
    fn G_3bc824_orig(c: *mut Cpu);
    fn G_3bc854_orig(c: *mut Cpu);
    fn G_3bc864_orig(c: *mut Cpu);
    fn G_3bab9c_orig(c: *mut Cpu);
    fn G_3ba14c_orig(c: *mut Cpu);
    fn G_3bae38_orig(c: *mut Cpu);
    fn G_3baf08_orig(c: *mut Cpu);
}

/// Model 0x9e (the tank-like one) may steer further than the rest.
#[no_mangle]
pub unsafe extern "C" fn G_3bc788(c: *mut Cpu) {
    let vehicle = (*c).x[0];
    verify::port(c, G_3bc788_orig, Ret::S0, |c| unsafe {
        let angle = if r16(vehicle + 0x7c) == 0x9e { f32::from_bits(0x3f33_3333) } else { 0.5 };
        c.set_s(0, angle);
    });
}

/// 1.0 at or below `from`, falling to `slowest` at `to` and beyond, for the turn `angle`.
#[no_mangle]
pub unsafe extern "C" fn G_3ba214(c: *mut Cpu) {
    let (angle, from, to, slowest) = ((*c).s(0), (*c).s(1), (*c).s(2), (*c).s(3));
    verify::port(c, G_3ba214_orig, Ret::S0, |c| unsafe {
        let a = limit_radian(c, angle);
        let a = if a < 0.0 { -a } else { a };
        let over = fmax(a - from, 0.0);
        let span = to - from;
        let ramp = fma(-over / span, 1.0 - slowest, 1.0);
        c.set_s(0, if over > span { slowest } else { ramp });
    });
}

/// Which way the road turns at node `b` when going from `a` to `c`: 4 right, 2 left, 1 straight, 0 if a leg is empty.
unsafe fn path_direction(a: u64, b: u64, third: u64) -> u32 {
    let nodes = r64(r64(got(GOT_PATH_NODES)));
    let point = |i: u64| {
        let n = nodes.wrapping_add(i.wrapping_mul(20));
        (ri16(n + 4) as f32 * 0.125, ri16(n + 6) as f32 * 0.125)
    };
    let (ax, ay) = point(a);
    let (bx, by) = point(b);
    let (cx, cy) = point(third);
    let (dy, dx) = (by - ay, bx - ax);
    let first = sqrt(fma(dx, dx, dy * dy));
    if first == 0.0 {
        return 0;
    }
    let (ey, ex) = (cy - by, cx - bx);
    let second = sqrt(fma(ex, ex, ey * ey));
    if second == 0.0 {
        return 0;
    }
    let turn = fma(dx / first, ey / second, ex / second * (-dy / first));
    if turn > f32::from_bits(0x3f45_1eb8) {
        4
    } else if turn < f32::from_bits(0xbf45_1eb8) {
        2
    } else {
        1
    }
}

#[no_mangle]
pub unsafe extern "C" fn G_3b9bf8(c: *mut Cpu) {
    let (a, b, third) = ((*c).x[0] as u32 as i32 as i64 as u64, (*c).x[1] as u32 as i32 as i64 as u64, (*c).x[2] as u32 as i32 as i64 as u64);
    verify::port(c, G_3b9bf8_orig, Ret::W0, |c| unsafe { c.set_w(0, path_direction(a, b, third)) });
}

/// Is `id` one of the two ids kept in the struct the global points to (1 or 0).
#[no_mangle]
pub unsafe extern "C" fn G_3ba1e4(c: *mut Cpu) {
    let id = (*c).x[0] as u32;
    verify::port(c, G_3ba1e4_orig, Ret::W0, |c| unsafe {
        let info = r64(got(GOT_PLAYER_INFO));
        c.set_w(0, (r16(info + 0x106) as u32 == id || r16(info + 0x10a) as u32 == id) as u32);
    });
}

/// Remember `v` in the two-slot list, with the time: the slot that holds it, else a free one, else the older one.
#[no_mangle]
pub unsafe extern "C" fn G_3bc7a8(c: *mut Cpu) {
    let v = (*c).x[0];
    let (list, times) = (got(GOT_RECENT), got(GOT_RECENT_TIME));
    verify::port_regions(c, G_3bc7a8_orig, Ret::None, &[(list, 16), (times, 8)], |_| unsafe {
        let (a, b) = (r64(list), r64(list + 8));
        let slot = if a == v {
            0
        } else if b == v {
            1
        } else {
            let slot = if a == 0 {
                0
            } else if b == 0 {
                1
            } else {
                (r32(times + 4) < r32(times)) as u64
            };
            w64(list + slot * 8, v);
            slot
        };
        w32(times + slot * 4, r32(got(GOT_TIMER_MS)));
    });
}

/// Forget `v`.
#[no_mangle]
pub unsafe extern "C" fn G_3bc824(c: *mut Cpu) {
    if porttest_faked(0x3bc824, c) != 0 {
        return;
    }
    let v = (*c).x[0];
    let list = got(GOT_RECENT);
    verify::port_regions(c, G_3bc824_orig, Ret::None, &[(list, 16)], |_| unsafe {
        if r64(list) == v {
            w64(list, 0);
        }
        if r64(list + 8) == v {
            w64(list + 8, 0);
        }
    });
}

/// Forget both.
#[no_mangle]
pub unsafe extern "C" fn G_3bc854(c: *mut Cpu) {
    let list = got(GOT_RECENT);
    verify::port_regions(c, G_3bc854_orig, Ret::None, &[(list, 16)], |_| unsafe {
        w64(list, 0);
        w64(list + 8, 0);
    });
}

/// Writes a small state (1, 2 or 3) to `*out` from the flag bits 0 and 3 of the word at +0x2cd; returns 1.
#[no_mangle]
pub unsafe extern "C" fn G_3bc864(c: *mut Cpu) {
    let (obj, out) = ((*c).x[0], (*c).x[1]);
    verify::port_regions(c, G_3bc864_orig, Ret::W0, &[(out, 4)], |c| unsafe {
        let flags = r32(obj + 0x2cd);
        let state = if flags & 1 != 0 { 2 } else if flags & 8 != 0 { 3 } else { 1 };
        w32(out, state);
        c.set_w(0, 1);
    });
}

const ATAN2F: u64 = 0x7c9280; // PLT
const TWO_PI: f32 = f32::from_bits(0x40c9_0fdb);

unsafe fn angle_to(c: *mut Cpu, dy: f32, dx: f32) -> f32 {
    let a = call_f(c, ATAN2F, &[], &[dy, dx]).1;
    if a < 0.0 {
        a + TWO_PI
    } else {
        a
    }
}

/// Steering, throttle and brake that drive the car `v` towards the point (tx, ty): x2 gets the steer angle, x3 the gas,
/// x4 the brake (all floats) and x5 a handbrake flag (byte).
#[no_mangle]
pub unsafe extern "C" fn G_3bab9c(c: *mut Cpu) {
    let (v, aux, steer_out, gas_out, brake_out, hand_out) = ((*c).x[0], (*c).x[1], (*c).x[2], (*c).x[3], (*c).x[4], (*c).x[5]);
    let (tx, ty) = ((*c).s(0), (*c).s(1));
    verify::port_regions(c, G_3bab9c_orig, Ret::None, &[(steer_out, 4), (gas_out, 4), (brake_out, 4), (hand_out, 1)], |c| unsafe {
        w8(hand_out, 0);
        let (fx, fy) = (rf32(v + 0x20), rf32(v + 0x24));
        let len = sqrt(fma(fx, fx, fy * fy));
        let (hx, hy) = if len == 0.0 { (1.0, fy) } else { (fx / len, fy / len) };
        let (px, py) = (rf32(v + 0x40), rf32(v + 0x44));
        let to_target = angle_to(c, ty - py, tx - px);
        let heading = angle_to(c, hy, hx);
        let mut target = to_target;
        if r8(v + 0x1c5) == 2 {
            target = call_f(c, 0x3b75e8, &[v, aux], &[target, heading]).1;
        }
        let d = limit_radian(c, target - heading);
        let (vx, vy, vz) = (rf32(v + 0x90), rf32(v + 0x94), rf32(v + 0x98));
        let speed = sqrt(fma(vz, vz, fma(vx, vx, vy * vy)));
        if speed > f32::from_bits(0x3e99_999a) {
            let a = if d < 0.0 { -d } else { d };
            if a > f32::from_bits(0x3f33_3333) {
                w8(hand_out, 1);
            }
        }
        let limit = if r16(v + 0x7c) == 0x9e { f32::from_bits(0x3f33_3333) } else { 0.5 };
        let steer = if d < -limit { -limit } else { d };
        let d2 = limit_radian(c, to_target - heading);
        let a2 = if d2 < 0.0 { -d2 } else { d2 };
        let over = fmax(a2 + f32::from_bits(0xbecc_cccd), 0.0);
        let ratio = over / f32::from_bits(0xbf4c_ccce);
        let factor = if over > f32::from_bits(0x3f4c_cccd) { f32::from_bits(0x3ecc_cccd) } else { fma(ratio, f32::from_bits(0x3f19_999a), 1.0) };
        let speed60 = speed * 60.0;
        let want = factor * (ri8(v + 0x1d0) as f32) - speed60;
        w32f(brake_out, 0.0);
        if want > 0.0 {
            w32f(gas_out, if speed60 < 25.0 { fmin(want / 10.0, 1.0) } else { 1.0 });
        } else {
            w32f(gas_out, 0.0);
            w32f(brake_out, fmin(want / -20.0, 0.5));
        }
        w32f(steer_out, if steer > limit { limit } else { steer });
    });
}

const GOT_TIME_STEP: u64 = 0x7f91e8;

/// CCarCtrl's counters and lists back to their start values.
#[no_mangle]
pub unsafe extern "C" fn G_3ba14c(c: *mut Cpu) {
    let one = got(0x7f90c0);
    let words = [got(0x7f9ef8), got(0x7faea0), got(0x7faea8), got(0x7faeb0), got(0x7faf08), got(0x7fae80), got(0x7fae78)];
    let mode = got(0x7fae90);
    let (recent, block) = (got(GOT_RECENT), got(0x7faec8));
    let regions = [
        (one, 4), (words[0], 4), (words[1], 4), (words[2], 4), (words[3], 4), (words[4], 4), (words[5], 4), (words[6], 4),
        (mode, 1), (recent, 16), (block, 0x2c),
    ];
    verify::port_regions(c, G_3ba14c_orig, Ret::None, &regions, |_| unsafe {
        w32(one, 1.0f32.to_bits());
        for w in words {
            w32(w, 0);
        }
        w8(mode, 2);
        w64(recent, 0);
        w64(recent + 8, 0);
        for i in 0..11 {
            w32(block + i * 4, 0);
        }
    });
}

/// Drive `v` at where a target at (s0, s1) moving at (s2, s3) will be 60 steps on (speed capped), and move the
/// mission on once within 5 units of that point.
#[no_mangle]
pub unsafe extern "C" fn G_3bae38(c: *mut Cpu) {
    let v = (*c).x[0];
    let outs = [(*c).x[1], (*c).x[2], (*c).x[3], (*c).x[4]];
    let (x, y, vx, vy) = ((*c).s(0), (*c).s(1), (*c).s(2), (*c).s(3));
    let regions = [(outs[0], 4), (outs[1], 4), (outs[2], 4), (outs[3], 1), (v + 0x1c5, 2)];
    verify::port_regions(c, G_3bae38_orig, Ret::None, &regions, |c| unsafe {
        let (mut vx, mut vy) = (vx, vy);
        let speed = sqrt(fma(vx, vx, vy * vy));
        let cap = f32::from_bits(0x3e05_1eb8);
        if speed > cap {
            let k = cap / speed;
            vx = k * vx;
            vy *= k;
        }
        let (tx, ty) = (fma(vx, 60.0, x), fma(vy, 60.0, y));
        w8(v + 0x1c5, 2);
        call_f(c, 0x3bab9c, &[v, 0, outs[0], outs[1], outs[2], outs[3]], &[tx, ty]);
        let (dx, dy) = (tx - rf32(v + 0x40), ty - rf32(v + 0x44));
        if fma(dx, dx, dy * dy) < 25.0 {
            w8(v + 0x1c6, if r8(v + 0x1c6) == 0x12 { 0x13 } else { 6 });
        }
    });
}

unsafe fn speed_of(v: u64) -> f32 {
    let (x, y, z) = (rf32(v + 0x90), rf32(v + 0x94), rf32(v + 0x98));
    sqrt(fma(z, z, fma(x, x, y * y)))
}

/// Ramming mission of `v` against the point (s0, s1), moving at (s2, s3): back to chasing when far, over when both
/// cars have come to rest (or the player's car has stayed put next to it for 2.5 s).
unsafe fn ram_update(c: *mut Cpu, v: u64, outs: [u64; 4], point: [f32; 4]) {
    let [x, y, vx, vy] = point;
    w32(outs[0], 0);
    w32(outs[1], 0);
    w32(outs[2], 1.0f32.to_bits());
    w8(outs[3], 1);
    let (dy, dx) = (rf32(v + 0x44) - y, rf32(v + 0x40) - x);
    let near = fma(dx, dx, dy * dy);
    let mission = r8(v + 0x1c6);
    if near > 100.0 {
        w8(v + 0x1c6, if mission == 0x13 { 0x12 } else { 5 });
        return;
    }
    let player = |c: *mut Cpu| unsafe { call(c, 0x354114, &[]).0 };
    let flagged = |v: u64| unsafe { r8(v + 0x2cd) & 1 != 0 };
    let done = if mission == 0x13 {
        let (cx, cy) = (rf32(v + 0x90), rf32(v + 0x94));
        fma(cx, cx, cy * cy) < f32::from_bits(0x38d1_b717) && fma(vx, vx, vy * vy) < f32::from_bits(0x39d1_b717) && flagged(v)
    } else {
        let still = f32::from_bits(0x3d4c_cccd);
        let pv = player(c);
        let slow = pv != 0 && speed_of(pv) < still;
        if slow {
            let step = rf32(got(GOT_TIME_STEP));
            let ms = fcvtzu(fma(step, f32::from_bits(0x4185_5555), r16(v + 0x2fc) as f32));
            w16(v + 0x2fc, ms.min(0xffff) as u16);
        } else {
            w16(v + 0x2fc, 0);
        }
        let pv = player(c);
        if pv != 0 && call(c, 0x4f9468, &[pv]).0 as u8 == 0 {
            let pv = player(c);
            speed_of(pv) < still && r16(v + 0x2fc) >= 0x9c5 && flagged(v) && near < 100.0
        } else {
            flagged(v) && near < 100.0
        }
    };
    if done {
        call(c, 0x3b19f0, &[v]);
        w8(v + 0x1d0, 0);
        w8(v + 0x1c6, 0);
    }
}

#[no_mangle]
pub unsafe extern "C" fn G_3baf08(c: *mut Cpu) {
    let v = (*c).x[0];
    let outs = [(*c).x[1], (*c).x[2], (*c).x[3], (*c).x[4]];
    let point = [(*c).s(0), (*c).s(1), (*c).s(2), (*c).s(3)];
    // Ending the mission (0x3b19f0) tells the people aboard and draws random numbers: it must not run twice, so a car
    // with anyone in it is not shadowed.
    if r64(v + 0x248) != 0 || r8(v + 0x294) != 0 {
        ram_update(c, v, outs, point);
        return;
    }
    let regions = [(outs[0], 4), (outs[1], 4), (outs[2], 4), (outs[3], 1), (v + 0x1c6, 1), (v + 0x1d0, 1), (v + 0x2fc, 2)];
    verify::port_regions(c, G_3baf08_orig, Ret::None, &regions, |c| unsafe { ram_update(c, v, outs, point) });
}

extern "C" {
    fn porttest_faked(address: u32, c: *mut Cpu) -> i32;
}
