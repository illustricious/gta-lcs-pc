//! Small CRadar functions (libGame.so 2.4.379): creating and changing blips, the radar/world transforms and the blip
//! part of a save. Checked against the recompiled originals with LCS_RS_VERIFY=1 (random inputs in game/porttest.c).
//!
//! A blip is 0x3c bytes: +0x00 colour, +0x04 type, +0x08 entity handle, +0x0c position, +0x18 position again, +0x28 use
//! count (high half of its handle), +0x2a bright, +0x2b in use, +0x2c short range, +0x30 radius, +0x34 scale, +0x36
//! display, +0x38 sprite.

use crate::cpu::Cpu;
use crate::guest::fma;
use crate::mem::*;
use crate::verify::{self, Ret};

const BLIPS: u64 = 0x7f9f48; // GOT: the 75 blips

macro_rules! change {
    ($name:ident, $orig:ident, $ret:expr, |$a:ident| [$($region:expr),*], |$c:ident| $body:block) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            let $a: Cpu = *c;
            let regions = [$($region),*];
            verify::port_regions(c, $orig, $ret, &regions, |$c| unsafe { $body });
        }
    };
}

unsafe fn blip(index: u64) -> u64 {
    got(BLIPS).wrapping_add(index.wrapping_mul(0x3c))
}
/// The blip a handle (use count << 16 | index) still names.
unsafe fn named(handle: u32) -> Option<u64> {
    let b = blip((handle & 0xffff) as u64);
    if handle != u32::MAX && r16(b + 0x28) as u32 == handle >> 16 { Some(b) } else { None }
}
fn next_use(count: u16) -> u16 {
    if count >= 0xfffe { 1 } else { count + 1 }
}

/// The word of the entity a blip follows that holds its marker bit.
unsafe fn marked(index: u32) -> u64 {
    let b = blip(index as i32 as i64 as u64);
    let (pool, size) = match r32(b + 4) {
        1 => (0x7f9720, 0x7b0),
        2 => (0x7f9a38, 0xdc0),
        3 => (0x7f9a40, 0x270),
        _ => return 0,
    };
    let handle = r32(b + 8);
    if (handle as i32) < 1 || handle < 0x100 {
        return 0;
    }
    let pool = r64(got(pool));
    let slot = (handle >> 8) as u64;
    if r8(r64(pool + 8) + slot) != handle as u8 {
        return 0;
    }
    let entity = r64(pool) + slot * size;
    if entity == 0 { 0 } else { entity + 0x58 }
}
// SetRadarMarkerState(int, u8)
change!(G_357460, G_357460_orig, Ret::None, |a| [(marked(a.w(0)), 8)], |c| {
    let at = marked(c.w(0));
    if at != 0 {
        w64(at, r64(at) & !(1 << 22) | (c.x[1] & 1) << 22);
    }
});
// GetNewUniqueBlipIndex(int)
change!(G_357e64, G_357e64_orig, Ret::W0, |a| [(blip(a.w(0) as i32 as i64 as u64) + 0x28, 2)], |c| {
    let b = blip(c.w(0) as i32 as i64 as u64);
    let n = next_use(r16(b + 0x28));
    w16(b + 0x28, n);
    c.set_w(0, c.w(0) | (n as u32) << 16);
});
// GetActualBlipArrayIndex(int)
change!(G_357e98, G_357e98_orig, Ret::W0, |_a| [], |c| {
    let handle = c.w(0);
    let index = if named(handle).is_some() { handle & 0xffff } else { u32::MAX };
    c.set_w(0, index);
});

// TransformRadarPointToRealWorldSpace(CVector2D &out, const CVector2D &in)
change!(G_35b4f4, G_35b4f4_orig, Ret::None, |a| [(a.x[0], 8)], |c| {
    let (out, p) = (c.x[0], c.x[1]);
    let sin = rf32(G + 0x857900);
    let cos = rf32(G + 0x857904);
    let x = fma(cos, rf32(p), rf32(p + 4) * -sin);
    w32f(out, x); // the original reads the input again after this, which matters when both are one vector
    let y = fma(sin, rf32(p), cos * rf32(p + 4));
    let range = rf32(got(0x7f9f50));
    w32f(out, x * range + rf32(G + 0x8577a8));
    w32f(out + 4, y * range + rf32(G + 0x8577ac));
});
// TransformRealWorldToTexCoordSpace(CVector2D &out, const CVector2D &in, int column, int row)
change!(G_35b55c, G_35b55c_orig, Ret::None, |a| [(a.x[0], 8)], |c| {
    let (out, p) = (c.x[0], c.x[1]);
    let x = rf32(p) - fma(c.w(2) as i32 as f32, 500.0, -2000.0);
    w32f(out, x);
    let y = rf32(p + 4) - fma(8u32.wrapping_sub(c.w(3)) as i32 as f32, 500.0, -2000.0);
    w32f(out, x * f32::from_bits(0x3b03126f));
    w32f(out + 4, y * f32::from_bits(0xbb03126f));
});

/// First unused blip.
unsafe fn free() -> Option<u32> {
    (0..75).find(|&i| r8(blip(i as u64) + 0x2b) == 0)
}
/// Takes blip `i` with the settings every new blip shares; returns its handle.
unsafe fn take(i: u32, sprite: u16, scale: u16, display: u16) -> u32 {
    let b = blip(i as u64);
    let n = next_use(r16(b + 0x28));
    w8(b + 0x3a, 0);
    w16(b + 0x2a, 0x101);
    w8(b + 0x2c, 0);
    w32f(b + 0x30, 1.0);
    w16(b + 0x34, scale);
    w16(b + 0x36, display);
    w16(b + 0x38, sprite);
    w16(b + 0x28, n);
    i | (n as u32) << 16
}
/// A new blip at a fixed place.
unsafe fn place(i: u32, position: u64) {
    let b = blip(i as u64);
    let p = [r32(position), r32(position + 4), r32(position + 8), r32(position + 12)];
    for (at, v) in [(0x0c, p[0]), (0x10, p[1]), (0x14, p[2]), (0x18, p[0]), (0x1c, p[1]), (0x20, p[2]), (0x24, p[3])] {
        w32(b + at, v);
    }
    w32(b + 8, 0);
}
/// Creates a blip and returns its handle in w0, or -1 when all are taken.
macro_rules! create {
    ($name:ident, $orig:ident, |$c:ident, $i:ident| $body:block) => {
        change!($name, $orig, Ret::W0, |_a| [(got(BLIPS), 75 * 0x3c)], |$c| {
            let handle = match free() {
                Some($i) => $body,
                None => u32::MAX,
            };
            $c.set_w(0, handle);
        });
    };
}
// SetCoordBlip(eBlipType, CVector, u32 colour, eBlipDisplay)
create!(G_35b5c0, G_35b5c0_orig, |c, i| {
    let b = blip(i as u64);
    w32(b, c.w(2));
    w32(b + 4, c.w(0));
    place(i, c.x[1]);
    take(i, 0, 1, c.w(3) as u16)
});
// SetTargetBlip(CVector)
create!(G_35b67c, G_35b67c_orig, |c, i| {
    w64(blip(i as u64), r64(G + 0x232bc8));
    place(i, c.x[0]);
    take(i, 0x31, 1, 2)
});
// SetShortRangeCoordBlip(eBlipType, CVector, u32 colour, eBlipDisplay)
create!(G_35b748, G_35b748_orig, |c, i| {
    let b = blip(i as u64);
    w32(b, c.w(2));
    w32(b + 4, c.w(0));
    place(i, c.x[1]);
    let handle = take(i, 0, 1, c.w(3) as u16);
    w8(b + 0x2c, 1);
    handle
});
// SetEntityBlip(eBlipType, int entity, u32 colour, eBlipDisplay)
create!(G_35b80c, G_35b80c_orig, |c, i| {
    let b = blip(i as u64);
    w32(b, c.w(2));
    w32(b + 4, c.w(0));
    w32(b + 8, c.w(1));
    take(i, 0, 1, c.w(3) as u16)
});

/// Changes one field of the blip a handle names.
macro_rules! set {
    ($name:ident, $orig:ident, $off:expr, $len:expr, |$c:ident, $at:ident| $body:expr) => {
        change!($name, $orig, Ret::None, |a| [(named(a.w(0)).map_or(0, |b| b + $off), $len)], |$c| {
            if let Some(b) = named($c.w(0)) {
                let $at = b + $off;
                $body;
            }
        });
    };
}
set!(G_35b9cc, G_35b9cc_orig, 0, 4, |c, at| w32(at, c.w(1))); // ChangeBlipColour
set!(G_35ba08, G_35ba08_orig, 0x2a, 1, |c, at| w8(at, (c.w(1) != 1) as u8)); // ChangeBlipBrightness
set!(G_35ba4c, G_35ba4c_orig, 0x34, 2, |c, at| w16(at, if r8(got(0x7f92c0) + 0x11) == 0 { c.w(1) as u16 } else { 1 })); // ChangeBlipScale
set!(G_35ba9c, G_35ba9c_orig, 0x36, 2, |c, at| w16(at, c.w(1) as u16)); // ChangeBlipDisplay
set!(G_35bcb0, G_35bcb0_orig, 0x2c, 1, |c, at| w8(at, c.w(1) as u8 & 1)); // SetBlipShortRange

// SaveAllRadarBlips(u8 *buffer, u32 *size)
change!(G_35ce04, G_35ce04_orig, Ret::None, |a| [(a.x[0], 0xf44), (a.x[1], 4)], |c| {
    let out = c.x[0];
    w32(c.x[1], 0xf44);
    w64(out, 0x0000_0f3c_0052_4452); // "RDR\0", size
    for i in 0..75u64 {
        let (from, to) = (blip(i), out + 8 + i * 0x34);
        for (t, f) in [(0, 0), (4, 0x30), (8, 4), (0x0c, 8), (0x10, 0x0c), (0x14, 0x10), (0x18, 0x18), (0x1c, 0x1c), (0x20, 0x20), (0x24, 0x24)] {
            w32(to + t, r32(from + f));
        }
        w16(to + 0x28, r16(from + 0x28));
        for k in 0..4 {
            w8(to + 0x2a + k, r8(from + 0x2a + k));
        }
        w16(to + 0x2e, r16(from + 0x34));
        w16(to + 0x30, r16(from + 0x36));
        w16(to + 0x32, r16(from + 0x38));
    }
});
