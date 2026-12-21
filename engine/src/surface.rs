//! CSurfaceTable lookups (0x36a3f8, 0x36a450, 0x36a478, 0x36a530), rewritten from libGame.so 2.4.379 (behaviour
//! unchanged). A surface type is a byte in 0..=0x22; anything else falls back to a default.

use crate::cpu::Cpu;
use crate::guest::fma;
use crate::mem::*;
use crate::verify::{self, Ret};

extern "C" {
    fn G_36a3f8_orig(c: *mut Cpu);
    fn G_36a450_orig(c: *mut Cpu);
    fn G_36a478_orig(c: *mut Cpu);
    fn G_36a530_orig(c: *mut Cpu);
}

const ADHESION_ROW: u64 = G + 0x23a6f0; // 35 x u64, first surface of the col point
const ADHESION_COLUMN: u64 = G + 0x23a808; // 35 x u64, second surface
const ADHESION_GROUP: u64 = G + 0x23a920; // 35 x u32
const GOT_ADHESION_TABLE: u64 = 0x7fa6d8; // -> pointer to float matrix
const GOT_WETNESS: u64 = 0x7f9278; // -> the float (how wet the road is)

const WET_STRONG: u64 = 0x1_3d83_fec4;
const WET_MEDIUM: u64 = 0x4_c270_0133;
const WET_LIGHT: u64 = 0x2_0004_0000;

/// Grip limit between the two surfaces of a collision point (col+0x24 and col+0x26).
pub unsafe fn adhesive_limit(col: u64) -> f32 {
    let a = ri8(col + 0x24) as i64 as u64;
    let b = ri8(col + 0x26) as i64 as u64;
    let a = if a <= 0x22 { r64(ADHESION_ROW + a * 8) } else { 2 };
    let b = if b <= 0x22 { r64(ADHESION_COLUMN + b * 8) } else { 0xc };
    let matrix = r64(got(GOT_ADHESION_TABLE));
    rf32(matrix + (b + a) * 4)
}

pub unsafe fn adhesion_group(surface: u32) -> u32 {
    let s = (surface & 0xff) as u64;
    if s <= 0x22 {
        r32(ADHESION_GROUP + s * 4)
    } else {
        2
    }
}

pub unsafe fn wet_multiplier(surface: u32) -> f32 {
    let s = (surface & 0xff) as u64;
    if s > 0x22 {
        return 1.0;
    }
    let bit = 1u64 << s;
    let wet = rf32(got(GOT_WETNESS));
    if bit & WET_STRONG != 0 {
        fma(wet, f32::from_bits(0xbe99_999a), 1.0)
    } else if bit & WET_MEDIUM != 0 {
        fma(wet, f32::from_bits(0xbe4c_cccd), 1.0)
    } else if bit & WET_LIGHT != 0 {
        fma(wet, 0.5, 1.0)
    } else {
        1.0
    }
}

pub fn is_soft_landing(surface: u32) -> u32 {
    let k = surface.wrapping_sub(2);
    if k & 0xff < 0x20 {
        (0x8001_0001u32 >> (k & 31)) & 1
    } else {
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn G_36a3f8(c: *mut Cpu) {
    let col = (*c).x[0];
    verify::port(c, G_36a3f8_orig, Ret::S0, |c| unsafe { c.set_s(0, adhesive_limit(col)) });
}

#[no_mangle]
pub unsafe extern "C" fn G_36a450(c: *mut Cpu) {
    let s = (*c).x[0] as u32;
    verify::port(c, G_36a450_orig, Ret::W0, |c| unsafe { c.set_w(0, adhesion_group(s)) });
}

#[no_mangle]
pub unsafe extern "C" fn G_36a478(c: *mut Cpu) {
    let s = (*c).x[0] as u32;
    verify::port(c, G_36a478_orig, Ret::S0, |c| unsafe { c.set_s(0, wet_multiplier(s)) });
}

#[no_mangle]
pub unsafe extern "C" fn G_36a530(c: *mut Cpu) {
    let s = (*c).x[0] as u32;
    verify::port(c, G_36a530_orig, Ret::W0, |c| c.set_w(0, is_soft_landing(s)));
}
