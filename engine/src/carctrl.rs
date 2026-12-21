//! Pure helpers of CCarCtrl, rewritten from libGame.so 2.4.379 (behaviour unchanged):
//! FindMaxSteerAngle (0x3bc788), FindSpeedMultiplier (0x3ba214) and FindPathDirection (0x3b9bf8), plus the small bookkeeping around
//! them: a mission-vehicle id test (0x3ba1e4), the two-slot recent vehicle list (0x3bc7a8, 0x3bc824, 0x3bc854) and a lane
//! state helper (0x3bc864).

use crate::cpu::Cpu;
use crate::guest::{fma, fmax, sqrt};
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
