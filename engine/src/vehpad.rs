//! Small functions of CVehicle and CPad (libGame.so 2.4.379).

use crate::cpu::Cpu;
use crate::guest::{call, fma};
use crate::mem::*;

const TIME_STEP: u64 = 0x7f91e8; // GOT
const LAW_ENFORCERS: u64 = 0x7faea0; // GOT
const TOUCHSCREEN: u64 = 0x7f9210; // GOT
const SHOW_SKIP: u64 = 0x7cec30;
const SET_MISSION: u64 = 0x7cec70;

// The base class's virtual functions that do nothing, and the pad's missing shakes.
change!(G_4d8dcc, G_4d8dcc_orig, None, |a| [], |c| {});
change!(G_4e37a0, G_4e37a0_orig, None, |a| [], |c| {});
change!(G_4e37a4, G_4e37a4_orig, None, |a| [], |c| {});
change!(G_4e713c, G_4e713c_orig, None, |a| [], |c| {});
change!(G_4e7160, G_4e7160_orig, None, |a| [], |c| {});
change!(G_4e716c, G_4e716c_orig, None, |a| [], |c| {});
change!(G_4e71a8, G_4e71a8_orig, None, |a| [], |c| {});
change!(G_4f18b0, G_4f18b0_orig, None, |a| [], |c| {});
change!(G_4f18b4, G_4f18b4_orig, None, |a| [], |c| {});
change!(G_4f18c0, G_4f18c0_orig, None, |a| [], |c| {});
change!(G_4fc8cc, G_4fc8cc_orig, None, |a| [], |c| {});
change!(G_3438bc, G_3438bc_orig, None, |a| [], |c| {});
change!(G_3438c0, G_3438c0_orig, None, |a| [], |c| {});
change!(G_3452c8, G_3452c8_orig, None, |a| [], |c| {});

// The ones that answer no.
change!(G_4e37c8, G_4e37c8_orig, W0, |a| [], |c| { c.x[0] = 0 });
change!(G_4e7140, G_4e7140_orig, W0, |a| [], |c| { c.x[0] = 0 });
change!(G_4e7148, G_4e7148_orig, W0, |a| [], |c| { c.x[0] = 0 });
change!(G_4e7150, G_4e7150_orig, W0, |a| [], |c| { c.x[0] = 0 });
change!(G_4e7158, G_4e7158_orig, W0, |a| [], |c| { c.x[0] = 0 });
change!(G_4e7164, G_4e7164_orig, W0, |a| [], |c| { c.x[0] = 0 });
change!(G_4e7170, G_4e7170_orig, W0, |a| [], |c| { c.x[0] = 0 });
change!(G_4f18b8, G_4f18b8_orig, W0, |a| [], |c| { c.x[0] = 0 });
change!(G_3464dc, G_3464dc_orig, W0, |a| [], |c| { c.x[0] = 0 });
change!(G_347318, G_347318_orig, W0, |a| [], |c| { c.x[0] = 0 });

/// float CVehicle::ProcessWheelRotation(tWheelState, CVector const&, CVector const&, float radius)
#[no_mangle]
pub unsafe extern "C" fn G_4f73b4(c: *mut Cpu) {
    let state = (*c).x[1] as u32;
    let result = match state {
        3 => 0.0,
        1 => f32::from_bits(0xbf8c_cccd),
        _ => {
            let (radius, a, b) = ((*c).s(0), (*c).x[2], (*c).x[3]);
            let along = fma(rf32(b), rf32(a), rf32(b + 4) * rf32(a + 4));
            fma(-rf32(b + 8), rf32(a + 8), -along) / radius
        }
    };
    (*c).set_s(0, result * rf32(r64(G + TIME_STEP)));
}

// void CVehicle::ChangeLawEnforcerState(unsigned char)
change!(G_4f9b3c, G_4f9b3c_orig, None, |a| [(a.x[0] + 0x2cd, 4), (r64(G + LAW_ENFORCERS), 4)], |c| {
    let (flags, on) = (c.x[0] + 0x2cd, c.x[1] & 0xff != 0);
    let value = r32(flags);
    if (value & 1 != 0) != on {
        let count = r64(G + LAW_ENFORCERS);
        w32(flags, value ^ 1);
        w32(count, r32(count).wrapping_add(if on { 1 } else { -1i32 as u32 }));
    }
});

// void CVehicle::UpdatePassengerList: the count is dropped when all eight seats are empty
change!(G_4fc300, G_4fc300_orig, None, |a| [(a.x[0] + 0x290, 1)], |c| {
    let this = c.x[0];
    if r8(this + 0x290) != 0 && (0..8).all(|i| r64(this + 0x250 + i * 8) == 0) {
        w8(this + 0x290, 0);
    }
});

// void CPad::SetDrunkInputDelay(int)
change!(G_3438b0, G_3438b0_orig, None, |a| [(a.x[0] + 0x98, 4)], |c| { w32(c.x[0] + 0x98, c.x[1] as u32) });

/// Tells the touch screen, if there is one, whether to hide the skip button.
unsafe fn show_skip(c: *mut Cpu, pressed: bool) {
    let screen = r64(r64(G + TOUCHSCREEN));
    if screen != 0 {
        call(c, SHOW_SKIP, &[screen, (!pressed) as u64]);
    }
}

/// bool CPad::GuiSelect
#[no_mangle]
pub unsafe extern "C" fn G_346da8(c: *mut Cpu) {
    let this = (*c).x[0];
    let pressed = r8(this + 0xdd) == 0 && r16(this + 0x2a) != 0;
    show_skip(c, pressed);
    (*c).x[0] = pressed as u64;
}

// bool CPad::GuiBack
change!(G_346df8, G_346df8_orig, W0, |a| [], |c| { c.x[0] = (r16(c.x[0] + 0x28) != 0) as u64 });

/// bool CPad::GetSkipCutscene
#[no_mangle]
pub unsafe extern "C" fn G_346e28(c: *mut Cpu) {
    let this = (*c).x[0];
    let pressed = r8(this + 0xdd) == 0 && r16(this + 0x2a) != 0 && r16(this + 0x5e) == 0;
    show_skip(c, pressed);
    (*c).x[0] = pressed as u64;
}

/// bool CPad::GetOddJobTrigger
#[no_mangle]
pub unsafe extern "C" fn G_346e80(c: *mut Cpu) {
    let this = (*c).x[0];
    let screen = r64(r64(G + TOUCHSCREEN));
    if screen != 0 {
        call(c, SET_MISSION, &[screen, 1]);
    }
    (*c).x[0] = (r16(this + 0xa) != 0 && r16(this + 0x3e) == 0) as u64;
}
