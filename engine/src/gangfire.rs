//! CGangs, and the smaller functions of CExplosion and CFireManager (libGame.so 2.4.379).
//!
//! Gang info: 0x18 bytes per gang: +0 vehicle model, +4 and +8 ped models, +0xc model override byte (0xff: none),
//! +0x10 and +0x14 weapons. Explosions: 48 entries of 0x48 bytes: +0 type, +4 position, +0x34 active, +0x35 active
//! counter, +0x37 makes sound. Fires: 40 entries of 0x40 bytes from +8 of the manager: +0 active, +1 script fire,
//! +4 position.

use crate::cpu::Cpu;
use crate::guest::{call, fma, sqrt};
use crate::mem::*;

const COPS_FLAGS: u64 = 0x7fb5b8; // GOT: one byte per gang ped type
const GANGS: u64 = 0x7f9b98; // GOT: gang info
const EXPLOSIONS: u64 = 0x9cc4d0;
const EXPLOSION_AUDIO: u64 = 0x81a790;
const DMAUDIO: u64 = 0x7f9098; // GOT

const RANDOM: u64 = 0x7c9330;
const CREATE_ENTITY: u64 = 0x7cb6e0;
const SET_ENTITY_STATUS: u64 = 0x7cb700;
const PROCESS_FIRE: u64 = 0x7cd7b0;
const EXTINGUISH: u64 = 0x7cd820;

#[inline]
unsafe fn gang(n: u64) -> u64 {
    r64(G + GANGS).wrapping_add((n as u16 as i16 as i64 * 0x18) as u64)
}

#[inline]
unsafe fn explosion(n: u64) -> u64 {
    G + EXPLOSIONS + (n & 0xff) * 0x48
}

#[inline]
fn gang_ped_type(t: u64) -> bool {
    (7..16).contains(&(t as u32))
}

// CGangs::SetWillAttackPlayerWithCops(ePedType, bool)
change!(G_419140, G_419140_orig, None, |a| [(r64(G + COPS_FLAGS), 9)], |c| {
    if gang_ped_type(c.x[0]) {
        w8(r64(G + COPS_FLAGS) + (c.x[0] as u32 - 7) as u64, c.x[1] as u8 & 1);
    }
});
// CGangs::GetWillAttackPlayerWithCops(ePedType)
change!(G_419164, G_419164_orig, W0, |a| [], |c| {
    let t = c.x[0];
    c.x[0] = (gang_ped_type(t) && r8(r64(G + COPS_FLAGS) + (t as u32 - 7) as u64) != 0) as u64;
});
// CGangs::Initialise: the default models and weapons, copied from the constants the original loads
change!(G_4191ac, G_4191ac_orig, None, |a| [(r64(G + GANGS), 0xd8)], |c| {
    let g = r64(G + GANGS);
    for (i, pair) in [0x2331d8u64, 0x232b98, 0x232ac8, 0x232eb0, 0x232968, 0x2325e8, 0x232768, 0x232c18, 0x232e30]
        .iter()
        .enumerate()
    {
        // gang i: the first two words from a constant pair, the third a small number
        w64(g + i as u64 * 0x18, r64(G + pair));
        w32(g + i as u64 * 0x18 + 8, 0x50 + 2 * i as u32);
    }
});
// CGangs::SetGangPedModels(short, int, int)
change!(G_41926c, G_41926c_orig, None, |a| [(gang(a.x[0]) + 4, 8)], |c| {
    let g = gang(c.x[0]);
    w32(g + 4, c.x[1] as u32);
    w32(g + 8, c.x[2] as u32);
});
// CGangs::SetGangVehicleModel(short, int)
change!(G_41928c, G_41928c_orig, None, |a| [(gang(a.x[0]), 4)], |c| { w32(gang(c.x[0]), c.x[1] as u32) });
// CGangs::SetGangWeapons(short, int, int)
change!(G_4192a8, G_4192a8_orig, None, |a| [(gang(a.x[0]) + 0x10, 8)], |c| {
    let g = gang(c.x[0]);
    w32(g + 0x10, c.x[1] as u32);
    w32(g + 0x14, c.x[2] as u32);
});

/// int CGangs::ChooseGangPedModel(short): the override, or one of the two models at random.
#[no_mangle]
pub unsafe extern "C" fn G_4192e8(c: *mut Cpu) {
    let g = gang((*c).x[0]);
    let second = r8(g + 0xc) == 0xff && (call(c, RANDOM, &[]).0 as u32) >> 30 != 0;
    (*c).x[0] = r32(g + if second { 8 } else { 4 }) as u64;
}

/// void CExplosion::Initialise
#[no_mangle]
pub unsafe extern "C" fn G_5059d4(c: *mut Cpu) {
    for i in 0..48 {
        let e = G + EXPLOSIONS + i * 0x48;
        core::ptr::write_bytes(e as *mut u8, 0, 0x10);
        w32(e + 0x10, 1.0f32.to_bits());
        w32(e + 0x14, 1.0f32.to_bits());
        w32(e + 0x18, 0);
        w32(e + 0x44, 0);
        w32(e + 0x38, 0);
        w16(e + 0x36, 0x100);
        core::ptr::write_bytes((e + 0x20) as *mut u8, 0, 0x10);
        core::ptr::write_bytes((e + 0x2d) as *mut u8, 0, 8);
    }
    let audio = r64(G + DMAUDIO);
    let id = call(c, CREATE_ENTITY, &[audio, 1, 1]).0 as u32;
    w32(G + EXPLOSION_AUDIO, id);
    if (id as i32) >= 0 {
        call(c, SET_ENTITY_STATUS, &[audio, id as u64, 1]);
    }
}

// GetExplosionActiveCounter, ResetExplosionActiveCounter, DoesExplosionMakeSound, GetExplosionType, GetExplosionPosition
change!(G_505a98, G_505a98_orig, W0, |a| [], |c| { c.x[0] = r8(explosion(c.x[0]) + 0x35) as u64 });
change!(G_505ab4, G_505ab4_orig, None, |a| [(explosion(a.x[0]) + 0x35, 1)], |c| { w8(explosion(c.x[0]) + 0x35, 0) });
change!(G_505ad0, G_505ad0_orig, W0, |a| [], |c| { c.x[0] = r8(explosion(c.x[0]) + 0x37) as u64 });
change!(G_505aec, G_505aec_orig, W0, |a| [], |c| { c.x[0] = r32(explosion(c.x[0])) as u64 });
change!(G_505b08, G_505b08_orig, X0, |a| [], |c| { c.x[0] = explosion(c.x[0]) + 4 });

// bool CExplosion::TestForExplosionInArea(eExplosionType, x1, x2, y1, y2, z1, z2)
change!(G_507020, G_507020_orig, W0, |a| [], |c| {
    let found = (0..48).any(|i| {
        let e = G + EXPLOSIONS + i * 0x48;
        r8(e + 0x34) != 0
            && r32(e) == c.x[0] as u32
            && (0..3).all(|k| {
                let p = rf32(e + 4 + 4 * k as u64);
                p >= c.s(2 * k) && p <= c.s(2 * k + 1)
            })
    });
    c.x[0] = found as u64;
});

#[inline]
unsafe fn distance_sq(from: u64, at: u64) -> f32 {
    let dx = rf32(from) - rf32(at);
    let dy = rf32(from + 4) - rf32(at + 4);
    fma(dx, dx, dy * dy)
}

// void CExplosion::RemoveAllExplosionsInArea(CVector, float)
change!(G_5070a8, G_5070a8_orig, None, |a| [(G + EXPLOSIONS, 48 * 0x48)], |c| {
    let limit = c.s(0) * c.s(0);
    for i in 0..48 {
        let e = G + EXPLOSIONS + i * 0x48;
        if r8(e + 0x34) == 0 {
            continue;
        }
        let dx = rf32(c.x[0]) - rf32(e + 4);
        let dy = rf32(c.x[0] + 4) - rf32(e + 8);
        let dz = rf32(c.x[0] + 8) - rf32(e + 0xc);
        if fma(dz, dz, fma(dx, dx, dy * dy)) < limit {
            w8(e + 0x34, 0);
        }
    }
});

/// void CFireManager::Update
#[no_mangle]
pub unsafe extern "C" fn G_339554(c: *mut Cpu) {
    let manager = (*c).x[0];
    for i in 0..40 {
        let fire = manager + 8 + i * 0x40;
        if r8(fire) != 0 {
            call(c, PROCESS_FIRE, &[fire]);
        }
    }
}

// CFire *CFireManager::FindNearestFire(CVector, float *distance)
change!(G_339a8c, G_339a8c_orig, X0, |a| [(a.x[2], 4)], |c| {
    let (mut best, mut found) = (999999.0f32, 0);
    for i in 0..40 {
        let fire = c.x[0] + 8 + i * 0x40;
        if r8(fire) == 0 || r8(fire + 1) != 0 {
            continue;
        }
        let d = sqrt(distance_sq(fire + 4, c.x[1]));
        if d < best {
            best = d;
            found = fire;
        }
    }
    wf32(c.x[2], best);
    c.x[0] = found;
});
// CFire *CFireManager::FindFurthestFire_NeverMindFireMen(CVector, float min, float max)
change!(G_339b18, G_339b18_orig, X0, |a| [], |c| {
    let (mut best, mut found) = (0.0f32, 0);
    for i in 0..40 {
        let fire = c.x[0] + 8 + i * 0x40;
        if r8(fire) == 0 || r8(fire + 1) != 0 {
            continue;
        }
        let d = sqrt(distance_sq(fire + 4, c.x[1]));
        if d > c.s(0) && d < c.s(1) && d > best {
            best = d;
            found = fire;
        }
    }
    c.x[0] = found;
});

/// void CFireManager::ExtinguishPoint(CVector, float radius)
#[no_mangle]
pub unsafe extern "C" fn G_33a168(c: *mut Cpu) {
    let (manager, at, radius) = ((*c).x[0], (*c).x[1], (*c).s(0));
    for i in 0..40 {
        let fire = manager + 8 + i * 0x40;
        if r8(fire) == 0 {
            continue;
        }
        let dy = rf32(at + 4) - rf32(fire + 8);
        let dx = rf32(at) - rf32(fire + 4);
        let dz = rf32(at + 8) - rf32(fire + 0xc);
        if fma(dz, dz, fma(dx, dx, dy * dy)) < radius * radius {
            call(c, EXTINGUISH, &[fire]);
        }
    }
}

#[inline]
fn script_fire(manager: u64, n: u64) -> u64 {
    manager.wrapping_add((n as u16 as i16 as i64 * 0x40) as u64) + 8
}

// bool CFireManager::IsScriptFireExtinguished(short)
change!(G_33a610, G_33a610_orig, W0, |a| [], |c| { c.x[0] = (r8(script_fire(c.x[0], c.x[1])) == 0) as u64 });

/// void CFireManager::RemoveScriptFire(short)
#[no_mangle]
pub unsafe extern "C" fn G_33a628(c: *mut Cpu) {
    let fire = script_fire((*c).x[0], (*c).x[1]);
    call(c, EXTINGUISH, &[fire]);
    w8(fire + 1, 0);
}

/// void CFireManager::RemoveAllScriptFires
#[no_mangle]
pub unsafe extern "C" fn G_33a654(c: *mut Cpu) {
    let manager = (*c).x[0];
    for i in 0..40 {
        let fire = manager + 8 + i * 0x40;
        if r8(fire + 1) != 0 {
            call(c, EXTINGUISH, &[fire]);
            w8(fire + 1, 0);
        }
    }
}

