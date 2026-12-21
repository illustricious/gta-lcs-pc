//! CPhysical::ApplyCollision(CColPoint&, float&) (0x34dfb8), rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! Collision of one body against something that does not move: x0 the body, x1 the CColPoint, x2 receives the impulse.
//! Returns 1 if the contact point was moving into the surface (and the speeds were changed), else 0. Move and turn
//! speeds stay within +-4 after the response.

use crate::cpu::Cpu;
use crate::guest::{fma, fmin};
use crate::math::{load, rotate_vector, store};
use crate::mem::*;
use crate::physics::{addr, torque};
use crate::verify::{self, Ret};

const GOT_NO_TURN: u64 = 0x7f9e28; // byte: while set, a car does not turn from this response

extern "C" {
    fn G_34dfb8_orig(c: *mut Cpu);
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    fma(a[2], b[2], fma(a[0], b[0], a[1] * b[1]))
}

/// ARM64 `fcmp x, -4; fcsel -4 if less, else fmin(x, 4)`.
fn clamp4(x: f32) -> f32 {
    if x < -4.0 { -4.0 } else { fmin(x, 4.0) }
}

unsafe fn apply(p: u64, col: u64, impulse: u64) -> u32 {
    let n: [f32; 3] = load(col + 0x14);
    if r8(p + 0x59) & 0x20 != 0 {
        // body that does not turn: the speed along the normal is simply taken away
        let v: [f32; 3] = load(p + 0x90);
        let d = fma(v[2], n[2], fma(v[0], n[0], v[1] * n[1]));
        if !(d < 0.0) {
            return 0;
        }
        let d = -d;
        let mass = rf32(p + 0xf0);
        let j = mass * d;
        w32f(impulse, j);
        let inverse = 1.0 / mass;
        let new: [f32; 3] = core::array::from_fn(|i| v[i] + (n[i] * j) * inverse);
        store(p + 0x90, &new);
        return 1;
    }
    let pos: [f32; 3] = load(p + 0x40);
    let point: [f32; 3] = load(col);
    let rel = [point[0] - pos[0], point[1] - pos[1], point[2] - pos[2]];
    let turn: [f32; 3] = load(p + 0xa0);
    let friction_turn: [f32; 3] = load(p + 0xc0);
    let spin = [turn[0] + friction_turn[0], turn[1] + friction_turn[1], turn[2] + friction_turn[2], 1.0];
    let rel4 = [rel[0], rel[1], rel[2], 1.0];
    let mut at = [0.0f32; 4];
    crate::math::cross(addr(&spin), addr(&rel4), core::ptr::addr_of_mut!(at) as u64);
    let at = core::ptr::read_volatile(&at);
    let v: [f32; 3] = load(p + 0x90);
    let friction_move: [f32; 3] = load(p + 0xb0);
    let contact: [f32; 3] = core::array::from_fn(|i| (at[i] + v[i]) + friction_move[i]);
    let speed = dot(contact, n);
    if !(speed < 0.0) {
        return 0;
    }

    let mut com = [0.0f32; 4];
    rotate_vector(p + 0x10, p + 0x108, core::ptr::addr_of_mut!(com) as u64);
    let com = core::ptr::read_volatile(&com);
    let inverse_mass = 1.0 / rf32(p + 0xf0);
    let arm = [rel[0] - com[0], rel[1] - com[1], rel[2] - com[2], 1.0];
    let n4 = [n[0], n[1], n[2], 1.0];
    let mut lever = [0.0f32; 4];
    crate::math::cross(addr(&arm), addr(&n4), core::ptr::addr_of_mut!(lever) as u64);
    let lever = core::ptr::read_volatile(&lever);
    let lever2 = dot([lever[0], lever[1], lever[2]], [lever[0], lever[1], lever[2]]);
    let k = -(rf32(p + 0x100) + 1.0);
    let j = (1.0 / (inverse_mass + lever2 / rf32(p + 0xf4))) * (speed * k);
    w32f(impulse, j);

    let flags = r64(p + 0x58);
    let steep = n[2] < f32::from_bits(0x3f33_3333); // 0.7
    let z = j * n[2];
    let force_z = if steep && flags & 0xe == 4 { z * f32::from_bits(0x3e99_999a) } else { z };
    if r16(p + 0x182) & 4 != 0 {
        return 1;
    }
    let inverse = 1.0 / rf32(p + 0xf0);
    let (fx, fy) = (n[0] * j, n[1] * j);
    let v: [f32; 3] = load(p + 0x90);
    let new = [
        clamp4(v[0] + fx * inverse),
        clamp4(fy * inverse + v[1]),
        clamp4(force_z * inverse + v[2]),
    ];
    store(p + 0x90, &new);
    if flags & 0xe == 4 && r8(got(GOT_NO_TURN)) != 0 {
        return 1;
    }
    let t = torque(p, [fx, fy, force_z], rel);
    let inverse_turn = 1.0 / rf32(p + 0xf4);
    let old: [f32; 3] = load(p + 0xa0);
    let new = [
        clamp4(t[0] * inverse_turn + old[0]),
        clamp4(t[1] * inverse_turn + old[1]),
        clamp4(t[2] * inverse_turn + old[2]),
    ];
    store(p + 0xa0, &new);
    1
}

#[no_mangle]
pub unsafe extern "C" fn G_34dfb8(c: *mut Cpu) {
    let (p, col, impulse) = ((*c).x[0], (*c).x[1], (*c).x[2]);
    let regions = [(p + 0x90, 12), (p + 0xa0, 12), (impulse, 4)];
    verify::port_regions(c, G_34dfb8_orig, Ret::W0, &regions, |c| unsafe {
        let ret = apply(p, col, impulse);
        c.set_w(0, ret);
    });
}
