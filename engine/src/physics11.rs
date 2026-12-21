//! CPhysical::GetSpeed(x, y, z) (0x54b9ac) and CPhysical::GetBoundRect (0x347a44), rewritten from libGame.so 2.4.379
//! (behaviour unchanged).
//!
//! GetSpeed: x0 is the body, s0..s2 a point relative to it, x8 receives the velocity of that point (a CVector with the
//! w lane set to 1.0). GetBoundRect: the 2D box (minx, maxy, maxx, miny) around the model's bounding sphere, returned
//! in s0..s3.

use crate::cpu::Cpu;
use crate::math::{load, transform};
use crate::mem::*;
use crate::physics::{addr, get_speed};
use crate::verify::{self, Ret};

const GOT_MODEL_INFO: u64 = 0x7f8fb0; // CModelInfo::ms_modelInfoPtrs

extern "C" {
    fn G_54b9ac_orig(c: *mut Cpu);
    fn G_347a44_orig(c: *mut Cpu);
}

#[no_mangle]
pub unsafe extern "C" fn G_54b9ac(c: *mut Cpu) {
    let (p, out) = ((*c).x[0], (*c).x[8]);
    let point = [(*c).s(0), (*c).s(1), (*c).s(2), 1.0f32];
    verify::port_regions(c, G_54b9ac_orig, Ret::None, &[(out, 16)], |_| unsafe {
        get_speed(p, addr(&point), out);
    });
}

unsafe fn bound_rect(p: u64) -> [f32; 4] {
    let table = r64(got(GOT_MODEL_INFO));
    let info = r64(table + (ri16(p + 0x7c) as i64 as u64).wrapping_mul(8));
    let sphere = r64(info + 0x30);
    let centre: [f32; 3] = load(sphere);
    let mut at = [0.0f32; 4];
    transform(p + 0x10, addr(&centre), core::ptr::addr_of_mut!(at) as u64);
    let at = core::ptr::read_volatile(&at);
    let r = rf32(sphere + 0xc);
    [at[0] - r, r + at[1], r + at[0], at[1] - r]
}

#[no_mangle]
pub unsafe extern "C" fn G_347a44(c: *mut Cpu) {
    let p = (*c).x[0];
    verify::port(c, G_347a44_orig, Ret::S4, |c| unsafe {
        let r = bound_rect(p);
        for (i, v) in r.iter().enumerate() {
            c.set_s(i, *v);
        }
    });
}
