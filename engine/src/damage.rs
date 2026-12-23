//! CDamageManager (libGame.so 2.4.379): damage state of a vehicle.
//!
//! +0 f32 wheel damage effect, +4 u8 fragile doors, +5 u8 engine status, +6 u8[4] wheels, +0xa u8[6] doors,
//! +0x10 u32 lights (2 bits each), +0x14 u32 panels (4 bits each).

use crate::cpu::Cpu;
use crate::mem::*;

const COMPONENT_DAMAGE: u64 = 0x7fcc60; // G_aComponentDamage, as a GOT slot
const SIZE: usize = 0x18;

/// (group, index within the group) of a component; `None` for a negative component.
fn group_of(component: i32) -> Option<(u32, u32)> {
    let w8 = component as u32;
    Some(if component >= 0xb {
        (if w8 > 0xf { 0 } else { 5 }, w8.wrapping_sub(0xb))
    } else if component >= 5 {
        match component {
            5 => (3, 0),
            6 => (4, 1),
            _ => (2, w8 - 5),
        }
    } else if component >= 1 {
        (1, w8 - 1)
    } else if component == 0 {
        (6, 0)
    } else {
        return None;
    })
}

fn nibble(word: u32, shift: u32) -> u32 {
    (word >> (shift & 31)) & 0xf
}

/// One more step of damage for a panel; false if it was at the last step already.
unsafe fn progress_panel(m: u64, panel: u32) -> bool {
    let shift = (panel & 0x3f) << 2;
    let all = r32(m + 0x14);
    let state = nibble(all, shift);
    if state != 3 {
        w32(m + 0x14, (all & !0xfu32.wrapping_shl(shift)) | (state + 1).wrapping_shl(shift));
    }
    state != 3
}

unsafe fn progress_wheel(m: u64, wheel: u32) -> bool {
    let at = m + (wheel & 0xff) as u64 + 6;
    let state = r8(at);
    if state != 2 {
        w8(at, state + 1);
    }
    state != 2
}

/// A fragile car's first door (the bonnet) skips a step.
unsafe fn progress_door(m: u64, door: u32) -> bool {
    let at = m + (door & 0xff) as u64 + 0xa;
    let state = r8(at);
    if state != 3 {
        w8(at, state.wrapping_add(1));
        if r8(m + 4) != 0 && (state as u32 | door) & 0xff == 0 {
            w8(at, state.wrapping_add(2));
        }
    }
    state != 3
}

// GetComponentGroup(component, group*, index*)
change!(G_4eaafc, G_4eaafc_orig, W0, |a| [(a.x[2], 4), (a.x[3], 1)], |c| {
    let (group, index) = (c.x[2], c.x[3]);
    w8(index, 0xfe);
    match group_of(c.w(1) as i32) {
        Some((g, i)) => {
            w32(group, g);
            w8(index, i as u8);
            c.set_w(0, 1);
        }
        None => c.set_w(0, 0),
    }
});

// ResetDamageStatus
change!(G_4eab78, G_4eab78_orig, None, |a| [(a.x[0], SIZE)], |c| {
    w64(c.x[0] + 0xd, 0);
    w64(c.x[0] + 5, 0);
    w32(c.x[0] + 0x14, 0);
});

// SetLightStatus(light, status)
change!(G_4eab88, G_4eab88_orig, None, |a| [(a.x[0], SIZE)], |c| {
    let shift = (c.w(1) & 0x7f) << 1;
    let at = c.x[0] + 0x10;
    w32(at, (r32(at) & !3u32.wrapping_shl(shift)) | c.w(2).wrapping_shl(shift));
});

// GetLightStatus(light)
change!(G_4eabac, G_4eabac_orig, W0, |a| [], |c| {
    let shift = (c.w(1) & 0x7f) << 1;
    let value = r32(c.x[0] + 0x10).wrapping_shr(shift) & 3;
    c.set_w(0, value);
});

// SetPanelStatus(panel, status)
change!(G_4eabc0, G_4eabc0_orig, None, |a| [(a.x[0], SIZE)], |c| {
    let shift = (c.w(1) & 0x3f) << 2;
    let at = c.x[0] + 0x14;
    w32(at, (r32(at) & !0xfu32.wrapping_shl(shift)) | c.w(2).wrapping_shl(shift));
});

// GetPanelStatus(panel)
change!(G_4eabe4, G_4eabe4_orig, W0, |a| [], |c| {
    let value = nibble(r32(c.x[0] + 0x14), (c.w(1) & 0x3f) << 2);
    c.set_w(0, value);
});

// SetWheelStatus(wheel, status)
change!(G_4eabf8, G_4eabf8_orig, None, |a| [(a.x[0], SIZE)], |c| {
    w8(c.x[0].wrapping_add(c.w(1) as i32 as u64) + 6, c.w(2) as u8);
});

// GetWheelStatus(wheel)
change!(G_4eac04, G_4eac04_orig, W0, |a| [], |c| {
    let value = r8(c.x[0].wrapping_add(c.w(1) as i32 as u64) + 6);
    c.set_w(0, value as u32);
});

// SetDoorStatus(door, status)
change!(G_4eac10, G_4eac10_orig, None, |a| [(a.x[0], SIZE)], |c| {
    let at = c.x[0].wrapping_add(c.w(1) as i32 as u64) + 0xa;
    let status = c.w(2);
    w8(at, status as u8);
    if r8(c.x[0] + 4) != 0 && c.w(1) == 0 && status == 1 {
        w8(at, 2);
    }
});

// GetDoorStatus(door)
change!(G_4eac38, G_4eac38_orig, W0, |a| [], |c| {
    let value = r8(c.x[0].wrapping_add(c.w(1) as i32 as u64) + 0xa);
    c.set_w(0, value as u32);
});

// SetEngineStatus(status)
change!(G_4eac44, G_4eac44_orig, None, |a| [(a.x[0], SIZE)], |c| {
    w8(c.x[0] + 5, c.w(1).min(0xfa) as u8);
});

// GetEngineStatus
change!(G_4eac58, G_4eac58_orig, W0, |a| [], |c| {
    let value = r8(c.x[0] + 5);
    c.set_w(0, value as u32);
});

// ProgressDoorDamage(door)
change!(G_4eac60, G_4eac60_orig, W0, |a| [(a.x[0], SIZE)], |c| {
    let more = progress_door(c.x[0], c.w(1));
    c.set_w(0, more as u32);
});

// ProgressEngineDamage(float)
change!(G_4eaca0, G_4eaca0_orig, W0, |a| [], |c| {
    c.set_w(0, 0);
});

// ProgressPanelDamage(panel)
change!(G_4eaca8, G_4eaca8_orig, W0, |a| [(a.x[0], SIZE)], |c| {
    let more = progress_panel(c.x[0], c.w(1));
    c.set_w(0, more as u32);
});

// ProgressWheelDamage(wheel)
change!(G_4eace8, G_4eace8_orig, W0, |a| [(a.x[0], SIZE)], |c| {
    let more = progress_wheel(c.x[0], c.w(1));
    c.set_w(0, more as u32);
});

// ApplyDamage(component, impulse, unused)
change!(G_4ead0c, G_4ead0c_orig, W0, |a| [(a.x[0], SIZE)], |c| {
    let m = c.x[0];
    let component = c.w(1) as i32;
    // for a negative component the original leaves the group register as it came
    let (group, index) = group_of(component).unwrap_or((c.w(9), 0xfe));
    let mut force = rf32(got(COMPONENT_DAMAGE) + group as u64 * 4) * c.s(0);
    if component == 0xf {
        force *= f32::from_bits(0x3f19_999a);
    }
    if force > 150.0 && group <= 5 {
        match group {
            0 => {
                progress_panel(m, index & 0xff);
            }
            1 => {
                progress_wheel(m, index);
            }
            5 => {
                let light = index & 0xff;
                let shift = (light & 0x7f) << 1;
                w32(m + 0x10, (r32(m + 0x10) & !3u32.wrapping_shl(shift)) | 1u32.wrapping_shl(shift));
                progress_panel(m, light);
            }
            _ => {
                progress_door(m, index);
            }
        }
    }
    c.set_w(0, (force > 150.0) as u32);
});

// FuckCarCompletely
change!(G_4eae98, G_4eae98_orig, None, |a| [(a.x[0], SIZE)], |c| {
    let m = c.x[0];
    w64(m + 0x10, 0);
    w32(m + 0xa, 0x0303_0303);
    w16(m + 0xe, 0x0303);
    w16(m + 5, 0x02fa);
});
