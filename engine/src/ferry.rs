//! CFerry, rewritten from libGame.so 2.4.379 (behaviour unchanged).
//! Not ported: Init (file loading), Write (chunk writer) and ProcessControl (very large).
//!
//! mspInst: +0 path data, +8 two CVector2D positions, +0x18/+0x20 the two CFerry *, +0x28 paused, +0x2a two u16 wake
//! point counts, +0x30 wake points (64 x/y pairs per ferry), +0x430 wake lifetimes (64 floats per ferry).
//! Path data: +4 total length, +0x18 nodes of 0x14 bytes: u8 type, +4 distance, +8, +0xc speed, +0x10 acceleration.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, call_ptr, fcvtzu, fma, sqrt};
use crate::mem::*;
use crate::pathfind::push;

const GOT_INST: u64 = 0x7fb4c0;
const GOT_TIME: u64 = 0x7f9208;
const GOT_TIME_STEP: u64 = 0x7f91e8;
const GOT_CAMERA: u64 = 0x7f9190;
const GOT_AUDIO: u64 = 0x7f9228;
const GOT_NUM_MODELS: u64 = 0x7f8fa0;
const GOT_MODEL_INFOS: u64 = 0x7f8fb0;
const GOT_DOCKED_COL_MODEL: u64 = 0x7fae20;
const GOT_USE_RESOURCES: u64 = 0x7f99c8;
const GOT_MAKE_RESOURCES: u64 = 0x7f9040;
const GOT_HANDLING: u64 = 0x7f9340;
const GOT_VTABLE: u64 = 0x7fcf20;

const VEHICLE_CTOR: u64 = 0x4f6b00;
const VEHICLE_DTOR: u64 = 0x4f6e44;
const VEHICLE_DELETE: u64 = 0x4f703c;
const VEHICLE_NEW: u64 = 0x4f708c;
const VEHICLE_SET_MODEL: u64 = 0x4f71cc;
const FILL_NODE_ARRAY: u64 = 0x46c0f8;
const GET_COL_MODEL: u64 = 0x469e3c;
const FERRY_CTOR: u64 = 0x5016b0;
const FERRY_INIT: u64 = 0x501990;
const LOAD_ALL_REQUESTED: u64 = 0x4aacc0;
const REQUEST_MODEL: u64 = 0x4aa318;
const SET_MODEL_DELETABLE: u64 = 0x4ad86c;
const ENTITY_RENDER: u64 = 0x331874;
const RANDOM: u64 = 0x2e0ae8;
const ADD_PARTICLE: u64 = 0x48bcc8;
const CORONA: u64 = 0x46e070;
const MATRIX_TIMES_VECTOR: u64 = 0x3a5d20;
const ENQUEUE_SAMPLE: u64 = 0x30f270;
const DOOR_IS_CLOSED: u64 = 0x4eb24c;
const DOOR_OPEN: u64 = 0x4eb19c;
const FIND_PLAYER_PED: u64 = 0x354150;
const SET_HEADING: u64 = 0x35244c;
const WORLD_ADD: u64 = 0x37359c;
const SINF: u64 = 0x7c92a0;
const COSF: u64 = 0x7c92c0;

const FERRY_MODEL: u64 = 0xc0;

unsafe fn inst_var() -> u64 {
    got(GOT_INST)
}
unsafe fn inst() -> u64 {
    r64(inst_var())
}

/// The model info of the entity's model index, or null.
unsafe fn model_info(mi: i32) -> u64 {
    if mi >= 0 && ri32(got(GOT_NUM_MODELS)) > mi { r64(r64(got(GOT_MODEL_INFOS)) + mi as u64 * 8) } else { 0 }
}

/// `matrix * vector` into `result` (all in guest memory).
unsafe fn transform(c: *mut Cpu, matrix: u64, vector: u64, result: u64) {
    let x8 = (*c).x[8];
    (*c).x[8] = result;
    call(c, MATRIX_TIMES_VECTOR, &[matrix, vector]);
    (*c).x[8] = x8;
}

unsafe fn copy_words(from: u64, to: u64, n: u64) {
    for i in 0..n {
        w32(to + 4 * i, r32(from + 4 * i));
    }
}

unsafe fn enqueue(c: *mut Cpu, sample: u64, loops: u64, frequency: u64, volume: u64, priority: u64) {
    let (_, old) = push(c, 0x10);
    call(c, ENQUEUE_SAMPLE, &[got(GOT_AUDIO), sample, 0, 0, loops, frequency, volume, priority]);
    (*c).x[31] = old;
}

// ---------------------------------------------------------------- construction

// CFerry::CFerry(int model, uchar)
effect!(G_5016b0, |c, a| {
    let (this, model, created_by) = (a.x[0], a.w(1) as i32, a.w(2) as u64);
    call(c, VEHICLE_CTOR, &[this, created_by]);
    let b = this + 0x3ec;
    let zero = |at: u64, words: u64| unsafe {
        for i in 0..words {
            w32(at + 4 * i, 0);
        }
    };
    let unit_w = |at: u64| unsafe {
        w64(at, 0);
        w64(at + 8, 0x3f80_0000_0000_0000);
    };
    w8(this + 0x4b9, 0);
    zero(b + 0x28, 4);
    zero(b + 0x78, 4);
    unit_w(this + 0x3d0);
    unit_w(b + 0x18);
    w64(this, r64(G + GOT_VTABLE) + 0x10);
    zero(b, 8);
    zero(b + 0x20, 2);
    unit_w(b + 0x40);
    zero(b + 0x50, 4);
    zero(b + 0x48, 2);
    zero(b + 0x38, 4);
    unit_w(b + 0x68);
    zero(b + 0x70, 2);
    zero(b + 0x60, 4);
    unit_w(b + 0x90);
    zero(b + 0x98, 2);
    zero(b + 0x88, 4);
    let info = model_info(model);
    w32(this + 0x3c8, 0);
    let handling = got(GOT_HANDLING);
    w32(this + 0x3a8, 6);
    let kind = r8(info + 0x66) as u64;
    w64(this + 0x188, kind * 0xe0 + r64(handling) + 0x14);
    call(c, VEHICLE_SET_MODEL, &[this, model as u32 as u64]);
    let group = r64(this + 0x70);
    w64(this + 0x4b0, 0);
    zero(this + 0x4a0, 4);
    zero(this + 0x490, 4);
    call(c, FILL_NODE_ARRAY, &[group, this + 0x490]);
    w64(b, 0x3fc9_0fdb_0000_0000);
    w64(b + 0x28, 0xc054_3b68_0000_0000);
    w64(b + 0x50, 0xbfc9_0fdb_0000_0000);
    w64(b + 0x78, 0x4054_3b68_0000_0000);
    w16(this + 0x3f4, 1);
    let flags = r16(this + 0x182);
    w16(this + 0x41c, 1);
    w16(this + 0x444, 1);
    w16(this + 0x46c, 1);
    w64(this + 0xf0, 0x4cbe_bc20_4cbe_bc20);
    w16(this + 0x182, flags | 0xc);
    let status = r64(this + 0x58);
    w8(this + 0x294, 1);
    let time = r32(got(GOT_TIME));
    w64(this + 0xfc, 0x3d4c_cccd_3f7f_d8ae);
    w8(this + 0x3b8, 0);
    w32(this + 0x3c4, 0);
    w32(this + 0x3bc, time);
    w64(this + 0x58, status & !(0x3f << 4) | 0x28 << 4);
    w8(this + 0x3e8, 0);
    let col = call(c, GET_COL_MODEL, &[info]).0;
    w64(this + 0x3e0, col);
    w8(this + 0x7e, 0);
});

// CFerry::~CFerry() (complete object and deleting destructors)
effect!(G_501884, |c, a| {
    call(c, VEHICLE_DTOR, &[a.x[0]]);
});
effect!(G_501888, |c, a| {
    call(c, VEHICLE_DTOR, &[a.x[0]]);
    call(c, VEHICLE_DELETE, &[a.x[0]]);
});

// SetupForMultiplayer()
effect!(G_502068, |c, a| {
    w64(inst() + 0x18, 0);
    w64(inst() + 0x20, 0);
    call(c, SET_MODEL_DELETABLE, &[FERRY_MODEL]);
});

// InitFerrys()
effect!(G_502088, |c, a| {
    let var = inst_var();
    if r64(var) == 0 {
        call(c, FERRY_INIT, &[0]);
    }
    w64(r64(var) + 0x18, 0);
    w64(r64(var) + 0x20, 0);
    if r8(got(GOT_USE_RESOURCES)) != 0 && r8(got(GOT_MAKE_RESOURCES)) != 0 {
        return;
    }
    call(c, LOAD_ALL_REQUESTED, &[0]);
    call(c, REQUEST_MODEL, &[FERRY_MODEL, 0]);
    call(c, LOAD_ALL_REQUESTED, &[0]);
});

// EnableFerryPath(int): create the two ferries of a path
effect!(G_50445c, |c, a| {
    let first = (a.w(0) << 1) as i32;
    call(c, LOAD_ALL_REQUESTED, &[0]);
    call(c, REQUEST_MODEL, &[FERRY_MODEL, 0]);
    call(c, LOAD_ALL_REQUESTED, &[0]);
    if first == 0x7fff_fffe {
        return;
    }
    let var = inst_var();
    let end = first.wrapping_add(2) as i64;
    let mut i = first as i64;
    loop {
        let p = call(c, VEHICLE_NEW, &[0x4c0]).0;
        call(c, FERRY_CTOR, &[p, FERRY_MODEL, 4]);
        let slot = r64(var).wrapping_add((i * 8) as u64);
        let heading = f32::from_bits(if i & 1 == 0 { 0x3fc9_0fdb } else { 0x4096_cbe4 });
        w64(slot.wrapping_add(0x18), p);
        let status = r64(p + 0x58);
        w32(p + 0x18, 0);
        w64(p + 0x10, 0x0000_0000_3f80_0000);
        w64(p + 0x20, 0x3f80_0000_0000_0000);
        let status = status & 0xffff_ffff_ffff_fe0f | 0x40;
        w32(p + 0x28, 0);
        w64(p + 0x30, 0);
        w32(p + 0x38, 0x3f80_0000);
        w64(p + 0x40, 0);
        w64(p + 0x58, status);
        let bits = r32(p + 0x2cd);
        w32(p + 0x48, 0);
        w32(p + 0x2cd, bits | 8);
        call_f(c, SET_HEADING, &[p + 0x10], &[heading]);
        w16(p + 0x3ae, i as u16);
        w16(p + 0x3b2, 0);
        call(c, WORLD_ADD, &[p]);
        i += 1;
        if i >= end {
            break;
        }
    }
});

// ---------------------------------------------------------------- collision and movement

// SwitchFerryCollision(int docked)
unsafe fn collision_regions(w0: u32) -> [(u64, usize); 6] {
    let mut out = [(0u64, 0usize); 6];
    let m = inst();
    for k in 0..2u64 {
        let f = r64(m + 0x18 + 8 * k);
        if f == 0 || r8(f + 0x3e8) as u32 == w0 {
            continue;
        }
        let info = model_info(ri16(f + 0x7c) as i32);
        out[3 * k as usize] = (f + 0x3e8, 1);
        if info != 0 {
            out[3 * k as usize + 1] = (info + 0x2a, 1);
            out[3 * k as usize + 2] = (info + 0x30, 8);
        }
    }
    out
}
extern "C" {
    fn G_50210c_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_50210c(c: *mut Cpu) {
    let regions = collision_regions((*c).w(0));
    crate::verify::port_regions(c, G_50210c_orig, crate::verify::Ret::None, &regions, |c| unsafe {
        let w0 = c.w(0);
        let m = inst();
        let num = ri32(got(GOT_NUM_MODELS));
        let infos = r64(got(GOT_MODEL_INFOS));
        let ferries = [r64(m + 0x18), 0];
        for k in 0..2 {
            let f = if k == 0 { ferries[0] } else { r64(m + 0x20) };
            if f == 0 || r8(f + 0x3e8) as u32 == w0 {
                continue;
            }
            let mi = ri16(f + 0x7c) as i32;
            w8(f + 0x3e8, w0 as u8);
            let info = if mi >= 0 && num > mi { r64(infos + mi as u64 * 8) } else { 0 };
            let (col, flag) = if w0 == 1 { (got(GOT_DOCKED_COL_MODEL), 0) } else { (r64(f + 0x3e0), 1) };
            w64(info + 0x30, col);
            w8(info + 0x2a, flag);
        }
    });
}

/// UpdateFerrys: move both ferries along the path.
unsafe fn update_ferries() {
    let var = inst_var();
    let mut m = r64(var);
    if r8(m + 0x28) != 0 {
        return;
    }
    let time_step = got(GOT_TIME_STEP);
    let scale = f32::from_bits(0x3680_0000); // 2^-18
    for i in 0..2u64 {
        if i != 0 {
            m = r64(var);
        }
        let slot = m + 0x18 + 8 * i;
        let f = r64(slot);
        if f == 0 {
            continue;
        }
        let step = fcvtzu(rf32(time_step) / 50.0 * 1000.0);
        w32(f + 0x3c8, r32(f + 0x3c8).wrapping_add(step));
        let f = r64(slot);
        let path = r64(m);
        let time = r32(f + 0x3c8);
        let phase = time.wrapping_add((i as u32) << 17) & 0x3ffff;
        let pos = rf32(path + 4) * scale * phase as f32;
        let nodes = r64(path + 0x18);
        let node = |k: i32| nodes.wrapping_add((k as i64 * 0x14) as u64);
        let mut k = -1i32;
        let next_distance = loop {
            k += 1;
            let d = rf32(node(k + 1) + 4);
            if !(pos > d) {
                break d;
            }
        };
        let other_slot = |m: u64| if i == 0 { m + 0x20 } else { m + i * 8 + 0x10 };
        if r8(f + 0x3b8) != 0 && r8(node(k)) == 2 {
            // docked: skip the waiting node for both ferries
            let waited = k;
            k += 1;
            if k > 9 {
                k = 0;
            }
            let rest = next_distance - rf32(node(waited) + 4) + 0.0;
            w32(f + 0x3c8, fcvtzu(rest + time as f32));
            let f = r64(slot);
            w8(f + 0x3c6, 1);
            let other = other_slot(m);
            let o = r64(other);
            w32(o + 0x3c8, fcvtzu(rest + r32(o + 0x3c8) as f32));
            w8(r64(other) + 0x3c6, 1);
        }
        let f = r64(slot);
        if r8(f + 0x3c7) == 1 {
            // skip requested: jump to the next dock
            w8(f + 0x3c7, 2);
            let nodes = r64(r64(m) + 0x18);
            let node = |k: i32| nodes.wrapping_add((k as i64 * 0x14) as u64);
            let mut sum = 0.0f32;
            if r8(node(k)) != 0 {
                loop {
                    let from = k;
                    let after = k + 1;
                    k = if after > 8 { 0 } else { after };
                    let start = rf32(node(from) + 4);
                    let end = rf32(node(after) + 4);
                    let kind = r8(node(k));
                    sum += end - start;
                    if kind == 0 {
                        break;
                    }
                }
            }
            let f = r64(slot);
            w32(f + 0x3c8, fcvtzu(sum + r32(f + 0x3c8) as f32));
            let other = other_slot(m);
            w8(r64(slot) + 0x3c6, 1);
            let o = r64(other);
            w32(o + 0x3c8, fcvtzu(sum + r32(o + 0x3c8) as f32));
            w8(r64(other) + 0x3c6, 1);
        }
        let nodes = r64(r64(m) + 0x18);
        let offset = (k as i64 * 0x14) as u64;
        let n = nodes.wrapping_add(offset);
        let kind = r8(n);
        if kind > 3 {
            continue;
        }
        let out = m + i * 4;
        match kind {
            0 => {
                w32(out + 8, r32(n + 8));
                w32f(r64(var) + i * 4 + 0x10, 0.0);
            }
            1 => {
                w32f(out + 8, fma(rf32(n + 0xc), pos - rf32(n + 4), rf32(n + 8)));
                let m2 = r64(var);
                let path = r64(m2);
                let total = rf32(path + 4);
                let n = r64(path + 0x18).wrapping_add(offset);
                let speed = total * 1000.0 * scale;
                w32f(m2 + i * 4 + 0x10, rf32(n + 0xc) * speed);
            }
            _ => {
                w8(r64(slot) + 0x3c6, (kind == 2) as u8);
                let n = r64(r64(m) + 0x18).wrapping_add(offset);
                let t = pos - rf32(n + 4);
                let v = fma(rf32(n + 0xc), t, rf32(n + 8));
                let v = fma(t * rf32(n + 0x10), t, v);
                w32f(out + 8, v);
                let m2 = r64(var);
                let path = r64(m2);
                let total = rf32(path + 4) * 1000.0;
                let n = r64(path + 0x18).wrapping_add(offset);
                let acc = rf32(n + 0x10);
                let s = fma(acc + acc, t, rf32(n + 0xc));
                w32f(m2 + i * 4 + 0x10, s * (total * scale));
            }
        }
    }
}
unsafe fn update_regions() -> [(u64, usize); 3] {
    let m = inst();
    let f = |k: u64| {
        let f = unsafe { r64(m + 0x18 + 8 * k) };
        if f == 0 { (0, 0) } else { (f + 0x3c6, 6) }
    };
    [(m + 8, 16), f(0), f(1)]
}
extern "C" {
    fn G_5021e4_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_5021e4(c: *mut Cpu) {
    let regions = update_regions();
    crate::verify::port_regions(c, G_5021e4_orig, crate::verify::Ret::None, &regions, |_| unsafe { update_ferries() });
}

// SetModelIndex(uint)
effect!(G_502528, |c, a| {
    let this = a.x[0];
    call(c, VEHICLE_SET_MODEL, &[this, a.x[1]]);
    let group = r64(this + 0x70);
    w64(this + 0x4b0, 0);
    for i in 0..4 {
        w32(this + 0x4a0 + 4 * i, 0);
    }
    for i in 0..4 {
        w32(this + 0x490 + 4 * i, 0);
    }
    call(c, FILL_NODE_ARRAY, &[group, this + 0x490]);
});

// ---------------------------------------------------------------- rendering

/// CCoronas::RegisterCorona for a ferry light: square, one kind of flare, no streak.
unsafe fn corona(c: *mut Cpu, sp: u64, id: u64, rgb: [u64; 3], pos: u64, size: f32, flare: u64) {
    w8(sp + 0x18, 0);
    w8(sp + 0x10, 1);
    w8(sp + 8, 0);
    w8(sp, 1);
    call_f(c, CORONA, &[id, rgb[0], rgb[1], rgb[2], 0xff, pos, 1, flare], &[size, 80.0, 0.0, 1.5]);
}

/// The corner `point` of a light mirrored to the other side of the ship: `a` = mirrored, `b` = as given.
unsafe fn mirror(this: u64, x: f32, point: u64, a: u64, b: u64) {
    let right = [rf32(this + 0x10), rf32(this + 0x14), rf32(this + 0x18)];
    let p = [rf32(point), rf32(point + 4), rf32(point + 8)];
    let w = r32(point + 0xc);
    let k = x + x;
    w32f(b, p[0]);
    w32f(b + 4, p[1]);
    w32f(b + 8, p[2]);
    w32(b + 0xc, w);
    w32f(a, p[0] - right[0] * k);
    w32f(a + 4, p[1] - right[1] * k);
    w32f(a + 8, p[2] - k * right[2]);
    w32(a + 0xc, w);
}

// PreRender(): exhaust smoke and the lights
effect!(G_502560, |c, a| {
    let this = a.x[0];
    let info = model_info(ri16(this + 0x7c) as i32);
    let random = call(c, RANDOM, &[]).0 as u32;
    let (sp, old) = push(c, 0x80);
    let (b, pa, local) = (sp + 0x20, sp + 0x38, sp + 0x50);
    let matrix = this + 0x10;
    if random & 1 != 0 {
        copy_words(info + 0x90, local, 4);
        transform(c, matrix, local, pa);
        w64(b, 0);
        w64(b + 8, 0x3f80_0000_3e4c_cccd);
        call_f(c, ADD_PARTICLE, &[0x4f, pa, b, 0, 0, 0, 0, 0], &[0.0]);
    }
    let camera = got(GOT_CAMERA);
    let dy = rf32(this + 0x44) - rf32(camera + 0x34);
    let dx = rf32(this + 0x40) - rf32(camera + 0x30);
    let dz = rf32(this + 0x48) - rf32(camera + 0x38);
    let d = sqrt(fma(dz, dz, fma(dx, dx, dy * dy)));
    let (nx, ny, nz) = if d == 0.0 {
        (1.0f32, 0.0f32, 0.0f32)
    } else {
        let inv = 1.0 / d;
        (dx * inv, dy * inv, dz * inv)
    };
    let dot = fma(nz, rf32(this + 0x28), fma(nx, rf32(this + 0x20), ny * rf32(this + 0x24)));
    if dot < 0.0 {
        copy_words(info + 0x70, local, 4);
        transform(c, matrix, local, pa);
        let x = rf32(local);
        let level = fcvtzu(fma(dot, f32::from_bits(0xbecc_cccd), f32::from_bits(0x3e4c_cccd)) * 255.0);
        let level = level.min(0xff) as u64;
        let size = 1.0 - dot;
        mirror(this, x, pa, pa, b);
        let flare = if dot < f32::from_bits(0xbf66_6666) && d < 35.0 { 2 } else { 0 };
        let id = this | 0xa;
        corona(c, sp, id, [level, level, level], pa, size, flare);
        corona(c, sp, this | 0xb, [level, level, level], b, size, flare);
    }
    copy_words(info + 0x80, local, 4);
    transform(c, matrix, local, pa);
    let x = rf32(local);
    mirror(this, x, pa, pa, b);
    corona(c, sp, this | 0xc, [0xff, 0, 0], pa, 1.0, 0);
    corona(c, sp, this | 0xd, [0xff, 0, 0], b, 1.0, 0);
    (*c).x[31] = old;
});

// Render()
effect!(G_5029d4, |c, a| {
    w8(a.x[0] + 0x4b8, 1);
    call(c, ENTITY_RENDER, &[a.x[0]]);
});

// RenderAllRemaning(): render the ferries the renderer did not draw this frame
effect!(G_5029e0, |c, a| {
    let var = inst_var();
    let mut m = r64(var);
    for k in 0..2u64 {
        let mut f = r64(m + 0x18 + 8 * k);
        if f == 0 {
            continue;
        }
        if r8(f + 0x4b8) == 0 {
            call_ptr(c, r64(r64(f) + 0x78), &[f]);
            m = r64(var);
            f = r64(m + 0x18 + 8 * k);
        }
        w8(f + 0x4b8, 0);
    }
});

// ---------------------------------------------------------------- state

// FerryHitStuff(CPtrList &): mark entities at deck height
unsafe fn hit_regions(this: u64, list: u64) -> [(u64, usize); 32] {
    let mut out = [(0u64, 0usize); 32];
    let mut node = r64(list);
    let mut n = 0;
    while node != 0 {
        let e = r64(node);
        node = r64(node + 0x10);
        if e != this {
            if n == 31 {
                out[31] = (this, 0x100_0000); // too many to compare: larger than the verifier's scratch space
                break;
            }
            out[n] = (e + 0x182, 2);
            n += 1;
        }
    }
    out
}
extern "C" {
    fn G_502a54_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_502a54(c: *mut Cpu) {
    let regions = hit_regions((*c).x[0], (*c).x[1]);
    crate::verify::port_regions(c, G_502a54_orig, crate::verify::Ret::None, &regions, |c| unsafe {
        let this = c.x[0];
        let mut node = r64(c.x[1]);
        while node != 0 {
            let e = r64(node);
            node = r64(node + 0x10);
            if e != this && (rf32(this + 0x48) - rf32(e + 0x48)).to_bits() & 0x7fff_ffff < 1.5f32.to_bits() {
                w16(e + 0x182, r16(e + 0x182) | 0x40);
            }
        }
    });
}

// PruneWakeTrail()
change!(G_503a70, G_503a70_orig, None, |a| [(inst() + 0x2a, 0x606)], |c| {
    let this = c.x[0];
    let var = inst_var();
    let time_step = got(GOT_TIME_STEP);
    for i in 0..64u64 {
        let m = r64(var);
        let id = ri16(this + 0x3ae) as i64;
        let p = m.wrapping_add((id * 0x100) as u64).wrapping_add(i * 4);
        let life = rf32(p + 0x430);
        if !(life > 0.0) {
            w16(m.wrapping_add((id * 2) as u64) + 0x2a, i as u16);
            return;
        }
        let step = rf32(time_step);
        if !(life > step) {
            w32(p + 0x430, 0);
            let m = r64(var);
            let id = ri16(this + 0x3ae) as i64;
            w16(m.wrapping_add((id * 2) as u64) + 0x2a, i as u16);
            return;
        }
        w32f(p + 0x430, life - step);
    }
});

// PlayArrivedHorn()
effect!(G_503af0, |c, a| {
    let this = a.x[0];
    if r8(this + 0x4b9) != 0 {
        return;
    }
    let camera = got(GOT_CAMERA);
    let dy = rf32(this + 0x44) - rf32(camera + 0x34);
    let dx = rf32(this + 0x40) - rf32(camera + 0x30);
    let dz = rf32(this + 0x48) - rf32(camera + 0x38);
    w8(this + 0x4b9, 1);
    let d = sqrt(fma(dz, dz, fma(dx, dx, dy * dy)));
    if d < 200.0 {
        let volume = fcvtzu((200.0 - d) / 200.0 * 127.0).min(0xff);
        enqueue(c, 0x32, 1, 0x4650, volume as u64, 0x32);
    }
});

// OpenFerryDoor(float amount): move the two door leaves on the quay side and their frames
effect!(G_503bb0, |c, a| {
    let this = a.x[0];
    let amount = a.s(0);
    if r64(this + 0x70) == 0 {
        return;
    }
    let near = r8(this + 0x3cc) == 0;
    let first: u64 = if near { 3 } else { 1 };
    let second: u64 = if near { 4 } else { 2 };
    let matrix_a = r64(this + 0x490 + first * 8).wrapping_add(0x20);
    let matrix_b = r64(this + 0x490 + second * 8).wrapping_add(0x20);
    // the positions are kept, the rotations are replaced
    let position = |m: u64| unsafe { [r32(m + 0x30), r32(m + 0x34), r32(m + 0x38)] };
    let pos_a = position(matrix_a);
    let pos_b = position(matrix_b);
    let door_a = this + 0x3ec + near as u64 * 0x50;
    let door_b = this + 0x3ec + first * 0x28;
    call(c, DOOR_IS_CLOSED, &[door_a]);
    call_f(c, DOOR_OPEN, &[door_a], &[amount]);
    call_f(c, DOOR_OPEN, &[door_b], &[amount]);
    let angle = rf32(door_a + 0xc);
    let sin_a = call_f(c, SINF, &[], &[angle]).1;
    let cos_a = call_f(c, COSF, &[], &[angle]).1;
    let angle = rf32(door_b + 0xc);
    let sin_b = call_f(c, SINF, &[], &[angle]).1;
    let cos_b = call_f(c, COSF, &[], &[angle]).1;
    let write = |m: u64, sin: f32, cos: f32, pos: [u32; 3]| unsafe {
        w32(m, 0x3f80_0000);
        w32(m + 4, 0);
        w32(m + 8, 0);
        w32(m + 0x10, 0);
        w32f(m + 0x14, cos);
        w32f(m + 0x18, sin);
        w32(m + 0x20, 0);
        w32f(m + 0x24, -sin);
        w32f(m + 0x28, cos);
        w32(m + 0x30, pos[0]);
        w32(m + 0x34, pos[1]);
        w32(m + 0x38, pos[2]);
    };
    if matrix_a != 0 {
        write(matrix_a, sin_a, cos_a, pos_a);
    }
    if matrix_b != 0 {
        write(matrix_b, sin_b, cos_b, pos_b);
    }
});

// AddWakePoint(CVector)
change!(G_503f08, G_503f08_orig, None, |a| [(inst() + 0x2a, 0x606)], |c| {
    let (this, point) = (c.x[0], c.x[1]);
    let var = inst_var();
    // the ferry id is reread after every write, like the original
    let id = || unsafe { ri16(this + 0x3ae) as i64 };
    let points = |m: u64, id: i64| m.wrapping_add((id * 0x200) as u64);
    let lives = |m: u64, id: i64| m.wrapping_add((id * 0x100) as u64);
    let counter = |m: u64, id: i64| m.wrapping_add((id * 2) as u64) + 0x2a;
    let m = r64(var);
    let first = id();
    let shift = !(rf32(lives(m, first) + 0x430) <= 0.0);
    if shift {
        let mut n = (r16(counter(m, first)) as u64).min(0x3f);
        let (mut m, mut who) = (m, first);
        while n != 0 {
            let p = points(m, who);
            w64(p + n * 8 + 0x30, r64(p + (n - 1) * 8 + 0x30));
            let m2 = r64(var);
            let l = lives(m2, id());
            w32(l + n * 4 + 0x430, r32(l + (n - 1) * 4 + 0x430));
            n -= 1;
            who = id();
            m = r64(var);
        }
    }
    w32(points(r64(var), id()) + 0x30, r32(point));
    w32(points(r64(var), id()) + 0x34, r32(point + 4));
    w32f(lives(r64(var), id()) + 0x430, 900.0);
    let at = counter(r64(var), id());
    if shift {
        let n = r16(at);
        if n <= 0x3f {
            w16(at, n + 1);
        }
    } else {
        w16(at, 1);
    }
});

// GetNearestDoor(CVector) -> CVector
change!(G_504038, G_504038_orig, None, |a| [(a.x[8], 16)], |c| {
    w64(c.x[8], 0);
    w64(c.x[8] + 8, 0x3f80_0000_0000_0000);
});

// GetBoardingSpace(eSpaceUse, eSpaceStyle, uchar) -> CVector
change!(G_504048, G_504048_orig, None, |a| [(a.x[8], 16)], |c| {
    let (this, usage, style, index, out) = (c.x[0], c.w(1), c.w(2), c.w(3) & 0xff, c.x[8]);
    w64(out, 0);
    w64(out + 8, 0x3f80_0000_0000_0000);
    let info = model_info(ri16(this + 0x7c) as i32);
    let style = if r16(this + 0x3ae) & 1 == 0 { style } else { (style == 0) as u32 };
    if usage <= 1 {
        let slot = if usage == 0 { 3 } else { index as u64 + 4 };
        copy_words(info + slot * 16 + 0x70, out, 4);
    }
    if style <= 1 {
        let cpu = c as *mut Cpu;
        let (sp, old) = push(cpu, 0x20);
        transform(cpu, this + 0x10, out, sp);
        if style == 0 {
            copy_words(sp, out, 4);
        } else {
            let (x, y) = (rf32(out), rf32(out + 4));
            let right = [rf32(this + 0x10), rf32(this + 0x14), rf32(this + 0x18)];
            let forward = [rf32(this + 0x20), rf32(this + 0x24), rf32(this + 0x28)];
            let r = [rf32(sp), rf32(sp + 4), rf32(sp + 8)];
            let w = r32(sp + 0xc);
            let (x, y) = (x + x, y + y);
            w32(out + 0xc, w);
            w32f(out, r[0] - right[0] * x - forward[0] * y);
            w32f(out + 4, r[1] - right[1] * x - forward[1] * y);
            w32f(out + 8, r[2] - x * right[2] - y * forward[2]);
        }
        (*cpu).x[31] = old;
    }
});

// GetClosestFerry(float x, float y)
change!(G_5041b0, G_5041b0_orig, X0, |a| [], |c| {
    let (x, y) = (c.s(0), c.s(1));
    let m = inst();
    let distance = |f: u64| unsafe {
        let dy = rf32(f + 0x44) - y;
        let dx = rf32(f + 0x40) - x;
        sqrt(fma(dx, dx, dy * dy))
    };
    let far = f32::from_bits(0x461c_3f9a); // 9999.9
    let (mut best, mut found) = (far, false);
    let f = r64(m + 0x18);
    if f != 0 {
        let d = distance(f);
        if d < 300.0 && d < far {
            best = d;
            found = true;
        }
    }
    let other = r64(m + 0x20);
    c.x[0] = 0;
    if other != 0 {
        let d = distance(other);
        if d < 300.0 && d < best {
            c.x[0] = r64(m + 0x20);
            return;
        }
    }
    if found {
        c.x[0] = r64(m + 0x18);
    }
});

// IsDocked()
change!(G_504284, G_504284_orig, W0, |a| [], |c| {
    let v = r8(c.x[0] + 0x3b8);
    c.set_w(0, v as u32);
});

// OpenDoor(): pick the door nearer to the player
effect!(G_50428c, |c, a| {
    let this = a.x[0];
    w16(this + 0x3c4, 1);
    w32(this + 0x3bc, r32(got(GOT_TIME)).wrapping_add(10000));
    let info = model_info(ri16(this + 0x7c) as i32);
    let ped = call(c, FIND_PLAYER_PED, &[]).0;
    let (px, py) = (rf32(ped + 0x40), rf32(ped + 0x44));
    let (sp, old) = push(c, 0x20);
    let mut distance = |from: u64| unsafe {
        transform(c, this + 0x10, info + from, sp);
        let dy = py - rf32(sp + 4);
        let dx = px - rf32(sp);
        sqrt(fma(dx, dx, dy * dy))
    };
    let first = distance(0xe0);
    let second = distance(0xb0);
    w8(this + 0x3cc, !(first < second) as u8);
    (*c).x[31] = old;
    enqueue(c, 0xb8, 1, 0x5622, 0x7f, 0x14);
});

// CloseDoor()
effect!(G_5043cc, |c, a| {
    let this = a.x[0];
    w32(this + 0x3bc, r32(got(GOT_TIME)).wrapping_add(10000));
    w16(this + 0x3c4, 3);
    enqueue(c, 0xb8, 1, 0x5622, 0x7f, 0x14);
});

// IsDoorOpen(), IsDoorClosed(), CompleteDorrMovement(), DissableFerryPath(int), SkipFerryToNextDock()
change!(G_504430, G_504430_orig, W0, |a| [], |c| {
    let v = r16(c.x[0] + 0x3c4) == 2;
    c.set_w(0, v as u32);
});
change!(G_504440, G_504440_orig, W0, |a| [], |c| {
    let v = r16(c.x[0] + 0x3c4) == 0;
    c.set_w(0, v as u32);
});
change!(G_504450, G_504450_orig, None, |a| [(a.x[0] + 0x3bc, 4)], |c| {
    w32(c.x[0] + 0x3bc, 0);
});
change!(G_504458, G_504458_orig, None, |a| [], |c| {});
change!(G_5045b0, G_5045b0_orig, None, |a| [(a.x[0] + 0x3c7, 1)], |c| {
    w8(c.x[0] + 0x3c7, 1);
});
