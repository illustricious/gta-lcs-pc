//! Per-bone pose callbacks of a skeleton update, rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! AnimBlendNodeData (one per bone): +0 u8 flags (2: leave the rotation alone, 4: leave the translation alone, 8: bone
//! is driven by velocity extraction while the clump flag is set, 0x10: 3D velocity), +4 f32[3] rest translation, +0x10
//! the bone's frame. AnimBlendUpdateData: +0 u32 "moving", +8 pointers to the next CAnimBlendNode of each association
//! in play (null terminated); every pointer advances by one node (0x30 bytes) per bone.

use crate::anim2::{find_key_frame, update};
use crate::cpu::Cpu;
use crate::guest::call;
use crate::mem::*;
use crate::quat::{dot, lanes, normalise, to_matrix};
use crate::verify::{self, Ret};

pub(crate) const CLUMP: u64 = G + 0x847d20;
pub(crate) const STOP_VECTOR: u64 = G + 0x235bc0;
// PLT entries of the velocity variants, so their hooks apply
const VELOCITY_SKINNED: u64 = 0x7c9a70;
const VELOCITY_3D_SKINNED: u64 = 0x7c9ab0;
const VELOCITY_NON_SKINNED: u64 = 0x7c9ac0;
const VELOCITY_3D_NON_SKINNED: u64 = 0x7c9ae0;

unsafe fn clump_flag() -> bool {
    r64(r64(CLUMP) + 0x18) != 0
}

/// A bone flagged for velocity extraction while the clump flag is set goes to the velocity callback.
unsafe fn velocity_route(c: &mut Cpu, node: u64, plain: u64, three_d: u64) -> bool {
    let flags = r8(node);
    if flags & 8 != 0 && clump_flag() {
        call(c, if flags & 0x10 != 0 { three_d } else { plain }, &[node]);
        return true;
    }
    false
}

/// Sum of the blend amounts of the associations flagged 0x10 (the ones that fade the others out).
pub(crate) unsafe fn priority_weight(ud: u64, first: u64) -> f32 {
    let mut sum = 0.0f32;
    let (mut p, mut n) = (ud + 0x10, first);
    loop {
        if r64(n + 0x20) != 0 {
            let assoc = r64(n + 0x28);
            if r16(assoc + 0x10) & 0x10 != 0 {
                sum += rf32(assoc + 0x18);
            }
        }
        n = r64(p);
        p += 8;
        if n == 0 {
            return sum;
        }
    }
}

unsafe fn skinned(c: &mut Cpu, node: u64, ud: u64) {
    if velocity_route(c, node, VELOCITY_SKINNED, VELOCITY_3D_SKINNED) {
        return;
    }
    let frame = r64(node + 0x10);
    let mut accum = [0f32; 4];
    let mut translation = [0f32; 4];
    let mut rotation = [0f32; 4];
    core::ptr::copy_nonoverlapping(STOP_VECTOR as *const u8, translation.as_mut_ptr() as *mut u8, 16);
    let first = r64(ud + 8);
    let sum = if r32(ud) != 0 { priority_weight(ud, first) } else { 0.0 };
    if first != 0 {
        let rest = 1.0 - sum;
        let (a, r) = (accum.as_mut_ptr() as u64, rotation.as_mut_ptr() as u64);
        let (mut slot, mut n) = (ud + 8, first);
        loop {
            if r64(n + 0x20) != 0 {
                update(c, n, translation.as_mut_ptr() as u64, r, rest);
                if dot(a, r) < 0.0 {
                    lanes(a, a, r, |x, y| x - y);
                } else {
                    lanes(a, a, r, |x, y| y + x);
                }
            }
            w64(slot, r64(slot) + 0x30);
            slot += 8;
            n = r64(slot);
            if n == 0 {
                break;
            }
        }
    }
    let flags = r8(node);
    if flags & 2 == 0 {
        normalise(accum.as_mut_ptr() as u64);
        for (i, v) in accum.iter().enumerate() {
            w32f(frame + 0xc + 4 * i as u64, *v);
        }
    }
    if r8(node) & 4 == 0 {
        w32f(frame + 0x1c, rf32(node + 4) + 0.0);
        w32f(frame + 0x20, rf32(node + 8) + 0.0);
        w32f(frame + 0x24, rf32(node + 0xc) + 0.0);
    }
}

unsafe fn non_skinned(c: &mut Cpu, node: u64, ud: u64) {
    if velocity_route(c, node, VELOCITY_NON_SKINNED, VELOCITY_3D_NON_SKINNED) {
        return;
    }
    let frame = r64(node + 0x10);
    let mut sum_xy = [0f32; 4];
    let mut sum_z = 0.0f32;
    let mut accum = [0f32; 4];
    let mut translation = [0f32; 4];
    let mut rotation = [0f32; 4];
    core::ptr::copy_nonoverlapping(STOP_VECTOR as *const u8, translation.as_mut_ptr() as *mut u8, 16);
    let first = r64(ud + 8);
    if first != 0 {
        let sum = if r32(ud) != 0 { priority_weight(ud, first) } else { 0.0 };
        let rest = 1.0 - sum;
        let (a, r) = (accum.as_mut_ptr() as u64, rotation.as_mut_ptr() as u64);
        let (mut slot, mut n) = (ud + 8, first);
        loop {
            if r64(n + 0x20) != 0 {
                update(c, n, translation.as_mut_ptr() as u64, r, rest);
                let z = sum_z + translation[2];
                if r16(r64(n + 0x20)) & 2 != 0 {
                    sum_z = z;
                    sum_xy[0] += translation[0];
                    sum_xy[1] += translation[1];
                }
                lanes(a, a, r, |x, y| y + x);
            }
            w64(slot, r64(slot) + 0x30);
            slot += 8;
            n = r64(slot);
            if n == 0 {
                break;
            }
        }
    }
    let mut flags = r8(node);
    if flags & 2 == 0 {
        w32(frame + 0x28, 0);
        w32(frame + 0x38, 0);
        w32(frame + 0x58, 0);
        w64(frame + 0x50, 0);
        normalise(accum.as_mut_ptr() as u64);
        to_matrix(accum.as_ptr() as u64, frame + 0x20);
        flags = r8(node);
    }
    if flags & 4 == 0 {
        w32f(frame + 0x50, rf32(node + 4) + sum_xy[0]);
        w32f(frame + 0x54, sum_xy[1] + rf32(node + 8));
        w32f(frame + 0x58, sum_z + rf32(node + 0xc));
    }
}

/// Bones driven by velocity extraction also go to their callback when drawn off screen.
unsafe fn offscreen(c: &mut Cpu, node: u64) {
    if r8(node) & 8 != 0 && clump_flag() {
        call(c, VELOCITY_SKINNED, &[node]);
    }
}

unsafe fn update_keyframes(c: *mut Cpu, bones: u64, ud: u64, count: u32) {
    let mut slot = ud + 8;
    let mut array = r64(slot);
    while array != 0 {
        if (count as i32) >= 1 {
            let assoc = r64(array + 0x28);
            for i in 0..count as u64 {
                if !(r8(bones + 0x20 * i) & 8 != 0 && clump_flag()) {
                    let node = r64(slot) + i * 0x30;
                    if r64(node + 0x20) != 0 {
                        find_key_frame(c, node, rf32(assoc + 0x3c) - rf32(assoc + 0x14));
                    }
                }
            }
        }
        slot += 8;
        array = r64(slot);
    }
}

/// Regions a bone callback writes: its update data, the first node of every association and the bone's frame.
pub(crate) unsafe fn regions(ud: u64, frame: u64, frame_from: u64, frame_len: usize) -> [(u64, usize); 16] {
    let mut out = [(0u64, 0usize); 16];
    out[0] = (ud, 0x70);
    out[1] = (frame + frame_from, frame_len);
    let mut slot = ud + 8;
    let mut i = 2;
    while i < 16 {
        let n = r64(slot);
        if n == 0 {
            break;
        }
        out[i] = (n, 0x30);
        slot += 8;
        i += 1;
    }
    out
}

extern "C" {
    fn G_2e9344_orig(c: *mut Cpu);
    fn G_2e94e0_orig(c: *mut Cpu);
}

// NodeUpdateCallBackSkinned(AnimBlendNodeData *, void *update data)
#[no_mangle]
pub unsafe extern "C" fn G_2e9344(c: *mut Cpu) {
    let (node, ud) = ((*c).x[0], (*c).x[1]);
    if r8(node) & 8 != 0 && clump_flag() {
        skinned(&mut *c, node, ud);
        return;
    }
    let list = regions(ud, r64(node + 0x10), 0xc, 0x1c);
    verify::port_regions(c, G_2e9344_orig, Ret::None, &list, |c| unsafe { skinned(c, node, ud) });
}
// NodeUpdateCallBackNonSkinned
#[no_mangle]
pub unsafe extern "C" fn G_2e94e0(c: *mut Cpu) {
    let (node, ud) = ((*c).x[0], (*c).x[1]);
    if r8(node) & 8 != 0 && clump_flag() {
        non_skinned(&mut *c, node, ud);
        return;
    }
    let list = regions(ud, r64(node + 0x10), 0x20, 0x3c);
    verify::port_regions(c, G_2e94e0_orig, Ret::None, &list, |c| unsafe { non_skinned(c, node, ud) });
}
// NodeUpdateCallBackOffscreen
#[no_mangle]
pub unsafe extern "C" fn G_2e971c(c: *mut Cpu) {
    let node = (*c).x[0];
    offscreen(&mut *c, node);
}
// RslAnimBlendNodeUpdateKeyframes(bones, update data, count): its nodes are only checked by the random test
#[no_mangle]
pub unsafe extern "C" fn G_2e9288(c: *mut Cpu) {
    let (bones, ud, count) = ((*c).x[0], (*c).x[1], (*c).w(2));
    update_keyframes(c, bones, ud, count);
}
