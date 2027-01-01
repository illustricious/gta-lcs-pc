//! Keys, references, render lists, shadows, car generators, water cannons, wind, colours, occluders, a few menu and
//! HUD functions and particle objects (libGame.so 2.4.379). None of them calls anything.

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

unsafe fn copy32(to: u64, from: u64) {
    w32(to, r32(from));
}

// CKeyGen::GetUppercaseKey(char const *): CRC-32 of the text in upper case
single!(G_383ca8, |c| {
    let mut at = (*c).x[0];
    let table = got(0x7fa930);
    let mut crc = u32::MAX;
    loop {
        let mut byte = r8(at);
        if byte == 0 {
            break;
        }
        if byte.is_ascii_lowercase() {
            byte ^= 0x20;
        }
        crc = r32(table + ((byte as u32 ^ (crc & 0xff)) as u64) * 4) ^ (crc >> 8);
        at += 1;
    }
    (*c).set_w(0, crc);
});

// CReferences::Init: 800 references of 16 bytes chained into the free list
single!(G_35db2c, |_c| {
    let table = got(0x7fa200);
    w64(got(0x7fa1f8), table);
    for i in 0..800u64 {
        w64(table + i * 16, if i < 799 { table + (i + 1) * 16 } else { 0 });
        w64(table + i * 16 + 8, 0);
    }
});

// CRenderer::ClearForFrame: the counts to zero and every link of the sorted list back to the free list
single!(G_35e264, |_c| {
    let list = G + 0x862fd8;
    for slot in [0x7fa208, 0x7fa210, 0x7fa218] {
        w32(got(slot), 0);
    }
    loop {
        let link = r64(list);
        if link == list + 8 {
            break;
        }
        let (previous, next) = (r64(link + 0x10), r64(link + 0x18));
        w64(next + 0x10, previous);
        let (previous, next) = (r64(link + 0x10), r64(link + 0x18));
        w64(previous + 0x18, next);
        let first = r64(list + 0x40);
        w64(link + 0x18, first);
        let first = r64(list + 0x40);
        w64(first + 0x10, link);
        w64(link + 0x10, list + 0x28);
        w64(list + 0x40, link);
    }
});

// CShadows::StoreShadowToBeRendered(type, texture, position, four floats, short, three bytes, float, flag, float,
// flag on the stack, float, flag on the stack)
single!(G_492fb0, |c| {
    if r8(got(0x7f9880)) != 0 {
        return;
    }
    let count = got(0x7fc2f0);
    let n = r16(count);
    if n > 0x2f {
        return;
    }
    let sp = (*c).x[31];
    let mut bits = if r8(sp) & 1 != 0 { 4 } else { 0 };
    bits |= ((*c).w(7) & 1) as u8;
    let last = r8(sp + 8) & 1;
    let e = got(0x7fc2f8) + n as u64 * 0x40;
    w16(count, n + 1);
    w8(e + 0x3a, (*c).w(0) as u8);
    let old = r8(e + 0x3e);
    w64(e + 0x30, (*c).x[1]);
    let position = (*c).x[2];
    for o in [0, 4, 8] {
        copy32(e + o, position + o);
    }
    let fourth = r32(position + 0xc);
    for i in 0..4 {
        wf32(e + 0x10 + i * 4, (*c).s(i as usize));
    }
    w16(e + 0x38, (*c).w(3) as u16);
    w8(e + 0x3b, (*c).w(4) as u8);
    w8(e + 0x3c, (*c).w(5) as u8);
    w8(e + 0x3d, (*c).w(6) as u8);
    wf32(e + 0x20, (*c).s(4));
    w8(e + 0x3e, old & 0xfa | bits);
    wf32(e + 0x24, (*c).s(5));
    w8(e + 0x3f, last);
    wf32(e + 0x28, (*c).s(6));
    w32(e + 0xc, fourth);
});

// CTheCarGenerators::CreateCarGenerator(x, y, z, angle, model, ...): the new index, or the last one when full
single!(G_4e7d44, |c| {
    let count = got(0x7fcc40);
    let n = ri32(count);
    if n > 0x1f3 {
        (*c).set_w(0, (n - 1) as u32);
        return;
    }
    let e = got(0x7fb418).wrapping_add((n as i64 * 0x30) as u64);
    w32(count, n.wrapping_add(1) as u32);
    for i in 0..4 {
        wf32(e + 4 + i * 4, (*c).s(i as usize));
    }
    w32(e, (*c).w(0));
    let time = r32(got(0x7f9208));
    w16(e + 0x14, (*c).w(1) as u16);
    w16(e + 0x16, (*c).w(2) as u16);
    for (o, r) in [(0x18, 3), (0x19, 4), (0x1a, 5)] {
        w8(e + o, (*c).w(r) as u8);
    }
    w16(e + 0x1c, (*c).w(6) as u16);
    w16(e + 0x1e, (*c).w(7) as u16);
    w32(e + 0x20, time.wrapping_add(1));
    w32(e + 0x24, u32::MAX);
    w16(e + 0x2a, 0);
    w8(e + 0x2c, 0);
    w8(e + 0x28, 0);
    (*c).set_w(0, n as u32);
});

// CVehicleToEffect::CVehicleToEffect(CVehicleToEffect const &)
single!(G_448ee4, |c| {
    let (this, from) = ((*c).x[0], (*c).x[1]);
    let constant = (r64(G + 0x235bc0), r64(G + 0x235bc8));
    for o in [8, 0x48, 0x88, 0xc8] {
        w64(this + o, constant.0);
        w64(this + o + 8, constant.1);
    }
    w64(this, r64(from));
    for block in [0, 0x40, 0x80, 0xc0] {
        let (to, from) = (this + block, from + block);
        for o in 0x18..0x1d {
            w8(to + o, r8(from + o));
        }
        for o in [8, 0xc, 0x10, 0x14] {
            copy32(to + o, from + o);
        }
        let (a, b) = (r32(from + 0x34), r64(from + 0x2c));
        w32(to + 0x34, a);
        w64(to + 0x2c, b);
        let (a, b) = (r32(from + 0x28), r64(from + 0x20));
        w32(to + 0x28, a);
        w64(to + 0x20, b);
        w8(to + 0x38, r8(from + 0x38));
    }
});

// CWaterCannons::Init
single!(G_4b4cc0, |_c| {
    let colours = G + 0x9bea40;
    w64(colours, r64(G + 0x233c50));
    w64(colours + 8, r64(G + 0x233c58));
    w64(colours + 0x10, r64(G + 0x232978));
    let pair = r64(G + 0x2326f8);
    for (o, v) in [(0x20, 0), (0x40, pair), (0x60, 0), (0x80, pair)] {
        w64(colours + o, v);
    }
    let time = r32(got(0x7f9208));
    let cannons = got(0x7f9270);
    for at in [0, 0x210, 0x430] {
        w64(cannons + at, 0);
    }
    for cannon in [0, 0x220, 0x440] {
        w16(cannons + cannon + 8, 0);
        w32(cannons + cannon + 0xc, time);
    }
    for at in [0x218, 0x438, 0x650] {
        w64(cannons + at, 0);
        w64(cannons + at + 8, 0);
    }
});

// CWindModifiers::RegisterOne(CVector, int): only within 100 of the camera, 16 at most
single!(G_4b7858, |c| {
    let count = got(0x7f9a78);
    let n = ri32(count);
    if n > 0xf {
        return;
    }
    let (at, kind) = ((*c).x[0], (*c).w(1));
    let camera = got(0x7f9190);
    let dx = rf32(at) - rf32(camera + 0x30);
    let dy = rf32(at + 4) - rf32(camera + 0x34);
    let dz = rf32(at + 8) - rf32(camera + 0x38);
    if !(sqrt(fma(dz, dz, fma(dx, dx, dy * dy))) < 100.0) {
        return;
    }
    let e = got(0x7fc880).wrapping_add((n as i64 * 0x14) as u64);
    w32(count, n.wrapping_add(1) as u32);
    for o in [0, 4, 8] {
        copy32(e + o, at + o);
    }
    let fourth = r32(at + 0xc);
    w32(e + 0x10, kind);
    w32(e + 0xc, fourth);
});

// cHSV::cHSV(CRGBA const &)
single!(G_46c54c, |c| {
    let (this, colour) = ((*c).x[0], (*c).x[1]);
    let (r, g, b) =
        (r8(colour) as f32 / 255.0, r8(colour + 1) as f32 / 255.0, r8(colour + 2) as f32 / 255.0);
    let low = if r < g { r } else { g };
    let low = if low < b { low } else { b };
    let high = if r > g { r } else { g };
    let high = if high > b { high } else { b };
    wf32(this + 8, high);
    if high == 0.0 {
        w32(this + 4, 0);
        wf32(this, -1.0);
        return;
    }
    let range = high - low;
    wf32(this + 4, range / high);
    let sector = if high == r {
        (g - b) / range
    } else if high == g {
        (b - r) / range + 2.0
    } else {
        (r - g) / range + 4.0
    };
    let hue = sector * 60.0;
    wf32(this, if hue < 0.0 { hue + 360.0 } else { hue });
});

// cJoyPad::Open: clears the state unless already open
single!(G_2d1ee0, |c| {
    let this = (*c).x[0];
    let open = r8(this);
    if open == 0 {
        for i in 0..12 {
            w64(this + 4 + i * 8, 0);
        }
    }
    (*c).x[0] = (open != 0) as u64;
});

// COcclusion::OccluderHidesBehind(CActiveOccluder *, CActiveOccluder *): both ends of every line of the first lie
// inside every line of the second
single!(G_489720, |c| {
    let (a, b) = ((*c).x[0], (*c).x[1]);
    let (n, m) = (ri32(a + 0x78).max(0) as u64, ri32(b + 0x78).max(0) as u64);
    let hides = (0..n).all(|i| {
        let line = a + i * 0x14;
        (0..m).all(|j| {
            let other = b + j * 0x14;
            let (x, y) = (rf32(line), rf32(line + 4));
            let (ox, oy) = (rf32(other), rf32(other + 4));
            let (dx, dy) = (rf32(other + 8), rf32(other + 0xc));
            if fma(x - ox, dy, dx * -(y - oy)) < 0.0 {
                return false;
            }
            let length = rf32(line + 0x10);
            let end_y = fma(rf32(line + 0xc), length, y) - oy;
            let end_x = fma(rf32(line + 8), length, x) - ox;
            !(fma(end_x, dy, dx * -end_y) < 0.0)
        })
    });
    (*c).x[0] = hides as u64;
});

// CMenuManager::HandleMapInput: takes the pointer position over to the menu
single!(G_5342a0, |c| {
    let this = (*c).x[0];
    let input = r64(got(0x7fa170));
    let zoom = rf32(input + 0x74);
    if zoom != 1.0 {
        wf32(this + 0x1c, fma(zoom + -1.0, f32::from_bits(0x438b_aaab), 162.0));
    }
    wf32(this + 0x20, rf32(input + 0x6c) * 640.0 / 640.0);
    wf32(this + 0x24, rf32(input + 0x70) * 450.0 / 448.0);
});

// CMenuManager::GetCurrentLabelValueSlider(int): -1 for entries that are not sliders
single!(G_534560, |c| {
    let (this, entry) = ((*c).x[0], (*c).w(1) as i32);
    let screen = ri32(this + 0x110) as i64;
    let e = got(0x7fd2f8).wrapping_add((screen * 0x8cc + entry as i64 * 0x14) as u64);
    let whole = |slot| r32(got(slot)) as i32 as f32;
    let value = match r32(e + 0x34) {
        0xb => whole(0x7fbf50),
        0xd => whole(0x7fd388),
        0xe => whole(0x7fd380),
        0x6d => whole(0x7fd2e8),
        0x57 => rf32(got(0x7fd3c0)),
        0x58 => rf32(got(0x7fd3e8)),
        _ => -1.0,
    };
    (*c).set_s(0, value);
});

// CHud::SetBigMessage(wchar *, unsigned short style): ignored while a message of that style is on screen
single!(G_48549c, |c| {
    let (text, style) = ((*c).x[0], (*c).w(1) as u16);
    if rf32(got(0x7fbdc0) + style as u64 * 4) != 0.0 {
        return;
    }
    let row = style as u64 * 0x200;
    let shown = got(0x7f91f0) + row;
    let last = got(0x7fbf18) + row;
    let mut n = 0u64;
    while n < 0x100 {
        let mut ch = r16(text + n * 2);
        if ch == 0 {
            break;
        }
        if style == 5 {
            if ch != r16(last + n * 2) {
                w32(got(0x7fbe38), 0);
                w16(got(0x7fbde8), 0);
                ch = r16(text + n * 2);
            }
            w16(shown + n * 2, ch);
            w16(last + n * 2, r16(text + n * 2));
        } else {
            w16(shown + n * 2, ch);
        }
        n += 1;
    }
    if style != 5 {
        w16(text, 0);
    }
    w16(shown + n * 2, 0);
    w16(last + n * 2, 0);
});

// CParticleObject: 70 objects of 0xb0 bytes; next at 0x60, previous at 0x68, state at 0x88 (3: free)
// CParticleObject::Initialise
single!(G_40fffc, |_c| {
    let first = G + 0x8b2930;
    w64(first + 0x118, first);
    w64(got(0x7fb448), 0);
    w64(got(0x7fb450), 0);
    w64(got(0x7fb558), first);
    w64(first + 0x60, first + 0xb0);
    w64(first + 0x68, 0);
    w16(first + 0x88, 3);
    for k in 1..=68u64 {
        let object = first + k * 0xb0;
        w16(object + 0x88, 3);
        w64(object + 0x60, object + 0xb0);
        w64(object + 0x118, object);
    }
    w64(first + 69 * 0xb0 + 0x60, 0);
    w16(first + 69 * 0xb0 + 0x88, 3);
});
// CParticleObject::RemoveObject: from the list of its state (1 or 2) to the free list
single!(G_410654, |c| {
    let this = (*c).x[0];
    let head = match r16(this + 0x88) {
        1 => 0x7fb448,
        2 => 0x7fb450,
        _ => return,
    };
    let (next, previous) = (r64(this + 0x60), r64(this + 0x68));
    if previous == 0 {
        w64(got(head), next);
        if next != 0 {
            w64(next + 0x68, 0);
        }
    } else if next == 0 {
        w64(previous + 0x60, 0);
    } else {
        w64(next + 0x68, previous);
        let (next, previous) = (r64(this + 0x60), r64(this + 0x68));
        w64(previous + 0x60, next);
    }
    let free = got(0x7fb558);
    let old = r64(free);
    w64(free, this);
    w64(this + 0x60, old);
    w64(this + 0x68, 0);
    if old != 0 {
        w64(old + 0x68, this);
    }
    w16(this + 0x88, 3);
});
