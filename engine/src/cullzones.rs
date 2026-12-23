//! CCullZones (libGame.so 2.4.379): boxes of the map with attributes for camera, police and weather.
//!
//! A zone is 0x10 bytes: i16 min x, max x, min y, max y, min z, max z, u16 flags, i16 wanted level drop.

use crate::cpu::Cpu;
use crate::guest::{call, fma};
use crate::mem::*;
use crate::pathfind::push;

// globals, as GOT slots
const COUNT: u64 = 0x7fc8a0; // CCullZones::NumAttributeZones
const ZONES: u64 = 0x7fc8a8; // CCullZones::aAttributeZones
const DROP: u64 = 0x7fc8b0; // CurrentWantedLevelDrop_Player
const PLAYER_FLAGS: u64 = 0x7fc8b8;
const CAMERA_FLAGS: u64 = 0x7fc8c0;
const SUBWAY_INVISIBLE: u64 = 0x7fc8c8; // bCurrentSubwayIsInvisible
const AT_BEACH: u64 = 0x7fc8d0; // bAtBeachForAudio
const NUMBER_TIMES: u64 = 0x7fc8d8;
const CAMERA: u64 = 0x7f9190; // TheCamera
const FRAME: u64 = 0x7f96c0; // CTimer::m_FrameCounter
const BUILDING_POOL: u64 = 0x7f9ee8;
const TREADABLE_POOL: u64 = 0x7f9ef0;
const VEHICLE_POOL: u64 = 0x7f9720;

const FIND_PLAYER_COORS: u64 = 0x354174; // result through x8
const CAMERA_POSITION: u64 = 0x3135fc; // CCamera::GetGameCamPosition
const NEW_ARRAY: u64 = 0x2e1d20;
const ALLOCATE_RAW: u64 = 0x2d2eb8; // base::cRelocatableChunkWriter::AllocateRaw

const INVISIBLE: u64 = 0x8_0000; // entity flag bit 19

/// Coordinates of the player, through a buffer on the guest stack.
pub(crate) unsafe fn player_coors(c: *mut Cpu) -> [f32; 3] {
    let (sp, old) = push(c, 0x20);
    call(c, FIND_PLAYER_COORS, &[0, 0, 0, 0, 0, 0, 0, 0, sp]);
    let out = [rf32(sp), rf32(sp + 4), rf32(sp + 8)];
    (*c).x[31] = old;
    out
}

unsafe fn inside(zone: u64, p: [f32; 3]) -> bool {
    (0..3).all(|i| p[i] > ri16(zone + 4 * i as u64) as f32 && p[i] < ri16(zone + 4 * i as u64 + 2) as f32)
}

/// Flags of all zones around a point.
unsafe fn flags_at(p: [f32; 3]) -> u32 {
    let mut flags = 0;
    for i in 0..(ri32(got(COUNT)).max(0) as u64) {
        let zone = r64(got(ZONES)) + i * 0x10;
        if inside(zone, p) {
            flags |= ri16(zone + 0xc) as i32 as u32;
        }
    }
    flags
}

/// Flags and wanted level drop for the player's position.
unsafe fn scan_player(c: *mut Cpu) {
    let p = player_coors(c);
    let count = ri32(got(COUNT));
    w32(got(DROP), 0);
    let (mut flags, mut drop) = (0u32, 0i32);
    for i in 0..(count.max(0) as u64) {
        let zone = r64(got(ZONES)) + i * 0x10;
        if inside(zone, p) {
            drop = drop.max(ri16(zone + 0xe) as i32);
            flags |= ri16(zone + 0xc) as i32 as u32;
            w32(got(DROP), drop as u32);
        }
    }
    w32(got(PLAYER_FLAGS), flags);
}

/// Whether the camera is on the beach: four half planes.
unsafe fn at_beach() -> bool {
    let cam = got(CAMERA);
    let (x, y) = (rf32(cam + 0x30), rf32(cam + 0x34));
    let f = f32::from_bits;
    let side = |ay: u32, sy: u32, ax: u32, sx: u32| fma(x + f(ax), f(sx), (y + f(ay)) * f(sy));
    let beach = !(side(0x44cd_8ccd, 0xc3af_f334, 0xc3c8_0000, 0x4536_0334) < 0.0)
        && !(side(0xc49e_799a, 0xc35c_0000, 0xc43b_f99a, 0xc24e_6680) < 0.0)
        && !(side(0xc498_0666, 0x4303_e668, 0xc472_f99a, 0xc539_0333) < 0.0)
        && !(side(0x44da_0000, 0x43dc_0000, 0xc452_0000, 0x42c7_3330) < 0.0);
    w8(got(AT_BEACH), beach as u8);
    beach
}

/// Set or clear the invisible bit of every subway building, treadable and vehicle.
unsafe fn mark_subway(invisible: bool) {
    let set = if invisible { INVISIBLE } else { 0 };
    let pools = [r64(got(BUILDING_POOL)), r64(got(TREADABLE_POOL)), r64(got(VEHICLE_POOL))];
    for (k, pool) in pools.into_iter().enumerate() {
        let size = r32(pool + 0x10);
        if size < 2 {
            continue;
        }
        let stride = if k == 2 { 0x7b0 } else { 0x90 };
        for i in (1..size).rev() {
            if ri8(r64(pool + 8) + i as u64) < 0 {
                continue;
            }
            let entity = r64(pool) + i as u64 * stride;
            if entity == 0 {
                continue;
            }
            let flags = r64(entity + 0x58);
            let mine = if k == 2 { r32(entity + 0x3a8) == 2 && r8(entity + 0x3c4) != 0 } else { flags & (1 << 36) != 0 };
            if mine {
                w64(entity + 0x58, (flags & !INVISIBLE) | set);
            }
        }
    }
}

// Init(count, zones)
effect!(G_4b7ba0, |c, a| {
    w32(got(COUNT), a.w(0));
    w64(got(ZONES), a.x[1]);
    if a.x[1] == 0 {
        let zones = call(c, NEW_ARRAY, &[0x3840]).0;
        w64(got(ZONES), zones);
    }
    w32(got(DROP), 0);
    w32(got(PLAYER_FLAGS), 0);
    w32(got(CAMERA_FLAGS), 0);
    w8(got(SUBWAY_INVISIBLE), 0);
});

// Update: the camera's flags, the beach and the player's flags, on different frames
effect!(G_4b7c10, |c, a| {
    match r32(got(FRAME)) & 7 {
        6 => scan_player(c),
        4 => {
            at_beach();
        }
        2 => {
            let at = call(c, CAMERA_POSITION, &[got(CAMERA)]).0;
            let p = [rf32(at), rf32(at + 4), rf32(at + 8)];
            let flags = flags_at(p);
            let visible = (flags & 0x80 == 0) as u8;
            w32(got(CAMERA_FLAGS), flags);
            if visible != r8(got(SUBWAY_INVISIBLE)) {
                mark_subway(flags & 0x80 != 0 || p[2] < 5.0);
                w8(got(SUBWAY_INVISIBLE), visible);
            }
        }
        _ => {}
    }
    if r8(got(CAMERA) + 0x78) != 0 {
        scan_player(c);
    }
});

// FindAttributesForCoors(position*, wanted level drop*): flags
effect!(G_4b837c, |c, a| {
    let (pos, out) = (a.x[0], a.x[1]);
    if out != 0 {
        w32(out, 0);
    }
    let mut flags = 0u32;
    let mut i = 0i64;
    let mut count = ri32(got(COUNT));
    while i < count as i64 {
        let zone = r64(got(ZONES)) + i as u64 * 0x10;
        if inside(zone, [rf32(pos), rf32(pos + 4), rf32(pos + 8)]) {
            flags |= ri16(zone + 0xc) as i32 as u32;
            if out != 0 {
                w32(out, ri32(out).max(ri16(zone + 0xe) as i32) as u32);
                count = ri32(got(COUNT));
            }
        }
        i += 1;
    }
    (*c).set_w(0, flags);
});

// MarkSubwayAsInvisible(bool)
effect!(G_4b8494, |c, a| {
    mark_subway(a.w(0) & 1 != 0);
});

// UpdateAtBeachForAudio
effect!(G_4b85f4, |c, a| {
    at_beach();
});

// ForceCullZoneCoors(CVector)
effect!(G_4b8724, |c, a| {});

// FindZoneWithStairsAttributeForPlayer
effect!(G_4b8728, |c, a| {
    let p = player_coors(c);
    let mut found = 0;
    for i in 0..(ri32(got(COUNT)).max(0) as u64) {
        let zone = r64(got(ZONES)) + i * 0x10;
        if r16(zone + 0xc) & 2 != 0 && inside(zone, p) {
            found = zone;
            break;
        }
    }
    (*c).x[0] = found;
});

/// fcvtzs to 32 bits, then clamped to 16 (Rust `as` saturates and maps NaN to 0 like the instruction).
fn clamp16(v: f32) -> u16 {
    (v as i32).clamp(-0x8000, 0x7fff) as u16
}

// AddCullZone(position&, min x, max x, min y, max y, min z, max z, flags, wanted level drop)
effect!(G_4b8830, |c, a| {
    let times = got(NUMBER_TIMES);
    w32(times, r32(times).wrapping_add(1));
    let entry = |k: u64| r64(got(ZONES)).wrapping_add((ri32(got(COUNT)) as i64 as u64) << 4) + k;
    for k in 0..6 {
        w16(entry(2 * k), clamp16(a.s(k as usize)));
    }
    w16(entry(0xc), a.w(1) as u16);
    w16(entry(0xe), a.w(2) as u16);
    w32(got(COUNT), r32(got(COUNT)).wrapping_add(1));
});

/// A getter of one bit of the player's or the camera's flags.
macro_rules! flag {
    ($name:ident, $orig:ident, $word:ident, $bit:expr) => {
        change!($name, $orig, W0, |a| [], |c| {
            let value = (r32(got($word)) >> $bit) & 1;
            c.set_w(0, value);
        });
    };
}
flag!(G_4b8964, G_4b8964_orig, PLAYER_FLAGS, 0); // CamCloseInForPlayer
flag!(G_4b8978, G_4b8978_orig, PLAYER_FLAGS, 1); // CamStairsForPlayer
flag!(G_4b898c, G_4b898c_orig, PLAYER_FLAGS, 2); // Cam1stPersonForPlayer
flag!(G_4b89a0, G_4b89a0_orig, PLAYER_FLAGS, 4); // NoPolice
flag!(G_4b89b4, G_4b89b4_orig, PLAYER_FLAGS, 8); // PoliceAbandonCars
flag!(G_4b89c8, G_4b89c8_orig, CAMERA_FLAGS, 9); // InRoomForAudio
flag!(G_4b89dc, G_4b89dc_orig, CAMERA_FLAGS, 10); // WaterFudge
flag!(G_4b89f0, G_4b89f0_orig, PLAYER_FLAGS, 6); // DoINeedToLoadCollision
flag!(G_4b8a04, G_4b8a04_orig, CAMERA_FLAGS, 3); // CamNoRain
flag!(G_4b8a18, G_4b8a18_orig, PLAYER_FLAGS, 3); // PlayerNoRain

// GetWantedLevelDrop
change!(G_4b8a2c, G_4b8a2c_orig, W0, |a| [], |c| {
    let value = r32(got(DROP));
    c.set_w(0, value);
});

// Write(writer)
effect!(G_4b8af0, |c, a| {
    let size = r32(got(COUNT)) << 4;
    call(c, ALLOCATE_RAW, &[a.x[0], r64(got(ZONES)), size as u64, 4, 0, 1]);
    (*c).set_w(0, r32(got(COUNT)));
    (*c).x[1] = r64(got(ZONES));
});
