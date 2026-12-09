//! CAnimBlendNode key frame search and pose evaluation, rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! CAnimBlendNode (see animation.rs): +0x00 f32 slerp angle, +0x04 f32 1 / sin(angle), +0x08 current key frame offset,
//! +0x10 previous key frame offset, +0x18 time left in the frame, +0x20 sequence, +0x28 association. A sequence has +0
//! u16 flags (1 rotation, 2 translation), +2 i16 frame count, +8 frames. A frame is 4 half floats of rotation, a half
//! float duration (+8) and, with translation, 3 half floats at +0xa; the stride is 0xa or 0x10.

use crate::animation::frame_time as half;
use crate::cpu::Cpu;
use crate::mem::*;
use crate::quat::{init_slerp, scale, slerp_with};
use crate::verify::{self, Ret};

/// ARM `b.hi` after `fcmp x, #0.0`: greater than zero, or unordered.
fn hi(v: f32) -> bool {
    v > 0.0 || v.is_nan()
}

const STOP_VECTOR: u64 = G + 0x235bc0; // 16 constant bytes: a zero translation with w = 1

/// float -> half float as the game's CompressedAnimVector does (flush below 2^-14, saturate to infinity, truncate the mantissa).
fn to_half(value: f32) -> u16 {
    let w = value.to_bits();
    let e = w >> 23 & 0xff;
    let sign = w >> 16 & 0x8000;
    let (mantissa, exponent) = if e < 0x71 {
        (0, 0)
    } else if e >= 0x8f {
        if w & 0x7f_ffff != 0 && e == 0xff {
            ((w >> 8 & 0x400) | (w & 0x3ff), 0x7c00)
        } else {
            (0, 0x7c00)
        }
    } else {
        ((w & 0x7f_ffff) >> 13, ((w >> 23) << 10).wrapping_add(0x4000) & 0x7c00)
    };
    (sign | mantissa | exponent) as u16
}

unsafe fn half_vec(at: u64) -> [f32; 3] {
    [half(r16(at)), half(r16(at + 2)), half(r16(at + 4))]
}
unsafe fn half_quat(at: u64) -> [f32; 4] {
    [half(r16(at)), half(r16(at + 2)), half(r16(at + 4)), half(r16(at + 6))]
}

unsafe fn stride(flags: u16) -> u64 {
    if flags & 2 != 0 { 0x10 } else { 0xa }
}

/// CAnimBlendNode::CalcDeltas: the slerp angle between the previous and the current rotation.
unsafe fn calc_deltas(c: *mut Cpu, this: u64) {
    let seq = r64(this + 0x20);
    if r16(seq) & 1 == 0 {
        return;
    }
    let frames = r64(seq + 8);
    let prev = half_quat(frames.wrapping_add(r64(this + 0x10)));
    let next = half_quat(frames.wrapping_add(r64(this + 8)));
    let (angle, inverse) = init_slerp(c, prev.as_ptr() as u64, next.as_ptr() as u64);
    w32f(this, angle);
    w32f(this + 4, inverse);
}

/// CAnimBlendNode::NextKeyFrame: step to the key frame after the time that ran out; true when the sequence wrapped.
unsafe fn next_key_frame(c: *mut Cpu, this: u64) -> u32 {
    let seq = r64(this + 0x20);
    let count = ri16(seq + 2) as i32;
    if count < 2 {
        return 0;
    }
    let step = stride(r16(seq)) as u32;
    let mut frames = r64(seq + 8);
    let mut time = rf32(this + 0x18);
    let mut at = frames.wrapping_add(r64(this + 8));
    let mut wrapped = 0u32;
    if !hi(time) {
        let end = frames.wrapping_add(step.wrapping_mul(count as u32) as u64);
        loop {
            at = at.wrapping_add(step as u64);
            if at >= end {
                if r16(r64(this + 0x28) + 0x10) & 2 == 0 {
                    w32(this + 0x18, 0);
                    return 0;
                }
                at = r64(seq + 8);
                wrapped = 1;
            }
            time += half(r16(at + 8));
            w32f(this + 0x18, time);
            if hi(time) {
                break;
            }
        }
        frames = r64(seq + 8);
    }
    w64(this + 8, at.wrapping_sub(frames));
    let before = if at == frames { (step.wrapping_mul((count - 1) as u32)) as i32 as i64 as u64 } else { 0u64.wrapping_sub(step as u64) };
    w64(this + 0x10, at.wrapping_add(before).wrapping_sub(r64(seq + 8)));
    calc_deltas(c, this);
    wrapped & 1
}

/// CAnimBlendNode::FindKeyFrame(time): the key frame that covers `time`; false when a non-looped animation has ended.
pub(crate) unsafe fn find_key_frame(c: *mut Cpu, this: u64, mut time: f32) -> u32 {
    let seq = r64(this + 0x20);
    let count = ri16(seq + 2) as i32;
    if count < 1 {
        return 0;
    }
    let frames = r64(seq + 8);
    if count == 1 {
        w64(this + 8, 0);
        w64(this + 0x10, 0);
        w32(this + 0x18, 0);
        calc_deltas(c, this);
        return 1;
    }
    let step = stride(r16(seq)) as u32;
    let end = frames.wrapping_add(step.wrapping_mul(count as u32) as u64);
    let base = frames.wrapping_sub(step as u64);
    let mut current = frames;
    loop {
        let next = current.wrapping_add(step as u64);
        let length = half(r16(next + 8));
        if time > length {
            time -= length;
            current = next;
            if next.wrapping_add(step as u64) < end {
                continue;
            }
            let looped = r16(r64(this + 0x28) + 0x10) & 2 != 0;
            current = base;
            if looped {
                continue;
            }
            calc_deltas(c, this);
            w32(this + 0x18, 0);
            return 0;
        }
        w64(this + 8, next.wrapping_sub(frames));
        w64(this + 0x10, current.wrapping_sub(r64(seq + 8)));
        w32f(this + 0x18, length - time);
        calc_deltas(c, this);
        return 1;
    }
}

/// Speed-scaled factor of the association: 1 when the association ignores the caller's speed (flag 0x10).
unsafe fn blend_scale(assoc: u64, speed: f32) -> f32 {
    let factor = if r16(assoc + 0x10) & 0x10 != 0 { 1.0 } else { speed };
    rf32(assoc + 0x18) * factor
}

/// Translation of the current frame, interpolated between the previous and the current key frame, times `scale`.
unsafe fn interpolated_translation(this: u64, out: u64, scale: f32) {
    let seq = r64(this + 0x20);
    let frames = r64(seq + 8);
    let current = frames.wrapping_add(r64(this + 8));
    let duration = half(r16(current + 8));
    let fraction = if duration == 0.0 { 0.0 } else { (duration - rf32(this + 0x18)) / duration };
    if r16(seq) & 2 != 0 {
        translation_between(out, scale, fraction, current, frames.wrapping_add(r64(this + 0x10)));
    }
}

unsafe fn translation_between(out: u64, scale: f32, fraction: f32, current: u64, previous: u64) {
    let (ca, pa) = (current + 0xa, previous + 0xa);
    let delta = [
        half(to_half(half(r16(ca)) - half(r16(pa)))),
        half(to_half(half(r16(ca + 2)) - half(r16(pa + 2)))),
        half(to_half(half(r16(ca + 4)) - half(r16(pa + 4)))),
    ];
    let start = half_vec(pa);
    w32f(out + 0xc, 1.0);
    w32f(out, scale * (fraction * delta[0] + start[0]));
    w32f(out + 4, scale * (fraction * delta[1] + start[1]));
    w32f(out + 8, scale * (fraction * delta[2] + start[2]));
}

macro_rules! no_return {
    ($name:ident, $orig:ident, $regions:expr, |$c:ident| $body:expr) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            let regions: [(u64, usize); 4] = ($regions)(&*c);
            verify::port_regions(c, $orig, Ret::None, &regions, |$c| unsafe { $body });
        }
    };
}
macro_rules! with_result {
    ($name:ident, $orig:ident, $regions:expr, |$c:ident| $body:expr) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            let regions: [(u64, usize); 4] = ($regions)(&*c);
            verify::port_regions(c, $orig, Ret::W0, &regions, |$c| unsafe {
                let v: u32 = $body;
                $c.set_w(0, v);
            });
        }
    };
}

// operator-(CompressedAnimVector, CompressedAnimVector) -> x8
no_return!(G_2e7d00, G_2e7d00_orig, |c: &Cpu| [(c.x[8], 6), (0, 0), (0, 0), (0, 0)], |c| {
    let (a, b, out) = (c.x[0], c.x[1], c.x[8]);
    for i in 0..3u64 {
        w16(out + 2 * i, to_half(half(r16(a + 2 * i)) - half(r16(b + 2 * i))));
    }
});
// CalcDeltas, NextKeyFrame, FindKeyFrame(float)
no_return!(G_2e7fa8, G_2e7fa8_orig, |c: &Cpu| [(c.x[0], 8), (0, 0), (0, 0), (0, 0)], |c| {
    let this = c.x[0];
    calc_deltas(c, this)
});
with_result!(G_2e7bc0, G_2e7bc0_orig, |c: &Cpu| [(c.x[0], 0x20), (0, 0), (0, 0), (0, 0)], |c| {
    let this = c.x[0];
    next_key_frame(c, this)
});
with_result!(G_2e8534, G_2e8534_orig, |c: &Cpu| [(c.x[0], 0x20), (0, 0), (0, 0), (0, 0)], |c| {
    let (this, time) = (c.x[0], c.s(0));
    find_key_frame(c, this, time)
});
// GetCurrentTranslation(CVector &, float), GetEndTranslation(CVector &, float)
no_return!(G_2e81ac, G_2e81ac_orig, |c: &Cpu| [(c.x[1], 16), (0, 0), (0, 0), (0, 0)], |c| {
    let (this, out) = (c.x[0], c.x[1]);
    w64(out, 0);
    w32(out + 8, 0);
    let s = blend_scale(r64(this + 0x28), c.s(0));
    if s > 0.0 {
        interpolated_translation(this, out, s);
    }
});
no_return!(G_2e8428, G_2e8428_orig, |c: &Cpu| [(c.x[1], 16), (0, 0), (0, 0), (0, 0)], |c| {
    let (this, out) = (c.x[0], c.x[1]);
    core::ptr::copy_nonoverlapping(STOP_VECTOR as *const u8, out as *mut u8, 16);
    let s = blend_scale(r64(this + 0x28), c.s(0));
    if s > 0.0 {
        let seq = r64(this + 0x20);
        if r16(seq) & 2 != 0 {
            let last = r64(seq + 8).wrapping_add((ri16(seq + 2) as i64 as u64) << 4).wrapping_sub(0x10);
            let t = half_vec(last + 0xa);
            w32f(out, s * t[0]);
            w32f(out + 4, s * t[1]);
            w32(out + 0xc, 0x3f80_0000);
            w32f(out + 8, s * t[2]);
        }
    }
});
// CAnimBlendNode::Update(CVector &translation, CQuaternion &rotation, float speed): true when it moved to a next key frame
with_result!(
    G_2e7760,
    G_2e7760_orig,
    |c: &Cpu| [(c.x[0], 0x20), (c.x[1], 16), (c.x[2], 16), (0, 0)],
    |c| {
        let (this, translation, rotation, speed) = (c.x[0], c.x[1], c.x[2], c.s(0));
        update(c, this, translation, rotation, speed)
    }
);

pub(crate) unsafe fn update(c: &mut Cpu, this: u64, translation: u64, rotation: u64, speed: f32) -> u32 {
    w64(translation, 0);
    w32(translation + 8, 0);
    w64(rotation, 0);
    w64(rotation + 8, 0);
    let assoc = r64(this + 0x28);
    let mut advanced = 0u32;
    if r16(assoc + 0x10) & 1 != 0 {
        let left = rf32(this + 0x18) - rf32(assoc + 0x14);
        w32f(this + 0x18, left);
        if left <= 0.0 {
            advanced = next_key_frame(c, this);
        }
    }
    let s = blend_scale(r64(this + 0x28), speed);
    if s > 0.0 {
        let seq = r64(this + 0x20);
        let frames = r64(seq + 8);
        let current = frames.wrapping_add(r64(this + 8));
        let duration = half(r16(current + 8));
        let previous = frames.wrapping_add(r64(this + 0x10));
        let fraction = if duration == 0.0 { 0.0 } else { (duration - rf32(this + 0x18)) / duration };
        if r16(seq) & 2 != 0 {
            translation_between(translation, s, fraction, current, previous);
        }
        if r16(r64(this + 0x20)) & 1 != 0 {
            let from = half_quat(previous);
            let to = half_quat(current);
            slerp_with(c, rotation, from.as_ptr() as u64, to.as_ptr() as u64, rf32(this), rf32(this + 4), fraction);
            scale(rotation, rotation, s);
        }
    }
    advanced & 1
}
