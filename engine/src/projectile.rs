//! CProjectileInfo (libGame.so 2.4.379): rockets, grenades and molotovs in flight. `AddProjectile` and `Update` are
//! still recompiled.

use crate::cpu::Cpu;
use crate::guest::{call, call_ptr};
use crate::mem::*;

const OBJECTS: u64 = 0x7f9250; // GOT: CProjectile *[32]
const INFOS: u64 = 0x81a798; // 32 x 0x30: weapon, owner +8, time +0x10, active +0x14, position +0x18, id +0x2c
const COUNT: u64 = 32;

const ADD_EXPLOSION: u64 = 0x505b24;
const WORLD_ADD: u64 = 0x37359c;
const WORLD_REMOVE: u64 = 0x373250;
const OBJECT_NEW: u64 = 0x40c0f0;
const PROJECTILE_CONSTRUCT: u64 = 0x412ac8;

fn info(i: u64) -> u64 {
    G + INFOS + i * 0x30
}
unsafe fn object(i: u64) -> u64 {
    r64(got(OBJECTS) + i * 8)
}
unsafe fn copy_words(to: u64, from: u64, offsets: &[u64]) {
    for &at in offsets {
        w32(to + at, r32(from + at));
    }
}

/// Run the deleting destructor of a removed projectile.
unsafe fn destroy(c: *mut Cpu, obj: u64) {
    if obj != 0 {
        call_ptr(c, r64(r64(obj) + 0x18), &[obj]);
    }
}
unsafe fn take_out(c: *mut Cpu, obj: u64) {
    call(c, WORLD_REMOVE, &[obj]);
    destroy(c, obj);
}

unsafe fn explode(c: *mut Cpu, culprit: u64, kind: u64, position: u64, loud: u64, extra: u64) {
    call(c, ADD_EXPLOSION, &[0, culprit, kind, position, 0, 1, loud, extra]);
}

unsafe fn create(
    c: *mut Cpu,
    weapon: u32,
    owner: u64,
    matrix: u64,
    velocity: u64,
    homing: u32,
    time: u32,
    speed: f32,
    byte_201: u32,
    flag_28: u32,
    bounce: bool,
    id: u32,
) -> u32 {
    let mut i = 0;
    while i < COUNT && r8(info(i) + 0x14) != 0 {
        i += 1;
    }
    // the original looks one entry past the table and gives up either way
    if i == COUNT {
        return 0;
    }
    let objects = got(OBJECTS);
    let slot = objects + i * 8;
    let kind = weapon.wrapping_sub(0xc);
    if kind <= 4 {
        let obj = call(c, OBJECT_NEW, &[0x240]).0;
        let (model, flag) = match kind {
            0 | 1 => (0x10e, 0),
            2 => (0x10f, 0),
            3 => (0x110, 0),
            _ => (0x111, bounce as u64),
        };
        call(c, PROJECTILE_CONSTRUCT, &[obj, model, flag]);
        w64(slot, obj);
        if kind <= 1 {
            wf32(obj + 0xf4, 10000.0);
        }
    }
    let obj = r64(slot);
    if obj == 0 {
        return 0xff;
    }
    let e = info(i);
    w32(e, weapon);
    w64(e + 8, owner);
    core::ptr::copy((matrix + 0x20) as *const u8, (obj + 0x30) as *mut u8, 32);
    let rsl = r64(obj + 0x50);
    core::ptr::copy(matrix as *const u8, (obj + 0x10) as *mut u8, 32);
    if rsl != 0 {
        for row in 0..4u64 {
            for k in 0..3u64 {
                w32(r64(obj + 0x50) + row * 0x10 + k * 4, r32(obj + 0x10 + row * 0x10 + k * 4));
            }
        }
    }
    copy_words(r64(slot) + 0x90, velocity, &[0, 4, 8, 12]);
    let obj = r64(slot);
    let flags = r16(obj + 0x182);
    w16(obj + 0x182, (flags & !2) | if homing & 1 != 0 { 2 } else { 0 });
    let obj = r64(slot);
    w32(e + 0x10, time);
    wf32(obj + 0x100, speed);
    w8(r64(slot) + 0x201, byte_201 as u8);
    let obj = r64(slot);
    w8(e + 0x28, (flag_28 & 1) as u8);
    w8(e + 0x14, 1);
    w32(e + 0x2c, id);
    call(c, WORLD_ADD, &[obj]);
    let obj = r64(slot);
    for k in 0..4 {
        w32(e + 0x18 + k * 4, r32(obj + 0x40 + k * 4));
    }
    if owner != 0 && r64(owner + 0x58) & 0xe == 6 && r64(owner + 0x690) == 0 {
        w64(owner + 0x690, obj);
    }
    i as u32
}

unsafe fn remove_detonators(c: *mut Cpu, id: u32) {
    for i in 0..COUNT {
        let e = info(i);
        if r8(e + 0x14) == 0 || r32(e) != 0xd {
            continue;
        }
        let obj = object(i);
        if id != u32::MAX && r32(e + 0x2c) != id {
            continue;
        }
        explode(c, r64(e + 8), 0, obj + 0x40, 1, 0);
        w8(e + 0x14, 0);
        call(c, WORLD_REMOVE, &[obj]);
        destroy(c, obj);
    }
}

unsafe fn remove_projectile(c: *mut Cpu, e: u64, obj: u64) {
    let weapon = r32(e);
    if weapon == 0x10 {
        let owner = r64(e + 8);
        if r64(owner + 0x58) & 0xe == 4 {
            explode(c, r64(owner + 0x248), 2, obj + 0x40, 0, 0);
        } else if r8(obj + 0x23a) == 0 {
            explode(c, owner, 2, obj + 0x40, 1, 0);
        }
    } else if weapon == 0xf {
        explode(c, r64(e + 8), 1, obj + 0x40, 0, 0);
    } else if weapon == 0xc {
        explode(c, r64(e + 8), 0, obj + 0x40, 0, r8(e + 0x28) as u64);
    }
    w8(e + 0x14, 0);
    take_out(c, obj);
}

unsafe fn remove_not_add(c: *mut Cpu, entity: u64, weapon: u32, position: u64) {
    let kind = match weapon {
        0xc => 0,
        0x10 => 2,
        0xf => 1,
        _ => return,
    };
    explode(c, entity, kind, position, 0, 0);
}

/// Is a rocket, grenade or molotov inside the box (min x, max x, min y, max y, min z, max z)? Optionally remove it.
unsafe fn in_range(c: *mut Cpu, b: [f32; 6], remove: bool) -> u32 {
    let mut found = 0;
    for i in 0..COUNT {
        let e = info(i);
        let weapon = r32(e);
        if r8(e + 0x14) == 0 || weapon > 0x10 || (1u32 << weapon) & 0x1d000 == 0 {
            continue;
        }
        let obj = object(i);
        let (x, y, z) = (rf32(obj + 0x40), rf32(obj + 0x44), rf32(obj + 0x48));
        if !(x >= b[0] && x <= b[1] && y >= b[2] && y <= b[3] && z >= b[4]) {
            continue;
        }
        let inside = z <= b[5];
        if !inside || !remove {
            found |= inside as u32;
            continue;
        }
        w8(e + 0x14, 0);
        take_out(c, obj);
        found = 1;
    }
    found
}

unsafe fn remove_all(c: *mut Cpu) {
    for i in 0..COUNT {
        if r8(info(i) + 0x14) != 0 {
            let obj = object(i);
            w8(info(i) + 0x14, 0);
            take_out(c, obj);
        }
    }
}

unsafe fn remove_if_projectile(c: *mut Cpu, obj: u64) -> u32 {
    let Some(i) = (0..COUNT).find(|&i| object(i) == obj) else {
        return 0;
    };
    let slot = got(OBJECTS) + i * 8;
    w8(info(i) + 0x14, 0);
    call(c, WORLD_REMOVE, &[obj]);
    destroy(c, r64(slot));
    w64(slot, 0);
    1
}

unsafe fn remove_owned_by(c: *mut Cpu, owner: u64) {
    for i in 0..COUNT {
        let obj = object(i);
        let e = info(i);
        if obj != 0 && r8(e + 0x14) != 0 && r64(e + 8) == owner {
            w8(e + 0x14, 0);
            take_out(c, obj);
        }
    }
}

// Initialise
change!(G_50723c, G_50723c_orig, None, |a| [(got(OBJECTS), 0x100), (G + INFOS, 0x600)], |c| {
    core::ptr::write_bytes(got(OBJECTS) as *mut u8, 0, 0x100);
    for i in 0..COUNT {
        let e = info(i);
        w32(e, 0xc);
        w64(e + 8, 0);
        w32(e + 0x10, 0);
        w8(e + 0x14, 0);
    }
});
// Shutdown: empty
change!(G_50729c, G_50729c_orig, None, |a| [], |c| {});
// GetProjectileInfo(int)
change!(G_5072a0, G_5072a0_orig, X0, |a| [], |c| {
    c.x[0] = (G + INFOS).wrapping_add((c.w(0) as i32 as i64 * 0x30) as u64);
});
// CreateProjectile(eWeaponType, CEntity *, CMatrix &, CVector &, bool, u32, float, u8, bool, bool, int)
effect!(G_507b5c, |c, a| {
    let sp = a.x[31];
    let slot = create(c, a.w(0), a.x[1], a.x[2], a.x[3], a.w(4), a.w(5), a.s(0), a.w(6), a.w(7), r8(sp) & 1 != 0, r32(sp + 8));
    (*c).x[0] = slot as u64;
});
// RemoveDetonatorProjectiles(int)
effect!(G_507e6c, |c, a| {
    if porttest_faked(0x507e6c, c) == 0 {
        remove_detonators(c, a.w(0))
    }
});
// RemoveProjectile(CProjectileInfo *, CProjectile *)
effect!(G_507f34, |c, a| { remove_projectile(c, a.x[0], a.x[1]) });
// RemoveNotAdd(CEntity *, eWeaponType, CVector)
effect!(G_50802c, |c, a| { remove_not_add(c, a.x[0], a.w(1), a.x[2]) });
// IsProjectileInRange(float x 6, bool)
effect!(G_508600, |c, a| {
    let b = [a.s(0), a.s(1), a.s(2), a.s(3), a.s(4), a.s(5)];
    let found = in_range(c, b, a.w(0) & 1 != 0);
    (*c).x[0] = found as u64;
});
// RemoveAllProjectiles
effect!(G_508734, |c, a| { remove_all(c) });
// RemoveIfThisIsAProjectile(CObject *)
effect!(G_5087ac, |c, a| {
    let removed = remove_if_projectile(c, a.x[0]);
    (*c).x[0] = removed as u64;
});
// RemoveAllProjectilesOwnedBy(CEntity *)
effect!(G_508854, |c, a| { remove_owned_by(c, a.x[0]) });

extern "C" {
    fn porttest_faked(address: u32, c: *mut Cpu) -> i32;
}
