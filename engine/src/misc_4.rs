//! Larger functions that call nothing: the HUD's and the message queue's clearing, help messages, ropes, garages,
//! stored cars, stuck cars and reference pruning (libGame.so 2.4.379).

use crate::cpu::Cpu;
use crate::guest::{fmax, fmin};
use crate::mem::*;

macro_rules! single {
    ($name:ident, |$c:ident| $body:block) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name($c: *mut Cpu) {
            $body
        }
    };
}

// globals, as GOT slots
const TIME_MS: u64 = 0x7f9208;
const ROPES: u64 = 0x7fa310;
const VEHICLE_POOL: u64 = 0x7f9720;
const IDENTITY: u64 = 0x235bc0;

unsafe fn global(slot: u64) -> u64 {
    r64(G + slot)
}
unsafe fn zero(at: u64, bytes: u64) {
    for i in 0..bytes / 8 {
        w64(at + i * 8, 0);
    }
}
unsafe fn copy(to: u64, from: u64, bytes: u64) {
    for i in 0..bytes / 8 {
        w64(to + i * 8, r64(from + i * 8));
    }
}
/// Characters before the terminator, counted as the original does in 16 bits.
unsafe fn wide_length(s: u64) -> u16 {
    let mut n = 0u64;
    while r16(s + n * 2) != 0 {
        n += 1;
    }
    n as u16
}
/// Copies a wide string into a buffer of 256 characters; without a source the buffer is emptied.
unsafe fn wide_copy(to: u64, from: u64) {
    let mut n = 255;
    if from == 0 {
        for i in 0..255 {
            w16(to + i * 2, 0);
        }
    } else {
        n = 0;
        while n < 255 {
            let ch = r16(from + n * 2);
            if ch == 0 {
                break;
            }
            w16(to + n * 2, ch);
            n += 1;
        }
    }
    w16(to + n * 2, 0);
}

// CHud::ClearBigMessagesExcept(short, short)
single!(G_484244, |c| {
    let (a, b) = ((*c).x[0] as u16, (*c).x[1] as u16);
    let messages = global(0x7f91f0);
    for style in 0..8u16 {
        if a != style && b != style {
            zero(messages + style as u64 * 0x200, 0x200);
        }
    }
});
// CHud::ClearSmallMessages
single!(G_4846a0, |_c| {
    for slot in [0x7fbd30, 0x7fa7f0, 0x7fbd60, 0x7fbd68, 0x7fbd48, 0x7fbd98, 0x7fbda0, 0x7fbda8] {
        w32(global(slot), 0);
    }
    for slot in [0x7f9638, 0x7f9648, 0x7fbd38, 0x7fbd90, 0x7fbd88] {
        w64(global(slot), 0);
    }
    for slot in [0x7fbd40, 0x7fbd50, 0x7fbd58, 0x7fbdb0] {
        zero(global(slot), 0x200);
    }
    w8(global(0x7fbd70), 0);
    w8(global(0x7fbd78), 0);
    w32(global(0x7fbd80), 0x3f800000);
});
// CMessages::ClearThisBigPrint(unsigned short *): eight styles of four queued messages, 0x40 bytes each
single!(G_4c12c8, |c| {
    let text = (*c).x[0];
    let time = r32(global(TIME_MS));
    let queues = global(0x7fb3d0);
    let same = |mut p: u64, mut q: u64| {
        if r16(p) != r16(q) {
            return false;
        }
        loop {
            p += 2;
            q += 2;
            let (a, b) = (r16(p), r16(q));
            if a != b {
                return false;
            }
            if a == 0 {
                return true;
            }
        }
    };
    'again: loop {
        for style in 0..8u64 {
            let queue = queues + style * 0x100;
            for slot in 0..4u64 {
                let message = r64(queue + slot * 0x40);
                if message == 0 {
                    break 'again;
                }
                if !same(message, text) {
                    continue;
                }
                w64(queue + slot * 0x40, 0);
                let mut i = slot;
                while i < 3 && r64(queue + (i + 1) * 0x40) != 0 {
                    copy(queue + i * 0x40, queue + (i + 1) * 0x40, 0x40);
                    i += 1;
                }
                w64(queue + i * 0x40, 0);
                if slot == 0 {
                    w32(queue + 0x10, time);
                }
                continue 'again;
            }
        }
        break;
    }
});
// CMessages::AddHelpMessage(unsigned short *): 32 buffers, newest first; a text already queued is not added again
single!(G_4c0de4, |c| {
    let text = (*c).x[0];
    let table = global(0x7fca78);
    let buffer = |i: u64| r64(table + i * 0x40);
    let (first, length) = (r16(text), wide_length(text));
    for i in 0..32 {
        let other = buffer(i);
        if wide_length(other) != length {
            continue;
        }
        if first == 0 || length == 0 {
            return;
        }
        if first != r16(other) {
            continue;
        }
        let mut n = 1u64;
        loop {
            let ch = r16(text + n * 2);
            if ch == 0 || n >= length as u64 {
                return;
            }
            if ch != r16(other + n * 2) {
                break;
            }
            n += 1;
        }
    }
    let queued = (0..32).find(|&i| r16(buffer(i)) == 0).unwrap_or(32) as u32 + 1;
    w16(buffer(31), 0);
    for i in (0..31).rev() {
        wide_copy(buffer(i + 1), buffer(i));
    }
    wide_copy(buffer(0), text);
    w32(global(0x7fca88), queued);
    w32(global(0x7fca90), 0);
});
// CGarage::MarkThisCarAsCollectedForCraig(int): true when all sixteen are collected
single!(G_3c632c, |c| {
    let (this, model) = ((*c).x[0], (*c).x[1] as u32);
    let kind = r8(this + 0xc8) as u32;
    let mut all = false;
    if kind > 0x16 || (1u32 << kind) & 0x400600 == 0 {
        let wanted = global(0x7fb0c0);
        if let Some(i) = (0..16u32).find(|&i| r32(wanted + i as u64 * 4) == model) {
            let collected = global(0x7fb0a0);
            let mask = r32(collected) | 1 << i;
            w32(collected, mask);
            all = mask & 0xffff == 0xffff;
        }
    }
    (*c).x[0] = all as u64;
});
// CReferences::PruneAllReferencesInWorld: nodes of pooled entities whose pointer no longer points back
single!(G_35de60, |_c| {
    let free = global(0x7fa1f8);
    for (slot, size) in [(0x7f9a38, 0xdc0), (VEHICLE_POOL, 0x7b0), (0x7f9a40, 0x270)] {
        let pool = r64(global(slot));
        let mut i = r32(pool + 0x10);
        while i > 1 {
            i -= 1;
            let index = i as i32 as i64;
            if (r8(r64(pool + 8).wrapping_add(index as u64)) as i8) < 0 {
                continue;
            }
            let entity = r64(pool).wrapping_add((index * size) as u64);
            if entity == 0 {
                continue;
            }
            let mut link = entity + 0x60;
            let mut node = r64(link);
            while node != 0 {
                let (next, pointer) = (r64(node), r64(node + 8));
                if r64(pointer) == entity {
                    link = node;
                } else {
                    w64(link, next);
                    w64(node, r64(free));
                    w64(free, node);
                }
                node = next;
            }
        }
    }
});
// CStuckCarCheck::AddCarToCheck(int, float, unsigned)
single!(G_3dd8e8, |c| {
    let (this, handle, limit) = ((*c).x[0], (*c).x[1] as u32, (*c).x[2] as u32);
    let distance = (*c).s(0);
    if (handle as i32) < 1 || handle < 0x100 {
        return;
    }
    let pool = r64(global(VEHICLE_POOL));
    let index = (handle >> 8) as u64;
    if r8(r64(pool + 8) + index) != handle as u8 {
        return;
    }
    let car = r64(pool) + index * 0x7b0;
    if car == 0 {
        return;
    }
    // with all sixteen entries taken it writes the one past them
    let i = (0..16).find(|&i| (r32(this + i * 0x24) as i32) < 0).unwrap_or(16);
    let entry = this + i * 0x24;
    w32(entry, handle);
    for o in 0..4 {
        w32(entry + 4 + o * 4, r32(car + 0x40 + o * 4));
    }
    let time = r32(global(TIME_MS));
    wf32(entry + 0x18, distance);
    w32(entry + 0x1c, limit);
    w8(entry + 0x20, 0);
    w32(entry + 0x14, time);
});

// ropes: eight of 0x418 bytes — active (+0), id (+8), 32 points of 16 bytes (+0x14)
unsafe fn find_rope(table: u64, id: u64) -> Option<u64> {
    (0..8).map(|i| table + i * 0x418).find(|&r| r8(r) != 0 && r64(r + 8) == id)
}
// CRopes::FindCoorsAlongRope(unsigned long, float, CVector *)
single!(G_3638e8, |c| {
    let (id, out) = ((*c).x[0], (*c).x[1]);
    let along = (*c).s(0);
    let Some(rope) = find_rope(global(ROPES), id) else {
        (*c).x[0] = 0;
        return;
    };
    let at = fmin(fmax(along, 0.0), f32::from_bits(0x3f7fbe77)) * 31.0;
    let k = at as i32 as i64;
    let t = at - k as f32;
    let point = |k: i64| (rope + 0x14).wrapping_add((k * 16) as u64);
    let (p, q) = (point(k), point(k + 1));
    let mix = |o: u64| rf32(p + o) * (1.0 - t) + rf32(q + o) * t;
    let (x, y, z) = (mix(0), mix(4), mix(8));
    w32(out + 0xc, 0x3f800000);
    wf32(out, x);
    wf32(out + 4, y);
    wf32(out + 8, z);
    (*c).x[0] = 1;
});
// CRopes::RegisterRope(unsigned long, CVector, bool): move the rope's top, or hang a new one in a free slot
single!(G_3634b0, |c| {
    let (id, point, timed) = ((*c).x[0], (*c).x[1], (*c).x[2] & 1 != 0);
    let table = global(ROPES);
    let identity = (r64(G + IDENTITY), r64(G + IDENTITY + 8));
    let top = |rope: u64| {
        for o in [0, 4, 8, 12] {
            w32(rope + 0x14 + o, r32(point + o));
        }
    };
    let turn = |at: u64| {
        w64(at, identity.0);
        w64(at + 8, identity.1);
    };
    if let Some(rope) = find_rope(table, id) {
        top(rope);
        turn(rope + 0x214);
        w8(rope + 1, 1);
        (*c).x[0] = 1;
        return;
    }
    let Some(rope) = (0..8).map(|i| table + i * 0x418).find(|&r| r8(r) == 0) else {
        (*c).x[0] = 0;
        return;
    };
    w64(rope + 8, id);
    let (mut x, mut y, mut z) = (rf32(point), rf32(point + 4), rf32(point + 8));
    top(rope);
    let time = r32(global(TIME_MS));
    turn(rope + 0x214);
    w16(rope + 1, 1);
    w32(rope + 0x10, if timed { time.wrapping_add(20000) } else { 0 });
    for i in 1..32u64 {
        let odd = i & 1 != 0;
        if odd {
            y += 0.0;
            z += 0.0;
        }
        x += if odd { 0.625 } else { -0.625 };
        let at = rope + 0x14 + i * 16;
        w32(at + 0xc, 0x3f800000);
        wf32(at + 4, y);
        wf32(at + 8, z);
        wf32(at, x);
        turn(rope + 0x214 + i * 16);
    }
    w8(rope, 1);
    (*c).x[0] = 1;
});
// CStoredCar::StoreCar(CVehicle *)
single!(G_3c8720, |c| {
    let (this, car) = ((*c).x[0], (*c).x[1]);
    w32(this, r16(car + 0x7c) as i16 as i32 as u32);
    for (to, from) in [(4, 0x40), (8, 0x44), (0xc, 0x48), (0x10, 0x20), (0x14, 0x24), (0x18, 0x28)] {
        w32(this + to, r32(car + from));
    }
    for (to, from) in [(0x24, 0x240), (0x25, 0x241), (0x26, 0x324), (0x27, 0x242), (0x28, 0x243)] {
        w8(this + to, r8(car + from));
    }
    w64(this + 0x1c, 0x3f800000);
    let extra = r16(car + 0x2d2) as u32;
    let mut flags = extra << 1 & 0x8000;
    let entity = r64(car + 0x58);
    for (bit, flag) in [(26, 1), (27, 2), (18, 4), (28, 8), (29, 0x10)] {
        if entity >> bit & 1 != 0 {
            flags |= flag;
        }
    }
    if extra & 0x200 != 0 {
        flags |= 0x20;
    }
    if r8(car + 0x2cf) & 1 != 0 {
        flags |= 0x40;
    }
    if r16(car + 0x182) & 1 != 0 {
        flags |= 0x80;
    }
    let kind = r32(car + 0x3a8);
    let mut value = 0;
    if kind == 5 {
        if r16(car + 0x604) & 0x10 != 0 {
            flags |= 0x100;
        }
        value = car + 0x5d4;
    } else if kind == 0 {
        let handling = r16(car + 0x6a5);
        if handling & 0x20 != 0 {
            flags |= 0x100;
        }
        if handling & 7 != 0 {
            flags |= 0x200;
        }
        if handling & 0x100 != 0 {
            flags |= 0x400;
        }
        value = car + 0x6e0;
    }
    w32(this + 0x20, flags);
    if value != 0 {
        w32(this + 0x1c, r32(value));
    }
});
