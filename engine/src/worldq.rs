//! Core world queries, rewritten from libGame.so 2.4.379 (behaviour unchanged): pool handles, the world's sector-list
//! scans and a few state queries. They are leaf functions that the whole game calls constantly.
//!
//! CPool: +0 object array, +8 flag bytes (bit 7 = free slot, low 7 bits = reuse counter), +0x10 u32 size. A handle is
//! `index << 8 | flag byte`; the object size is 0x270 (CObject), 0x7b0 (CVehicle) or 0xdc0 (CPed). `Get*Ref` recovers the
//! index from an object address with the multiplicative inverse of the odd part of the object size, exactly like the
//! compiler did.
//!
//! Sector lists are CPtrList: +0 first node; a node is {entity, previous, next at +0x10}. The scans mark entities with
//! the current scan code (entity +0x78, u16, global CWorld::ms_nCurrentScanCode) so each is visited once.
//! CEntity: +0x40 / +0x44 / +0x48 position, +0x58 flags, +0x59 more flags, +0x7c i16 type.

use crate::cpu::Cpu;
use crate::guest::fma;
use crate::mem::*;
use crate::verify::{self, Ret};

const GOT_PED_POOL: u64 = 0x7f9a38;
const GOT_VEHICLE_POOL: u64 = 0x7f9720;
const GOT_OBJECT_POOL: u64 = 0x7f9a40;
const GOT_SCAN_CODE: u64 = 0x7f9e10; // u16 *
const GOT_CURRENT_AREA: u64 = 0x7f9220; // u32 *

unsafe fn pool(slot: u64) -> u64 {
    r64(got(slot))
}

/// The handle of an object, or -1 when its address is outside the pool.
unsafe fn handle_of(slot: u64, object: u64, shift: u32, inverse: u64) -> u32 {
    let p = pool(slot);
    let (objects, size) = (r64(p), r32(p + 0x10));
    let index = ((object.wrapping_sub(objects) as i64 >> shift) as u64).wrapping_mul(inverse) as u32;
    if size <= index {
        return u32::MAX;
    }
    let flag = r8(r64(p + 8) + index as u64) as u32;
    flag | (index & 0xff_ffff) << 8
}

/// The object of a handle, or 0 when the handle is stale or invalid.
unsafe fn object_of(slot: u64, handle: u32, object_size: u64) -> u64 {
    if (handle as i32) < 1 || handle < 0x100 {
        return 0;
    }
    let p = pool(slot);
    let index = (handle >> 8) as u64;
    if r8(r64(p + 8) + index) as u32 != handle & 0xff {
        return 0;
    }
    index.wrapping_mul(object_size).wrapping_add(r64(p))
}

macro_rules! query32 {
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
macro_rules! query_ptr {
    ($name:ident, $orig:ident, |$c:ident| $body:expr) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            verify::port(c, $orig, Ret::X0, |$c| unsafe {
                let value: u64 = $body;
                $c.x[0] = value;
            });
        }
    };
}

// CPools::GetPedRef(CPed *), GetPed(int)
query32!(G_355690, G_355690_orig, |c| handle_of(GOT_PED_POOL, c.x[0], 6, 0x6fb5_86fb_586f_b587));
query_ptr!(G_3556e0, G_3556e0_orig, |c| object_of(GOT_PED_POOL, c.w(0), 0xdc0));
// CPools::GetVehicleRef(CVehicle *), GetVehicle(int)
query32!(G_355734, G_355734_orig, |c| handle_of(GOT_VEHICLE_POOL, c.x[0], 4, 0x2fde_b2fd_eb2f_deb3));
query_ptr!(G_355784, G_355784_orig, |c| object_of(GOT_VEHICLE_POOL, c.w(0), 0x7b0));
// CPools::GetObjectRef(CObject *), GetObject(int)
query32!(G_3557d8, G_3557d8_orig, |c| handle_of(GOT_OBJECT_POOL, c.x[0], 4, 0x6f96_f96f_96f9_6f97));
query_ptr!(G_355828, G_355828_orig, |c| object_of(GOT_OBJECT_POOL, c.w(0), 0x270));

// CGame::CanSeeOutSideFromCurrArea: areas 0, 1, 2 and 4
query32!(G_33c7a0, G_33c7a0_orig, |c| {
    let area = r32(got(GOT_CURRENT_AREA));
    (area < 5 && (0x17u32 >> (area & 31)) & 1 != 0) as u32
});
// CGame::CanSeeWaterFromCurrArea: areas 0, 1 and 2
query32!(G_33c7c4, G_33c7c4_orig, |c| {
    let area = r32(got(GOT_CURRENT_AREA));
    (area & 0xffff_fffd == 0 || area == 1) as u32
});

// CPhysical::RemoveRefsToEntity(CEntity *): drop every occurrence from the list of 8-byte entries at +0x130 (count at +0x12a)
extern "C" {
    fn G_352168_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_352168(c: *mut Cpu) {
    if porttest_faked(0x352168, c) != 0 {
        return;
    }
    let this = (*c).x[0];
    let len = 6 + r8(this + 0x12a) as usize * 8;
    verify::port_regions(c, G_352168_orig, Ret::None, &[(this + 0x12a, len), (0, 0), (0, 0), (0, 0)], |c| unsafe {
        let (this, entity) = (c.x[0], c.x[1]);
        let entry = |i: i32| this + 0x130 + (i as i16 as i64 as u64).wrapping_mul(8);
        let mut count = r8(this + 0x12a) as i32;
        if count == 0 {
            return;
        }
        let mut i = 0i32;
        loop {
            if r64(entry(i)) != entity {
                i += 1;
                if (i as i16 as i32) >= count {
                    return;
                }
                continue;
            }
            let mut j = i as i16 as i32;
            if count - 1 > j {
                loop {
                    w64(entry(j), r64(entry(j) + 8));
                    j = (j + 1) as i16 as i32;
                    count = r8(this + 0x12a) as i32;
                    if !(count - 1 > j) {
                        break;
                    }
                }
            }
            count = (count - 1) & 0xff;
            w8(this + 0x12a, count as u8);
            if !((i as i16 as i32) < count) {
                return;
            }
        }
    });
}

/// Regions a scan writes: the count, the output array and the scan code of every entity in the list.
const MAX_WATCHED: usize = 600;
unsafe fn scan_regions(list: u64, count: u64, out: u64, max: i16) -> ([(u64, usize); MAX_WATCHED], usize) {
    let mut regions = [(0u64, 0usize); MAX_WATCHED];
    let mut n = 0;
    if count != 0 {
        regions[n] = (count, 2);
        n += 1;
    }
    if out != 0 && max > 0 {
        regions[n] = (out, max as usize * 8);
        n += 1;
    }
    let mut node = r64(list);
    while node != 0 && n < MAX_WATCHED {
        regions[n] = (r64(node) + 0x78, 2);
        n += 1;
        node = r64(node + 0x10);
    }
    (regions, n)
}

struct Scan {
    centre: u64,
    radius: f32,
    flat: bool,
    count: u64,
    max: i16,
    out: u64,
    kind: Option<i32>,
}

unsafe fn scan_list(list: u64, s: &Scan) {
    let mut node = r64(list);
    if node == 0 {
        return;
    }
    let radius2 = s.radius * s.radius;
    let scan = r16(got(GOT_SCAN_CODE));
    while node != 0 {
        let entity = r64(node);
        node = r64(node + 0x10);
        if r16(entity + 0x78) == scan {
            continue;
        }
        let kind = ri16(entity + 0x7c) as i32;
        w16(entity + 0x78, scan);
        if let Some(wanted) = s.kind {
            if kind != wanted {
                continue;
            }
        }
        let dx = rf32(s.centre) - rf32(entity + 0x40);
        let dy = rf32(s.centre + 4) - rf32(entity + 0x44);
        let mut d = fma(dx, dx, dy * dy);
        if !s.flat {
            let dz = rf32(s.centre + 8) - rf32(entity + 0x48);
            d = fma(dz, dz, d);
        }
        if !(d < radius2) {
            continue;
        }
        let n = ri16(s.count);
        if n as i32 >= s.max as i32 {
            continue;
        }
        if s.out != 0 {
            w64(s.out + (n as i64 as u64) * 8, entity);
        }
        w16(s.count, (n as u16).wrapping_add(1));
    }
}

// CWorld::FindObjectsInRangeSectorList(CPtrList &, CVector const &, float radius, bool flat, short *count, short max, CEntity **out)
extern "C" {
    fn G_379950_orig(c: *mut Cpu);
    fn G_37a2ec_orig(c: *mut Cpu);
    fn G_377cd4_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_379950(c: *mut Cpu) {
    let x = (*c).x;
    let (regions, n) = scan_regions(x[0], x[3], x[5], x[4] as i16);
    verify::port_regions(c, G_379950_orig, Ret::None, &regions[..n], |c| unsafe {
        let x = c.x;
        scan_list(x[0], &Scan { centre: x[1], radius: c.s(0), flat: x[2] & 1 != 0, count: x[3], max: x[4] as i16, out: x[5], kind: None });
    });
}

// CWorld::FindObjectsOfTypeInRangeSectorList(uint type, CPtrList &, CVector const &, float radius, bool flat, short *count, short max, CEntity **out)
#[no_mangle]
pub unsafe extern "C" fn G_37a2ec(c: *mut Cpu) {
    let x = (*c).x;
    let (regions, n) = scan_regions(x[1], x[4], x[6], x[5] as i16);
    verify::port_regions(c, G_37a2ec_orig, Ret::None, &regions[..n], |c| unsafe {
        let x = c.x;
        scan_list(
            x[1],
            &Scan { centre: x[2], radius: c.s(0), flat: x[3] & 1 != 0, count: x[4], max: x[5] as i16, out: x[6], kind: Some(c.w(0) as i32) },
        );
    });
}

// CWorld::CastShadowSectorList(CPtrList &, float, float, float, float): mark the entities that cast shadows (flag 0x2 at +0x59)
#[no_mangle]
pub unsafe extern "C" fn G_377cd4(c: *mut Cpu) {
    let (regions, n) = scan_regions((*c).x[0], 0, 0, 0);
    verify::port_regions(c, G_377cd4_orig, Ret::None, &regions[..n], |c| unsafe {
        let mut node = r64(c.x[0]);
        if node == 0 {
            return;
        }
        let scan = r16(got(GOT_SCAN_CODE));
        while node != 0 {
            let entity = r64(node);
            node = r64(node + 0x10);
            if r16(entity + 0x78) != scan && r8(entity + 0x59) & 2 != 0 {
                w16(entity + 0x78, scan);
            }
        }
    });
}

extern "C" {
    fn porttest_faked(address: u32, c: *mut Cpu) -> i32;
}
