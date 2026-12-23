//! CAccidentManager (libGame.so 2.4.379): injured peds that the medics should attend.
//!
//! 20 entries of 16 bytes: +0 CPed *, +8 u32 medics attending, +0xc u32 medics at work.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, fma, sqrt};
use crate::mem::*;
use crate::pathfind::push;

const EVENTS: u64 = 0x7f9320; // gaEvent

const IS_PLAYER: u64 = 0x41b1ac;
const PROCESS_VERTICAL_LINE: u64 = 0x3763c0;
const REGISTER_REFERENCE: u64 = 0x35dc00;
const GET_EVENT: u64 = 0x333a80;
const CLEAR_EVENT: u64 = 0x333ad8;
const GET_PED: u64 = 0x3556e0;

const COUNT: u64 = 20;

unsafe fn next_free(m: u64) -> u64 {
    (0..COUNT).map(|i| m + i * 16).find(|&e| r64(e) == 0).unwrap_or(0)
}

unsafe fn report(c: *mut Cpu, m: u64, ped: u64) {
    if call(c, IS_PLAYER, &[ped]).0 & 1 != 0 || r8(ped + 0x1d8) == 2 || r8(ped + 0x5a) & 0x20 != 0 {
        return;
    }
    if r64(ped + 0x1c0) & ((1 << 21) | (1 << 49)) != 1 << 49 || r16(ped + 0x182) & 0x10 != 0 {
        return;
    }
    if (0..COUNT).any(|i| r64(m + i * 16) != 0 && r64(m + i * 16) == ped) || r64(ped + 0x5d8) != 0 {
        return;
    }
    // a building below the ped's feet: not reported
    let (sp, old) = push(c, 0x80);
    let (from, point, entity) = (sp + 0x20, sp + 0x30, sp + 0x18);
    w32(from, r32(ped + 0x40));
    w32(from + 4, r32(ped + 0x44));
    wf32(from + 8, rf32(ped + 0x48) - 2.0);
    w32(from + 12, r32(ped + 0x4c));
    for k in [0u64, 0x14] {
        w32(point + k, 0);
        w32(point + k + 4, 0);
        w32(point + k + 8, 0);
        wf32(point + k + 12, 1.0);
    }
    let hit = call_f(c, PROCESS_VERTICAL_LINE, &[from, point, entity, 1, 0, 0, 0, 0], &[-100.0]).0 & 1 != 0;
    (*c).x[31] = old;
    if hit {
        return;
    }
    let entry = next_free(m);
    if entry == 0 {
        return;
    }
    w64(entry, ped);
    call(c, REGISTER_REFERENCE, &[ped, entry]);
    w64(entry + 8, 0);
    w64(ped + 0x648, entry);
}

/// The nearest live ped at about the same height whose entry has `busy` medics at work.
unsafe fn nearest(m: u64, pos: u64, busy: u32, best: &mut f32) -> Option<u64> {
    let mut found = None;
    for i in 0..COUNT {
        let ped = r64(m + i * 16);
        if ped == 0 || r8(ped + 0x1d8) == 2 || rf32(ped + 0x5a0) != 0.0 || r32(m + i * 16 + 0xc) != busy {
            continue;
        }
        let dy = rf32(ped + 0x44) - rf32(pos + 4);
        let dx = rf32(ped + 0x40) - rf32(pos);
        let distance = sqrt(fma(dx, dx, dy * dy));
        let dz = rf32(ped + 0x48) - rf32(pos + 8);
        if dz < distance * 0.5 && distance < *best {
            *best = distance;
            found = Some(i);
        }
    }
    found
}

// constructor, destructor
change!(G_311620, G_311620_orig, None, |a| [(a.x[0], 0x140)], |c| {
    core::ptr::write_bytes(c.x[0] as *mut u8, 0, 0x140);
});
change!(G_311650, G_311650_orig, None, |a| [], |c| {});
// RemoveAccident(CAccident *)
change!(G_311654, G_311654_orig, None, |a| [(a.x[1], 8)], |c| { w64(c.x[1], 0) });
// GetNextFreeAccident
change!(G_31165c, G_31165c_orig, X0, |a| [], |c| { c.x[0] = next_free(c.x[0]) });
// ReportAccident(CPed *)
effect!(G_311764, |c, a| { report(c, a.x[0], a.x[1]) });
// WorkToDoForMedics
change!(G_3119c4, G_3119c4_orig, W0, |a| [], |c| {
    let m = c.x[0];
    let any = (0..COUNT).any(|i| r64(m + i * 16) != 0 && r32(m + i * 16 + 8) < 2);
    c.set_w(0, any as u32);
});
// Update
effect!(G_311a0c, |c, a| {
    let (sp, old) = push(c, 0x10);
    if call(c, GET_EVENT, &[5, sp + 4]).0 & 1 != 0 {
        let event = got(EVENTS).wrapping_add((ri32(sp + 4) as i64 * 0x30) as u64);
        let ped = call(c, GET_PED, &[r32(event + 8) as u64]).0;
        if ped != 0 {
            report(c, a.x[0], ped);
            call(c, CLEAR_EVENT, &[r32(sp + 4) as u64]);
        }
    }
    (*c).x[31] = old;
});
// FindNearestAccident(CVector, float *distance)
change!(G_311a98, G_311a98_orig, X0, |a| [(a.x[2], 4)], |c| {
    let (m, pos, out) = (c.x[0], c.x[1], c.x[2]);
    let mut best = f32::from_bits(0x4974_23f0);
    let mut found = nearest(m, pos, 0, &mut best);
    wf32(out, best);
    if found.is_none() {
        best = f32::from_bits(0x4974_23f0);
        found = nearest(m, pos, 1, &mut best);
        wf32(out, best);
    }
    c.x[0] = found.map_or(0, |i| m + i * 16);
});
// CountActiveAccidents
change!(G_311c10, G_311c10_orig, W0, |a| [], |c| {
    let m = c.x[0];
    let n = (0..COUNT).filter(|&i| r64(m + i * 16) != 0).count();
    c.set_w(0, n as u32);
});
// UnattendedAccidents
change!(G_311db8, G_311db8_orig, W0, |a| [], |c| {
    let m = c.x[0];
    let any = (0..COUNT).any(|i| r64(m + i * 16) != 0 && r32(m + i * 16 + 8) == 0);
    c.set_w(0, any as u32);
});
