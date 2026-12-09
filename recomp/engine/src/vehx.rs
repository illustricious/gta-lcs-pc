//! More small CVehicle / CAutomobile / CBike / cHandlingDataMgr functions, rewritten from libGame.so 2.4.379
//! (behaviour unchanged). All of them are leaf functions found by filtering for bodies without calls.
//!
//! tHandlingData: +0 mass, +0xc, +0x7c u8 drive type, +0x80 / +0x88 / +0x98 floats that ConvertDataToGameUnits and
//! ConvertDataToWorldUnits convert back and forth. cHandlingDataMgr: +0x48d0 flying table (6 x 0x58, ids 0x4b..),
//! +0x4ae0 boat table (3 x 0x48, ids 0x48..); an id outside its table gets the first entry.

use crate::cpu::Cpu;
use crate::mem::*;
use crate::verify::{self, Ret};

const GOT_TIMER_MS: u64 = 0x7f9208; // CTimer::m_snTimeInMilliseconds
const GOT_ALL_TAXI_LIGHTS: u64 = 0x7fcac0; // bool

/// A function that returns a 64-bit value in x0.
macro_rules! query64 {
    ($name:ident, $orig:ident, |$c:ident| $body:expr) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            verify::port(c, $orig, Ret::X0, |$c| unsafe {
                let value: u64 = $body;
                $c.x[0] = value;
            });
        }
    };
}

// cHandlingDataMgr::ConvertDataToWorldUnits(tHandlingData *): the inverse of ConvertDataToGameUnits
change_at!(
    G_4ec450,
    G_4ec450_orig,
    |c: &Cpu| [(c.x[1] + 0xc, 4), (c.x[1] + 0x80, 4), (c.x[1] + 0x88, 4), (c.x[1] + 0x98, 4)],
    |c| {
        let h = c.x[1];
        let (a, b) = (f32::from_bits(0x39d1_b717), f32::from_bits(0x3bb6_0b6a));
        let drive = r8(h + 0x7c);
        let v80 = rf32(h + 0x80) / a;
        let v88 = rf32(h + 0x88) / b;
        let v98 = rf32(h + 0x98) / a;
        let vc = rf32(h + 0xc) * rf32(h) / 2000.0;
        w32f(h + 0x88, v88);
        w32f(h + 0x98, v98);
        w32f(h + 0x80, v80 * if drive == 0x34 { 4.0 } else { 2.0 });
        w32f(h + 0xc, vc);
    }
);

// cHandlingDataMgr::GetFlyingPointer(uchar), GetBoatPointer(uchar)
query64!(G_4ec7bc, G_4ec7bc_orig, |c| {
    let i = (c.w(1) & 0xff).wrapping_sub(0x4b);
    c.x[0] + 0x48d0 + if i < 6 { i as u64 * 0x58 } else { 0 }
});
query64!(G_4ec7e0, G_4ec7e0_orig, |c| {
    let i = (c.w(1) & 0xff).wrapping_sub(0x48);
    c.x[0] + 0x4ae0 + if i < 3 { i as u64 * 0x48 } else { 0 }
});

// CAutomobile::ResetSuspension, CBike::ResetSuspension
change_at!(G_4cf0b4, G_4cf0b4_orig, |c: &Cpu| [(c.x[0] + 0x620, 16), (c.x[0] + 0x640, 16), (c.x[0] + 0x674, 16), (c.x[0] + 0x79c, 16)], |c| {
    let v = c.x[0];
    w64(v + 0x620, 0x3f80_0000_3f80_0000);
    w64(v + 0x628, 0x3f80_0000_3f80_0000);
    for at in [0x640, 0x674, 0x79c] {
        w64(v + at, 0);
        w64(v + at + 8, 0);
    }
});
change_at!(G_4defa4, G_4defa4_orig, |c: &Cpu| [(c.x[0] + 0x550, 32), (c.x[0] + 0x590, 8), (c.x[0] + 0x698, 8), (0, 0)], |c| {
    let v = c.x[0];
    w64(v + 0x590, 0);
    w64(v + 0x698, 0);
    w64(v + 0x550, 0x3f80_0000_3f80_0000);
    w64(v + 0x558, 0x3f80_0000_3f80_0000);
    w64(v + 0x570, 0);
    w64(v + 0x578, 0);
});

// CAutomobile::SetBusDoorTimer(uint time, uchar closing): start and end of the door movement
change_at!(G_4d85a0, G_4d85a0_orig, |c: &Cpu| [(c.x[0] + 0x6b4, 8), (0, 0), (0, 0), (0, 0)], |c| {
    let v = c.x[0];
    let now = r32(got(GOT_TIMER_MS));
    let start = if c.w(2) & 0xff == 0 { now } else { now.wrapping_sub(500) };
    let duration = if c.w(1) > 1000 { c.w(1) } else { 1000 };
    w32(v + 0x6b8, start);
    w32(v + 0x6b4, start.wrapping_add(duration));
});

// CAutomobile::SetTaxiLight(bool), SetAllTaxiLights(bool)
change_at!(G_4d75f8, G_4d75f8_orig, |c: &Cpu| [(c.x[0] + 0x6a5, 2), (0, 0), (0, 0), (0, 0)], |c| {
    let at = c.x[0] + 0x6a5;
    let on = if c.w(1) & 1 != 0 { 8 } else { 0 };
    w16(at, r16(at) & !8 | on);
});
change_at!(G_4d761c, G_4d761c_orig, |_c: &Cpu| [(got(GOT_ALL_TAXI_LIGHTS), 1), (0, 0), (0, 0), (0, 0)], |c| {
    w8(got(GOT_ALL_TAXI_LIGHTS), c.w(0) as u8);
});

// CBike::Fix
change_at!(G_4e2f30, G_4e2f30_orig, |c: &Cpu| [(c.x[0] + 0x48c, 2), (c.x[0] + 0x604, 2), (c.x[0] + 0x2cd, 4), (0, 0)], |c| {
    let v = c.x[0];
    let bits = r16(v + 0x604) & 0xfbff;
    let flags = r32(v + 0x2cd) & 0xfffd_ffff;
    w16(v + 0x48c, 0);
    w16(v + 0x604, bits);
    w32(v + 0x2cd, flags);
});
