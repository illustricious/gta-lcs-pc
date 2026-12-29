//! CPed state queries and small state changes, rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! CPed (see physics.rs for the CEntity / CPhysical part): +0x1c0 u64 flags, +0x270 objective, +0x274 stored objective,
//! +0x3dc state, +0x3e0 stored state, +0x3e4 move state, +0x3ec stored move state, +0x3f8..+0x43c follow path,
//! +0x5a0 f32 health, +0x650 ped type (0: player), +0x7cc i8 weapon slot in use, +0x6a8 weapon slots (0x1c each),
//! +0x7d0 lock-on target, +0x818 look timer, +0x82c objective timer.

use crate::cpu::Cpu;
use crate::guest::{call, fma, sqrt};
use crate::mem::*;
use crate::verify::{self, Ret};

const GOT_TIME_MS: u64 = 0x7f9208; // CTimer::m_snTimeInMilliseconds
const GET_WEAPON_INFO: u64 = 0x7c9e00; // PLT: CWeaponInfo::GetWeaponInfo

unsafe fn now() -> u32 {
    r32(got(GOT_TIME_MS))
}

unsafe fn state(p: u64) -> i32 {
    ri32(p + 0x3dc)
}

/// (state - first) is above 8, or its bit is set in `mask`.
unsafe fn outside_or_in(p: u64, first: i32, mask: u32) -> u32 {
    let i = state(p).wrapping_sub(first) as u32;
    ((i > 8) as u32 | mask >> (i & 31)) & 1
}

unsafe fn can_use_torso(p: u64) -> bool {
    if state(p) == 0x32 || state(p) == 0x39 || r64(p + 0x1c0) >> 36 & 1 != 0 {
        return false;
    }
    let anim = r32(p + 0x370);
    anim != 0x30 && anim != 0x2d
}

unsafe fn in_control(p: u64) -> bool {
    state(p) <= 0x26 && r64(p + 0x1c0) & 0x1800 == 0 && !(rf32(p + 0x5a0) <= 0.0)
}

unsafe fn clear_aim(p: u64) {
    let flags = r64(p + 0x1c0);
    if flags & 0x80 != 0 {
        w32(p + 0x818, 0);
        w64(p + 0x1c0, flags & !0x180 | 0x100);
        w32(p + 0x3c8, r32(p + 0x3c8) & !4);
    }
    if r32(p + 0x650) == 0 {
        w32(p + 0xd60, 0);
    }
}

unsafe fn store_state(p: u64) {
    if r32(p + 0x3e0) != 0 {
        return;
    }
    let s = state(p);
    if s > 0x26 || ((s as u32) <= 0x1f && 0x8043_1006u32 >> s & 1 != 0) {
        return;
    }
    let mut moving = ri32(p + 0x3e4);
    if s == 5 {
        w64(p + 0x1c0, r64(p + 0x1c0) | 0x80_0000);
        if moving <= 1 {
            moving = 2;
            w32(p + 0x3e4, 2);
        }
    }
    let stored = ri32(p + 0x3ec);
    w32(p + 0x3e0, s as u32);
    if moving >= stored {
        w32(p + 0x3ec, moving as u32);
    }
}

unsafe fn can_return_to_state(p: u64) -> bool {
    if state(p) > 0x26 {
        return false;
    }
    let i = state(p).wrapping_sub(2) as u32;
    i > 0x1d || 0x1fef_3bfeu32 >> i & 1 != 0
}

pub(crate) unsafe fn weapon_info(c: *mut Cpu, kind: u64) -> u64 {
    call(c, GET_WEAPON_INFO, &[kind]).0
}

unsafe fn start_timer(timer: u64, duration: u32) {
    let now = now();
    if now > r32(timer) {
        w32(timer, now.wrapping_add(duration));
    }
}

unsafe fn store_objective(p: u64) {
    let (stored, current) = (r32(p + 0x274), r32(p + 0x270));
    if stored == current || (current <= 0x35 && 0x0022_3980_0307_ff08u64 >> current & 1 != 0) {
        return;
    }
    w32(p + 0x274, current);
}

fn is_temporary_objective(o: u32) -> bool {
    o == 0x1d || o & !2 == 0x10 || o == 0x11 || o == 0x26
}

unsafe fn can_strike_target(p: u64) -> bool {
    let target = r64(p + 0x7d0);
    if target == 0 {
        return false;
    }
    let (x, y) = (rf32(target + 0x40) - rf32(p + 0x40), rf32(target + 0x44) - rf32(p + 0x44));
    let z = rf32(target + 0x48) - rf32(p + 0x48);
    let distance = sqrt(fma(z, z, fma(x, x, y * y)));
    // in reach and in front
    distance <= f32::from_bits(0x3fcc_cccd) && fma(z, rf32(p + 0x28), fma(x, rf32(p + 0x20), y * rf32(p + 0x24))) >= 0.0
}

/// False while a gang mate near the ped is still getting into the same car.
unsafe fn can_drive_off(p: u64) -> bool {
    if state(p) != 0x32 || r32(p + 0x818) > now() {
        return false;
    }
    let count = r16(p + 0x898) as i32;
    if count == 0 {
        return true;
    }
    let mut i = 0i32;
    loop {
        let other = r64(p.wrapping_add((i as i16 as i64 * 8) as u64) + 0x848);
        if r32(other + 0x650) == r32(p + 0x650) && r32(other + 0x270) == 0x11 && r64(other + 0x280) == r64(p + 0x280) {
            w32(p + 0x818, now().wrapping_add(1000));
            return false;
        }
        i += 1;
        if count <= i as i16 as i32 {
            return true;
        }
    }
}

// CPed::CanUseTorsoWhenLooking, IsPedInControl, IsPlayer
query!(G_41a628, G_41a628_orig, |c| can_use_torso(c.x[0]) as u32);
query!(G_41b178, G_41b178_orig, |c| in_control(c.x[0]) as u32);
query!(G_41b1ac, G_41b1ac_orig, |c| (r32(c.x[0] + 0x650) == 0) as u32);
// CanPedReturnToState, CanSetPedState, IsGangMember
query!(G_41b3f0, G_41b3f0_orig, |c| can_return_to_state(c.x[0]) as u32);
query!(G_41b6a4, G_41b6a4_orig, |c| outside_or_in(c.x[0], 0x36, 0xc8));
query!(G_41c24c, G_41c24c_orig, |c| (r32(c.x[0] + 0x650).wrapping_sub(7) < 9) as u32);
// CanWeRunAndFireWithWeapon, GetWeaponSlot
query!(G_41cecc, G_41cecc_orig, |c| {
    let p = c.x[0];
    let slot = ri8(p + 0x7cc) as i64;
    let kind = r32(p.wrapping_add((slot * 0x1c) as u64) + 0x6a8);
    (r8(weapon_info(c, kind as u64) + 0x64) >> 7) as u32
});
query!(G_425314, G_425314_orig, |c| {
    let kind = c.w(1) as u64;
    r32(weapon_info(c, kind) + 0x60)
});
// IsPedShootable, CanStrafeOrMouseControl, UseGroundColModel, CanBeArrested
query!(G_41de58, G_41de58_orig, |c| (state(c.x[0]) < 0x2f) as u32);
query!(G_41e4e8, G_41e4e8_orig, |c| {
    let s = state(c.x[0]) as u32;
    (s < 0x2a && 0x0200_0043_0303u64 >> s & 1 != 0) as u32
});
query!(G_42b25c, G_42b25c_orig, |c| {
    let i = state(c.x[0]).wrapping_sub(0x2a) as u32;
    (i < 0xe && 0x3009u32 >> i & 1 != 0) as u32
});
query!(G_42b27c, G_42b27c_orig, |c| outside_or_in(c.x[0], 0x36, 0xac));
// CanBeDeleted, CanBeDeletedEvenInVehicle, HasAttractor
query!(G_42cbe0, G_42cbe0_orig, |c| (r8(c.x[0] + 0x618) == 0 && r8(c.x[0] + 0x1d8) != 2) as u32);
query!(G_42cc00, G_42cc00_orig, |c| (r8(c.x[0] + 0x1d8) != 2) as u32);
query!(G_434ab0, G_434ab0_orig, |c| (r64(c.x[0] + 0x630) != 0) as u32);
// IsTemporaryObjective (static: the argument is in w1), CanBeDamagedByThisGangMember, CanStrikeLockonTarget
query!(G_435fbc, G_435fbc_orig, |c| is_temporary_objective(c.w(1)) as u32);
query!(G_448b80, G_448b80_orig, |c| {
    let bit = r32(c.x[1] + 0x650).wrapping_sub(7) & 31;
    (r16(c.x[0] + 0x1ce) as u32) >> bit & 1
});
query!(G_457248, G_457248_orig, |c| can_strike_target(c.x[0]) as u32);

/// A function that only writes the listed ranges of the CPed in x0.
macro_rules! change {
    ($name:ident, $orig:ident, [$(($at:expr, $len:expr)),+], |$c:ident| $body:expr) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            let p = (*c).x[0];
            verify::port_regions(c, $orig, Ret::None, &[$((p + $at, $len)),+], |$c| unsafe { $body });
        }
    };
}

// ClearAimFlag, SetStoredState
change!(G_41b1bc, G_41b1bc_orig, [(0x1c0, 16), (0x3c8, 4), (0x818, 4), (0xd60, 4)], |c| clear_aim(c.x[0]));
change!(G_41b370, G_41b370_orig, [(0x1c0, 8), (0x3e0, 16)], |c| store_state(c.x[0]));
// SetLookTimer, ClearFollowPath, RestoreHeadingRate
change!(G_422058, G_422058_orig, [(0x818, 4)], |c| start_timer(c.x[0] + 0x818, c.w(1)));
#[no_mangle]
pub unsafe extern "C" fn G_42a020(c: *mut Cpu) {
    extern "C" {
        fn porttest_faked(address: u32, c: *mut Cpu) -> i32;
    }
    if porttest_faked(0x42a020, c) == 0 {
        core::ptr::write_bytes(((*c).x[0] + 0x3f8) as *mut u8, 0, 0x44);
    }
}
change!(G_433dd0, G_433dd0_orig, [(0x5d0, 4)], |c| w32(c.x[0] + 0x5d0, r32(r64(c.x[0] + 0x658) + 0x20)));
// SetObjectiveTimer, SetStoredObjective
change!(G_435f04, G_435f04_orig, [(0x82c, 4)], |c| if c.x[1] == 0 {
    w32(c.x[0] + 0x82c, 0)
} else {
    start_timer(c.x[0] + 0x82c, c.w(1))
});
change!(G_435f34, G_435f34_orig, [(0x274, 4)], |c| store_objective(c.x[0]));
// CanPedDriveOff also restarts the look timer
extern "C" {
    fn G_434700_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_434700(c: *mut Cpu) {
    let p = (*c).x[0];
    verify::port_regions(c, G_434700_orig, Ret::W0, &[(p + 0x818, 4)], |c| unsafe {
        let ready = can_drive_off(c.x[0]);
        c.set_w(0, ready as u32);
    });
}
