//! CPlayerPed and CWeapon queries and small state changes, rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! CPlayerPed extends CPed (see ped.rs): +0x658 ped stats, +0x610 uber pickup target, +0x7d0 lock-on target, +0xc2c
//! sprint energy, +0xc30 its maximum, +0xc34 sprint exhaustion, +0xc68 adrenaline timer, +0xc6f adrenaline flag,
//! +0xd98 pickup timer, +0xda0 pickup flags, +0xda1 targeting flag, +0xda8 free-aim target.
//! CWeapon: +0 type, +8 ammo in clip, +0xc total ammo.

use crate::cpu::Cpu;
use crate::guest::{fcvtzu, fma};
use crate::mem::*;
use crate::ped::weapon_info;
use crate::verify::{self, Ret};

const GOT_TIME_STEP: u64 = 0x7f91e8; // CTimer::ms_fTimeStep
const GOT_PLAYER_FOCUS: u64 = 0x7f9118; // CWorld::PlayerInFocus (u8)
const GOT_PLAYERS: u64 = 0x7f9120; // CWorld::Players, 0x1a0 bytes each
const GOT_TIME_SCALE: u64 = 0x7f9b50; // CTimer::ms_fTimeScale

unsafe fn time_step() -> f32 {
    rf32(got(GOT_TIME_STEP))
}

unsafe fn restore_sprint(p: u64, amount: f32) {
    let energy = rf32(p + 0xc2c);
    if energy < rf32(p + 0xc30) {
        w32f(p + 0xc2c, energy + time_step() * amount * 0.5);
    }
}

unsafe fn use_sprint(p: u64) {
    let energy = rf32(p + 0xc2c);
    if energy > -150.0 {
        let player = got(GOT_PLAYERS) + r8(got(GOT_PLAYER_FOCUS)) as u64 * 0x1a0;
        if r8(player + 0x18c) == 0 && r8(p + 0xc6f) == 0 {
            let step = time_step();
            let tired = fma(step, 0.5, rf32(p + 0xc34));
            w32f(p + 0xc2c, fma(-step, 0.5, energy));
            w32f(p + 0xc34, tired);
        }
    }
    if rf32(p + 0xc34) >= 500.0 {
        let max = rf32(p + 0xc30);
        w32(p + 0xc34, 0);
        if max < 2000.0 {
            w32f(p + 0xc30, max + 10.0);
        }
    }
}

unsafe fn is_aiming_priority(me: u64, p: u64) -> bool {
    if r32(p + 0x1c8) >> 21 & 1 == 0 || r64(p + 0x7d0) == me {
        return true;
    }
    if r32(p + 0x270) & !1 == 8 && r64(p + 0x278) == me {
        return true;
    }
    r32(p + 0x3dc) == 0x27
}

unsafe fn annoy(p: u64, loud: bool) {
    let stats = r64(p + 0x658);
    let level = ri8(stats + 0x25);
    let raw = level as u8;
    if level <= 0x33 {
        w8(stats + 0x25, raw.wrapping_add(1));
    } else if loud {
        w8(stats + 0x25, if raw <= 0x36 { raw.wrapping_add(1) } else { 0x2e });
    }
}

unsafe fn is_type_2handed(kind: u32) -> bool {
    let i = kind.wrapping_sub(0x13);
    i < 0x11 && 0x1_7787u32 >> (i & 31) & 1 != 0
}

macro_rules! change_at {
    ($name:ident, $orig:ident, $regions:expr, |$c:ident| $body:expr) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            let regions: [(u64, usize); 4] = ($regions)(&*c);
            verify::port_regions(c, $orig, Ret::None, &regions, |$c| unsafe { $body });
        }
    };
}

// CPlayerPed::IsTargetFreeAimTarget, MovementDisabledBecauseOfTargeting, IsThisPedAnAimingPriority
query!(G_46086c, G_46086c_orig, |c| {
    let p = c.x[0];
    (r64(p + 0x7d0) != 0 && r64(p + 0xda8) != 0 && r64(p + 0x7d0) == r64(p + 0xda8)) as u32
});
query!(G_45f83c, G_45f83c_orig, |c| {
    let p = c.x[0];
    let kind = r32(p.wrapping_add((ri8(p + 0x7cc) as i64 * 0x1c) as u64) + 0x6a8);
    if r8(weapon_info(c, kind as u64) + 0x64) >> 7 == 0 && r64(p + 0x7d0) != 0 {
        1
    } else {
        (r8(p + 0xda1) != 0) as u32
    }
});
query!(G_460ca8, G_460ca8_orig, |c| is_aiming_priority(c.x[0], c.x[1]) as u32);

// CPlayerPed::GetPlayerInfoForThisPlayerPed (returns CWorld::Players when this is the first player's ped)
extern "C" {
    fn G_461258_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_461258(c: *mut Cpu) {
    verify::port(c, G_461258_orig, Ret::X0, |c| unsafe {
        let players = got(GOT_PLAYERS);
        c.x[0] = if r64(players) == c.x[0] { players } else { 0 };
    });
}

// CPlayerPed::RestoreSprintEnergy(float), UseSprintEnergy
change_at!(G_45cc28, G_45cc28_orig, |c: &Cpu| [(c.x[0] + 0xc2c, 4), (0, 0), (0, 0), (0, 0)], |c| restore_sprint(c.x[0], c.s(0)));
change_at!(G_45f640, G_45f640_orig, |c: &Cpu| [(c.x[0] + 0xc2c, 16), (0, 0), (0, 0), (0, 0)], |c| use_sprint(c.x[0]));
// CPlayerPed::AnnoyPlayerPed(bool), ClearAdrenaline
change_at!(G_46128c, G_46128c_orig, |c: &Cpu| [(r64(c.x[0] + 0x658) + 0x25, 1), (0, 0), (0, 0), (0, 0)], |c| annoy(c.x[0], c.w(1) & 1 != 0));
change_at!(
    G_4612c4,
    G_4612c4_orig,
    |c: &Cpu| [(c.x[0] + 0xc68, 4), (got(GOT_TIME_SCALE), 4), (0, 0), (0, 0)],
    |c| {
        let p = c.x[0];
        if r8(p + 0xc6f) != 0 && r32(p + 0xc68) != 0 {
            w32(p + 0xc68, 0);
            w32f(got(GOT_TIME_SCALE), 1.0);
        }
    }
);
// CPlayerPed::UpdatePickupTimer, RemoveUberPickup
change_at!(G_461964, G_461964_orig, |c: &Cpu| [(c.x[0] + 0xd98, 4), (0, 0), (0, 0), (0, 0)], |c| {
    let p = c.x[0];
    let elapsed = fcvtzu(time_step() / 50.0 * 1000.0);
    w32(p + 0xd98, r32(p + 0xd98).wrapping_sub(elapsed));
});
change_at!(
    G_461910,
    G_461910_orig,
    |c: &Cpu| {
        let p = c.x[0];
        let target = r64(p + 0x610);
        let (a, b) = if target != 0 { (target + 0x5d4, target + 0x6e0) } else { (0, 0) };
        [(p + 0xd98, 4), (p + 0xda0, 1), (a, 4), (b, 4)]
    },
    |c| {
        let p = c.x[0];
        let flags = r8(p + 0xda0);
        let target = r64(p + 0x610);
        if flags >> 4 & 1 != 0 && target != 0 {
            w32f(if r32(target + 0x3a8) != 0 { target + 0x5d4 } else { target + 0x6e0 }, 1.0);
        }
        w8(p + 0xda0, 0);
        w32(p + 0xd98, 0);
        if flags >> 5 & 1 != 0 {
            w8(p + 0xda0, 0x20);
        }
    }
);

// CWeapon::IsTypeMelee, IsType2Handed, HasWeaponAmmoToBeUsed
query!(G_513610, G_513610_orig, |c| (r32(weapon_info(c, r32(c.x[0]) as u64)) == 0) as u32);
query!(G_513634, G_513634_orig, |c| is_type_2handed(r32(c.x[0])) as u32);
query!(G_514468, G_514468_orig, |c| (r32(c.x[0]) < 0xc || r32(c.x[0] + 0xc) != 0) as u32);
// CWeapon::Reload: the clip takes at most what the weapon holds
change_at!(G_508f60, G_508f60_orig, |c: &Cpu| [(c.x[0] + 8, 4), (0, 0), (0, 0), (0, 0)], |c| {
    let w = c.x[0];
    let ammo = ri32(w + 0xc);
    if ammo != 0 {
        let clip = ri32(weapon_info(c, r32(w) as u64) + 0x10);
        w32(w + 8, if ammo < clip { ammo } else { clip } as u32);
    }
});
