//! Larger core functions (libGame.so 2.4.379): entity sector lists, ped objectives, car steering, ped pool relief,
//! gun selection and the shadow-casting marks. Their callees run through the guest, so hooks still apply.
//! They have side effects and are not shadow-verified; `game/porttest_core_1.c` compares them with the originals.

use crate::cpu::Cpu;
use crate::guest::{call, call_ptr, call_ptr_rect, fma, sqrt};
use crate::mem::*;

macro_rules! single {
    ($name:ident, |$c:ident| $body:block) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name($c: *mut Cpu) {
            $body
        }
    };
}

/// World coordinate to sector number (100 sectors of 40 units, the map centre at 50), truncating towards zero.
fn sector(v: f32) -> i32 {
    (v / 40.0 + 50.0) as i32
}

// CPhysical::Add: puts the entity on the moving list of every sector its bounding rectangle touches
single!(G_347b04, |c| {
    let this = (*c).x[0];
    let rect = call_ptr_rect(c, r64(r64(this) + 0x48), &[this]);
    let (x_low, x_high, y_low, y_high) = (sector(rect[0]), sector(rect[2]), sector(rect[3]), sector(rect[1]));
    let x_centre = sector((rect[0] + rect[2]) * 0.5);
    let y_centre = sector((rect[3] + rect[1]) * 0.5);
    let mut y = y_low;
    while y <= y_high {
        let row = y.min(99).max(0) * 100;
        let mut x = x_low;
        while x <= x_high {
            let index = (x.min(99).max(0) + row) as u32 as u64;
            let kind = (r32(this + 0x58) >> 1) & 7;
            let base = r64(got(0x7f9838));
            let at = base.wrapping_add((x.min(99).max(0) + row) as i64 as u64 * 0x58);
            let centre = x_centre == x && y_centre == y;
            let list = match (kind, centre) {
                (2, true) => at + 0x28,
                (3, true) => at + 0x38,
                (4, true) => at + 0x18,
                (2, false) => at + 0x30,
                (3, false) => at + 0x40,
                (4, false) => at + 0x20,
                (6, _) => at + 0x10,
                _ => 0,
            };
            let node = call(c, 0x357104, &[0x18]).0;
            w64(node, this);
            w64(node + 8, 0);
            w64(node + 0x10, r64(list));
            let first = r64(list);
            if first != 0 {
                w64(first + 8, node);
            }
            w64(list, node);
            let entry = call(c, 0x333130, &[0x28]).0;
            w64(entry, list);
            w64(entry + 8, node);
            w64(entry + 0x10, base.wrapping_add(index * 0x58));
            w64(entry + 0x18, 0);
            w64(entry + 0x20, r64(this + 0x118));
            let first = r64(this + 0x118);
            if first != 0 {
                w64(first + 0x18, entry);
            }
            w64(this + 0x118, entry);
            x += 1;
        }
        y += 1;
    }
});

// CWorld::CastShadow(float x0, float y0, float x1, float y1): marks the shadow casters in the sectors of the area
single!(G_377ac4, |c| {
    let (x_low, y_low) = (sector((*c).s(0)).max(0), sector((*c).s(1)).max(0));
    let (x_high, y_high) = (sector((*c).s(2)).min(100), sector((*c).s(3)).min(100));
    let counter = got(0x7f9e10);
    let sectors = r64(got(0x7f9838));
    let mut code = r16(counter);
    if code == 0xffff {
        for i in 0..10000u64 {
            for list in [0, 0x28, 0x38, 0x18, 0x48] {
                let mut node = r64(sectors + i * 0x58 + list);
                while node != 0 {
                    w16(r64(node) + 0x78, 0);
                    node = r64(node + 0x10);
                }
            }
        }
        code = 1;
    } else {
        code += 1;
    }
    w16(counter, code);
    if y_low > y_high {
        return;
    }
    let mut y = y_low;
    loop {
        let row = (y as u32).min(99) as u64 * 100;
        if x_low <= x_high {
            let mut x = x_low;
            loop {
                let index = (x as u32).min(99) as u64 + row;
                for list in [0, 8] {
                    let mut node = r64(sectors + index * 0x58 + list);
                    while node != 0 {
                        let entity = r64(node);
                        node = r64(node + 0x10);
                        if r16(entity + 0x78) != code && r8(entity + 0x59) & 2 != 0 {
                            w16(entity + 0x78, code);
                        }
                    }
                }
                if x == x_high {
                    break;
                }
                x += 1;
            }
        }
        if y == y_high {
            break;
        }
        y += 1;
    }
});

// CPed::SelectGunIfArmed
single!(G_43e500, |c| {
    let this = (*c).x[0];
    for slot in 0..10u64 {
        let weapon = this + 0x6a8 + slot * 0x1c;
        let gun = r32(weapon).wrapping_sub(17);
        if ri32(weapon + 0xc) >= 1 && gun < 15 && 0x6b5fu32 >> gun & 1 != 0 {
            call(c, 0x42cdc0, &[this, slot]);
            (*c).x[0] = 1;
            return;
        }
    }
    call(c, 0x42cf04, &[this, 0]);
    (*c).x[0] = 0;
});

// CPopulation::RemovePedsIfThePoolGetsFull: with fewer than eight free slots, removes the farthest ped that may go
single!(G_4634f8, |c| {
    if r32(got(0x7f96c0)) & 7 != 4 {
        return;
    }
    let pool = r64(got(0x7f9a38));
    let size = ri32(pool + 0x10);
    let mut used = 0;
    let flags = r64(pool + 8);
    for i in 0..size.max(0) as u64 {
        used += (r8(flags + i) & 0x80 == 0) as i32;
    }
    if size - used > 7 || size == 0 {
        return;
    }
    let camera = got(0x7f9190);
    let (mut best, mut farthest) = (0, 0.0f32);
    let mut i = size - 1;
    while i > 0 {
        if r8(r64(pool + 8) + i as u64) & 0x80 == 0 {
            let ped = r64(pool).wrapping_add(i as u64 * 0xdc0);
            if ped != 0 && call(c, 0x42cbe0, &[ped]).0 & 0xff != 0 {
                let dy = rf32(camera + 0x34) - rf32(ped + 0x44);
                let dx = rf32(camera + 0x30) - rf32(ped + 0x40);
                let dz = rf32(camera + 0x38) - rf32(ped + 0x48);
                let distance = sqrt(fma(dz, dz, fma(dx, dx, dy * dy)));
                if distance > farthest {
                    farthest = distance;
                    best = ped;
                }
            }
        }
        i -= 1;
    }
    if best != 0 {
        call(c, 0x373250, &[best]); // CWorld::Remove
        let delete = r64(r64(best) + 0x18);
        call_ptr(c, delete, &[best]);
    }
});

unsafe fn same_point(a: u64, b: u64) -> bool {
    rf32(a) == rf32(b) && rf32(a + 4) == rf32(b + 4) && rf32(a + 8) == rf32(b + 8)
}

/// The stores of the ped flags (0x1c0) and the two halves kept apart at 0x1c8 and 0x1cc.
unsafe fn flags(this: u64, low: u32, high: u16, value: u64) {
    w32(this + 0x1c8, low);
    w64(this + 0x1c0, value);
    w16(this + 0x1cc, high);
}

/// End of SetObjective: keeps or replaces the previous objective, then sets the new one.
unsafe fn store_objective(this: u64, objective: u32) {
    let current = r32(this + 0x270);
    if current <= 0x26 && 0x0000_0040_2007_0000u64 >> current & 1 != 0 {
        w32(this + 0x274, objective);
        return;
    }
    let keep = current == objective
        || r32(this + 0x274) == current
        || (current <= 0x35 && 0x0022_3980_0300_ff08u64 >> current & 1 != 0);
    if !keep {
        w32(this + 0x274, current);
    }
    w32(this + 0x270, objective);
}

// CPed::SetObjective(eObjective, CVector)
single!(G_436b58, |c| {
    let (this, objective, at) = ((*c).x[0], (*c).w(1), (*c).x[2]);
    if r32(this + 0x3dc) & !1 == 0x36 {
        return;
    }
    if objective == r32(this + 0x274) && objective != 0 {
        return;
    }
    // walking to a point (4) keeps its own target and move state
    let walk_to = |c: *mut Cpu| {
        for o in [0, 4, 8, 0xc] {
            if o == 0xc {
                let w = r32(at + o);
                w32(this + 0x910, 5.0f32.to_bits());
                w32(this + 0x90c, w);
            } else {
                w32(this + 0x900 + o, r32(at + o));
            }
        }
        call(c, 0x41ae08, &[this, 1]); // SetMoveState
        store_objective(this, objective);
    };
    if r32(this + 0x270) == objective {
        if objective.wrapping_sub(0x17) < 3 || objective == 0x31 {
            if same_point(this + 0x288, at) {
                return;
            }
        } else if objective == 4 {
            if same_point(this + 0x900, at) {
                return;
            }
            call(c, 0x44d724, &[this]); // ClearPointGunAt
            let old = r64(this + 0x1c0);
            w32(this + 0x82c, 0);
            w64(this + 0x1c0, old & 0xffff_ffff_bfff_ffff);
            walk_to(c);
            return;
        }
    }
    call(c, 0x44d724, &[this]);
    let old = r64(this + 0x1c0);
    let high = r16(this + 0x1cc);
    w32(this + 0x82c, 0);
    let low = r32(this + 0x1c8);
    let mut value = old & 0xffff_ffff_bfff_ffff;
    w64(this + 0x1c0, value);
    if objective > 0x35 {
        store_objective(this, objective);
        return;
    }
    let bit = 1u64 << objective;
    if bit & 0x0020_3980_0180_0000 != 0 {
        value = old & 0xffff_ffff_bfff_dfff;
        w32(this + 0x1c8, low);
        w64(this + 0x580, 0);
        w16(this + 0x1cc, high);
        w64(this + 0x1c0, value);
        let x = rf32(at);
        wf32(this + 0x288, x);
        let y = rf32(at + 4);
        wf32(this + 0x28c, y);
        let z = rf32(at + 8);
        wf32(this + 0x290, z);
        let w = rf32(at + 0xc);
        wf32(this + 0x600, z);
        let mut near = 0.5f32;
        wf32(this + 0x5f8, x);
        wf32(this + 0x5fc, y);
        wf32(this + 0x294, w);
        wf32(this + 0x604, w);
        wf32(this + 0x61c, 0.5);
        if bit & 0x0000_1980_0000_0000 != 0 || objective == 0x2d || objective == 0x35 {
            if bit & 0x0000_1980_0000_0000 == 0 {
                value |= 0x2000;
                flags(this, low, high, value);
            }
            let limits = r64(this + 0x630);
            near = rf32(limits + 0x50);
            wf32(this + 0x61c, near);
            wf32(this + 0x620, rf32(limits + 0x54));
        }
        value &= 0xffff_ffff_dfff_ffff;
        flags(this, low, high, value);
        let dy = y - rf32(this + 0x44);
        let dx = x - rf32(this + 0x40);
        let distance = fma(dx, dx, dy * dy) + 0.0;
        if !(distance < near * near) {
            store_objective(this, objective);
            return;
        }
        if bit & 0x0020_3980_0000_0000 != 0 && !((rf32(this + 0x5c8) - rf32(this + 0x298)).abs() < rf32(this + 0x620)) {
            store_objective(this, objective);
        }
        return;
    }
    if bit & 0x0002_0000_0200_0000 != 0 {
        value |= 0x2000;
        w64(this + 0x580, 0);
        let (px, py) = (rf32(this + 0x40), rf32(this + 0x44));
        flags(this, low, high, value);
        let x = rf32(at);
        wf32(this + 0x288, x);
        let dx = x - px;
        let y = rf32(at + 4);
        let dy = y - py;
        wf32(this + 0x28c, y);
        let z = rf32(at + 8);
        wf32(this + 0x290, z);
        let w = rf32(at + 0xc);
        wf32(this + 0x5f8, x);
        wf32(this + 0x5fc, y);
        wf32(this + 0x61c, 0.5);
        let distance = fma(dx, dx, dy * dy) + 0.0;
        value |= 0x2000_2000;
        wf32(this + 0x294, w);
        wf32(this + 0x600, z);
        wf32(this + 0x604, w);
        flags(this, low, high, value);
        if !(distance < 0.25) {
            store_objective(this, objective);
        }
        return;
    }
    if objective == 4 {
        walk_to(c);
        return;
    }
    store_objective(this, objective);
});

// CCarCtrl::SteerAICarWithPhysics(CVehicle *): steering, gas and brake for the driving mission at 0x1c7
single!(G_3ba27c, |c| {
    let this = (*c).x[0];
    let mission = r8(this + 0x1c7) as i8 as i32;
    let now = || r32(got(0x7f9208));
    let since = || r32(this + 0x1c8);
    let stop = || w8(this + 0x1c7, 0);
    // results: steering (0x2c0), gas (0x2c4), brake (0x2c8) and the handbrake bit of 0x2cd
    let (steer, gas, brake, hand): (f32, f32, f32, u32) = match mission {
        9 | 10 => {
            let mut steer = if mission == 10 { 0.15f32 } else { -0.15 };
            let time = now();
            if !(time <= since().wrapping_sub(1000)) {
                steer = -steer;
            }
            if time > since() {
                stop();
            }
            (steer, 0.0, 0.001, 0)
        }
        1 => {
            let time = now();
            if !(time <= since()) {
                stop();
                w32(this + 0x1b8, time);
                w32(this + 0x1bc, time);
            }
            (0.0, 0.0, 0.2, 0)
        }
        3 | 4 | 5 => {
            if now() > since() {
                stop();
            }
            (match mission { 3 => 1.0, 4 => -1.0, _ => 0.0 }, 0.0, 0.0, 0x20)
        }
        6 | 7 | 8 => {
            if now() > since() {
                stop();
            }
            match mission {
                6 => (1.0, 1.0, 0.0, 0),
                7 => (-1.0, 1.0, 0.0, 0),
                _ => (0.0, 0.5, 0.0, 0),
            }
        }
        _ => {
            // CCarCtrl::SteerAICarWithPhysics_OnlyMission(vehicle, &steer, &gas, &brake, &handbrake)
            let mut out = [0u32; 4];
            let base = out.as_mut_ptr() as u64;
            call(c, 0x3ba63c, &[this, base, base + 4, base + 8, base + 12]);
            let (steer, gas, brake, flag) =
                (rf32(base), rf32(base + 4), rf32(base + 8), r8(base + 12) as u32);
            if mission != 2 {
                (steer, gas, brake, flag << 5)
            } else {
                // backing off: the opposite steering, and reverse while still rolling forwards
                let forward = fma(
                    rf32(this + 0x98),
                    rf32(this + 0x28),
                    fma(rf32(this + 0x90), rf32(this + 0x20), rf32(this + 0x94) * rf32(this + 0x24)),
                );
                let rolling = forward > f32::from_bits(0x3d23_d70a);
                let gas = if rolling { 0.0 } else { -0.5 };
                let brake = if rolling { 0.5 } else { 0.0 };
                if now() > since() {
                    let state = r8(this + 0x2cc);
                    stop();
                    if state == 2 && r8(this + 0x1c5) == 0 {
                        w8(this + 0x1c5, 2);
                    }
                }
                (-steer, gas, brake, 0)
            }
        }
    };
    wf32(this + 0x2c0, steer);
    wf32(this + 0x2c4, gas);
    wf32(this + 0x2c8, brake);
    w32(this + 0x2cd, r32(this + 0x2cd) & !0x20 | hand);
});
