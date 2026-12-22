//! The CPad getters that do not carry a PC key binding: d-pad and stick reads, the menu (Gui*) edge detectors,
//! camera and sniper look, car gun, DoubleJump and Clear. Behaviour is exactly that of libGame.so 2.4.379; each is
//! checked against the recompiled original with LCS_RS_VERIFY=1 (random inputs in game/porttest.c).
//!
//! Pad offsets are listed in pad.rs. The previous frame's state is the same field 0x34 bytes later.

use crate::cpu::Cpu;
use crate::mem::*;
use crate::verify::{self, Ret};

const PADS: u64 = 0x7f9280; // GOT: the pad array (0xe0 bytes each)
const TIME: u64 = 0x7f9208; // GOT: u32 game time in ms
const TOUCH_DPAD: u64 = 0x7f9bd8; // GOT: u8, the d-pad stands in for the stick
const LOOK_SCALE: u64 = 0x7f9da0; // GOT: f32
const LOOK_INVERT: u64 = 0x7f9da8; // GOT: u8
const CLEAR_DEFAULTS: u64 = 0x235610; // 16 bytes of constant data
// last stick value seen by each menu edge detector (i16 globals)
const LAST_UP: u64 = 0x855424;
const LAST_DOWN: u64 = 0x855428;
const LAST_LEFT: u64 = 0x85542c;
const LAST_RIGHT: u64 = 0x855430;
const LAST_LEFT_UP: u64 = 0x855434;
const LAST_RIGHT_UP: u64 = 0x855438;

/// Returns a value in w0, writes nothing.
macro_rules! query {
    ($name:ident, $orig:ident, |$pad:ident| $body:expr) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            verify::port(c, $orig, Ret::W0, |c| unsafe {
                let $pad = c.x[0];
                let value: u32 = $body;
                c.set_w(0, value);
            });
        }
    };
}

/// Returns a value in w0 and writes the listed memory ranges.
macro_rules! change {
    ($name:ident, $orig:ident, |$pad:ident| [$($region:expr),*], $body:expr) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            let $pad = (*c).x[0];
            let regions = [$($region),*];
            verify::port_regions(c, $orig, Ret::W0, &regions, |c| unsafe {
                let value: u32 = $body;
                c.set_w(0, value);
            });
        }
    };
}

unsafe fn touch() -> bool {
    r8(got(TOUCH_DPAD)) != 0
}
unsafe fn nz(a: u64) -> bool {
    r16(a) != 0
}
unsafe fn disabled(pad: u64) -> bool {
    nz(pad + 0xa2)
}
unsafe fn scheme(pad: u64) -> u16 {
    r16(pad + 0x9e)
}
/// Offset of a d-pad direction: up 0x12, down 0x14, left 0x16, right 0x18; the touch copies are 8 bytes later.
unsafe fn dir(off: u64) -> u64 {
    if touch() { off + 8 } else { off }
}
unsafe fn pressed(pad: u64, off: u64) -> bool {
    nz(pad + off) && !nz(pad + off + 0x34)
}
unsafe fn released(pad: u64, off: u64) -> bool {
    !nz(pad + off) && nz(pad + off + 0x34)
}
/// (positive - negative) / 2, rounding toward zero.
unsafe fn axis(pad: u64, pos: u64, neg: u64) -> i32 {
    (ri16(pad + pos) as i32 - ri16(pad + neg) as i32) / 2
}

query!(G_3451b4, G_3451b4_orig, |p| pressed(p, dir(0x12)) as u32); // DPadUpJustDown
query!(G_3451f8, G_3451f8_orig, |p| pressed(p, dir(0x14)) as u32); // DPadDownJustDown
query!(G_34523c, G_34523c_orig, |p| pressed(p, dir(0x16)) as u32); // DPadLeftJustDown
query!(G_345280, G_345280_orig, |p| pressed(p, dir(0x18)) as u32); // DPadRightJustDown
query!(G_347428, G_347428_orig, |p| released(p, dir(0x12)) as u32); // DPadUpJustUp
query!(G_347474, G_347474_orig, |p| released(p, dir(0x14)) as u32); // DPadDownJustUp
query!(G_3474c0, G_3474c0_orig, |p| released(p, dir(0x16)) as u32); // DPadLeftJustUp
query!(G_34750c, G_34750c_orig, |p| released(p, dir(0x18)) as u32); // DPadRightJustUp
query!(G_3458a0, G_3458a0_orig, |p| ri16(p + dir(0x12)) as u32); // GetDPadUp
query!(G_34587c, G_34587c_orig, |p| ri16(p + dir(0x14)) as u32); // GetDPadDown
query!(G_345660, G_345660_orig, |p| ri16(p + dir(0x16)) as u32); // GetDPadLeft
query!(G_34563c, G_34563c_orig, |p| ri16(p + dir(0x18)) as u32); // GetDPadRight

// CycleCameraMode{Up,Down,}JustDown
query!(G_345eac, G_345eac_orig, |p| (!nz(p + 0xe) && pressed(p, dir(0x12))) as u32);
query!(G_345ef8, G_345ef8_orig, |p| pressed(p, dir(0x14)) as u32);
query!(G_345f3c, G_345f3c_orig, |p| (!nz(p + 0xe) && pressed(p, dir(0x12))) as u32);
// ChangeStation{Up,Down}JustDown
query!(G_345f88, G_345f88_orig, |p| (!disabled(p) && scheme(p) <= 3 && pressed(p, dir(0x18))) as u32);
query!(G_345fe0, G_345fe0_orig, |p| (!disabled(p) && scheme(p) <= 3 && pressed(p, dir(0x16))) as u32);

// GetLeftStickX / Y
query!(G_34545c, G_34545c_orig, |p| if touch() { axis(p, 0x18, 0x16) as u32 } else { r16(p + 2) as u32 });
query!(G_345540, G_345540_orig, |p| if touch() { axis(p, 0x14, 0x12) as u32 } else { r16(p + 4) as u32 });

/// The stick, or half the d-pad difference when that is larger. With a touch d-pad its difference stands in for the
/// stick, and the copies 8 bytes later are the d-pad.
unsafe fn analogue(pad: u64, stick: u64, pos: u64, neg: u64) -> u32 {
    if scheme(pad) > 3 {
        return 0;
    }
    let s = if touch() { axis(pad, pos, neg) as u32 } else { r16(pad + stick) as u32 };
    let d = ri16(pad + dir(pos)) as i32 - ri16(pad + dir(neg)) as i32;
    let t = (d + (d < 0) as i32) as u32;
    if (s as i16).wrapping_abs() > ((t >> 1) as u16 as i16).wrapping_abs() { s } else { t >> 1 }
}
query!(G_3456e0, G_3456e0_orig, |p| analogue(p, 2, 0x18, 0x16)); // GetAnalogueLeftRight
query!(G_3457dc, G_3457dc_orig, |p| analogue(p, 4, 0x14, 0x12)); // GetAnalogueUpDown

unsafe fn car_gun(pad: u64) -> bool {
    !disabled(pad) && scheme(pad) <= 3 && r8(pad + 0xde) == 0
}
query!(G_345574, G_345574_orig, |p| if car_gun(p) && nz(p + 0x2c) { r16(p + 8) as u32 } else { 0 }); // GetCarGunUpDown
query!(G_3455a8, G_3455a8_orig, |p| (car_gun(p) && nz(p + 0x2c)) as u32); // GetCarGunFired
query!(G_345af8, G_345af8_orig, |p| (car_gun(p) && nz(p + 0x2c) && !nz(p + 0x60)) as u32); // CarGunJustDown
query!(G_345b34, G_345b34_orig, |p| (car_gun(p) && !nz(p + 0x2c) && nz(p + 0x60)) as u32); // CarGunJustUp
// GetCarGunLeftRight(bool): the argument is ignored
query!(G_3455dc, G_3455dc_orig, |p| if disabled(p) || scheme(p) > 3 { 0 } else { axis(p, dir(0x18), dir(0x16)) as u32 });

query!(G_3465b4, G_3465b4_orig, |p| (!disabled(p) && scheme(p) <= 1 && nz(p + 0x30)) as u32); // ForceCameraBehindVehicle
query!(G_3465e0, G_3465e0_orig, |p| (!disabled(p) && scheme(p) <= 3 && nz(p + dir(0x12))) as u32); // SniperZoomIn
query!(G_346628, G_346628_orig, |p| (!disabled(p) && scheme(p) <= 3 && nz(p + dir(0x14))) as u32); // SniperZoomOut
query!(G_346ed4, G_346ed4_orig, |p| (scheme(p) <= 3 && nz(p + 0xe) && nz(p + dir(0x14))) as u32); // EnterFreeAim
query!(G_346e08, G_346e08_orig, |p| released(p, 0x28) as u32); // GuiBackJustUp

/// A look axis scaled by the sensitivity and clamped to i16.
unsafe fn look(v: i16) -> u32 {
    let scaled = (rf32(got(LOOK_SCALE)) + 0.5) * v as f32;
    (scaled as i32).clamp(-0x8000, 0x7fff) as u32
}
// SniperModeLookLeftRight
query!(G_346780, G_346780_orig, |p| look(if touch() { axis(p, 0x18, 0x16) as i16 } else { r16(p + 2) as i16 }));
// SniperModeLookUpDown
query!(G_3467f0, G_3467f0_orig, |p| {
    let v = if touch() { axis(p, 0x14, 0x12) } else { r16(p + 4) as i32 };
    look(if r8(got(LOOK_INVERT)) != 0 { v as i16 } else { v.wrapping_neg() as i16 })
});
// LookAroundLeftRight / UpDown: always the first pad
query!(G_34689c, G_34689c_orig, |_p| look(ri16(got(PADS) + 6)));
query!(G_3468e8, G_3468e8_orig, |_p| {
    let v = r16(got(PADS) + 8) as i32;
    look(if r8(got(LOOK_INVERT)) != 0 { v as i16 } else { v.wrapping_neg() as i16 })
});

// LeftStickX / YJustActivated
query!(G_45d3f8, G_45d3f8_orig, |p| if touch() {
    (pressed(p, 0x12) || pressed(p, 0x14)) as u32
} else {
    pressed(p, 2) as u32
});
query!(G_45d450, G_45d450_orig, |p| if touch() {
    (pressed(p, 0x16) || pressed(p, 0x18)) as u32
} else {
    pressed(p, 4) as u32
});

/// What the menu detectors compare: half the d-pad difference of the first pad with a touch d-pad, else its stick.
unsafe fn menu_value(stick: u64, pos: u64, neg: u64) -> u32 {
    let pad = got(PADS);
    if touch() { axis(pad, pos, neg) as u32 } else { r16(pad + stick) as u32 }
}

/// Gui{Up,Down,Left,Right}: true when the stick reaches `limit` from no further than `was`, or on a new press of the
/// d-pad direction `off` of this pad.
unsafe fn gui(pad: u64, stick: u64, pos: u64, neg: u64, last: u64, limit: i32, was: i32, off: u64) -> u32 {
    let v = menu_value(stick, pos, neg) as i16 as i32;
    let prev = ri16(G + last) as i32;
    w16(G + last, v as u16);
    let crossed = if limit > 0 { v >= limit && prev <= was } else { v <= limit && prev >= was };
    (crossed || pressed(pad, dir(off))) as u32
}
change!(G_346b78, G_346b78_orig, |p| [(G + LAST_UP, 2)], gui(p, 4, 0x14, 0x12, LAST_UP, -16, -5, 0x12));
change!(G_346c90, G_346c90_orig, |p| [(G + LAST_DOWN, 2)], gui(p, 4, 0x14, 0x12, LAST_DOWN, 16, 5, 0x14));
change!(G_346948, G_346948_orig, |p| [(G + LAST_LEFT, 2)], gui(p, 2, 0x18, 0x16, LAST_LEFT, -26, -20, 0x16));
change!(G_346a60, G_346a60_orig, |p| [(G + LAST_RIGHT, 2)], gui(p, 2, 0x18, 0x16, LAST_RIGHT, 26, 20, 0x18));

/// GetAnaloguePad{Up,Down,Left,Right}.
unsafe fn analogue_pad(stick: u64, pos: u64, neg: u64, last: u64, past: fn(i16) -> bool, was: fn(i16) -> bool) -> u32 {
    let v = menu_value(stick, pos, neg);
    let prev = ri16(G + last);
    w16(G + last, v as u16);
    (past(v as i16) && was(prev)) as u32
}
change!(G_346c28, G_346c28_orig, |_p| [(G + LAST_UP, 2)], analogue_pad(4, 0x14, 0x12, LAST_UP, |v| v < -15, |p| p > -6));
change!(G_346d40, G_346d40_orig, |_p| [(G + LAST_DOWN, 2)], analogue_pad(4, 0x14, 0x12, LAST_DOWN, |v| v > 15, |p| p < 6));
change!(G_3469f8, G_3469f8_orig, |_p| [(G + LAST_LEFT, 2)], analogue_pad(2, 0x18, 0x16, LAST_LEFT, |v| v < -25, |p| p > -21));
change!(G_346b10, G_346b10_orig, |_p| [(G + LAST_RIGHT, 2)], analogue_pad(2, 0x18, 0x16, LAST_RIGHT, |v| v > 25, |p| p < 21));

/// GetAnaloguePad{Left,Right}JustUp.
unsafe fn analogue_up(last: u64, was: fn(i16) -> bool) -> u32 {
    let p = got(PADS);
    let ok = !disabled(p) && ri16(p) <= 6 && scheme(p) <= 3;
    let v = if ok { menu_value(2, 0x18, 0x16) as u16 } else { 0 };
    let prev = ri16(G + last);
    w16(G + last, v);
    (v == 0 && was(prev)) as u32
}
change!(G_347328, G_347328_orig, |_p| [(G + LAST_LEFT_UP, 2)], analogue_up(LAST_LEFT_UP, |p| p < 0));
change!(G_3473a8, G_3473a8_orig, |_p| [(G + LAST_RIGHT_UP, 2)], analogue_up(LAST_RIGHT_UP, |p| p > 0));

/// int CPad::DoubleJump(): 2 for two jumps within 750 ms, 1 for a single one once the second did not come.
unsafe fn double_jump(p: u64) -> u32 {
    if disabled(p) {
        return 0;
    }
    let time = r32(got(TIME));
    if scheme(p) <= 3 && pressed(p, 0x26) {
        w32(p + 0xcc, r32(p + 0xd0));
        w32(p + 0xd0, time);
    }
    let first = time.wrapping_sub(r32(p + 0xcc)) as i32;
    let second = time.wrapping_sub(r32(p + 0xd0)) as i32;
    let result = if first < 750 && second < 750 {
        2
    } else if first > 750 && (51..=249).contains(&second) && scheme(p) <= 3 && nz(p + 0x26) {
        1
    } else {
        return 0;
    };
    w32(p + 0xcc, -10000i32 as u32);
    w32(p + 0xd0, -10000i32 as u32);
    result
}
change!(G_345ce8, G_345ce8_orig, |p| [(p + 0xcc, 8)], double_jump(p));

// GetPad(int) returns a pointer; InputHowLongAgo a time difference
extern "C" {
    fn G_343870_orig(c: *mut Cpu);
    fn G_346f1c_orig(c: *mut Cpu);
    fn G_3437c0_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_343870(c: *mut Cpu) {
    verify::port(c, G_343870_orig, Ret::X0, |c| unsafe {
        c.x[0] = got(PADS).wrapping_add((c.w(0) as i32 as i64 * 0xe0) as u64);
    });
}
query!(G_343898, G_343898_orig, |p| r32(got(TIME)).wrapping_sub(r32(p + 0xc0)));

/// void CPad::ResetAverageWeapon()
#[no_mangle]
pub unsafe extern "C" fn G_346f1c(c: *mut Cpu) {
    let p = (*c).x[0];
    verify::port_regions(c, G_346f1c_orig, Ret::None, &[(p + 0xc4, 8)], |_| unsafe {
        let v = if car_gun(p) { ri16(p + 0x2c) as u32 } else { 0 };
        w32(p + 0xc4, v);
        w32(p + 0xc8, 1);
    });
}

/// void CPad::Clear(bool resetDisabled)
#[no_mangle]
pub unsafe extern "C" fn G_3437c0(c: *mut Cpu) {
    let p = (*c).x[0];
    verify::port_regions(c, G_3437c0_orig, Ret::None, &[(p, 0xe0)], |c| unsafe {
        let zero = |from: u64, len: usize| core::ptr::write_bytes((p + from) as *mut u8, 0, len);
        let (accelerate, gun, horn, keep) = (r16(p + 0x2a), r16(p + 0x2c), r16(p + 0x22), r8(p + 0xdd));
        zero(0, 0x32);
        zero(0x36, 0x30);
        if keep != 0 {
            w16(p + 0x2a, accelerate);
        }
        if r8(p + 0xde) != 0 {
            w16(p + 0x2c, gun);
        }
        if r8(p + 0xdf) != 0 {
            w16(p + 0x22, horn);
        }
        zero(0xa5, 1);
        zero(0xa0, 2);
        zero(0x84, 0x18);
        zero(0x9c, 2);
        if c.w(1) & 1 != 0 {
            zero(0xa2, 2);
        }
        zero(0xad, 4);
        zero(0xa6, 8);
        zero(0x6c, 0x18);
        w64(p + 0xb1, 0x2020202020202020);
        w32(p + 0xb9, 0x20202020);
        w64(p + 0xc4, r64(G + CLEAR_DEFAULTS));
        w64(p + 0xcc, r64(G + CLEAR_DEFAULTS + 8));
        w32(p + 0xc0, r32(got(TIME)));
    });
}
