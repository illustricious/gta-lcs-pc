//! The four velocity-extraction bone callbacks, rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! Bones flagged 8 (while the clump flag is set) go to these instead of the plain callbacks in anim3.rs. Besides blending
//! the pose they collect the root motion of the associations flagged 0x40 into the clump's velocity vector
//! (`*(*CLUMP + 0x18)`), and leave the pose without that motion.
//!
//!   0x2e9a88  WithVelocityExtractionSkinned         x/y motion, skinned bone (no work without associations)
//!   0x2e97e4  With3dVelocityExtractionSkinned       x/y/z motion, skinned bone
//!   0x2ea0ac  WithVelocityExtractionNonSkinned      x/y motion, non-skinned bone
//!   0x2e9dc8  With3dVelocityExtractionNonSkinned    x/y/z motion, non-skinned bone
//!
//! Association flags: 0x10 fades the others out, 0x40 extracts velocity, 0x80 also takes the x motion. A sequence with
//! bit 1 set holds translation. `Update` returns bit 0 set when the node moved to its next key frame, in which case the
//! end translation of the finished key frame is added as well.

use crate::anim2::update;
use crate::anim3::{priority_weight, regions, CLUMP, STOP_VECTOR};
use crate::cpu::Cpu;
use crate::guest::{call_f, fma};
use crate::mem::*;
use crate::quat::{dot, lanes, normalise, to_matrix};
use crate::verify::{self, Ret};

const GET_CURRENT_TRANSLATION: u64 = 0x2e81ac;
const GET_END_TRANSLATION: u64 = 0x2e8428;
const MATRIX_ROW_X: u64 = G + 0x232e60; // 8 bytes stored at frame +0x30
const MATRIX_ROW_Z: u64 = G + 0x2326f8; // 8 bytes stored at frame +0x20

/// Scratch the original keeps on its stack.
struct Work {
    accum: [f32; 4],
    translation: [f32; 4],
    rotation: [f32; 4],
}

impl Work {
    unsafe fn new() -> Work {
        let mut translation = [0f32; 4];
        core::ptr::copy_nonoverlapping(STOP_VECTOR as *const u8, translation.as_mut_ptr() as *mut u8, 16);
        Work { accum: [0.0; 4], translation, rotation: [0.0; 4] }
    }
    fn t(&mut self) -> u64 {
        self.translation.as_mut_ptr() as u64
    }
    fn a(&mut self) -> u64 {
        self.accum.as_mut_ptr() as u64
    }
    fn r(&mut self) -> u64 {
        self.rotation.as_mut_ptr() as u64
    }
}

/// 1.0 minus the blend amounts of the associations flagged 0x10.
unsafe fn rest_weight(ud: u64, first: u64) -> f32 {
    1.0 - if r32(ud) != 0 { priority_weight(ud, first) } else { 0.0 }
}

unsafe fn seq_has_translation(n: u64) -> bool {
    r16(r64(n + 0x20)) & 2 != 0
}

unsafe fn assoc_flags(n: u64) -> u16 {
    r16(r64(n + 0x28) + 0x10)
}

/// Visit every association node of the update data, first loop: the ones flagged 0x40 with translation.
unsafe fn each_extracting(c: &mut Cpu, w: &mut Work, ud: u64, first: u64, rest: f32, mut f: impl FnMut(&Work, u16)) {
    let (mut slot, mut n) = (ud + 0x10, first);
    loop {
        if r64(n + 0x20) != 0 && seq_has_translation(n) && assoc_flags(n) & 0x40 != 0 {
            call_f(c, GET_CURRENT_TRANSLATION, &[n, w.t()], &[rest]);
            f(w, assoc_flags(n));
        }
        n = r64(slot);
        slot += 8;
        if n == 0 {
            return;
        }
    }
}

/// The second loop: blend every association into the accumulated rotation and hand the translation of the ones that
/// have it to `f(work, node, flags, node_moved_on)`. Every slot advances by one node (0x30 bytes).
unsafe fn each_blended(
    c: &mut Cpu,
    w: &mut Work,
    ud: u64,
    rest: f32,
    skinned_flip: bool,
    mut f: impl FnMut(&mut Cpu, &mut Work, u64, u16, bool),
) {
    let mut slot = ud + 8;
    let mut n = r64(slot);
    loop {
        if r64(n + 0x20) != 0 {
            let moved = update(c, n, w.t(), w.r(), rest) & 1 != 0;
            let (a, r) = (w.a(), w.r());
            if skinned_flip && dot(a, r) < 0.0 {
                lanes(a, a, r, |x, y| x - y);
            } else {
                lanes(a, a, r, |x, y| y + x);
            }
            if seq_has_translation(n) {
                f(c, w, n, assoc_flags(n), moved);
            }
        }
        w64(slot, r64(slot) + 0x30);
        slot += 8;
        n = r64(slot);
        if n == 0 {
            return;
        }
    }
}

unsafe fn velocity_vector() -> u64 {
    r64(r64(CLUMP) + 0x18)
}

/// Rotation into the bone frame (skinned: a quaternion at +0xc, non-skinned: a matrix at +0x20).
unsafe fn store_rotation_skinned(node: u64, frame: u64, w: &mut Work) {
    if r8(node) & 2 == 0 {
        normalise(w.a());
        for (i, v) in w.accum.iter().enumerate() {
            w32f(frame + 0xc + 4 * i as u64, *v);
        }
    }
}

unsafe fn store_rotation_matrix(node: u64, frame: u64, w: &mut Work) {
    if r8(node) & 2 == 0 {
        w32(frame + 0x28, 0);
        w32(frame + 0x38, 0);
        w32(frame + 0x58, 0);
        w32(frame + 0x48, 0x3f80_0000);
        w64(frame + 0x40, 0);
        w64(frame + 0x30, r64(MATRIX_ROW_X));
        w64(frame + 0x20, r64(MATRIX_ROW_Z));
        w64(frame + 0x50, 0);
        normalise(w.a());
        to_matrix(w.a(), frame + 0x20);
    }
}

/// 0x2e9a88
unsafe fn plain_skinned(c: &mut Cpu, node: u64, ud: u64) {
    let frame = r64(node + 0x10);
    let first = r64(ud + 8);
    if first == 0 {
        return;
    }
    let mut w = Work::new();
    let rest = rest_weight(ud, first);
    let (mut sum_y, mut start_x) = (0f32, 0f32);
    each_extracting(c, &mut w, ud, first, rest, |w, fl| {
        sum_y += w.translation[1];
        if fl & 0x80 != 0 {
            start_x += w.translation[0];
        }
    });
    let (mut all_x, mut all_y, mut all_z) = (0f32, 0f32, 0f32);
    let (mut ext_x, mut ext_y) = (0f32, 0f32);
    let (mut end_y, mut end_x, mut moved_any) = (0f32, 0f32, false);
    each_blended(c, &mut w, ud, rest, true, |c, w, n, fl, moved| unsafe {
        let t = w.translation;
        all_x += t[0];
        all_y += t[1];
        all_z += t[2];
        if fl & 0x40 != 0 {
            ext_y += t[1];
            if fl & 0x80 != 0 {
                ext_x += t[0];
            }
            if moved {
                call_f(c, GET_END_TRANSLATION, &[n, w.t()], &[rest]);
                end_y += w.translation[1];
                if assoc_flags(n) & 0x80 != 0 {
                    end_x += w.translation[0];
                }
                moved_any = true;
            }
        }
    });
    store_rotation_skinned(node, frame, &mut w);
    if r8(node) & 4 == 0 {
        let q = velocity_vector();
        w32f(q, ext_x - start_x);
        w32f(q + 4, ext_y - sum_y);
        if moved_any {
            let q = velocity_vector();
            w32f(q, end_x + rf32(q));
            w32f(q + 4, end_y + rf32(q + 4));
        }
        let (x, y) = (all_x - ext_x, all_y - ext_y);
        w32f(frame + 0x24, all_z);
        w32f(frame + 0x1c, x);
        w32f(frame + 0x20, y);
        if !(all_z < -0.8) {
            let k = fma(all_z, 2.5, 2.0);
            let rest_z = rf32(node + 0xc);
            let blended = fma(rest_z, k, all_z);
            let plain = all_z + rest_z;
            w32f(frame + 0x24, if all_z < -0.4 { blended } else { plain });
        }
        w32f(frame + 0x1c, rf32(node + 4) + x);
        w32f(frame + 0x20, y + rf32(node + 8));
    }
}

/// Sums shared by the two 3D variants.
struct Sums3 {
    all: [f32; 3],      // every translation
    ext: [f32; 3],      // flagged 0x40
    start: [f32; 3],    // flagged 0x40 at the start of the frame (first loop)
    end: [f32; 3],      // end translations of finished key frames
    moved_any: bool,
}

unsafe fn collect_3d(c: &mut Cpu, w: &mut Work, ud: u64, rest: f32) -> Sums3 {
    let mut s = Sums3 { all: [0.0; 3], ext: [0.0; 3], start: [0.0; 3], end: [0.0; 3], moved_any: false };
    let first = r64(ud + 8);
    each_extracting(c, w, ud, first, rest, |w, _| {
        for i in 0..3 {
            s.start[i] += w.translation[i];
        }
    });
    each_blended(c, w, ud, rest, false, |c, w, n, fl, moved| unsafe {
        let t = w.translation;
        for i in 0..3 {
            s.all[i] += t[i];
        }
        if fl & 0x40 != 0 {
            for i in 0..3 {
                s.ext[i] += t[i];
            }
            if moved {
                call_f(c, GET_END_TRANSLATION, &[n, w.t()], &[rest]);
                for i in 0..3 {
                    s.end[i] += w.translation[i];
                }
                s.moved_any = true;
            }
        }
    });
    s
}

unsafe fn store_velocity_3d(s: &Sums3) {
    let q = velocity_vector();
    w32f(q, s.ext[0] - s.start[0]);
    w32f(q + 4, s.ext[1] - s.start[1]);
    w32f(q + 8, s.ext[2] - s.start[2]);
    w32(q + 0xc, 0x3f80_0000);
    if s.moved_any {
        let q = velocity_vector();
        w32f(q, s.end[0] + rf32(q));
        w32f(q + 4, s.end[1] + rf32(q + 4));
        w32f(q + 8, s.end[2] + rf32(q + 8));
    }
}

/// 0x2e97e4
unsafe fn skinned_3d(c: &mut Cpu, node: u64, ud: u64) {
    let frame = r64(node + 0x10);
    let first = r64(ud + 8);
    let mut w = Work::new();
    let rest = rest_weight(ud, first);
    let s = collect_3d(c, &mut w, ud, rest);
    store_rotation_skinned(node, frame, &mut w);
    if r8(node) & 4 == 0 {
        store_velocity_3d(&s);
        let (x, y, z) = (s.all[0] - s.ext[0], s.all[1] - s.ext[1], s.all[2] - s.ext[2]);
        w32f(frame + 0x1c, x);
        w32f(frame + 0x20, y);
        w32f(frame + 0x24, z);
        w32f(frame + 0x1c, rf32(node + 4) + x);
        w32f(frame + 0x20, y + rf32(node + 8));
        w32f(frame + 0x24, z + rf32(node + 0xc));
    }
}

/// 0x2e9dc8
unsafe fn non_skinned_3d(c: &mut Cpu, node: u64, ud: u64) {
    let frame = r64(node + 0x10);
    let first = r64(ud + 8);
    let mut w = Work::new();
    let rest = rest_weight(ud, first);
    let s = collect_3d(c, &mut w, ud, rest);
    store_rotation_matrix(node, frame, &mut w);
    if r8(node) & 4 == 0 {
        store_velocity_3d(&s);
        let (x, y, z) = (s.all[0] - s.ext[0], s.all[1] - s.ext[1], s.all[2] - s.ext[2]);
        w32f(frame + 0x50, x);
        w32f(frame + 0x54, y);
        w32f(frame + 0x58, z);
        w32f(frame + 0x50, rf32(node + 4) + x);
        w32f(frame + 0x54, y + rf32(node + 8));
        w32f(frame + 0x58, z + rf32(node + 0xc));
    }
}

/// 0x2ea0ac
unsafe fn plain_non_skinned(c: &mut Cpu, node: u64, ud: u64) {
    let frame = r64(node + 0x10);
    let first = r64(ud + 8);
    let mut w = Work::new();
    let (mut sum_y, mut start_x) = (0f32, 0f32);
    let (mut all_x, mut all_y, mut all_z) = (0f32, 0f32, 0f32);
    let (mut ext_x, mut ext_y) = (0f32, 0f32);
    let (mut end_y, mut end_x, mut moved_any) = (0f32, 0f32, false);
    if first != 0 {
        let rest = rest_weight(ud, first);
        each_extracting(c, &mut w, ud, first, rest, |w, fl| {
            sum_y += w.translation[1];
            if fl & 0x80 != 0 {
                start_x += w.translation[0];
            }
        });
        each_blended(c, &mut w, ud, rest, false, |c, w, n, fl, moved| unsafe {
            let t = w.translation;
            all_x += t[0];
            all_y += t[1];
            all_z += t[2];
            if fl & 0x40 != 0 {
                if fl & 0x80 != 0 {
                    ext_x += t[0];
                }
                ext_y += t[1];
                if moved {
                    call_f(c, GET_END_TRANSLATION, &[n, w.t()], &[rest]);
                    end_y += w.translation[1];
                    if assoc_flags(n) & 0x80 != 0 {
                        end_x += w.translation[0];
                    }
                    moved_any = true;
                }
            }
        });
    }
    store_rotation_matrix(node, frame, &mut w);
    if r8(node) & 4 == 0 {
        let q = velocity_vector();
        w32f(q, ext_x - start_x);
        w32f(q + 4, ext_y - sum_y);
        if moved_any {
            let q = velocity_vector();
            w32f(q, end_x + rf32(q));
            w32f(q + 4, end_y + rf32(q + 4));
        }
        w32f(frame + 0x58, all_z);
        w32f(frame + 0x50, all_x - ext_x);
        w32f(frame + 0x54, all_y - ext_y);
    }
}

/// Memory the callbacks write: update data, the first node of every association, the bone's frame and the velocity vector.
unsafe fn watched(ud: u64, frame: u64, from: u64, len: usize) -> [(u64, usize); 18] {
    let base = regions(ud, frame, from, len);
    let mut out = [(0u64, 0usize); 18];
    out[..16].copy_from_slice(&base);
    let clump = r64(CLUMP);
    if clump != 0 {
        out[16] = (r64(clump + 0x18), 16);
    }
    out
}

macro_rules! velocity_callback {
    ($name:ident, $orig:ident, $body:ident, $from:expr, $len:expr) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            let (node, ud) = ((*c).x[0], (*c).x[1]);
            let list = watched(ud, r64(node + 0x10), $from, $len);
            verify::port_regions(c, $orig, Ret::None, &list, |c| unsafe { $body(c, node, ud) });
        }
    };
}

velocity_callback!(G_2e9a88, G_2e9a88_orig, plain_skinned, 0xc, 0x1c);
velocity_callback!(G_2e97e4, G_2e97e4_orig, skinned_3d, 0xc, 0x1c);
velocity_callback!(G_2ea0ac, G_2ea0ac_orig, plain_non_skinned, 0x20, 0x3c);
velocity_callback!(G_2e9dc8, G_2e9dc8_orig, non_skinned_3d, 0x20, 0x3c);
