//! CPhoneInfo, the city's pay phones (libGame.so 2.4.379).
//!
//! CPhoneInfo: +0 number of phones, +8 sixty phones of 0x58 bytes: +0x00 position (4 floats), +0x10 six message
//! strings, +0x40 time and state data, +0x48 the phone box object, +0x50 state.

use crate::guest::{fma, sqrt};
use crate::mem::*;

const SIZE: usize = 0x14a8;
const PHONES: u64 = 60;
const PHONE: u64 = 0x58;
const DISABLED: u64 = G + 0x890614;
const SHOWN: u64 = G + 0x890618; // the phone whose message is on screen
const OBJECTS: u64 = 0x7f9ee8; // GOT: the object pool pointer

/// `this + id * 0x58`; a phone's fields are 8 bytes further on.
fn slot(this: u64, id: u32) -> u64 {
    this.wrapping_add((id as i32 as i64 * PHONE as i64) as u64)
}
unsafe fn pool() -> u64 {
    r64(got(OBJECTS))
}
/// The part of a phone that a save holds: +0x00..+0x10 and +0x10..+0x55.
unsafe fn copy_phone(from: u64, to: u64) {
    core::ptr::copy_nonoverlapping(from as *const u8, to as *mut u8, 0x55);
}

// constructor: the same 16 bytes at the start of every phone
change!(G_3d386c, G_3d386c_orig, None, |a| [(a.x[0], SIZE)], |c| {
    let value = core::ptr::read_unaligned((G + 0x235bc0) as *const [u8; 16]);
    for i in 0..PHONES {
        core::ptr::write_unaligned((c.x[0] + 8 + i * PHONE) as *mut [u8; 16], value);
    }
});
// Initialise: collect the phone boxes among the objects (the pool's slot 0 is never looked at)
change!(G_3d39c4, G_3d39c4_orig, None, |a| [(a.x[0], SIZE), (DISABLED, 0x1c)], |c| {
    let this = c.x[0];
    w64(SHOWN, 0);
    w64(G + 0x890628, 0);
    w8(G + 0x890620, 0);
    w64(this, 0);
    w8(DISABLED, 0);
    let pool = pool();
    let size = r32(pool + 0x10);
    if size < 2 {
        return;
    }
    let mut i = size - 1;
    while i != 0 {
        let at = i as i32 as i64 as u64;
        let flags = ri8(r64(pool + 8).wrapping_add(at));
        let object = r64(pool).wrapping_add(at.wrapping_mul(0x90));
        if flags >= 0 && object != 0 && ri16(object + 0x7c) as i32 == r16(r64(got(0x7f9608)) + 0x54) as i32 {
            w32(slot(this, r32(this)) + 0x58, 0);
            for k in 0..4 {
                w32(slot(this, r32(this)) + 8 + 4 * k, r32(object + 0x40 + 4 * k));
            }
            w64(slot(this, r32(this)) + 0x50, object);
            w32(this, r32(this).wrapping_add(1));
        }
        i -= 1;
    }
});
// FindNearestFreePhone: within 60 units; the states come from the global CPhoneInfo, not `this`
change!(G_3d3ac8, G_3d3ac8_orig, W0, |a| [], |c| {
    let (this, point) = (c.x[0], c.x[1]);
    let count = ri32(this);
    let mut best = u32::MAX;
    if count >= 1 {
        let states = got(0x7f9a18) + 0x58;
        let mut nearest = 60.0f32;
        for i in 0..count as u64 {
            if r32(states + i * PHONE) != 0 {
                continue;
            }
            let dy = rf32(this + 0xc + i * PHONE) - rf32(point + 4);
            let dx = rf32(this + 8 + i * PHONE) - rf32(point);
            let distance = sqrt(fma(dx, dx, dy * dy) + 0.0);
            if distance < nearest {
                nearest = distance;
                best = i as u32;
            }
        }
    }
    c.set_w(0, best);
});
// PhoneAtThisPosition
change!(G_3d4224, G_3d4224_orig, W0, |a| [], |c| {
    let (this, point) = (c.x[0], c.x[1]);
    let count = ri32(this).max(0) as u64;
    let found = (0..count).any(|i| rf32(point) == rf32(this + 8 + i * PHONE) && rf32(point + 4) == rf32(this + 0xc + i * PHONE));
    c.set_w(0, found as u32);
});

macro_rules! set {
    ($name:ident, $orig:ident, $state:expr) => {
        // SetPhoneMessage_*(id, six strings): without a first string the message is cleared
        change!($name, $orig, None, |a| [(slot(a.x[0], a.w(1)) + 0x18, 0x44)], |c| {
            let at = slot(c.x[0], c.w(1));
            let mut state = 3;
            if c.x[2] != 0 {
                for k in 0..6 {
                    w64(at + 0x18 + 8 * k as u64, c.x[2 + k]);
                }
                state = $state;
            }
            w32(at + 0x58, state);
        });
    };
}
set!(G_3d43bc, G_3d43bc_orig, 5); // Repeatedly
set!(G_3d43f4, G_3d43f4_orig, 4); // JustOnce

// HasMessageBeenDisplayed
change!(G_3d442c, G_3d442c_orig, W0, |a| [], |c| {
    let shown = r8(DISABLED) & 1 == 0 && r32(slot(c.x[0], c.w(1)) + 0x58).wrapping_sub(6) < 3;
    c.set_w(0, shown as u32);
});
// IsMessageBeingDisplayed
change!(G_3d445c, G_3d445c_orig, W0, |a| [], |c| {
    let shown = r64(SHOWN) == slot(c.x[0], c.w(1)).wrapping_add(8);
    c.set_w(0, shown as u32);
});
// Save: object pointers become pool index + 1
change!(G_3d447c, G_3d447c_orig, None, |a| [(a.x[1], SIZE), (a.x[2], 4)], |c| {
    let (this, out) = (c.x[0], c.x[1]);
    w32(c.x[2], SIZE as u32);
    w32(out, r32(this));
    w32(out + 4, r32(this + 4));
    for i in 0..PHONES {
        let at = 8 + i * PHONE;
        copy_phone(this + at, out + at);
        let object = r64(out + at + 0x48);
        if object != 0 {
            // (object - first) / 0x90: shift, then multiply by the inverse of 9
            let ninths = (object.wrapping_sub(r64(pool())) as i64 >> 4) as u64;
            w64(out + at + 0x48, ninths.wrapping_mul(0x8e38_e38e_38e3_8e39).wrapping_add(1));
        }
    }
});
// Load
change!(G_3d453c, G_3d453c_orig, None, |a| [(a.x[0], SIZE)], |c| {
    let (this, from) = (c.x[0], c.x[1]);
    w32(this, r32(from));
    w32(this + 4, r32(from + 4));
    for i in 0..PHONES {
        let at = 8 + i * PHONE;
        copy_phone(from + at, this + at);
        let saved = r64(this + at + 0x48);
        if saved == 0 {
            continue;
        }
        let index = saved - 1;
        let mut object = 0;
        if index != 0 {
            let pool = pool();
            if ri8(r64(pool + 8).wrapping_add(index)) >= 0 {
                object = index.wrapping_mul(0x90).wrapping_add(r64(pool));
            }
        }
        w64(this + at + 0x48, object);
    }
});

// destructor: empty
change!(G_3d39ac, G_3d39ac_orig, None, |a| [], |c| {});
// Shutdown
change!(G_3d3ac0, G_3d3ac0_orig, None, |a| [(a.x[0], 8)], |c| { w64(c.x[0], 0) });
// GrabPhone(x, y): swap the nearest phone not yet taken into the next taken slot, marked busy
change!(G_3d4288, G_3d4288_orig, W0, |a| [(a.x[0] - PHONE, SIZE + PHONE as usize)], |c| {
    let this = c.x[0];
    let (count, taken) = (ri32(this), ri32(this + 4));
    let mut best = -1i32;
    if taken < count {
        let mut nearest = 100.0f32;
        for j in taken..count {
            let at = slot(this, j as u32) + 8;
            let dy = rf32(at + 4) - c.s(1);
            let dx = rf32(at) - c.s(0);
            let distance = sqrt(fma(dx, dx, dy * dy));
            if distance < nearest {
                nearest = distance;
                best = j;
            }
        }
    }
    let a = slot(this, best as u32).wrapping_add(8);
    let b = slot(this, taken as u32) + 8;
    w32(a + 0x50, 3);
    let mut from_a = [0u8; 0x55];
    let mut from_b = [0u8; 0x55];
    core::ptr::copy_nonoverlapping(a as *const u8, from_a.as_mut_ptr(), 0x55);
    core::ptr::copy_nonoverlapping(b as *const u8, from_b.as_mut_ptr(), 0x55);
    core::ptr::copy_nonoverlapping(from_b.as_ptr(), a as *mut u8, 0x55);
    core::ptr::copy_nonoverlapping(from_a.as_ptr(), b as *mut u8, 0x55);
    let old = r32(this + 4);
    w32(this + 4, old.wrapping_add(1));
    c.set_w(0, old);
});
