//! Small cAudioManager functions (libGame.so 2.4.379): volume and pan maths, entity and mission audio bookkeeping, crime
//! ageing, skid values. Checked against the recompiled originals with LCS_RS_VERIFY=1 (random inputs in game/porttest.c).

use crate::cpu::Cpu;
use crate::guest::{fma, fmin, sqrt};
use crate::mem::*;
use crate::verify::{self, Ret};

const CAMERA: u64 = 0x7f9190; // GOT: camera matrix
const TIME: u64 = 0x7f9208; // GOT: u32 game time in ms
const PAN_TABLE: u64 = 0x238ff4; // u8[64]
const LABELS: u64 = 0x7e5d48; // { char *label; u32 sample; } ending with a null label
const EMPTY_LABEL: u64 = 0x212b25;
const NO_SAMPLE: u32 = 0x161e;

macro_rules! with_result {
    ($name:ident, $orig:ident, $ret:expr, |$c:ident| $body:block) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            verify::port(c, $orig, $ret, |$c| unsafe { $body });
        }
    };
}
/// w0 from reading only.
macro_rules! query {
    ($name:ident, $orig:ident, |$c:ident| $body:expr) => {
        with_result!($name, $orig, Ret::W0, |$c| {
            let value: u32 = $body;
            $c.set_w(0, value);
        });
    };
}
/// s0 from reading only.
macro_rules! scalar {
    ($name:ident, $orig:ident, |$c:ident| $body:expr) => {
        with_result!($name, $orig, Ret::S0, |$c| {
            let value: f32 = $body;
            $c.set_s(0, value);
        });
    };
}
/// Writes the listed memory ranges (computed from the arguments before either version runs).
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

unsafe fn on(am: u64) -> bool {
    r8(am) != 0
}
fn byte(v: u64) -> u64 {
    v & 0xff
}

// GetCollisionRatio(value, low, high, range)
scalar!(G_2f1338, G_2f1338_orig, |c| {
    let (v, low, high) = (c.s(0), c.s(1), c.s(2));
    if v > low { ((if v > high { high } else { v }) - low) / c.s(3) } else { 0.0 }
});
// GetCollisionLoopingRatio
scalar!(G_2f135c, G_2f135c_orig, |c| {
    let max = f32::from_bits(0x3ca3d70a);
    if c.s(0) > 0.0 { fmin(c.s(0), max) / max } else { 0.0 }
});
// GetDistanceSquared(const CVector &): height counts for less
scalar!(G_2f192c, G_2f192c_orig, |c| {
    let (cam, p) = (got(CAMERA), c.x[1]);
    let dx = rf32(p) - rf32(cam + 0x30);
    let dy = rf32(p + 4) - rf32(cam + 0x34);
    let dz = (rf32(p + 8) - rf32(cam + 0x38)) * f32::from_bits(0x3f266666);
    dx * dx + dy * dy + dz * dz
});
// CalculateDistance(bool &done, float squared)
change!(G_2f1970, G_2f1970_orig, Ret::None, |a| [(a.x[0] + 0x30, 4), (a.x[1], 1)], |c| {
    if r8(c.x[1]) == 0 {
        w32f(c.x[0] + 0x30, sqrt(c.s(0)));
        w8(c.x[1], 1);
    }
});
// UpdateGasPedalAudio(CVehicle *, int type)
unsafe fn pedal(a: &Cpu) -> u64 {
    match a.w(2) {
        5 => a.x[1] + 0x694,
        0 => a.x[1] + 0x798,
        _ => 0,
    }
}
change!(G_2f6230, G_2f6230_orig, Ret::None, |a| [(pedal(&a), 4)], |c| {
    let p = pedal(c);
    if p != 0 {
        let target = f32::from_bits(rf32(c.x[1] + 0x2c4).to_bits() & 0x7fff_ffff);
        let v = rf32(p);
        let down = v + f32::from_bits(0xbd8f5c29);
        let up = v + f32::from_bits(0x3db851ec);
        let down = if down > target { down } else { target };
        let up = if up < target { up } else { target };
        w32f(p, if target > v { up } else { down });
    }
});
// UsesReverseWarning / HasAirBrakes(model)
query!(G_2f76d4, G_2f76d4_orig, |c| (c.w(1) <= 0x31 && 0x0002_0008_8000_0310u64 >> c.w(1) & 1 != 0) as u32);
query!(G_2f7828, G_2f7828_orig, |c| (c.w(1) <= 0x31 && 0x0002_000a_8000_0310u64 >> c.w(1) & 1 != 0) as u32);
// PlayerJustGotInCar
change!(G_2f905c, G_2f905c_orig, Ret::None, |_a| [(G + 0x84aec0, 1)], |c| {
    if on(c.x[0]) {
        w8(G + 0x84aec0, 1);
    }
});

fn abs(v: f32) -> f32 {
    f32::from_bits(v.to_bits() & 0x7fff_ffff)
}
/// The end both skid values share: the sideways speed can only raise the value.
unsafe fn skid_tail(vehicle: u64, value: f32) -> f32 {
    let side = fmin(abs(rf32(vehicle + 0xa8)) * 20.0, 1.0);
    if value > side { value } else { side }
}
unsafe fn skid_share(transmission: u64, speed: f32) -> f32 {
    fmin(abs(speed) / rf32(transmission + 0x54), 1.0)
}
// GetVehicleDriveWheelSkidValue(CVehicle *, tWheelState, float spin, cTransmission *, float speed)
scalar!(G_2f933c, G_2f933c_orig, |c| {
    let (mut spin, speed, transmission) = (c.s(0), c.s(1), c.x[3]);
    let threshold = f32::from_bits(0x3ecccccd);
    let above = |s: f32| (s + f32::from_bits(0xbecccccd)) / f32::from_bits(0x3f19999a);
    let value = match c.w(2) {
        3 => {
            if spin > threshold {
                spin = above(spin);
            }
            let slip = if abs(speed) > f32::from_bits(0x3d23d70a) { skid_share(transmission, speed) } else { 0.0 };
            if spin > slip { spin } else { slip }
        }
        2 => skid_share(transmission, speed),
        1 if spin > threshold => above(spin) * 0.75,
        _ => 0.0,
    };
    skid_tail(c.x[1], value)
});
// GetVehicleNonDriveWheelSkidValue(CVehicle *, tWheelState, cTransmission *, float speed)
scalar!(G_2f9440, G_2f9440_orig, |c| {
    let value = if c.w(2) == 2 { skid_share(c.x[3], c.s(0)) } else { 0.0 };
    skid_tail(c.x[1], value)
});
// GetJumboTaxiFreq
query!(G_2fac0c, G_2fac0c_orig, |c| ((rf32(c.x[0] + 0x30) / 180.0 * 10950.0) as u32).wrapping_add(0x5622));
// SetPlayersMood(u8 mood, u32 duration)
change!(G_2fc5d4, G_2fc5d4_orig, Ret::None, |a| [(a.x[0] + 0x481e, 6)], |c| {
    if byte(c.x[1]) <= 3 && on(c.x[0]) {
        w8(c.x[0] + 0x481e, c.w(1) as u8);
        w32(c.x[0] + 0x4820, r32(got(TIME)).wrapping_add(c.w(2)));
    }
});
// GetPhrase(u32 &phrase, u32 &previous, u32 first, u32 count)
change!(G_308d7c, G_308d7c_orig, Ret::None, |a| [(a.x[1], 4), (a.x[2], 4)], |c| {
    let (am, first, count) = (c.x[0], c.w(3), c.w(4));
    let value = if count == 0 {
        w32(c.x[1], NO_SAMPLE);
        NO_SAMPLE
    } else {
        let mut n = (r32(am + 0x5690 + (r32(am + 0x14) as u64 & 3) * 4) % count).wrapping_add(first);
        w32(c.x[1], n);
        if n == r32(c.x[2]) {
            n = if n.wrapping_add(1) >= count.wrapping_add(first) { first } else { n.wrapping_add(1) };
            w32(c.x[1], n);
        }
        n
    };
    w32(c.x[2], value);
});
// GetMissionAudioLoadedLabel(u8 slot)
with_result!(G_30b2a8, G_30b2a8_orig, Ret::X0, |c| {
    let (am, slot) = (c.x[0], byte(c.x[1]));
    let mut result = G + EMPTY_LABEL;
    if slot <= 4 && on(am) {
        let sample = r32(am + 0x5620 + slot * 4);
        if sample != 0x8ed && sample != NO_SAMPLE {
            let mut entry = G + LABELS;
            while r64(entry) != 0 {
                if r32(entry + 8) == sample {
                    result = r64(entry);
                    break;
                }
                entry += 0x10;
            }
        }
    }
    c.x[0] = result;
});
// SetMissionAudioLocation(u8 slot, float x, float y, float z)
change!(G_30bcb0, G_30bcb0_orig, Ret::None, |a| [(a.x[0] + 0x55c8 + byte(a.x[1]).min(4) * 16, 12), (a.x[0] + 0x5618 + byte(a.x[1]).min(4), 1)], |c| {
    let (am, slot) = (c.x[0], byte(c.x[1]));
    if slot <= 4 && on(am) {
        w8(am + 0x5618 + slot, 0);
        for i in 0..3 {
            w32f(am + 0x55c8 + slot * 16 + i * 4, c.s(i as usize));
        }
    }
});
// PlayLoadedMissionAudio(u8 slot)
change!(G_30bcec, G_30bcec_orig, Ret::None, |a| [(a.x[0] + 0x5639, 8), (a.x[0] + 0x5684, 8)], |c| {
    let (am, slot) = (c.x[0], byte(c.x[1]));
    if slot <= 4 && on(am) && r32(am + 0x5620 + slot * 4) != NO_SAMPLE && r8(am + 0x5634 + slot) == 1 && r8(am + 0x5639 + slot) == 0 {
        let other = byte(c.x[1] ^ 1);
        w8(am + 0x5684 + slot, 1);
        w8(am + 0x5684 + other, 0);
        w8(am + 0x5639 + other, 0);
    }
});
/// With audio off a mission sample "plays" for 63 of every 64 queries.
unsafe fn tick(table: u64, slot: u64) -> bool {
    let at = G + table + slot * 4;
    let n = r32(at);
    w32(at, n.wrapping_add(1));
    n & 0x3f != 0
}
// ShouldDuckMissionAudio(u8 slot)
change!(G_30bd6c, G_30bd6c_orig, Ret::W0, |a| [(G + 0x8115cc + byte(a.x[1]) * 4, 4)], |c| {
    let (am, slot) = (c.x[0], byte(c.x[1]));
    let ducking = || r8(got(0x7f91f8) + 0x10) != 0;
    let value = if r8(got(0x7f9248) + 0x3a0) != 0 {
        true
    } else if !on(am) {
        tick(0x8115cc, slot) && ducking()
    } else if slot <= 4 {
        r8(am + 0x5639 + slot) == 1 && ducking()
    } else {
        ducking()
    };
    c.set_w(0, value as u32);
});
// IsMissionAudioSamplePlaying(u8 slot)
change!(G_30be14, G_30be14_orig, Ret::W0, |a| [(G + 0x8115cc + byte(a.x[1]) * 4, 4)], |c| {
    let (am, slot) = (c.x[0], byte(c.x[1]));
    let value = if !on(am) { tick(0x8115cc, slot) } else { slot > 4 || r8(am + 0x5639 + slot) == 1 };
    c.set_w(0, value as u32);
});
// IsMissionAudioSampleFinished(u8 slot)
change!(G_30be70, G_30be70_orig, Ret::W0, |a| [(G + 0x8115b8 + byte(a.x[1]) * 4, 4)], |c| {
    let (am, slot) = (c.x[0], byte(c.x[1]));
    let value = if !on(am) { !tick(0x8115b8, slot) } else { slot > 4 || r8(am + 0x5639 + slot) == 2 };
    c.set_w(0, value as u32);
});
// ClearActiveSamples
change!(G_30c7bc, G_30c7bc_orig, Ret::None, |a| [(a.x[0] + 0xdb8, r8(a.x[0] + 3) as usize * 0x54)], |c| {
    for i in 0..r8(c.x[0] + 3) as u64 {
        let s = c.x[0] + 0xdb8 + i * 0x54;
        w64(s, 0x0000_0000_ffff_fffb);
        w32(s + 0x08, NO_SAMPLE);
        w16(s + 0x0c, 0x44);
        w64(s + 0x10, 5);
        w8(s + 0x18, 0);
        w64(s + 0x1c, 0x1_0000_0000);
        w64(s + 0x24, 0x4348_0000_0000_0000);
        w8(s + 0x2c, 0);
        w64(s + 0x30, 0);
        w32(s + 0x38, 0);
        w16(s + 0x40, 0);
        w8(s + 0x42, 0x3f);
        w32(s + 0x44, 0);
        w16(s + 0x48, 0);
        w32(s + 0x4c, 0);
        w8(s + 0x50, 0xff);
    }
});
// CreateEntity(eAudioType, void *)
change!(G_30cf4c, G_30cf4c_orig, Ret::W0, |a| [(a.x[0] + 0x1448, 250 * 0x30), (a.x[0] + 0x4328, 0x3ec)], |c| {
    let (am, kind, object) = (c.x[0], c.w(1) as i32, c.x[2]);
    let result: i32 = if !on(am) {
        -4
    } else if object == 0 {
        -2
    } else if kind > 15 {
        -1
    } else {
        match (0..250u64).find(|i| r8(am + 0x1458 + i * 0x30) == 0) {
            None => -3,
            Some(i) => {
                let e = am + 0x1448 + i * 0x30;
                w32(e, kind as u32);
                w64(e + 8, object);
                w8(e + 0x2c, 0);
                w16(e + 0x10, 1);
                w64(e + 0x12, 0x00d1_00d1_00d1_00d1);
                let n = r32(am + 0x4710);
                w32(am + 0x4710, n.wrapping_add(1));
                w32(am + 0x4328 + n as u64 * 4, i as u32);
                i as i32
            }
        }
    };
    c.set_w(0, result as u32);
});
/// The entity record of an id in use.
unsafe fn entity(am: u64, id: u32) -> Option<u64> {
    let e = am + id as u64 * 0x30;
    if id <= 0xf9 && on(am) && r8(e + 0x1458) != 0 { Some(e) } else { None }
}
// GetEntityStatus / SetEntityStatus / GetEntityPointer
query!(G_30d0b0, G_30d0b0_orig, |c| entity(c.x[0], c.w(1)).map_or(0, |e| r8(e + 0x1459) as u32));
change!(G_30d0f4, G_30d0f4_orig, Ret::None, |a| [(a.x[0] + a.w(1).min(249) as u64 * 0x30 + 0x1459, 1)], |c| {
    if let Some(e) = entity(c.x[0], c.w(1)) {
        w8(e + 0x1459, c.w(2) as u8);
    }
});
with_result!(G_30d324, G_30d324_orig, Ret::X0, |c| {
    c.x[0] = entity(c.x[0], c.w(1)).map_or(0, |e| r64(e + 0x1450));
});
// ComputeVolume(u8 emitting, float range, float distance)
query!(G_30e604, G_30e604_orig, |c| {
    let (mut range, mut distance, max) = (c.s(0), c.s(1), c.w(1));
    let near = range * f32::from_bits(0x3e4ccccd);
    if range <= 0.0 {
        0
    } else if near > distance {
        max
    } else {
        range -= near;
        distance -= near;
        let share = (range - distance) / range;
        ((share * share * (max & 0xff) as f32) as u32).min(127)
    }
});
// TranslateEntity(CVector *in, CVector *out): into camera space
change!(G_30e670, G_30e670_orig, Ret::None, |a| [(a.x[2], 12)], |c| {
    let (m, p, out) = (got(CAMERA), c.x[1], c.x[2]);
    let dx = rf32(p) - rf32(m + 0x30);
    let dy = rf32(p + 4) - rf32(m + 0x34);
    let dz = rf32(p + 8) - rf32(m + 0x38);
    for row in 0..3u64 {
        let r = m + row * 0x10;
        let flat = fma(rf32(r), dx, dy * rf32(r + 4));
        w32f(out + row * 4, fma(rf32(r + 8), dz, flat));
    }
});
/// Table value for how far to one side a sound is.
unsafe fn side(range: f32, offset: f32) -> u32 {
    let i = ((offset / (range * 0.015625)) as i32).wrapping_abs();
    r8((G + PAN_TABLE).wrapping_add((if i < 63 { i } else { 63 }) as i64 as u64)) as u32
}
// ComputeFrontRearMix(float range, CVector *)
query!(G_30e6e0, G_30e6e0_orig, |c| {
    let y = rf32(c.x[1] + 4);
    let v = side(c.s(0), y);
    if y <= 0.0 { v.min(64) + 63 } else { (63 - v as i32).max(0) as u32 }
});
// ComputePan(float range, CVector *)
query!(G_30e73c, G_30e73c_orig, |c| {
    let x = rf32(c.x[1]);
    let v = side(c.s(0), x);
    if x <= 0.0 { v.min(0x2c) + 63 } else { (63 - v as i32).max(20) as u32 }
});
// RandomDisplacement(u32 limit): sign alternates through a global flag
change!(G_30e860, G_30e860_orig, Ret::W0, |_a| [(G + 0x850610, 4), (G + 0x8115e0, 1)], |c| {
    let (am, limit) = (c.x[0], c.w(1));
    let mut result = 0;
    if limit != 0 {
        let seed = r32(G + 0x850610);
        let v = r32(am + 0x5690 + (seed.wrapping_add(limit) % 5) as u64 * 4) % limit;
        let mut flag = r8(G + 0x8115e0) as u32;
        w32(G + 0x850610, v.wrapping_add(seed));
        if v & 1 != 0 {
            flag = (flag == 0) as u32;
            w8(G + 0x8115e0, flag as u8);
        }
        result = if flag == 0 { v.wrapping_neg() } else { v };
    }
    c.set_w(0, result);
});
// InitialisePoliceRadio
change!(G_30ff3c, G_30ff3c_orig, Ret::None, |a| [(a.x[0] + 0x4e54, 0xe0), (got(0x7f92f0), 1), (got(0x7f92f8), 0x50)], |c| {
    let p = c.x[0] + 0x4e54;
    w16(p, 0);
    w8(p + 2, 0);
    for i in 0..10 {
        w32(p + 4 + i * 0x18, 0);
    }
    let fill = r32(p + 0x854);
    w8(got(0x7f92f0), 0);
    let queue = got(0x7f92f8);
    for i in 0..20 {
        w32(queue + i * 4, fill);
    }
});
// SetMissionScriptPoliceAudio(u32 sample)
change!(G_310060, G_310060_orig, Ret::None, |_a| [(got(0x7f9300), 1), (got(0x7f9308), 4)], |c| {
    let state = got(0x7f9300);
    if on(c.x[0]) && r8(state) != 1 {
        w8(state, 0);
        w32(got(0x7f9308), c.w(1));
    }
});
// AgeCrimes: a crime is forgotten after 900 ticks
change!(G_31090c, G_31090c_orig, Ret::None, |a| [(a.x[0] + 0x4e58, 0xf0)], |c| {
    for i in 0..10 {
        let e = c.x[0] + 0x4e58 + i * 0x18;
        if r32(e) != 0 {
            let age = r16(e + 0x14).wrapping_add(1);
            w16(e + 0x14, age);
            if age >= 0x385 {
                w32(e, 0);
            }
        }
    }
});
