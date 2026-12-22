//! CDebug frame metrics (libGame.so 2.4.379): 30 frames of counters and their averages.

use crate::mem::*;

const INDEX: u64 = 0x7f97d8; // GOT: the current frame, 0..30
const EE: u64 = 0x7f97e0;
const MUSIC: u64 = 0x7f97e8;
const SAMPLE: u64 = 0x7f97f0;
const POLYS: u64 = 0x7f97f8;
const TEXTURE: u64 = 0x7f9800;

unsafe fn current(array: u64) -> u64 {
    got(array).wrapping_add((ri32(got(INDEX)) as i64 as u64).wrapping_mul(4))
}
/// Mean of 30 frames, summed in order in single precision like the original.
unsafe fn average(arrays: &[u64]) -> f32 {
    let mut sum = 0.0f32;
    for i in 0..30 {
        let mut n = 0u32;
        for &a in arrays {
            n = n.wrapping_add(r32(got(a) + 4 * i));
        }
        sum += n as i32 as f32;
    }
    sum / 30.0
}

// MetricsFrameStart
change!(G_32ecf4, G_32ecf4_orig, None,
    |a| [(got(INDEX), 4), (got(EE), 120), (got(MUSIC), 120), (got(SAMPLE), 120), (got(POLYS), 120), (got(TEXTURE), 120)],
    |c| {
        let old = r32(got(INDEX));
        let next = if old.wrapping_add(1) as i32 > 29 { 0 } else { old.wrapping_add(1) };
        w32(got(INDEX), next);
        for array in [EE, MUSIC, SAMPLE, POLYS, TEXTURE] {
            w32(current(array), 0);
        }
    });

macro_rules! add {
    ($name:ident, $orig:ident, $array:expr) => {
        change!($name, $orig, None, |a| [(current($array), 4)], |c| {
            let at = current($array);
            w32(at, r32(at).wrapping_add(c.w(0)));
        });
    };
}
add!(G_32ed54, G_32ed54_orig, POLYS); // AddPolysRendered
add!(G_32ed7c, G_32ed7c_orig, TEXTURE); // AddTextureUpload
add!(G_32eda4, G_32eda4_orig, EE); // AddEEStreamBytes
add!(G_32edcc, G_32edcc_orig, MUSIC); // AddMusicStreamBytes
add!(G_32edf4, G_32edf4_orig, SAMPLE); // AddSampStreamBytes

macro_rules! scalar {
    ($name:ident, $orig:ident, $value:expr) => {
        change!($name, $orig, S0, |a| [], |c| { c.set_s(0, $value) });
    };
}
scalar!(G_32ee1c, G_32ee1c_orig, average(&[EE])); // GetAvgEEStreamBytes
scalar!(G_32ef38, G_32ef38_orig, average(&[MUSIC])); // GetAvgMusicStreamBytes
scalar!(G_32f054, G_32f054_orig, average(&[SAMPLE])); // GetAvgSampStreamBytes
scalar!(G_32f170, G_32f170_orig, average(&[EE, MUSIC, SAMPLE])); // GetAvgStreamBytes
scalar!(G_32f208, G_32f208_orig, average(&[POLYS])); // GetAvgPolysRendered
scalar!(G_32f324, G_32f324_orig, average(&[TEXTURE])); // GetAvgTextureUpload
scalar!(G_32f440, G_32f440_orig, ri32(current(POLYS)) as f32); // GetPolysRendered
scalar!(G_32f460, G_32f460_orig, ri32(current(TEXTURE)) as f32); // GetTextureUpload

// DebugInitTextBuffer
change!(G_32ecdc, G_32ecdc_orig, None, |a| [(got(0x7f97d0), 2)], |c| { w16(got(0x7f97d0), 0) });
// DebugAddText and DebugDisplayTextBuffer are empty in this build
change!(G_32ecec, G_32ecec_orig, None, |a| [], |c| {});
change!(G_32ecf0, G_32ecf0_orig, None, |a| [], |c| {});
