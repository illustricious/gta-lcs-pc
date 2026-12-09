//! More CPed / CPlayerPed state functions, rewritten from libGame.so 2.4.379 (behaviour unchanged). See ped.rs for the
//! CPed layout; extra fields used here: +0x500 hold-position counter, +0x510 copy of the matrix at +0x10, +0x550 pointer to
//! the matrix of the hold position, +0x570 objective flag, +0x800..+0x818 look data, +0x82c objective timer, +0x89a team,
//! +0x8e0 / +0x8e4 phrase and its time, CPlayerPed +0xc58..+0xc64 targettable object handles, +0xd28..+0xd50 melee list.

use crate::cpu::Cpu;
use crate::guest::{fma, sqrt};
use crate::mem::*;
use crate::verify::{self, Ret};

const GOT_TIME_MS: u64 = 0x7f9208; // CTimer::m_snTimeInMilliseconds
const GOT_PED_STATS: u64 = 0x7fb5d8; // CPedStats **
const GOT_OBJECTS: u64 = 0x7f9a40; // CPool<CObject> **
const SEAT_ENTRY: u64 = G + 0x23c4f0; // u64 per vehicle model: row of the seat offset table
const SEAT_ROWS: u64 = G + 0x23c46c; // 12-byte rows {x, y, z}

unsafe fn now() -> u32 {
    r32(got(GOT_TIME_MS))
}

unsafe fn set_look_flag(p: u64, time: f32, flag: bool, force: bool) {
    if r32(p + 0x818) >= now() && !force {
        return;
    }
    let flags = r64(p + 0x1c0);
    w32f(p + 0x808, time);
    w64(p + 0x800, 0);
    w32(p + 0x818, 0);
    w64(p + 0x1c0, flags & !0x70 | if flag { 0x20 } else { 0 } | 0x10);
    let state = r32(p + 0x3dc);
    if state == 0x32 || state == 0x39 || flags >> 36 & 1 != 0 {
        return;
    }
    let anim = r32(p + 0x370);
    if anim == 0x2d || anim == 0x30 {
        return;
    }
    w32(p + 0x3c8, r32(p + 0x3c8) & !2);
}

/// CPed::ForceStoredObjective(objective): remember the current objective unless it is one of the temporary ones.
unsafe fn force_stored_objective(p: u64, objective: u32) {
    let current = r32(p + 0x270);
    if objective.wrapping_sub(0x11) <= 1 && current <= 0x35 && 0x0022_3980_0306_7d08u64 >> current & 1 != 0 {
        return;
    }
    w32(p + 0x274, current);
}

/// CPed::SetObjective(objective, flag): only objective 0x2f (leave the car) does anything.
unsafe fn set_objective(p: u64, objective: u32, flag: u32) {
    if objective != 0x2f {
        return;
    }
    w8(p + 0x570, flag as u8);
    let entity = r64(p + 0x280);
    if entity != 0 {
        let at = entity + 0x2cd;
        core::ptr::write_unaligned(at as *mut u32, core::ptr::read_unaligned(at as *const u32) & 0xfeff_ffff);
    }
    if r32(p + 0x3dc) & !1 == 0x36 || r64(p + 0x8a8) != 0 {
        return;
    }
    let stored = r32(p + 0x274);
    if stored == 0x2f {
        return;
    }
    let current = r32(p + 0x270);
    w32(p + 0x82c, 0);
    if current <= 0x2f {
        if 1u64 << current & 0x40_2007_0000 != 0 {
            w32(p + 0x274, 0x2f);
            w64(p + 0x1c0, r64(p + 0x1c0) & !0x4000_0000);
            return;
        }
        if current == 0x2f {
            return;
        }
    }
    if stored != current && (current > 0x35 || 0x0022_3980_0300_ff08u64 >> current & 1 == 0) {
        w32(p + 0x274, current);
    }
    w32(p + 0x270, 0x2f);
    w64(p + 0x1c0, r64(p + 0x1c0) & !0x4000_0000);
}

unsafe fn update_hold_position(p: u64) {
    let counter = r8(p + 0x500);
    if counter != 0 {
        w8(p + 0x500, counter - 1);
    }
    core::ptr::copy_nonoverlapping((p + 0x10) as *const u8, (p + 0x510) as *mut u8, 64);
    if r64(p + 0x550) == 0 {
        return;
    }
    for (src, dst) in [(0x510, 0), (0x514, 4), (0x518, 8), (0x520, 0x10), (0x524, 0x14), (0x528, 0x18), (0x530, 0x20), (0x534, 0x24), (0x538, 0x28), (0x540, 0x30), (0x544, 0x34), (0x548, 0x38)] {
        w32(r64(p + 0x550) + dst, r32(p + src));
    }
}

unsafe fn adjust_front_seat(p: u64, pos: u64) {
    let vehicle = r64(p + 0x610);
    if vehicle == 0 || r32(vehicle + 0x3a8) != 5 {
        return;
    }
    let kind = r32(p + 0x650);
    if kind == 5 || kind == 0x14 {
        let model = (r16(vehicle + 0x7c) as u32).wrapping_sub(0xcb);
        if model > 7 || 0xcfu32 >> model & 1 == 0 {
            return;
        }
        let row = SEAT_ROWS.wrapping_add(r64(SEAT_ENTRY + model as u64 * 8).wrapping_mul(12));
        let z = rf32(pos + 8);
        w32f(pos + 4, rf32(row + 4) + rf32(pos + 4));
        w32f(pos + 8, rf32(row + 8) + z);
    } else if kind == 0x15 && r16(p + 0x7c) == 0x1a {
        w32f(pos + 8, rf32(pos + 8) + f32::from_bits(0x3de1_47ae));
        w32f(pos + 4, rf32(pos + 4) + f32::from_bits(0xbe99_999a));
    }
}

/// CPlayerPed::MakeObjectTargettable: the handle goes into the first of four slots that no longer names a live object.
unsafe fn make_object_targettable(p: u64, handle: u32) {
    let pool = r64(got(GOT_OBJECTS));
    let (objects, flags) = (r64(pool), r64(pool + 8));
    for slot in [0xc58u64, 0xc5c, 0xc60, 0xc64] {
        let h = r32(p + slot);
        let live = (h as i32) >= 1 && h >= 0x100 && {
            let index = (h >> 8) as u64;
            r8(flags + index) == h as u8 && objects.wrapping_add(index * 0x270) != 0
        };
        if !live {
            w32(p + slot, handle);
            return;
        }
    }
}

unsafe fn remove_from_melee_list(p: u64, ped: u64) {
    for slot in [0xd28u64, 0xd30, 0xd38, 0xd40, 0xd48, 0xd50] {
        if r64(p + slot) == ped {
            w64(p + slot, 0);
            w32(ped + 0x820, 0);
            return;
        }
    }
}

unsafe fn reached_route_point(p: u64, within: f32) -> bool {
    let (x, y) = (rf32(p + 0x40), rf32(p + 0x44));
    let dy = rf32(p + 0x28c) - y;
    let dx = rf32(p + 0x288) - x;
    let distance = sqrt(fma(dx, dx, dy * dy));
    if distance < within {
        w16(p + 0x5b8, r16(p + 0x5b8).wrapping_add(r16(p + 0x5bc)));
    }
    distance < within
}

// CPed::SetPedStats(ePedStats), HoldPosition, TeamId(ushort), Say(ushort, int)
change_at!(G_41a610, G_41a610_orig, |c: &Cpu| [(c.x[0] + 0x658, 8), (0, 0), (0, 0), (0, 0)], |c| {
    let table = r64(got(GOT_PED_STATS));
    w64(c.x[0] + 0x658, r64(table.wrapping_add((c.w(1) as i32 as i64 * 8) as u64)));
});
change_at!(G_42c1e0, G_42c1e0_orig, |c: &Cpu| [(c.x[0] + 0x500, 1), (0, 0), (0, 0), (0, 0)], |c| w8(c.x[0] + 0x500, 2));
change_at!(G_435538, G_435538_orig, |c: &Cpu| [(c.x[0] + 0x89a, 2), (0, 0), (0, 0), (0, 0)], |c| w16(c.x[0] + 0x89a, c.w(1) as u16));
change_at!(G_435508, G_435508_orig, |c: &Cpu| [(c.x[0] + 0x8e0, 8), (0, 0), (0, 0), (0, 0)], |c| {
    let p = c.x[0];
    if r32(p + 0x8e0) == u32::MAX {
        w32(p + 0x8e0, c.w(1) & 0xffff);
        w32(p + 0x8e4, now().wrapping_add(c.w(2)));
    }
});
// CPed::SetLookFlag(float, bool, bool), ForceStoredObjective(eObjective)
change_at!(
    G_41c3e8,
    G_41c3e8_orig,
    |c: &Cpu| [(c.x[0] + 0x800, 0x20), (c.x[0] + 0x1c0, 8), (c.x[0] + 0x3c8, 4), (0, 0)],
    |c| set_look_flag(c.x[0], c.s(0), c.w(1) & 1 != 0, c.w(2) & 1 != 0)
);
change_at!(G_435f78, G_435f78_orig, |c: &Cpu| [(c.x[0] + 0x274, 4), (0, 0), (0, 0), (0, 0)], |c| force_stored_objective(c.x[0], c.w(1)));
// CPed::SetObjective(eObjective, int)
change_at!(
    G_436fc4,
    G_436fc4_orig,
    |c: &Cpu| {
        let target = r64(c.x[0] + 0x280);
        [(c.x[0] + 0x270, 8), (c.x[0] + 0x1c0, 8), (c.x[0] + 0x570, 1), (if target != 0 { target + 0x2cd } else { 0 }, 4)]
    },
    |c| set_objective(c.x[0], c.w(1), c.w(2))
);
// CPed::UpdateHoldPosition
extern "C" {
    fn G_435730_orig(c: *mut Cpu);
    fn G_43383c_orig(c: *mut Cpu);
    fn G_431dd0_orig(c: *mut Cpu);
    fn G_4617b0_orig(c: *mut Cpu);
    fn G_43aa64_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_435730(c: *mut Cpu) {
    let p = (*c).x[0];
    let matrix = r64(p + 0x550);
    let at_matrix = if matrix != 0 { matrix } else { 0 };
    verify::port_regions(c, G_435730_orig, Ret::None, &[(p + 0x500, 1), (p + 0x510, 64), (at_matrix, 0x3c), (0, 0)], |c| unsafe {
        update_hold_position(c.x[0]);
    });
}
// CPed::AdjustFrontSeatPosition(CVector &)
#[no_mangle]
pub unsafe extern "C" fn G_43383c(c: *mut Cpu) {
    let pos = (*c).x[1];
    verify::port_regions(c, G_43383c_orig, Ret::None, &[(pos + 4, 8), (0, 0), (0, 0), (0, 0)], |c| unsafe {
        adjust_front_seat(c.x[0], c.x[1]);
    });
}
// CPed::FinishDieAnimCB(CAnimBlendAssociation *, void *ped): the ped is in x1
#[no_mangle]
pub unsafe extern "C" fn G_431dd0(c: *mut Cpu) {
    let ped = (*c).x[1];
    verify::port_regions(c, G_431dd0_orig, Ret::None, &[(ped + 0x1c0, 16), (0, 0), (0, 0), (0, 0)], |c| unsafe {
        let ped = c.x[1];
        let flags = r64(ped + 0x1c0);
        if flags >> 28 & 1 != 0 {
            w64(ped + 0x1c0, flags & !0x1000_0000);
        }
    });
}
// CPlayerPed::MakeObjectTargettable(int), RemovePedFromMeleeList(CPed *)
change_at!(G_460ef4, G_460ef4_orig, |c: &Cpu| [(c.x[0] + 0xc58, 16), (0, 0), (0, 0), (0, 0)], |c| make_object_targettable(c.x[0], c.w(1)));
#[no_mangle]
pub unsafe extern "C" fn G_4617b0(c: *mut Cpu) {
    let (p, ped) = ((*c).x[0], (*c).x[1]);
    verify::port_regions(c, G_4617b0_orig, Ret::None, &[(p + 0xd28, 0x30), (ped + 0x820, 4), (0, 0), (0, 0)], |c| unsafe {
        remove_from_melee_list(c.x[0], c.x[1]);
    });
}
// CPed::HaveReachedNextPointOnRoute(float): true when closer than the given distance, and advances the point counter
#[no_mangle]
pub unsafe extern "C" fn G_43aa64(c: *mut Cpu) {
    let p = (*c).x[0];
    verify::port_regions(c, G_43aa64_orig, Ret::W0, &[(p + 0x5b8, 2), (0, 0), (0, 0), (0, 0)], |c| unsafe {
        let near = reached_route_point(c.x[0], c.s(0));
        c.set_w(0, near as u32);
    });
}
