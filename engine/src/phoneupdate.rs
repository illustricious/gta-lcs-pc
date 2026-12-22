//! CPhoneInfo::Update (libGame.so 2.4.379): ringing phones, picking one up, hanging up and re-arming.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, fma, sqrt};
use crate::mem::*;

const FIND_PLAYER_PED: u64 = 0x354150;
const FIND_PLAYER_VEHICLE: u64 = 0x354114;
const MAKE_PLAYER_SAFE: u64 = 0x354afc;
const WIDESCREEN_OFF: u64 = 0x326a20;
const WIDESCREEN_ON: u64 = 0x32dffc;
const GET_ASSOCIATION: u64 = 0x2ef998;
const BLEND_ANIMATION: u64 = 0x2ea8e0;
const SET_FINISH_CALLBACK: u64 = 0x2e6fb4;
const GET_PAD: u64 = 0x343870;
const RANDOM: u64 = 0x2e0ae8;
const PLAY_SOUND: u64 = 0x30f808; // PlayOneShotScriptObject(id, position)
const UPDATE_RSL_NODE: u64 = 0x3308cc;
const PED_IN_CONTROL: u64 = 0x41b178;
const SET_HEADING: u64 = 0x35244c;
const CLEAN_REFERENCE: u64 = 0x35dc58;
const CLEAR_FOLLOW_PATH: u64 = 0x42a020;
const PICK_UP: u64 = 0x3d3660; // PhonePickUpCB
const ATAN2F: u64 = 0x7c9280; // PLT

const PHONE: u64 = 0x58;
const TIME: u64 = 0x7f9208; // GOT: milliseconds
const CAMERA: u64 = 0x7f9190; // GOT
const BUSY: u64 = G + 0x890620; // a phone is being used

/// Every other 1/8 s slice of a second or so: whether the ringing phone is in the quiet half.
unsafe fn quiet(slot: u64) -> bool {
    ((r32(got(slot)) >> 3) as u64 * 0x22dc_0d13) & (1 << 0x25) != 0
}
/// Copy the object's matrix to its frame and refresh the node.
unsafe fn refresh(c: *mut Cpu, object: u64, holder: u64) {
    if r64(object + 0x50) != 0 {
        for row in 0..4 {
            for k in 0..3 {
                let at = 0x10 * row + 4 * k;
                let value = r32(object + 0x10 + at);
                w32(r64(object + 0x50) + at, value);
            }
        }
    }
    call(c, UPDATE_RSL_NODE, &[r64(holder)]);
}
/// A random swell of the ringing box; the bell sounds in the loud half.
unsafe fn ring(c: *mut Cpu, holder: u64, only_above_ground: bool) {
    let silent = quiet(0x7f9e68);
    let random = call(c, RANDOM, &[]).0 as u32 & 0x3ff;
    let object = r64(holder);
    w32f(object + 0x38, random as f32 / 16000.0 + 1.0);
    if !silent {
        if only_above_ground {
            let ped = call(c, FIND_PLAYER_PED, &[]).0;
            if !(rf32(ped + 0x48) > -5.0) {
                return;
            }
        }
        call(c, PLAY_SOUND, &[0x4c, r64(holder) + 0x40]);
    }
}
unsafe fn pad_busy(c: *mut Cpu, on: bool) {
    let pad = call(c, GET_PAD, &[0]).0;
    let v = r16(pad + 0xa2);
    w16(pad + 0xa2, if on { v | 0x40 } else { v & !0x40 });
}
/// The player hung up: give the controls back and play the put-down animation.
unsafe fn hang_up(c: *mut Cpu, ped: u64, info: u64) {
    call(c, MAKE_PLAYER_SAFE, &[info, 0]);
    call(c, WIDESCREEN_OFF, &[got(CAMERA)]);
    w8(G + 0x890614, 0);
    w64(G + 0x890618, 0);
    let talking = call(c, GET_ASSOCIATION, &[r64(ped + 0x70), 0xa2]).0;
    if talking != 0 && rf32(talking + 0x18) > 0.5 {
        let put_down = call_f(c, BLEND_ANIMATION, &[r64(ped + 0x70), 0, 0xa1], &[8.0]).0;
        if put_down != 0 {
            w16(put_down + 0x10, r16(put_down + 0x10) & 0xfffb);
            call(c, SET_FINISH_CALLBACK, &[put_down, got(0x7fb150), ped]);
            return;
        }
    }
    pad_busy(c, false);
    if r32(ped + 0x3dc) == 0x13 {
        w32(ped + 0x3dc, 1);
    }
}
/// The player walked into a ringing phone: turn to it and answer.
unsafe fn answer(c: *mut Cpu, ped: u64, info: u64, x: f32, y: f32, object: u64, position: u64) {
    let oy = rf32(object + 0x44);
    let ox = rf32(object + 0x40);
    let mut angle = call_f(c, ATAN2F, &[], &[y - oy, x - ox]).1;
    let turn = f32::from_bits(0x40c9_0fdb);
    if angle < 0.0 {
        angle += turn;
    }
    angle += f32::from_bits(0x3fc9_0fdb);
    if angle > turn {
        angle += f32::from_bits(0xc0c9_0fdb);
    }
    w32f(ped + 0x5c8, angle);
    w32f(ped + 0x5cc, angle);
    call_f(c, SET_HEADING, &[ped + 0x10], &[angle]);
    if r32(ped + 0x3dc) == 0xb {
        let target = r64(ped + 0x448);
        if target != 0 {
            call(c, CLEAN_REFERENCE, &[target, ped + 0x448]);
            w64(ped + 0x448, 0);
        }
        call(c, CLEAR_FOLLOW_PATH, &[ped]);
    }
    w32(ped + 0x3dc, 0x13);
    pad_busy(c, true);
    call(c, WIDESCREEN_ON, &[got(CAMERA)]);
    call(c, MAKE_PLAYER_SAFE, &[info, 1]);
    let pick_up = call_f(c, BLEND_ANIMATION, &[r64(ped + 0x70), 0, 0xa0], &[4.0]).0;
    w64(G + 0x890628, ped);
    w8(BUSY, 1);
    if pick_up != 0 {
        call(c, SET_FINISH_CALLBACK, &[pick_up, got(0x7fb148), position]);
    } else {
        call(c, PICK_UP, &[0, position]);
    }
}

effect!(G_3d3b5c, |c, a| {
    let this = a.x[0];
    let ped = call(c, FIND_PLAYER_PED, &[]).0;
    let info = got(0x7f9120).wrapping_add(r8(got(0x7f9118)) as u64 * 0x1a0);
    if r8(G + 0x890614) == 1 && r32(got(TIME)) > r32(G + 0x890610) {
        hang_up(c, ped, info);
    }
    let vehicle = call(c, FIND_PLAYER_VEHICLE, &[]).0;
    let (x, position) = if vehicle != 0 {
        let x = rf32(call(c, FIND_PLAYER_VEHICLE, &[]).0 + 0x40);
        (x, call(c, FIND_PLAYER_VEHICLE, &[]).0 + 0x40)
    } else {
        (rf32(ped + 0x40), ped + 0x40)
    };
    if ri32(this + 4) < 1 {
        return;
    }
    let y = rf32(position + 4);
    let camera = got(CAMERA);
    let mut i = 0u64;
    loop {
        let phone = this + 8 + i * PHONE;
        let holder = phone + 0x48;
        let distance = || {
            let dy = rf32(camera + 0x34) - rf32(phone + 4);
            let dx = rf32(camera + 0x30) - rf32(phone);
            fma(dx, dx, dy * dy)
        };
        if r8(phone + 0x54) == 0 {
            // one sixteenth of the far phones per frame: arm those that came near
            let object = r64(holder);
            if (r32(got(0x7f96c0)).wrapping_add(r16(object + 0x7a) as u32)) & 0xf == 0 && distance() < 6400.0 {
                w8(phone + 0x54, 1);
            }
        } else {
            let state = r32(phone + 0x50);
            if state.wrapping_sub(4) < 3 {
                if r8(BUSY) & 1 == 0 && quiet(TIME) {
                    ring(c, holder, false);
                } else {
                    w32f(r64(holder) + 0x38, 1.0);
                }
                let object = r64(holder);
                refresh(c, object, holder);
                if (vehicle != 0) as u8 | r8(BUSY) & 1 == 0 && call(c, PED_IN_CONTROL, &[ped]).0 & 1 != 0 {
                    let dx = x - rf32(phone);
                    if (if dx < 0.0 { -dx } else { dx }) < 1.0 {
                        let dy = y - rf32(phone + 4);
                        if (if dy < 0.0 { -dy } else { dy }) < 1.0 {
                            let object = r64(holder);
                            let across = dy * rf32(object + 0x24);
                            let facing = fma(rf32(object + 0x20), dx, across) / sqrt(fma(dx, dx, dy * dy));
                            if facing < f32::from_bits(0xbf59_999a) {
                                answer(c, ped, info, x, y, object, phone);
                            }
                        }
                    }
                }
            } else if state == 8 {
                if r32(got(TIME)).wrapping_sub(r32(phone + 0x40)) >= 0xea61 {
                    w32(phone + 0x50, 6);
                }
            } else if state == 9 {
                if quiet(TIME) {
                    ring(c, holder, true);
                } else {
                    w32f(r64(holder) + 0x38, 1.0);
                }
                let object = r64(holder);
                refresh(c, object, holder);
            }
            if !(distance() <= 10000.0) && !distance().is_nan() {
                w8(phone + 0x54, 0);
            }
        }
        i += 1;
        if i as i64 >= ri32(this + 4) as i64 {
            break;
        }
    }
});
