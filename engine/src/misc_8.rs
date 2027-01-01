//! Pool allocation of a few classes, message clearing, the stuck and upside-down car checks and parts of
//! CVisibilityComponents (libGame.so 2.4.379). None of them calls anything.

use crate::cpu::Cpu;
use crate::guest::{fma, sqrt};
use crate::mem::*;

macro_rules! single {
    ($name:ident, |$c:ident| $body:block) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name($c: *mut Cpu) {
            $body
        }
    };
}

// A pool: entries (0), a flag byte per slot (8), size (0x10) and the slot last handed out (0x14).
// Flag bit 7 marks a free slot, the low bits count how often it was used.

/// operator new: the next free slot after the last one, cleared; 0 when the pool is full.
unsafe fn pool_new(slot: u64, size: u64) -> u64 {
    let pool = r64(got(slot));
    let flags = r64(pool + 8);
    let end = ri32(pool + 0x10);
    let mut i = ri32(pool + 0x14);
    let mut wrapped = false;
    loop {
        i = i.wrapping_add(1);
        w32(pool + 0x14, i as u32);
        if i == end {
            if wrapped {
                return 0;
            }
            wrapped = true;
            i = 0;
            w32(pool + 0x14, 0);
        }
        let at = flags.wrapping_add(i as i64 as u64);
        let flag = r8(at);
        if flag & 0x80 != 0 {
            w8(at, flag & 0x7f);
            break;
        }
    }
    let used = ri32(pool + 0x14) as i64;
    let at = r64(pool + 8).wrapping_add(used as u64);
    let flag = r8(at);
    w8(at, flag & 0x80 | (flag.wrapping_add(1) & 0x7f));
    let object = r64(pool).wrapping_add((used as u64).wrapping_mul(size));
    for o in (0..size).step_by(8) {
        w64(object + o, 0);
    }
    object
}

/// operator delete. The size is divided out as the original does it: a shift and the inverse of the odd part.
unsafe fn pool_delete(slot: u64, object: u64, shift: u32, inverse: u64) {
    let pool = r64(got(slot));
    let offset = object.wrapping_sub(r64(pool)) as i64 >> shift;
    let i = (offset as u64).wrapping_mul(inverse) as i32;
    let at = r64(pool + 8).wrapping_add(i as i64 as u64);
    w8(at, r8(at) | 0x80);
    if ri32(pool + 0x14) > i {
        w32(pool + 0x14, i as u32);
    }
}

const INVERSE_3: u64 = 0xaaaa_aaaa_aaaa_aaab;
const INVERSE_5: u64 = 0xcccc_cccc_cccc_cccd;
const INVERSE_9: u64 = 0x8e38_e38e_38e3_8e39;

macro_rules! pooled {
    ($new:ident, $delete:ident, $slot:expr, $size:expr, $shift:expr, $inverse:expr) => {
        single!($new, |c| {
            (*c).x[0] = pool_new($slot, $size);
        });
        single!($delete, |c| {
            pool_delete($slot, (*c).x[0], $shift, $inverse);
        });
    };
}
pooled!(G_357104, G_35719c, 0x7f9ee0, 0x18, 3, INVERSE_3); // CPtrNode
pooled!(G_333130, G_3331cc, 0x7f9960, 0x28, 3, INVERSE_5); // CEntryInfoNode
pooled!(G_3a5f18, G_3a5ec8, 0x7f9ee8, 0x90, 4, INVERSE_9); // CBuilding
pooled!(G_3a6364, G_3a6314, 0x7f9ef0, 0x90, 4, INVERSE_9); // CTreadable
pooled!(G_32f7b8, G_32f768, 0x7f9830, 0x90, 4, INVERSE_9); // CDummy

// CMessages: the big messages are 32 records of 0x40 bytes, the brief ones 8; each holds two pointers.
unsafe fn clear(slot: u64, records: u64) {
    let table = got(slot);
    for i in 0..records {
        w64(table + i * 0x40, 0);
        w64(table + i * 0x40 + 0x30, 0);
    }
}
// CMessages::ClearMessages
single!(G_4bf984, |_c| {
    clear(0x7fb3d0, 32);
    clear(0x7fb3d8, 8);
});
// CMessages::ClearBigMessagesOnly
single!(G_4bfb24, |_c| {
    clear(0x7fb3d0, 32);
});
// CMessages::HandleButtonIcons(wchar const *, wchar *): copies the text, turning "~X~" into an icon glyph
single!(G_4c009c, |c| {
    let (mut from, mut to) = ((*c).x[0], (*c).x[1]);
    if from == 0 {
        return;
    }
    let mut ch = r16(from);
    if ch == 0 {
        return;
    }
    // A terminator met while copying is written; one met right after a "~X~" is not.
    loop {
        if ch == b'~' as u16 {
            let key = (r16(from + 2) as u32).wrapping_sub(0x4c);
            if key <= 0xc && 0x11cdu32 >> key & 1 != 0 {
                w16(to, r16(G + 0x23d828 + key as u64 * 2));
                to += 2;
            }
            from += 6;
            ch = r16(from);
            if ch == 0 {
                return;
            }
        } else {
            w16(to, ch);
            if r16(from) == 0 {
                return;
            }
            from += 2;
            ch = r16(from);
            to += 2;
        }
    }
});

/// The vehicle a script handle names (slot << 8 | flag byte), or 0.
unsafe fn vehicle(handle: u32) -> u64 {
    if handle < 0x100 {
        return 0;
    }
    let pool = r64(got(0x7f9720));
    let i = (handle >> 8) as u64;
    if r8(r64(pool + 8) + i) != handle as u8 {
        return 0;
    }
    r64(pool).wrapping_add(i * 0x7b0)
}
unsafe fn length(x: f32, y: f32, z: f32) -> f32 {
    sqrt(fma(z, z, fma(x, x, y * y)))
}

// CStuckCarCheck::HasCarBeenStuckForAWhile(int)
single!(G_3ddacc, |c| {
    let (this, id) = ((*c).x[0], (*c).w(1));
    let found = (0..16u64).map(|i| this + i * 0x24).find(|&e| r32(e) == id);
    (*c).x[0] = found.map_or(0, |e| (r8(e + 0x20) != 0) as u64);
});
// CStuckCarCheck::Process
single!(G_3dd7d0, |c| {
    let this = (*c).x[0];
    let now = r32(got(0x7f9208));
    for e in (0..16u64).map(|i| this + i * 0x24) {
        let handle = r32(e);
        if (handle as i32) < 0 || now <= r32(e + 0x1c).wrapping_add(r32(e + 0x14)) {
            continue;
        }
        let v = vehicle(handle);
        if v == 0 {
            w32(e + 0x14, u32::MAX);
            w32(e, u32::MAX);
            w64(e + 4, r64(G + 0x234f50));
            w64(e + 0xc, r64(G + 0x234f58));
            w64(e + 0x18, 0);
            w8(e + 0x20, 0);
            continue;
        }
        let dy = rf32(v + 0x44) - rf32(e + 8);
        let dx = rf32(v + 0x40) - rf32(e + 4);
        let dz = rf32(v + 0x48) - rf32(e + 0xc);
        w8(e + 0x20, (length(dx, dy, dz) < rf32(e + 0x18)) as u8);
        for o in [0, 4, 8] {
            w32(e + 4 + o, r32(v + 0x40 + o));
        }
        let last = r32(v + 0x4c);
        w32(e + 0x14, now);
        w32(e + 0x10, last);
    }
});
// CUpsideDownCarCheck::UpdateTimers: counts while a car lies on its roof, nearly still and not turning
single!(G_3dd47c, |c| {
    let this = (*c).x[0];
    let step = (rf32(got(0x7f91e8)) / 50.0 * 1000.0) as u32;
    for e in (0..6u64).map(|i| this + i * 8) {
        let handle = r32(e);
        if (handle as i32) < 0 {
            continue;
        }
        let v = vehicle(handle);
        if v == 0 {
            w64(e, 0xffff_ffff);
            continue;
        }
        let still = |at: u64| length(rf32(v + at), rf32(v + at + 4), rf32(v + at + 8));
        let upside_down = rf32(v + 0x38) <= f32::from_bits(0xbf78_51ec);
        let counting =
            upside_down && still(0x90) < f32::from_bits(0x3c23_d70a) && still(0xa0) < f32::from_bits(0x3ca3_d70a);
        w32(e + 4, if counting { r32(e + 4).wrapping_add(step) } else { 0 });
    }
});

// CVisibilityComponents::SetObjectDistanceAlpha(RslObject *, int): an object of type 2 is a list of children
single!(G_4bdd18, |c| {
    let (object, alpha) = ((*c).x[0], (*c).w(1));
    if object == 0 {
        return;
    }
    if r8(object) != 2 {
        w32(object + 0xe0, alpha);
        return;
    }
    let head = object + 0x10;
    let mut link = r64(head);
    while link != head {
        w32(link + 0xa8, alpha);
        link = r64(link);
    }
});
// CVisibilityComponents::GetObjectDistanceAlpha(RslObject *)
single!(G_4bd84c, |c| {
    let object = (*c).x[0];
    let mut alpha = 0xff;
    if object != 0 {
        if r8(object) != 2 {
            alpha = r32(object + 0xe0);
        } else if r64(object + 0x10) != object + 0x10 {
            alpha = r32(r64(object + 0x10) + 0xa8);
        }
    }
    (*c).set_w(0, alpha);
});
// CVisibilityComponents::GetDotProductWithCameraVector(RslMatrix *, RslMatrix *, unsigned flags)
single!(G_4bd764, |c| {
    let (matrix, other, flags) = ((*c).x[0], (*c).x[1], (*c).w(2));
    let camera = r64(got(0x7fca28));
    let dx = rf32(matrix + 0x30) - rf32(camera);
    let dy = rf32(matrix + 0x34) - rf32(camera + 4);
    let dz = rf32(matrix + 0x38) - rf32(camera + 8);
    let axis = if flags & 0x30 != 0 {
        Some(other + 0x10)
    } else if flags & 0xc != 0 {
        Some(other)
    } else {
        None
    };
    let mut dot = match axis {
        Some(a) => fma(dz, rf32(a + 8), fma(dx, rf32(a), dy * rf32(a + 4))),
        None => 0.0,
    };
    if flags & 0x24 != 0 {
        dot = -dot;
    }
    if flags & 0x600 != 0 {
        let side = fma(dx, rf32(other + 0x10), dy * rf32(other + 0x14));
        let height = rf32(other + 0x18);
        let second = if flags & 0x200 != 0 { fma(-dz, height, -side) } else { fma(dz, height, side) };
        dot += if second < 0.0 && dot < 0.0 { second } else { -0.0 };
        dot += if second > 0.0 && dot > 0.0 { second } else { -0.0 };
    }
    (*c).set_s(0, dot);
});
// CVisibilityComponents::InsertEntityIntoSortedList(CEntity *, float): false when no free link is left.
// A link holds the entity (0), its distance (8), the previous (0x10) and the next link (0x18).
single!(G_4bdde8, |c| {
    let (entity, distance) = ((*c).x[0], (*c).s(0));
    let list = got(0x7fa2c0);
    let tail = list + 0x20;
    let mut at = r64(list + 0x18);
    while at != tail && !(rf32(at + 8) >= distance) {
        at = r64(at + 0x18);
    }
    let link = r64(list + 0x58);
    if link == list + 0x60 {
        (*c).x[0] = 0;
        return;
    }
    let (previous, next) = (r64(link + 0x10), r64(link + 0x18));
    w64(link, entity);
    wf32(link + 8, distance);
    w64(next + 0x10, previous);
    let (previous, next) = (r64(link + 0x10), r64(link + 0x18));
    w64(previous + 0x18, next);
    let before = r64(at + 0x10);
    let after = r64(before + 0x18);
    w64(link + 0x18, after);
    let after = r64(before + 0x18);
    w64(after + 0x10, link);
    w64(link + 0x10, before);
    w64(before + 0x18, link);
    (*c).x[0] = (link != 0) as u64;
});
