//! CRadar (libGame.so 2.4.379): clearing and restyling blips, loading them, the cached camera angle and the streaming of
//! the map tiles. The drawing functions are still recompiled.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, fma, screen_size, sqrt};
use crate::mem::*;
use crate::pathfind::push;

const BLIPS: u64 = 0x7f9f48; // GOT: 75 blips of 0x3c bytes, see radar.rs
const BLIP_COUNT: u64 = 75;
const RANGE: u64 = 0x7f9f50;
const ALPHA: u64 = 0x7f9f58; // u8
const SHOW_PLAYER: u64 = 0x7f9f70; // u8
const FADE_DOWN: u64 = 0x7f9f78; // u8
const TILE_IDS: u64 = 0x7f9f60; // int[64]: texture list slot of each map tile
const TILE_LOADED: u64 = 0x7f9f68; // u8[64]
const TILE_NAMES: u64 = 0x7ed498; // char *[64]
const TILES_FOUND: u64 = 0x8578f0; // u8
const ORIGIN: u64 = 0x8577a8; // two floats
const ANGLE: u64 = 0x8578fc; // then its sine and cosine
const MENU: u64 = 0x7f92c0;
const CAMERA: u64 = 0x7f9190;

const SET_MARKER_STATE: u64 = 0x357460;
const REMOVE_SECTION: u64 = 0x35bee0;
const ADD_TEXTURE_REF: u64 = 0x4bbc10;
const FIND_TEXTURE_SLOT: u64 = 0x4bb674;
const LOOK_DIRECTION: u64 = 0x329e54;
const ATAN2F: u64 = 0x7c9280; // PLT
const SINCOSF: u64 = 0x7c9270; // PLT

unsafe fn blip(i: u64) -> u64 {
    got(BLIPS).wrapping_add(i.wrapping_mul(0x3c))
}
unsafe fn unmark(c: *mut Cpu, i: u64) {
    call(c, SET_MARKER_STATE, &[i, 0]);
}
/// Free a blip: no longer in use, no type, not shown.
unsafe fn free(b: u64) {
    w8(b + 0x2b, 0);
    w32(b + 4, 0);
    w32(b + 0x36, 0);
}

unsafe fn clear_blip(c: *mut Cpu, handle: u32) {
    if handle == u32::MAX {
        return;
    }
    let i = (handle & 0xffff) as u64;
    if r16(blip(i) + 0x28) as u32 != handle >> 16 {
        return;
    }
    unmark(c, i);
    free(blip(i));
}

/// Give a blip a sprite and drop every other blip that would look exactly the same.
unsafe fn set_sprite(c: *mut Cpu, handle: u32, sprite: u32) {
    if handle == u32::MAX {
        return;
    }
    let i = (handle & 0xffff) as u64;
    let b = blip(i);
    if r16(b + 0x28) as u32 != handle >> 16 {
        return;
    }
    w16(b + 0x38, sprite as u16);
    if sprite == 0 {
        return;
    }
    for j in 0..BLIP_COUNT {
        let o = blip(j);
        if j == i || r32(o + 4) == 0 || r16(o + 0x38) != r16(b + 0x38) {
            continue;
        }
        if [0xc, 0x10, 0x18, 0x1c, 0x20, 0x14].iter().any(|&at| !(rf32(o + at) == rf32(b + at))) {
            continue;
        }
        if r16(o + 0x34) != r16(b + 0x34) || r16(o + 0x36) != r16(b + 0x36) || r8(o + 0x2c) != r8(b + 0x2c) {
            continue;
        }
        unmark(c, j);
        w32(o + 4, 0);
        w16(o + 0x38, 0);
        w8(o + 0x2b, 0);
        w16(o + 0x36, 0);
    }
}

/// The parts of a saved blip: (offset in the record, offset in the blip, bytes).
const SAVED: &[(u64, u64, usize)] = &[
    (0x00, 0x00, 4),
    (0x04, 0x30, 4),
    (0x08, 0x04, 16),
    (0x18, 0x18, 16),
    (0x28, 0x28, 6),
    (0x2e, 0x34, 6),
];

/// Every blip free, the radar range and fade reset, the slots of the 64 map tiles looked up.
unsafe fn reset(c: *mut Cpu) {
    for i in 0..BLIP_COUNT {
        let b = blip(i);
        w16(b + 0x28, 1);
        unmark(c, i);
        w16(b + 0x2b, 0);
        w8(b + 0x3a, 0);
        w32(b + 4, 0);
        w32(b + 0x36, 0);
        w8(b + 0x2d, 0xff);
    }
    wf32(got(RANGE), 280.0);
    w8(got(ALPHA), 0);
    w8(got(SHOW_PLAYER), 1);
    w8(got(FADE_DOWN), 0);
    let (ids, loaded) = (got(TILE_IDS), got(TILE_LOADED));
    for i in 0..64 {
        let slot = call(c, FIND_TEXTURE_SLOT, &[r64(G + TILE_NAMES + 8 * i)]).0;
        let found = r8(G + TILES_FOUND);
        w32(ids + 4 * i, slot as u32);
        if found & 1 == 0 {
            w8(loaded + i, 0);
        }
    }
    w8(G + TILES_FOUND, 1);
}

unsafe fn load_blips(c: *mut Cpu, data: u64) {
    reset(c);
    for i in 0..BLIP_COUNT {
        let (from, to) = (data + 8 + 0x34 * i, blip(i));
        for &(at, field, n) in SAVED {
            core::ptr::copy((from + at) as *const u8, (to + field) as *mut u8, n);
        }
    }
}

/// floor and ceil as fcvtms / fcvtps: saturating, NaN -> 0.
fn floor_int(v: f32) -> i32 {
    let t = v as i32;
    if (t as f32) > v { t.saturating_sub(1) } else { t }
}
fn ceil_int(v: f32) -> i32 {
    let t = v as i32;
    if (t as f32) < v { t.saturating_add(1) } else { t }
}

/// Keep the 3 x 3 map tiles around column `x`, row `y` loading and drop the rest.
unsafe fn stream_tiles(c: *mut Cpu, x: i32, y: i32) {
    for column in 0..8i32 {
        let outside = column < x.wrapping_sub(1) || column > x.wrapping_add(1);
        for row in 0..8i32 {
            if outside || row < y.wrapping_sub(1) || row > y.wrapping_add(1) {
                call(c, REMOVE_SECTION, &[column as u64, row as u64]);
                continue;
            }
            let tile = (column | row * 8) as u64;
            if r8(got(TILE_LOADED) + tile) == 0 {
                call(c, ADD_TEXTURE_REF, &[r32(got(TILE_IDS) + 4 * tile) as u64]);
                w8(got(TILE_LOADED) + tile, 1);
            }
        }
    }
}
unsafe fn stream_around(c: *mut Cpu, x: f32, y: f32) {
    let column = floor_int((x + 2000.0) / 500.0);
    let row = ceil_int(7.0 - (y + 2000.0) / 500.0);
    stream_tiles(c, column, row);
}

/// The angle of the camera over the map, with its sine and cosine.
pub(crate) unsafe fn cache_angle(c: *mut Cpu) {
    if r8(got(MENU) + 0x11) != 0 {
        wf32(G + ANGLE + 4, 0.0);
        wf32(G + ANGLE + 8, 1.0);
        return;
    }
    let camera = got(CAMERA);
    let (x, y) = if call(c, LOOK_DIRECTION, &[camera]).0 as u32 == 3 {
        (rf32(camera + 0x10), rf32(camera + 0x14))
    } else {
        let cam = camera + 0x298 * r8(camera + 0x8f) as u64;
        let target = r64(cam + 0x3f0);
        if r16(cam + 0x1bc) == 0x10 {
            let (fx, fy, fz) = (rf32(target + 0x20), rf32(target + 0x24), rf32(target + 0x28));
            let length = fma(fz, fz, fma(fx, fx, fy * fy));
            if length <= 0.0 {
                (1.0, fy)
            } else {
                let scale = 1.0 / sqrt(length);
                (fx * scale, fy * scale)
            }
        } else {
            (rf32(target + 0x40) - rf32(cam + 0x35c), rf32(target + 0x44) - rf32(cam + 0x360))
        }
    };
    let angle = if x == 0.0 && y == 0.0 { 0.0 } else { call_f(c, ATAN2F, &[], &[-x, y]).1 };
    wf32(G + ANGLE, angle);
    let (sp, old) = push(c, 0x10);
    call_f(c, SINCOSF, &[sp + 4, sp], &[angle]);
    let (cos, sin) = (r32(sp), r32(sp + 4));
    (*c).x[31] = old;
    w32(G + ANGLE + 4, sin);
    w32(G + ANGLE + 8, cos);
}

/// The colour of a blip: eight named ones, dim or bright; any other value is the colour itself.
pub(crate) fn trace_colour(colour: u32, bright: bool) -> u32 {
    let pick = |dim: u32, full: u32| if bright { full } else { dim };
    match colour {
        0 => pick(0x7f00_00ff, 0xff48_4dff),
        1 => pick(0x007f_00ff, 0x5fa0_6aff),
        2 => pick(0x0000_7fff, 0x484d_ffff),
        3 => pick(0x7f7f_7fff, 0xe1e1_e1ff),
        4 => pick(0x7f7f_00ff, 0xffff_00ff),
        5 => pick(0x7f00_7fff, 0xff00_ffff),
        6 => pick(0x007f_7fff, 0x00ff_ffff),
        7 => 0x7f00_7fff,
        other => other,
    }
}
// GetRadarTraceColour(u32, bool)
change!(G_358a68, G_358a68_orig, W0, |a| [], |c| {
    let v = trace_colour(c.w(0), c.w(1) & 0xff != 0);
    c.set_w(0, v);
});
// ShowRadarMarker(CVector, u32, float), ShowAltitudeBar(int, int, int): empty
change!(G_358b30, G_358b30_orig, None, |a| [], |c| {});
change!(G_35be20, G_35be20_orig, None, |a| [], |c| {});
// TransformScreenSpaceToRadarPoint(CVector2D &out, const CVector2D &in, bool)
effect!(G_35b410, |c, a| {
    let menu = got(MENU);
    let (out, from) = (a.x[0], a.x[1]);
    let (scale, offset) = (rf32(menu + 0x1c), rf32(menu + 0x20));
    let dx = rf32(from) - (offset + -320.0 + 320.0);
    let wide = fma(scale, 0.5, -0.005) * f32::from_bits(0x3fb6_db6e);
    let (w, h) = screen_size(c);
    wf32(out, dx / (wide / (w as f32 / h as f32)));
    let middle = rf32(menu + 0x24) + -225.0 + 225.0;
    wf32(out + 4, (middle - rf32(from + 4)) / (rf32(menu + 0x1c) * 0.5) + -0.5);
});
// ClearBlip(int)
effect!(G_35b918, |c, a| { clear_blip(c, a.w(0)) });
// ClearAllBlips
effect!(G_35b97c, |c, a| {
    for i in 0..BLIP_COUNT {
        unmark(c, i);
        free(blip(i));
    }
});
// SetBlipSprite(int, int)
effect!(G_35bad8, |c, a| { set_sprite(c, a.w(0), a.w(1)) });
// LoadAllRadarBlips(u8 *, u32)
effect!(G_35ced0, |c, a| { load_blips(c, a.x[0]) });
// RemoveRadarSections
effect!(G_35789c, |c, a| {
    for column in 0..8 {
        for row in 0..8 {
            call(c, REMOVE_SECTION, &[column, row]);
        }
    }
});
// CalculateCachedSinCos
effect!(G_357ffc, |c, a| { cache_angle(c) });
// StreamRadarSections(int, int), (const CVector &), ()
effect!(G_35bfa0, |c, a| { stream_tiles(c, a.w(0) as i32, a.w(1) as i32) });
effect!(G_35cba0, |c, a| { stream_around(c, rf32(a.x[0]), rf32(a.x[0] + 4)) });
effect!(G_35cccc, |c, a| { stream_around(c, rf32(G + ORIGIN), rf32(G + ORIGIN + 4)) });
// Initialise
effect!(G_357360, |c, a| { reset(c) });
// ClearBlipForEntity(eBlipType, int)
effect!(G_35b898, |c, a| {
    for i in 0..BLIP_COUNT {
        if r32(blip(i) + 4) == a.w(0) && r32(blip(i) + 8) == a.w(1) {
            unmark(c, i);
            free(blip(i));
        }
    }
});
