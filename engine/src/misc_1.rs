//! Small functions of the clock, collision shapes, doors, car generators, on-screen timers and a few constructors
//! (libGame.so 2.4.379). None of them calls anything.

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

// globals, as GOT slots
const HOURS: u64 = 0x7f9770;
const MINUTES: u64 = 0x7f9788;
const SECONDS: u64 = 0x7f9790;
const STORED_HOURS: u64 = 0x7f97b8;
const STORED_MINUTES: u64 = 0x7f97c0;
const STORED_SECONDS: u64 = 0x7f97c8;
const STORED_FLAG: u64 = 0x7f9780;
const MS_PER_MINUTE: u64 = 0x7f9768;
const LAST_TICK: u64 = 0x7f9778;
const ENV_MAP: u64 = 0x7f9798;
const TIME_MS: u64 = 0x7f9208;
const GENERATORS_ON: u64 = 0x7fcc30;
const ROADBLOCKS: u64 = 0x7fb238;
const IDENTITY: u64 = 0x235bc0;

unsafe fn global(slot: u64) -> u64 {
    r64(G + slot)
}
unsafe fn copy_words(to: u64, from: u64, offsets: &[u64]) {
    for &o in offsets {
        w32(to + o, r32(from + o));
    }
}
unsafe fn copy_16(to: u64, from: u64) {
    w64(to, r64(from));
    w64(to + 8, r64(from + 8));
}

// void CClock::Initialise(unsigned)
single!(G_32e888, |c| {
    let tick = r32(global(TIME_MS));
    w32(global(MS_PER_MINUTE), (*c).x[0] as u32);
    w8(global(HOURS), 12);
    w32(global(LAST_TICK), tick);
    w8(global(MINUTES), 0);
    w16(global(SECONDS), 0);
    w8(global(STORED_FLAG), 0);
    wf32(global(ENV_MAP), 1.0);
});
// float CClock::GetMinutesSinceMidnight
single!(G_32e8f4, |c| {
    let whole = r8(global(HOURS)) as i32 * 60 + r8(global(MINUTES)) as i32;
    let value = r8(global(SECONDS)) as f32 / 60.0 + whole as f32;
    (*c).set_s(0, value);
});
// void CClock::CalcEnvMapTimeMultiplicator
single!(G_32ebf4, |c| {
    let v = 1.0 - (r8(global(HOURS)) as f32 / 24.0 - 0.5).abs();
    wf32(global(ENV_MAP), v * v);
});
// void CClock::StoreClock
single!(G_32ec34, |c| {
    w8(global(STORED_HOURS), r8(global(HOURS)));
    w8(global(STORED_MINUTES), r8(global(MINUTES)));
    w16(global(STORED_SECONDS), r16(global(SECONDS)));
    w8(global(STORED_FLAG), 1);
});
// void CClock::RestoreClock
single!(G_32ec90, |c| {
    let (h, m, s) = (r8(global(STORED_HOURS)), r8(global(STORED_MINUTES)), r16(global(STORED_SECONDS)));
    w8(global(HOURS), h);
    w8(global(MINUTES), m);
    w16(global(SECONDS), s);
});
// void CRoadBlocks::ClearScriptRoadBlocks
single!(G_3dabdc, |c| {
    let base = global(ROADBLOCKS);
    for i in 0..16 {
        w8(base + 0x20 + 0x24 * i, 0);
    }
});

// void CBox::Set(const CVector &min, const CVector &max)
single!(G_3a647c, |c| {
    let (this, a, b) = ((*c).x[0], (*c).x[1], (*c).x[2]);
    copy_words(this, a, &[0, 4, 8, 12]);
    copy_words(this + 0x10, b, &[0, 4, 8, 12]);
});
// void CColBox::Set(const CVector &, const CVector &, u8, u8)
single!(G_3a64c0, |c| {
    let (this, a, b, surface, piece) = ((*c).x[0], (*c).x[1], (*c).x[2], (*c).x[3], (*c).x[4]);
    copy_words(this, a, &[0, 4, 8, 12]);
    copy_words(this + 0x10, b, &[0, 4, 8]);
    let last = r32(b + 12);
    w8(this + 0x20, surface as u8);
    w8(this + 0x21, piece as u8);
    w32(this + 0x1c, last);
});
// CColBox &CColBox::operator=
single!(G_3a650c, |c| {
    let (this, from) = ((*c).x[0], (*c).x[1]);
    copy_words(this, from, &[0, 4, 8, 12, 16, 20, 24, 28]);
    w16(this + 0x20, r16(from + 0x20));
});
// CColLine::CColLine(const CVector &, const CVector &)
single!(G_3a6558, |c| {
    let (this, a, b) = ((*c).x[0], (*c).x[1], (*c).x[2]);
    copy_16(this, G + IDENTITY);
    copy_16(this + 0x10, G + IDENTITY);
    copy_words(this, a, &[0, 4, 8, 12]);
    copy_words(this + 0x10, b, &[0, 4, 8, 12]);
});
// CColPoint &CColPoint::operator=
single!(G_3a7470, |c| {
    let (this, from) = ((*c).x[0], (*c).x[1]);
    copy_words(this, from, &[0, 4, 8, 12, 20, 24, 28, 32]);
    w16(this + 0x24, r16(from + 0x24));
    w16(this + 0x26, r16(from + 0x26));
});
unsafe fn set_sphere(c: *mut Cpu) {
    let (this, centre) = ((*c).x[0], (*c).x[1]);
    wf32(this + 0xc, (*c).s(0));
    let (z, xy) = (r32(centre + 8), r64(centre));
    w32(this + 8, z);
    w64(this, xy);
}
// void CSphere::Set(float, const CVector &)
single!(G_3a74c4, |c| { set_sphere(c) });
// void CColSphere::Set(float, const CVector &, u8, u8)
single!(G_3a74dc, |c| {
    let (this, surface, piece) = ((*c).x[0], (*c).x[2], (*c).x[3]);
    wf32(this + 0xc, (*c).s(0));
    w8(this + 0x10, surface as u8);
    w8(this + 0x11, piece as u8);
    set_sphere(c);
});

/// Between two bounds given in either order; false for NaN.
unsafe fn between(value: f32, a: f32, b: f32) -> bool {
    let (low, high) = if a > b { (b, a) } else { (a, b) };
    value >= low && value <= high
}
// bool CPlaceable::IsWithinArea(x1, y1, x2, y2)
single!(G_352764, |c| {
    let this = (*c).x[0];
    let s = [(*c).s(0), (*c).s(1), (*c).s(2), (*c).s(3)];
    (*c).x[0] = (between(rf32(this + 0x30), s[0], s[2]) && between(rf32(this + 0x34), s[1], s[3])) as u64;
});
// bool CPlaceable::IsWithinArea(x1, y1, z1, x2, y2, z2)
single!(G_3527ac, |c| {
    let this = (*c).x[0];
    let s = [(*c).s(0), (*c).s(1), (*c).s(2), (*c).s(3), (*c).s(4), (*c).s(5)];
    (*c).x[0] = (between(rf32(this + 0x30), s[0], s[3])
        && between(rf32(this + 0x34), s[1], s[4])
        && between(rf32(this + 0x38), s[2], s[5])) as u64;
});

/// The angle of a door's two limits that is nearer to / farther from zero.
unsafe fn closed_angle(door: u64) -> f32 {
    let (a, b) = (rf32(door), rf32(door + 4));
    if b.abs() > a.abs() { a } else { b }
}
unsafe fn open_angle(door: u64) -> f32 {
    let (a, b) = (rf32(door), rf32(door + 4));
    if b.abs() > a.abs() { b } else { a }
}
// float CDoor::GetAngleOpenRatio
single!(G_4eb1ec, |c| {
    let this = (*c).x[0];
    let open = open_angle(this);
    let value = if open == 0.0 { 0.0 } else { rf32(this + 0xc) / open };
    (*c).set_s(0, value);
});
// float CDoor::RetAngleWhenClosed, CTrainDoor::RetTranslationWhenClosed
single!(G_4eb21c, |c| {
    let value = closed_angle((*c).x[0]);
    (*c).set_s(0, value);
});
single!(G_4eb2f8, |c| {
    let value = closed_angle((*c).x[0]);
    (*c).set_s(0, value);
});
// bool CTrainDoor::IsClosed
single!(G_4eb2d4, |c| {
    let this = (*c).x[0];
    (*c).x[0] = (rf32(this + 0xc) == closed_angle(this)) as u64;
});
// void CTrainDoor::Open(float)
single!(G_4eb38c, |c| {
    let (this, amount) = ((*c).x[0], (*c).s(0));
    let open = open_angle(this);
    w32(this + 0x10, r32(this + 0xc));
    if amount < 1.0 {
        wf32(this + 0xc, open * amount);
    } else {
        wf32(this + 0xc, open);
        w8(this + 9, 1);
    }
});

// void CCarGenerator::SwitchOff
single!(G_4e7264, |c| {
    w16((*c).x[0] + 0x2a, 0);
    let count = global(GENERATORS_ON);
    w32(count, r32(count).wrapping_sub(1));
});
// void CCarGenerator::SwitchOn
single!(G_4e7280, |c| {
    let this = (*c).x[0];
    w16(this + 0x2a, 0xffff);
    let time = r32(global(TIME_MS));
    let count = global(GENERATORS_ON);
    let on = r32(count);
    w32(this + 0x20, time.wrapping_add(4));
    w32(count, on.wrapping_add(1));
});

// void CRouteNode::Initialise
single!(G_458f8c, |c| {
    for i in 0..200 {
        let node = G + 0x8b6204 + i * 0x14;
        w16(node, 0xffff);
        copy_16(node + 4, G + IDENTITY);
    }
});
// CPedIK::CPedIK(CPed *)
single!(G_457354, |c| {
    let this = (*c).x[0];
    w64(this, (*c).x[1]);
    w32(this + 0x30, 0);
    for o in [8, 16, 24, 32] {
        w64(this + o, 0);
    }
});
// CStinger::CStinger
single!(G_412c90, |c| {
    let this = (*c).x[0];
    w8(this, 0);
    core::ptr::write_bytes((this + 0x20) as *mut u8, 0, 0x1e0);
    copy_16(this + 8, G + IDENTITY);
});
// CMattRenderer::CMattRenderer
single!(G_38514c, |c| {
    let this = (*c).x[0];
    let vtable = global(0x7faa70);
    w32(this + 0x20, 0x3f800000);
    w64(this + 0x28, this + 0x28);
    w64(this + 0x30, this + 0x28);
    for o in [0x10, 0x18, 0x38, 0x40, 0x48, 0x50, 0x68] {
        w64(this + o, 0);
    }
    w64(this, vtable + 0x10);
    w64(this + 0x58, this + 0x58);
    w64(this + 0x60, this + 0x58);
});
// int CMessages::GetWideStringLength(unsigned short *)
single!(G_4be3b8, |c| {
    let mut at = (*c).x[0];
    let mut length = 0u32;
    while r16(at) != 0 {
        at += 2;
        length = length.wrapping_add(1);
    }
    (*c).x[0] = length as u64;
});
// bool CEmergencyPed::InRange(CPed *)
single!(G_4190f0, |c| {
    let (this, other) = ((*c).x[0], (*c).x[1]);
    let near = r64(this + 0x610);
    let mut inside = true;
    if near != 0 {
        let d = |o: u64| rf32(near + o) - rf32(other + o);
        let (dx, dy, dz) = (d(0x40), d(0x44), d(0x48));
        inside = !(sqrt(fma(dz, dz, fma(dx, dx, dy * dy))) > 30.0);
    }
    (*c).x[0] = inside as u64;
});
// bool CCivilianPed::IsAttractedTo(int) const
single!(G_415754, |c| {
    let kind = (*c).x[1] as u32;
    let wet = || rf32(global(0x7f9230)) >= 0.2 || rf32(global(0x7fb580)) >= 0.2;
    (*c).x[0] = (kind < 4 || (kind == 4 && wet())) as u64;
});
// void COnscreenTimer::ClearClock(unsigned)
single!(G_3cb444, |c| {
    let (this, id) = ((*c).x[0], (*c).x[1] as u32);
    if r32(this) == id {
        w32(this, 0);
        w8(this + 4, 0);
        w8(this + 0x40, 0);
        w16(this + 0x38, 0x100);
    }
});
// void COnscreenTimer::ClearCounter(unsigned): three counters of 0x58 bytes
single!(G_3cb468, |c| {
    let (this, id) = ((*c).x[0], (*c).x[1] as u32);
    for k in 0..3 {
        let counter = this + k * 0x58;
        if r32(counter + 0x44) == id {
            w32(counter + 0x44, 0);
            for o in [0x4c, 0x56, 0x8e, 0x98] {
                w8(counter + o, 0);
            }
            w32(counter + 0x60, 0);
        }
    }
});
