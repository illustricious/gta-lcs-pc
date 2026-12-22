//! Small CGarage / CGarages functions (libGame.so 2.4.379): door state, the collect-these-cars lists and point-in-garage
//! tests. Checked against the recompiled originals with LCS_RS_VERIFY=1 (random inputs in game/porttest.c).
//!
//! A garage is 0xe0 bytes: +0x60 i32, +0x64 origin x/y, +0x6c bottom, +0x70 first edge direction, +0x78 second edge
//! direction, +0x80 top, +0x88/+0x8c edge lengths, +0x90.. bounding rectangle, +0xc8 type, +0xc9 door state.

use crate::cpu::Cpu;
use crate::guest::fma;
use crate::mem::*;
use crate::verify::{self, Ret};

const GARAGES: u64 = 0x7f9268; // GOT: CGarage[32]
const CRAIG_CARS: u64 = 0x7fb0c0; // GOT: i32[16] models
const CRAIG_DONE: u64 = 0x7fb0a0; // GOT: u32 bit per model
const SIXTY_CARS: u64 = 0x7fb0f0; // GOT: i32[5] models

macro_rules! query {
    ($name:ident, $orig:ident, |$c:ident| $body:expr) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            verify::port(c, $orig, Ret::W0, |$c| unsafe {
                let value: u32 = $body;
                $c.set_w(0, value);
            });
        }
    };
}
macro_rules! scalar {
    ($name:ident, $orig:ident, |$c:ident| $body:expr) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            verify::port(c, $orig, Ret::S0, |$c| unsafe {
                let value: f32 = $body;
                $c.set_s(0, value);
            });
        }
    };
}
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

/// Garage number (a sign-extended short in x0).
unsafe fn nth(index: u64) -> u64 {
    got(GARAGES).wrapping_add((index as i16 as i64 * 0xe0) as u64)
}
unsafe fn state(g: u64) -> u8 {
    r8(g + 0xc9)
}

// SetLeaveCameraForThisGarage(short)
change!(G_3c4a38, G_3c4a38_orig, Ret::None, |a| [(nth(a.x[0]) + 0xd5, 1)], |c| {
    w8(nth(c.x[0]) + 0xd5, 1);
});
// ChangeGarageType(short, u8 type, u32)
change!(G_3c5328, G_3c5328_orig, Ret::None, |a| [(nth(a.x[0]) + 0x60, 4), (nth(a.x[0]) + 0xc8, 2)], |c| {
    let g = nth(c.x[0]);
    w8(g + 0xc8, c.w(1) as u8);
    w32(g + 0x60, c.w(2));
    w8(g + 0xc9, 0);
});
// IsCarSprayable(CAutomobile *)
query!(G_3c5984, G_3c5984_orig, |c| {
    let n = (ri16(c.x[0] + 0x7c) as i32 as u32).wrapping_sub(0x8a);
    (n > 0x1b) as u32 | (0x0067_f9feu32.wrapping_shr(n) & 1)
});
// CalcDistToGarageRectangleSquared(float x, float y)
scalar!(G_3c5af0, G_3c5af0_orig, |c| {
    let (g, x, y) = (c.x[0], c.s(0), c.s(1));
    let outside = |v: f32, min: f32, max: f32| if min > v { v - min } else if max < v { v - max } else { 0.0 };
    let dx = outside(x, rf32(g + 0x90), rf32(g + 0x94));
    let dy = outside(y, rf32(g + 0x98), rf32(g + 0x9c));
    fma(dx, dx, dy * dy)
});

/// Place of a model in a list of `count` models.
unsafe fn listed(list: u64, count: u32, model: u32) -> Option<u32> {
    (0..count).find(|&i| r32(got(list) + i as u64 * 4) == model)
}
/// Craig's list, for the garage types that use it: (place, already delivered).
unsafe fn craig(g: u64, model: u32) -> Option<bool> {
    let kind = r8(g + 0xc8) as u32;
    if kind <= 0x16 && 0x40_0600u32 >> kind & 1 != 0 {
        return None;
    }
    listed(CRAIG_CARS, 16, model).map(|i| r32(got(CRAIG_DONE)) >> i & 1 != 0)
}
query!(G_3c61a4, G_3c61a4_orig, |c| (craig(c.x[0], c.w(1)) == Some(false)) as u32); // DoesCraigNeedThisCar
query!(G_3c8110, G_3c8110_orig, |c| (craig(c.x[0], c.w(1)) == Some(true)) as u32); // HasCraigCollectedThisCar
// Does60SecondsNeedThisCar(int model)
query!(G_3c8294, G_3c8294_orig, |c| listed(SIXTY_CARS, 5, c.w(1)).map_or(0, |i| (r8(c.x[0] + 0xd6) as u32 >> i & 1 == 0) as u32));
query!(G_3c8318, G_3c8318_orig, |c| listed(SIXTY_CARS, 5, c.w(1)).is_some() as u32); // Does60SecondsNeedThisCarAtAll
// MarkThisCarAsCollectedFor60Seconds(int model)
change!(G_3c83c0, G_3c83c0_orig, Ret::None, |a| [(a.x[0] + 0xd6, 1)], |c| {
    if let Some(i) = listed(SIXTY_CARS, 5, c.w(1)) {
        let at = c.x[0] + 0xd6;
        w8(at, r8(at) | 1 << i);
    }
});

// CalcSmallestDistToGarageDoorSquared(float x, float y): the doors, or half the distance to the middle without any
scalar!(G_3c64e0, G_3c64e0_orig, |c| {
    let (g, x, y) = (c.x[0], c.s(0), c.s(1));
    let far = f32::from_bits(0x4b189680);
    let to = |px: f32, py: f32| {
        let (dx, dy) = (px - x, py - y);
        fma(dx, dx, dy * dy)
    };
    let less = |a: f32, b: f32| if a < b { a } else { b };
    let (first, second) = (r64(g) != 0, r64(g + 8) != 0);
    if !first && !second {
        let mx = fma(rf32(g + 0x78), 0.5, fma(rf32(g + 0x70), 0.5, rf32(g + 0x64)));
        let my = fma(rf32(g + 0x7c), 0.5, fma(rf32(g + 0x74), 0.5, rf32(g + 0x68)));
        less(far, to(mx, my) * 0.5)
    } else {
        let a = if first { to(rf32(g + 0xac), rf32(g + 0xb0)) } else { far };
        let b = if second { to(rf32(g + 0xb4), rf32(g + 0xb8)) } else { far };
        less(less(a, b), far)
    }
});

/// Point inside the garage box, grown by `margin` on every side.
unsafe fn inside(g: u64, p: u64, margin: f32) -> bool {
    let z = rf32(p + 8);
    if z < rf32(g + 0x6c) - margin || z > rf32(g + 0x80) + margin {
        return false;
    }
    let (dx, dy) = (rf32(p) - rf32(g + 0x64), rf32(p + 4) - rf32(g + 0x68));
    let along = |axis: u64, length: u64| {
        let t = fma(dx, rf32(g + axis), dy * rf32(g + axis + 4));
        !(t < -margin) && !(t > rf32(g + length) + margin)
    };
    along(0x70, 0x88) && along(0x78, 0x8c)
}
// CountCarsWithCenterPointWithinGarage(CEntity *ignore): pool slot 0 is never looked at
query!(G_3c6874, G_3c6874_orig, |c| {
    let (g, ignore) = (c.x[0], c.x[1]);
    let pool = r64(got(0x7f9720));
    let mut count = 0;
    for i in (1..r32(pool + 0x10) as u64).rev() {
        if ri8(r64(pool + 8) + i) < 0 {
            continue;
        }
        let car = r64(pool) + i * 0x7b0;
        if car != 0 && car != ignore && inside(g, car + 0x40, 0.0) {
            count += 1;
        }
    }
    count
});
// FindSafeHouseIndexForGarageType(int type)
query!(G_3c6d38, G_3c6d38_orig, |c| {
    let n = c.w(0).wrapping_sub(0x11);
    if n <= 0xf { r32(G + 0x23ad8c + n as u64 * 4) } else { 0 }
});
// CountCarsInHideoutGarage(u8 type): the four stored-car records of that safehouse
query!(G_3c6d5c, G_3c6d5c_orig, |c| {
    let base = got(0x7fb0b0);
    let n = c.w(0).wrapping_sub(0x11) & 0xff;
    let (a, b, d, index) = if n <= 0xf {
        let at = n as u64 * 8;
        (r64(G + 0x7edd80 + at), r64(G + 0x7ede00 + at), r64(G + 0x7edd00 + at), r64(G + 0x23add0 + at))
    } else {
        (base, base + 0x2c, base + 0x58, 0)
    };
    let e = base.wrapping_add(index.wrapping_mul(0xb0));
    (r32(a) != 0) as u32 + (r32(b) != 0) as u32 + (r32(d) != 0) as u32 + (r32(e + 0x84) != 0) as u32
});
query!(G_3c6ec0, G_3c6ec0_orig, |c| inside(c.x[0], c.x[1], c.s(0)) as u32); // IsPointInsideGarage(CVector, float)
query!(G_3c7524, G_3c7524_orig, |c| inside(c.x[0], c.x[1], 0.0) as u32); // IsPointInsideGarage(CVector)

query!(G_3c7f38, G_3c7f38_orig, |c| (state(nth(c.x[0])) == 5) as u32); // HasCarBeenDroppedOffYet
// DeActivateGarage
change!(G_3c7f60, G_3c7f60_orig, Ret::None, |a| [(nth(a.x[0]) + 0xcd, 1)], |c| {
    w8(nth(c.x[0]) + 0xcd, 1);
});
// ActivateGarage
change!(G_3c7f84, G_3c7f84_orig, Ret::None, |a| [(nth(a.x[0]) + 0xc9, 5)], |c| {
    let g = nth(c.x[0]);
    w8(g + 0xcd, 0);
    if r8(g + 0xc8) == 0xb && state(g) == 0 {
        w8(g + 0xc9, 3);
    }
});
query!(G_3c808c, G_3c808c_orig, |c| matches!(state(nth(c.x[0])), 1 | 4) as u32); // IsGarageOpen
query!(G_3c80c0, G_3c80c0_orig, |c| (state(nth(c.x[0])) == 0) as u32); // IsGarageClosed
query!(G_3c80e8, G_3c80e8_orig, |c| (r8(nth(c.x[0]) + 0xd6) as u32).wrapping_shr(c.w(1)) & 1); // HasThisCarBeenCollected
// OpenThisGarage
change!(G_3c8378, G_3c8378_orig, Ret::None, |a| [(a.x[0] + 0xc9, 1)], |c| {
    if matches!(state(c.x[0]), 0 | 2 | 5) {
        w8(c.x[0] + 0xc9, 3);
    }
});
// CloseThisGarage
change!(G_3c83a4, G_3c83a4_orig, Ret::None, |a| [(a.x[0] + 0xc9, 1)], |c| {
    if state(c.x[0]) | 2 == 3 {
        w8(c.x[0] + 0xc9, 2);
    }
});
// HasResprayHappened: reads and clears
change!(G_3c8660, G_3c8660_orig, Ret::W0, |a| [(nth(a.x[0]) + 0xce, 1)], |c| {
    let at = nth(c.x[0]) + 0xce;
    let v = r8(at);
    w8(at, 0);
    c.set_w(0, v as u32);
});
query!(G_3c8708, G_3c8708_orig, |c| (r32(got(0x7fb078)) == c.w(0)) as u32); // HasCarBeenCrushed

/// First garage of an accepted type that holds the point.
unsafe fn any_holds(p: u64, margin: f32, accept: fn(u8) -> bool) -> bool {
    (0..32).any(|i| {
        let g = got(GARAGES) + i * 0xe0;
        accept(r8(g + 0xc8)) && inside(g, p, margin)
    })
}
query!(G_3c8c08, G_3c8c08_orig, |c| any_holds(c.x[0], 0.5, |t| t != 0) as u32); // IsPointInAGarageCameraZone
query!(G_3c8f18, G_3c8f18_orig, |c| any_holds(c.x[0], 0.0, |t| (0x10..=0x12).contains(&t) || (0x18..=0x20).contains(&t)) as u32);
query!(G_3c8fe0, G_3c8fe0_orig, |c| any_holds(c.x[0], 0.0, |t| t != 0) as u32); // IsPointWithinAnyGarage

/// What an arrest or death does to one garage's door.
unsafe fn arrested(g: u64) {
    let kind = r8(g + 0xc8);
    if kind > 0x20 {
        return;
    }
    if 0x1_ffff_dfc2u64 >> kind & 1 != 0 {
        if matches!(state(g), 1..=3) {
            w8(g + 0xc9, 2);
        }
    } else if 0x203cu64 >> kind & 1 != 0 && matches!(state(g), 0 | 2 | 3) {
        w8(g + 0xc9, 3);
    }
}
// CGarages::PlayerArrestedOrDied
change!(G_3c8cec, G_3c8cec_orig, Ret::None, |_a| [(got(GARAGES), 32 * 0xe0), (got(0x7fb058), 4), (got(0x7fb060), 4)], |c| {
    for i in 0..32 {
        arrested(got(GARAGES) + i * 0xe0);
    }
    w32(got(0x7fb058), 0);
    w32(got(0x7fb060), 0);
    let _ = c;
});
// CGarage::PlayerArrestedOrDied
change!(G_3c8d98, G_3c8d98_orig, Ret::None, |a| [(a.x[0] + 0xc9, 1)], |c| {
    arrested(c.x[0]);
});
