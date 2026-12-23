//! CWeaponEffects (libGame.so 2.4.379): the target marker. `Render` and `DrawBoxCrossHair` are still recompiled.

use crate::cpu::Cpu;
use crate::guest::call;
use crate::mem::*;

const STATE: u64 = 0x9ce9a0; // a static struct, not reached through the GOT: see `mark`
const COLOUR: u64 = 0x9ce9c0; // CRGBA, followed by the health fraction at +0x10
const TARGET: u64 = 0x9ce9c8;
const ROTATION: u64 = 0x9ce9b8;
const RED_INTENSITY: u64 = 0x7fcf70; // GOT
const CROSSHAIR_SPRITE: u64 = 0x7fcf78; // GOT
const FREE_AIM_SPRITE: u64 = 0x7fcf80; // GOT
const INITIAL_POSITION: u64 = 0x235bc0; // 16 bytes of .rodata
const INITIAL_PAIR: u64 = 0x2326f8;

const CREATE_SPRITE: u64 = 0x540844;
const SPRITE_DESTRUCT: u64 = 0x4a281c;
const DELETE: u64 = 0x2e1da4;
const HSV_FROM_RGBA: u64 = 0x46c54c;
const RGBA_FROM_HSV: u64 = 0x46c430;

unsafe fn init(c: *mut Cpu) {
    w8(G + STATE, 0);
    w32(G + STATE + 0x30, 0);
    wf32(got(RED_INTENSITY), -1.0);
    core::ptr::copy((G + INITIAL_POSITION) as *const u8, (G + STATE + 4) as *mut u8, 16);
    w64(G + STATE + 0x28, 0);
    w64(G + STATE + 0x14, r64(G + INITIAL_PAIR));
    w64(G + STATE + 0x1c, 0xe100_00ff_0000_0000);
    let sprite = call(c, CREATE_SPRITE, &[G + 0x1f0506, 1]).0;
    w64(got(CROSSHAIR_SPRITE), sprite);
    let sprite = call(c, CREATE_SPRITE, &[G + 0x1ffb0a, 1]).0;
    w64(got(FREE_AIM_SPRITE), sprite);
}

unsafe fn shutdown(c: *mut Cpu) {
    for slot in [CROSSHAIR_SPRITE, FREE_AIM_SPRITE] {
        let sprite = r64(got(slot));
        if sprite != 0 {
            call(c, SPRITE_DESTRUCT, &[sprite]);
            call(c, DELETE, &[sprite]);
            w64(got(slot), 0);
        }
    }
}

/// Mark `entity` with a cross hair; a ped also shows its health in the colour's brightness.
unsafe fn mark(c: *mut Cpu, position: u64, colour: [u8; 4], size: f32, entity: u64) {
    if entity == 0 || r64(G + TARGET) == entity {
        return;
    }
    let s = G + STATE;
    w64(s + 0x28, entity);
    w8(s, 1);
    let ped = r64(entity + 0x58) & 0xe == 6;
    for i in 0..4 {
        w32(s + 4 + i * 4, r32(position + i * 4));
    }
    wf32(s + 0x14, size);
    for (i, v) in colour.iter().enumerate() {
        w8(s + 0x20 + i as u64, *v);
    }
    w64(s + 0x18, 0);
    let mut fraction = 1.0f32;
    if ped {
        fraction = rf32(entity + 0x5a0) / rf32(entity + 0x91c);
        w32(G + COLOUR, 0xe100_ff00);
    }
    // 0/0 health keeps its NaN bits, as the recompiled fmax does
    let fraction = if fraction.is_nan() { fraction } else { crate::guest::fmax(fraction, 0.0) };
    wf32(G + COLOUR + 0x10, fraction);
    let (hsv, old) = crate::pathfind::push(c, 0x20);
    call(c, HSV_FROM_RGBA, &[hsv, G + COLOUR]);
    wf32(hsv + 8, rf32(G + COLOUR + 0x10));
    call(c, RGBA_FROM_HSV, &[G + COLOUR, hsv]);
    (*c).x[31] = old;
}

/// ARM64 fmaxnm / fminnm: a NaN loses against a number.
fn maxnm(a: f32, b: f32) -> f32 {
    if a.is_nan() { b } else if b.is_nan() { a } else { crate::guest::fmax(a, b) }
}
fn minnm(a: f32, b: f32) -> f32 {
    if a.is_nan() { b } else if b.is_nan() { a } else { crate::guest::fmin(a, b) }
}

// CWeaponEffects()
change!(G_514574, G_514574_orig, None, |a| [(a.x[0] + 4, 16)], |c| {
    core::ptr::copy((G + INITIAL_POSITION) as *const u8, (c.x[0] + 4) as *mut u8, 16);
});
// ~CWeaponEffects, DrawCrossHair(u32, float): both empty
change!(G_514584, G_514584_orig, None, |a| [], |c| {});
change!(G_514d88, G_514d88_orig, None, |a| [], |c| {});
// Init, Shutdown
effect!(G_514588, |c, a| { init(c) });
effect!(G_514618, |c, a| { shutdown(c) });
// MarkTarget(CVector, u8, u8, u8, u8, float, CEntity *)
effect!(G_514678, |c, a| {
    mark(c, a.x[0], [a.x[1] as u8, a.x[2] as u8, a.x[3] as u8, a.x[4] as u8], a.s(0), a.x[5])
});
// ClearCrossHair
change!(G_51477c, G_51477c_orig, None, |a| [(G + STATE, 1), (G + STATE + 0x28, 8)], |c| {
    w8(G + STATE, 0);
    w64(G + STATE + 0x28, 0);
});
// PlayerTakesDamage(float)
change!(G_515050, G_515050_orig, None, |a| [(got(RED_INTENSITY), 4)], |c| {
    let at = got(RED_INTENSITY);
    let v = maxnm(rf32(at), -0.0) + c.s(0);
    wf32(at, minnm(maxnm(v, 40.0), f32::from_bits(0x4285_5555)));
});
// SetRotation(float, float)
change!(G_515090, G_515090_orig, None, |a| [(G + ROTATION, 8)], |c| {
    wf32(G + ROTATION, c.s(0));
    wf32(G + ROTATION + 4, c.s(1));
});
// GetTargetEntity
change!(G_5150a4, G_5150a4_orig, X0, |a| [], |c| { c.x[0] = r64(G + TARGET) });
