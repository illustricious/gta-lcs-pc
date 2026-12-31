//! Road blocks, script spheres, set pieces, object data, antennas, coronas, occluders, shadows and skid marks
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
const MODEL_COUNT: u64 = 0x7f8fa0;
const MODELS: u64 = 0x7f8fb0;
const TIME_MS: u64 = 0x7f9208;
const SHADOWS: u64 = 0x7fc2e8;

unsafe fn global(slot: u64) -> u64 {
    r64(G + slot)
}
unsafe fn vector(to: u64, from: u64) {
    for o in [0, 4, 8, 12] {
        w32(to + o, r32(from + o));
    }
}

// CRoadBlocks::Init
single!(G_3daaf8, |_c| {
    let paths = r64(global(0x7f9338));
    let count = r32(paths + 0x2c) as i32;
    let total = global(0x7fb220);
    w16(total, 0);
    if count >= 1 {
        let (ids, flags) = (global(0x7fb228), global(0x7fb230));
        let mut n = 0u32;
        for i in 0..count as u64 {
            let node = r16(r64(paths) + 0x10 + i * 0x14);
            if node & 0x80 != 0 && node & 0xf == 2 && (n as i16) <= 0x12b {
                let at = n as i16 as i64;
                n = n.wrapping_add(1);
                w16(ids.wrapping_add((at * 2) as u64), i as u16);
                w8(flags.wrapping_add(at as u64), 1);
                w16(total, n as u16);
            }
        }
    }
    let blocks = global(0x7fb238);
    for i in 0..16 {
        w8(blocks + 0x20 + i * 0x24, 0);
    }
});
// CTheScripts::AddScriptSphere(unsigned, CVector, float): without a free slot the last one is taken over
single!(G_3f2bc8, |c| {
    let (id, centre) = ((*c).x[0] as u32, (*c).x[1]);
    let radius = (*c).s(0);
    let table = global(0x7fb378);
    let k = (0..16u64).find(|&k| r8(table + k * 0x1c) == 0).unwrap_or(16);
    let e = table + k * 0x1c;
    w8(e, 1);
    w32(e + 4, id.wrapping_add(k as u32));
    let used = r16(e + 2) as u32;
    let next = if used >= 0xfffe { 1 } else { used + 1 };
    vector(e + 8, centre);
    wf32(e + 0x18, radius);
    w16(e + 2, next as u16);
    (*c).x[0] = (k as u32 | next << 16) as u64;
});
// CRope::CRope
single!(G_362f6c, |c| {
    let this = (*c).x[0];
    let identity = (r64(G + 0x235bc0), r64(G + 0x235bc8));
    for i in 0..64 {
        w64(this + 0x14 + i * 16, identity.0);
        w64(this + 0x1c + i * 16, identity.1);
    }
});
// CSetPieces::AddOne(unsigned char type, CVector2D x6)
single!(G_40a4f0, |c| {
    let count = global(0x7fb508);
    let n = r32(count) as i32;
    if n > 0x5f {
        return;
    }
    let e = global(0x7fb518).wrapping_add((n as i64 * 0x38) as u64);
    let s = |i: usize| (*c).s(i);
    let (low_x, high_x) = (if s(0) < s(2) { s(0) } else { s(2) }, if s(0) > s(2) { s(0) } else { s(2) });
    let (low_y, high_y) = (if s(1) < s(3) { s(1) } else { s(3) }, if s(1) > s(3) { s(1) } else { s(3) });
    w32(count, n.wrapping_add(1) as u32);
    w8(e, (*c).x[0] as u8);
    for (o, v) in [(0x10, high_x), (8, low_x), (0xc, low_y), (0x14, high_y)] {
        wf32(e + o, v);
    }
    for (o, v) in [(0x18, s(4)), (0x1c, s(5)), (0x28, s(6)), (0x2c, s(7))] {
        wf32(e + o, v);
    }
    let sp = (*c).x[31];
    for (o, from) in [(0x20, 0), (0x24, 4), (0x30, 8), (0x34, 12)] {
        w32(e + o, r32(sp + from));
    }
});
// CObjectData::SetObjectData(int model, CObject &)
single!(G_40f400, |c| {
    let (model, object) = ((*c).x[0] as i32, (*c).x[1]);
    let mut info = 0;
    if model >= 0 && r32(global(MODEL_COUNT)) as i32 > model {
        info = r64(r64(global(MODELS)) + model as u64 * 8);
    }
    let id = r16(info + 0x3a);
    if id == 0xffff {
        return;
    }
    let e = r64(global(0x7fa8a0)).wrapping_add((id as i16 as i64 * 32) as u64);
    for (from, to) in [(0, 0xf0), (4, 0xf4), (8, 0xfc), (0xc, 0x100), (0x10, 0x104), (0x14, 0x1f0), (0x18, 0x1fc)] {
        w32(object + to, r32(e + from));
    }
    for i in 0..3 {
        w8(object + 0x200 + i, r8(e + 0x1c + i));
    }
    if rf32(e) >= f32::from_bits(0x47c34f00) {
        let flags = r16(object + 0x182);
        let entity = r64(object + 0x58);
        w16(object + 0x182, flags & !0xe | 0xc);
        w64(object + 0x58, entity | 0x40000);
    }
});
// CPedAttractor::IsRegisteredWithPed(CPed *) const
single!(G_44ab84, |c| {
    let (this, ped) = ((*c).x[0], (*c).x[1]);
    let listed = |from: u64| {
        let (begin, end) = (r64(this + from), r64(this + from + 8));
        let bytes = end.wrapping_sub(begin);
        let count = (bytes >> 3) as u32;
        count as i32 >= 1 && (0..count as u64).any(|i| r64(begin + i * 8) == ped)
    };
    (*c).x[0] = (listed(0x10) || listed(0x28)) as u64;
});
// CAntennas::Update
single!(G_469364, |_c| {
    let antennas = global(0x7fb8d0);
    for i in 0..8 {
        let a = antennas + i * 0xd8;
        if r8(a) == 1 && r8(a + 1) == 0 {
            w8(a, 0);
        }
        w8(a + 1, 0);
    }
});
// CCoronas::UpdateCoronaCoors(unsigned long, CVector const &, float range, float)
single!(G_46e2a0, |c| {
    let (id, position) = ((*c).x[0], (*c).x[1]);
    let (range, angle) = ((*c).s(0), (*c).s(1));
    let camera = global(0x7f9190);
    let dy = rf32(camera + 0x34) - rf32(position + 4);
    let dx = rf32(camera + 0x30) - rf32(position);
    if fma(dx, dx, dy * dy) > range * range {
        return;
    }
    let table = global(0x7fba50);
    let Some(e) = (0..56u64).map(|i| table + i * 0x78).find(|&e| r64(e + 0x10) == id) else {
        return;
    };
    if r8(e + 0x40) != 0 {
        vector(e, position);
        wf32(e + 0x2c, angle);
    } else {
        w64(e + 0x10, 0);
    }
});
// CActiveOccluder::IsPointWithinOcclusionArea(float x, float y, float margin): inside all of its lines
single!(G_489c9c, |c| {
    let this = (*c).x[0];
    let (x, y, margin) = ((*c).s(0), (*c).s(1), (*c).s(2));
    let count = r32(this + 0x78) as i32;
    let inside = (0..count.max(0) as u64).all(|k| {
        let line = this + k * 0x14;
        let d = fma(x - rf32(line), rf32(line + 0xc), rf32(line + 8) * -(y - rf32(line + 4)));
        !(d < margin)
    });
    (*c).x[0] = inside as u64;
});
// CShadows::AddPermanentShadow
single!(G_49265c, |c| {
    let table = global(SHADOWS);
    let Some(e) = (0..48u64).map(|i| table + i * 0x40).find(|&e| r8(e + 0x3a) == 0) else {
        return;
    };
    let (kind, texture, position) = ((*c).x[0] as u8, (*c).x[1], (*c).x[2]);
    w8(e + 0x3a, kind);
    w64(e + 0x30, texture);
    for o in [0, 4, 8] {
        w32(e + o, r32(position + o));
    }
    let w = r32(position + 0xc);
    for i in 0..4 {
        wf32(e + 0x10 + i * 4, (*c).s(i as usize));
    }
    let time = r32(global(TIME_MS));
    w16(e + 0x38, (*c).x[3] as u16);
    for i in 0..3 {
        w8(e + 0x3b + i, (*c).x[4 + i as usize] as u8);
    }
    wf32(e + 0x20, (*c).s(4));
    w32(e + 0xc, w);
    w32(e + 0x28, time);
    w32(e + 0x2c, (*c).x[7] as u32);
});
// CShadows::CalcPedShadowValues(CVector, float *x6)
single!(G_495fc0, |c| {
    let v = (*c).x[0];
    let out: [u64; 6] = core::array::from_fn(|i| (*c).x[1 + i]);
    wf32(out[0], -rf32(v));
    let y = rf32(v + 4);
    wf32(out[1], -y);
    let back = rf32(out[0]);
    let length = sqrt(fma(back, back, y * y));
    let stretch = (length + 1.0) / length;
    wf32(out[0], back * stretch);
    wf32(out[1], rf32(out[1]) * stretch);
    wf32(out[2], -rf32(v + 4) / length);
    wf32(out[3], rf32(v) / length);
    wf32(out[4], -rf32(v));
    wf32(out[5], -rf32(v + 4));
    for p in out {
        wf32(p, rf32(p) * 0.5);
    }
});
// CShadows::TidyUpShadows
single!(G_496454, |_c| {
    let table = global(SHADOWS);
    for i in 0..48 {
        w8(table + 0x3a + i * 0x40, 0);
    }
});
// CSkidmarks::Update: finished marks fade out, then their slot is freed
single!(G_497804, |_c| {
    let time = r32(global(TIME_MS));
    let marks = global(0x7fc350);
    let ahead = r64(G + 0x232f38);
    let later = |add: u32| time.wrapping_add(add);
    for i in 0..32 {
        let fresh = marks + 0x19b + i * 0x1a0;
        let state = r8(fresh - 1);
        if state == 2 {
            if time > r32(fresh - 0xb) {
                w8(fresh - 1, 0);
            }
        } else if state == 1 && r8(fresh) == 0 {
            let points = r16(fresh - 3);
            w8(fresh - 1, 2);
            if points as i16 <= 3 {
                w32(fresh - 0xf, later(2500));
                w32(fresh - 0xb, later(5000));
            } else if points <= 8 {
                w32(fresh - 0xf, later(5000));
                w32(fresh - 0xb, later(ahead as u32));
            } else {
                w32(fresh - 0xf, later(ahead as u32));
                w32(fresh - 0xb, later((ahead >> 32) as u32));
            }
        }
        w8(fresh, 0);
    }
});
// CVehicleModelInfo::GetMaximumNumberOfPassengersFromNumberOfDoors(int)
single!(G_4b38d8, |c| {
    let model = (*c).x[0] as i32;
    let valid = model >= 0 && r32(global(MODEL_COUNT)) as i32 > model;
    let info = if valid { r64(r64(global(MODELS)) + model as u64 * 8) } else { 0 };
    let doors = if r32(info + 0x5c) == 1 {
        (*c).x[0] = 0;
        return;
    } else {
        match model {
            0xd5 => 1,
            0xc5 => 3,
            0x8a => 2,
            _ => r8(info + 0x68) as u32,
        }
    };
    (*c).x[0] = if doors == 0 {
        (model != 0xa9) as u64
    } else if model == 0xa5 {
        8
    } else {
        (doors - 1) as u64
    };
});
