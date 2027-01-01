//! CWorld queries and sweeps over the entity pools, rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! Pools (CPool): +0 object array, +8 flag bytes (negative = free slot), +0x10 i32 size. Slot 0 is never visited.
//! CVehicle objects are 0x7b0 bytes; +0x2cd is a u32 (unaligned) of vehicle flags. CWorld sectors: 10000 of 0x58 bytes with
//! five entity lists at +0x00 +0x28 +0x38 +0x18 +0x48; a node is {entity, _, next}, and CEntity +0x78 is the scan code.
//!
//! The sweeps only store constants into pool objects, so they are not shadow-verified at run time; rt/porttest.c runs the
//! original and the port on two copies of random pools and compares them.

use crate::cpu::Cpu;
use crate::mem::*;
use crate::verify::{self, Ret};

const GOT_VEHICLE_POOL: u64 = 0x7f9720; // CPool<CVehicle>** (CPools::ms_pVehiclePool)
const GOT_PLAYERS: u64 = 0x7f9120; // CWorld::Players
const GOT_SECTORS: u64 = 0x7f9838; // CWorld::ms_aSectors
const GOT_SIREN_COUNT: u64 = 0x7fa868; // int
const SIREN_TABLE: u64 = G + 0x872e18; // CVehicle *[]
const STOP_VELOCITY: u64 = G + 0x235bc0; // 16 constant bytes stored into stopped vehicles

const VEHICLE_SIZE: u64 = 0x7b0;

/// Visit the vehicles of a pool in index order `slots`: calls `f` with the object address.
unsafe fn each_vehicle(descending: bool, mut f: impl FnMut(u64)) {
    let pool = r64(got(GOT_VEHICLE_POOL));
    let size = ri32(pool + 0x10);
    if size < 2 {
        return;
    }
    let (objects, flags) = (r64(pool), r64(pool + 8));
    let mut visit = |i: u64| {
        if ri8(flags + i) >= 0 {
            let object = objects.wrapping_add(i * VEHICLE_SIZE);
            if object != 0 {
                f(object);
            }
        }
    };
    if descending {
        let mut i = size as u64 - 1;
        while i >= 1 {
            visit(i);
            i -= 1;
        }
    } else {
        for i in 1..size as u32 as u64 {
            visit(i);
        }
    }
}

unsafe fn set_all_cars_can_be_damaged(on: bool) {
    let bit = if on { 0x40_0000 } else { 0 };
    each_vehicle(false, |v| {
        let at = v + 0x2cd;
        let flags = core::ptr::read_unaligned(at as *const u32);
        core::ptr::write_unaligned(at as *mut u32, flags & 0xffbf_ffff | bit);
    });
}

unsafe fn stop_all_law_enforcers() {
    let velocity = core::ptr::read_unaligned(STOP_VELOCITY as *const [u8; 16]);
    each_vehicle(true, |v| {
        if r8(v + 0x2cd) & 1 != 0 {
            core::ptr::write_unaligned((v + 0x90) as *mut [u8; 16], velocity);
        }
    });
}

unsafe fn clear_scan_codes() {
    let sectors = r64(got(GOT_SECTORS));
    for i in 0..10000u64 {
        let sector = sectors + i * 0x58;
        for list in [0x00, 0x28, 0x38, 0x18, 0x48] {
            let mut node = r64(sector + list);
            while node != 0 {
                w16(r64(node) + 0x78, 0);
                node = r64(node + 0x10);
            }
        }
    }
}

// CWorld::SetAllCarsCanBeDamaged(bool), StopAllLawEnforcersInTheirTracks, ClearScanCodes
#[no_mangle]
pub unsafe extern "C" fn G_37de54(c: *mut Cpu) {
    set_all_cars_can_be_damaged((*c).w(0) & 1 != 0);
}
#[no_mangle]
pub unsafe extern "C" fn G_37e8a8(_c: *mut Cpu) {
    if porttest_faked(0x37e8a8, _c) != 0 {
        return;
    }
    stop_all_law_enforcers();
}
#[no_mangle]
pub unsafe extern "C" fn G_378ef4(_c: *mut Cpu) {
    if porttest_faked(0x378ef4, _c) != 0 {
        return;
    }
    clear_scan_codes();
}

// CWorld::GetClosestSirenVehicle(int): the table entry, or null past the count
extern "C" {
    fn G_378ec8_orig(c: *mut Cpu);
    fn G_37e918_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_378ec8(c: *mut Cpu) {
    verify::port(c, G_378ec8_orig, Ret::X0, |c| unsafe {
        let index = c.w(0) as i32;
        c.x[0] = if ri32(got(GOT_SIREN_COUNT)) <= index { 0 } else { r64(SIREN_TABLE.wrapping_add((index as i64 * 8) as u64)) };
    });
}
// CWorld::FindPlayerSlotWithPedPointer: 0 for the first player's ped, else -1
#[no_mangle]
pub unsafe extern "C" fn G_37e918(c: *mut Cpu) {
    verify::port(c, G_37e918_orig, Ret::W0, |c| unsafe {
        let same = r64(got(GOT_PLAYERS)) == c.x[0];
        c.set_w(0, if same { 0 } else { u32::MAX });
    });
}

extern "C" {
    fn porttest_faked(address: u32, c: *mut Cpu) -> i32;
}
