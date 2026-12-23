//! CWaterLevel (libGame.so 2.4.379).
//!
//! CWaterLevel::mspInst: level count +0x00, level heights +0x08, a second table of 16-byte entries +0x10, a grid of
//! level indices (0x80 = no water) +0x1018, indexed [x * 128 + y] with 32 units a cell, and two RslElements at
//! +0x5018 / +0x5020.
//!
//! Every float operation is written in the order of the original, fused where it uses fmadd and friends.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, fcvtzu, fma, fmax, fmin, sqrt};
use crate::mem::*;

const SINF: u64 = 0x7c92a0; // PLT
const COSF: u64 = 0x7c92c0;

const GOT_INST: u64 = 0x7fcdb0; // CWaterLevel::mspInst
const GOT_TIME: u64 = 0x7f9208; // CTimer::m_snTimeInMilliseconds
const GOT_TIME_STEP: u64 = 0x7f91e8; // CTimer::ms_fTimeStep
const GOT_WIND: u64 = 0x7fc810; // CWeather::WindClipped
const GOT_WAVY_MODEL: u64 = 0x7fcdf0; // CWaterLevel::msWavyWaterModel
const GOT_MODELS: u64 = 0x7fce08; // CWaterLevel::msWaterModel[4]
const GOT_NOISE: u64 = 0x7fce00; // CWaterLevel::pNoise
const GOT_NEAR: u64 = 0x7fce10; // CWaterLevel::mRecentlyRenderedWavySector
const GOT_NEAR_COUNTED: u64 = 0x7fce18; // CWaterLevel::mbIncrementedRecentlyRenderedWavySector
const GOT_WAVES_DONE: u64 = 0x7fce50; // CWaterLevel::WavesCalculatedThisFrame
const GOT_LAYERS: u64 = 0x7fce88; // CWaterLevel::m_nRenderWaterLayers
const GOT_VIEW_OFFSET: u64 = 0x7f9750; // gCurrentViewOffs
const GOT_VERTICES: u64 = 0x7fa330; // TempVertexBuffer, 32 bytes a vertex
const GOT_VERTEX_COUNT: u64 = 0x7fba98; // TempBufferVerticesStored
const GOT_INDEX_COUNT: u64 = 0x7fba90; // TempBufferIndicesStored
const UV_OFFSET: u64 = G + 0x9cab74; // scrolling offset of the water texture (u, v)

const RENDER_AND_EMPTY_STRIPS: u64 = 0x501088;
const RENDER_STATE: u64 = 0x515b50; // RslRenderStateSet(state, value)
const CALC_WAVES: u64 = 0x50072c;
const WAKE_STRIPS: u64 = 0x500d10;
const MATRIX_DESTROY: u64 = 0x51b400; // RslMatrixDestroy
const REGISTER_INSTANCE: u64 = 0x55f2d0; // WaterBlock::RegisterInstance(CMatrix&)
const BLOCK_OPEN: u64 = 0x55f23c;
const BLOCK_CLOSE: u64 = 0x55f2b4;
const BLOCK_SET_VERTEX: u64 = 0x55f240;
const BLOCK_SET_POSITION: u64 = 0x55f250;
const BLOCK_SET_UV: u64 = 0x55f280;
const BLOCK_SET_NORMAL: u64 = 0x55f294;

/// Run `f` with `size` bytes of guest stack below the caller's.
unsafe fn with_stack<T>(c: *mut Cpu, size: u64, f: impl FnOnce(u64) -> T) -> T {
    let sp = (*c).x[31];
    let frame = (sp - size) & !15;
    (*c).x[31] = frame;
    let result = f(frame);
    (*c).x[31] = sp;
    result
}
unsafe fn sinf(c: *mut Cpu, v: f32) -> f32 {
    call_f(c, SINF, &[], &[v]).1
}
unsafe fn cosf(c: *mut Cpu, v: f32) -> f32 {
    call_f(c, COSF, &[], &[v]).1
}
/// The wave clock: the low 12 bits of the game time, as a float.
unsafe fn clock() -> f32 {
    (r32(got(GOT_TIME)) & 0xfff) as f32
}
unsafe fn wind() -> f32 {
    rf32(got(GOT_WIND))
}

const F32: f32 = 32.0;
const PER_CELL: f32 = 0.03125;
const CLOCK_RATE: u32 = 0x3ac9_0e56; // about 2 pi / 4096
const WAVE_SPACE: u32 = 0x3e49_0e56;

// ---- queries -------------------------------------------------------------------------------------------------------

/// The level index of the grid cell holding (x, y), given as x + 2048 and y + 2048.
#[inline]
unsafe fn level_at(inst: u64, x: f32, y: f32) -> u64 {
    let ix = (x * PER_CELL) as i32 as i64;
    let iy = (y * PER_CELL) as i32 as i64;
    r8(inst.wrapping_add((ix << 7) as u64).wrapping_add(iy as u64).wrapping_add(0x1018)) as u64
}

// GetWaterLevel(x, y, z, level, ignoreDepth): false if there is no water, or if the point is more than 3 below it
// (then the level reads 0)
change!(G_4fd6ec, G_4fd6ec_orig, W0, |a| [(a.x[0], 4)], |c| {
    let (out, deep_ok, z) = (c.x[0], c.w(1), c.s(2));
    let x = c.s(0) + 2048.0 + 0.0;
    let y = c.s(1) + 2048.0;
    let inst = r64(got(GOT_INST));
    let index = level_at(inst, x, y);
    let mut found = false;
    if index != 0x80 {
        let ix = (x * PER_CELL) as i32;
        let iy = (y * PER_CELL) as i32;
        let level = rf32(r64(inst + 8) + 4 * index);
        w32f(out, level);
        let local = fma(-(ix as f32), F32, x) + fma(-(iy as f32), F32, y);
        let phase = fma(local, f32::from_bits(WAVE_SPACE), clock() * f32::from_bits(CLOCK_RATE));
        let height = fma(wind(), f32::from_bits(0x3ecc_cccd), f32::from_bits(0x3e4c_cccd));
        let wave = sinf(c, phase);
        let surface = fma(height, wave, level);
        let under = ((surface - z > 3.0) as u32) & !deep_ok;
        w32f(out, if under != 0 { 0.0 } else { surface });
        found = under & 1 == 0;
    }
    c.set_w(0, found as u32);
});
// GetWaterLevelNoWaves(x, y, z, level)
change!(G_4fd830, G_4fd830_orig, W0, |a| [(a.x[0], 4)], |c| {
    let out = c.x[0];
    let inst = r64(got(GOT_INST));
    let mut found = false;
    if inst == 0 {
        w32(out, 0);
    } else {
        let index = level_at(inst, c.s(0) + 2048.0 + 0.0, c.s(1) + 2048.0);
        if index != 0x80 {
            w32(out, r32(r64(inst + 8) + 4 * index));
            found = true;
        }
    }
    c.set_w(0, found as u32);
});
// GetWaterWavesOnly(short x, short y): the wave height
change!(G_4fd8b0, G_4fd8b0_orig, S0, |a| [], |c| {
    let sum = (c.w(1) as u16 as i16 as i32).wrapping_add(c.w(0) as u16 as i16 as i32);
    let phase = fma((sum.wrapping_shl(2)) as f32, f32::from_bits(WAVE_SPACE), clock() * f32::from_bits(CLOCK_RATE));
    let height = fma(wind(), f32::from_bits(0x3f33_3333), f32::from_bits(0x3e99_999a));
    let wave = sinf(c, phase);
    c.set_s(0, height * wave);
});

/// CrossProduct((1, 0, a), (0, 1, b)).
#[inline]
fn slope_normal(a: f32, b: f32) -> [f32; 3] {
    let (ax, ay, az) = (1.0f32, 0.0f32, a);
    let (bx, by, bz) = (0.0f32, 1.0f32, b);
    [fma(ay, bz, by * -az), fma(-ax, bz, az * bx), fma(ax, by, bx * -ay)]
}

// GetWaterNormal(x, y) -> CVector (x8)
change!(G_4fd93c, G_4fd93c_orig, None, |a| [(a.x[8], 16)], |c| {
    let out = c.x[8];
    let x = c.s(0) + 2048.0;
    let y = c.s(1) + 2048.0;
    let ix = (x * PER_CELL) as i32;
    let iy = (y * PER_CELL) as i32;
    let time = clock() * f32::from_bits(CLOCK_RATE);
    let local = fma(-(ix as f32), F32, x) + fma(-(iy as f32), F32, y);
    let height = fma(wind(), f32::from_bits(0x3ecc_cccd), f32::from_bits(0x3e4c_cccd));
    let phase = fma(local, f32::from_bits(WAVE_SPACE), time);
    w64(out, 0);
    w64(out + 8, 0x3f80_0000_0000_0000);
    let slope = height * f32::from_bits(WAVE_SPACE);
    let tilt = cosf(c, phase) * slope;
    let n = slope_normal(tilt, tilt);
    w32f(out + 4, n[1]);
    w32f(out + 8, n[2]);
    w32f(out + 0xc, 1.0);
    let len2 = fma(n[2], n[2], fma(n[0], n[0], n[1] * n[1]));
    if !(len2 <= 0.0) {
        let inv = 1.0 / sqrt(len2);
        w32f(out, n[0] * inv);
        w32f(out + 4, n[1] * inv);
        w32f(out + 8, n[2] * inv);
    } else {
        w32f(out, 1.0);
    }
});
// NearWater
change!(G_4fde94, G_4fde94_orig, W0, |a| [], |c| {
    let v = r32(got(GOT_NEAR));
    c.set_w(0, v);
});
// IsLocationOutOfWorldBounds_WS(position, margin)
change!(G_4ff0ac, G_4ff0ac_orig, W0, |a| [], |c| {
    let (pos, margin) = (c.x[0], c.w(1) as i32);
    let ix = (rf32(pos) / 40.0 + 50.0) as i32;
    let high = 100i32.wrapping_sub(margin);
    let out = ix < margin || ix >= high || {
        let iy = (rf32(pos + 4) / 40.0 + 50.0) as i32;
        iy < margin || iy >= high
    };
    c.set_w(0, out as u32);
});
// RenderShipsOnHorizon, RenderWakeSegment: empty
change!(G_4ff114, G_4ff114_orig, None, |a| [], |c| {});
change!(G_501084, G_501084_orig, None, |a| [], |c| {});

/// Count the frame as "near water", once: the counter goes up by 2 to at most 75.
unsafe fn count_near_water() {
    let done = got(GOT_NEAR_COUNTED);
    if r8(done) != 0 {
        return;
    }
    let counter = got(GOT_NEAR);
    w8(done, 1);
    let v = (r32(counter) as i32).wrapping_add(2);
    w32(counter, (if v < 75 { v } else { 75 }) as u32);
}
// DoCodeForAmbienceVolume
change!(G_500c90, G_500c90_orig, None, |a| [(got(GOT_NEAR_COUNTED), 1), (got(GOT_NEAR), 4)], |c| {
    count_near_water();
});

// CalcDistanceToWater(x, y): from 23 units around the nearest water cell's middle, at most 75
change!(G_50118c, G_50118c_orig, S0, |a| [], |c| {
    let (x, y) = (c.s(0), c.s(1));
    let cell = |v: f32| (v as i32).max(0).min(127) as u64;
    let y0 = cell((y + -75.0 + 2048.0) * PER_CELL + -1.0);
    let y1 = cell((y + 75.0 + 2048.0) * PER_CELL + 1.0);
    let x0 = cell((x + -75.0 + 0.0 + 2048.0) * PER_CELL + -1.0);
    let x1 = cell((x + 75.0 + 0.0 + 2048.0) * PER_CELL + 1.0);
    let mut best = f32::from_bits(0x5015_02f9); // 1e10
    if x0 <= x1 {
        let inst = r64(got(GOT_INST));
        for ix in x0..=x1 {
            if y0 > y1 {
                continue;
            }
            let dx = fma((ix as i32 - 0x40) as f32, F32, F32) - x;
            for iy in y0..=y1 {
                if (r8(inst + ix * 128 + iy + 0x1018) as i8) < 0 {
                    continue;
                }
                let dy = fma((iy as i32 - 0x40) as f32, F32, F32) - y;
                let d = fma(dx, dx, dy * dy);
                if d < best {
                    best = d;
                }
            }
        }
    }
    c.set_s(0, fmin(fmax(sqrt(best) + -23.0, 0.0), 75.0));
});

// ---- ground under water --------------------------------------------------------------------------------------------

const PROCESS_VERTICAL_LINE: u64 = 0x3763c0; // CWorld::ProcessVerticalLine

/// Probe straight down from `range` above (x, y, z) for buildings.
unsafe fn ground_level(c: *mut Cpu, start: [f32; 3], range: f32, level: u64, surface: u64) -> bool {
    with_stack(c, 0x80, |frame| unsafe {
        let (entity, start_at, col) = (frame + 0x28, frame + 0x18, frame + 0x30);
        for at in [col, col + 0x14] {
            w64(at, 0);
            w64(at + 8, 0x3f80_0000_0000_0000);
        }
        w32f(start_at, start[0]);
        w32f(start_at + 4, start[1]);
        w32f(start_at + 8, start[2]);
        w32f(start_at + 0xc, 1.0);
        w8(frame + 0x10, 0);
        w64(frame + 8, 0);
        w8(frame, 0);
        let args = [start_at, col, entity, 1, 0, 0, 0, 1];
        let hit = call_f(c, PROCESS_VERTICAL_LINE, &args, &[-range]).0 & 1 != 0;
        if hit {
            w32(level, r32(col + 8));
            if surface != 0 {
                w16(surface, r16(col + 0x26));
            }
        }
        hit
    })
}
// GetGroundLevel(position, level, surface, range)
effect!(G_4feeb0, |c, a| {
    let pos = a.x[0];
    let start = [rf32(pos) + 0.0, rf32(pos + 4) + 0.0, rf32(pos + 8) + a.s(0)];
    let hit = ground_level(c, start, a.s(0), a.x[1], a.x[2]);
    (*c).set_w(0, hit as u32);
});
// GetGroundLevel_WS: the same, only inside the world
effect!(G_4fef84, |c, a| {
    let pos = a.x[0];
    let (x, y) = (rf32(pos), rf32(pos + 4));
    let inside = |v: f32| ((v / 40.0 + 50.0) as i32 as u32) <= 99;
    let mut hit = false;
    if inside(x) && inside(y) {
        let start = [x + 0.0, y + 0.0, rf32(pos + 8) + a.s(0)];
        hit = ground_level(c, start, a.s(0), a.x[1], a.x[2]);
    }
    (*c).set_w(0, hit as u32);
});

// ---- loading and unloading -----------------------------------------------------------------------------------------

// SuspendHandler(state): forget the display lists
change!(G_4fd158, G_4fd158_orig, None,
    |a| [(got(0x7fcdd8), 8), (got(0x7fcde0), 8), (got(0x7fcde8), 16)], |c| {
    if c.w(0) <= 3 {
        w64(got(0x7fcdd8), 0);
        w64(got(0x7fcde0), 0);
        w64(got(0x7fcde8), 0);
        w64(got(0x7fcde8) + 8, 0);
    }
});

const OPERATOR_NEW: u64 = 0x2e1c9c;

// CreateWavyElement: the wave mesh (17 x 17), its noise and the four flat squares of 32 to 256 units
effect!(G_4fd188, |c, _a| {
    let wavy = got(GOT_WAVY_MODEL);
    let block = call(c, OPERATOR_NEW, &[0xa0]).0;
    call(c, 0x55ed1c, &[block, 17, 17, 100, 1]); // WaterBlock::WaterBlock
    w64(wavy, block);
    let noise = call(c, OPERATOR_NEW, &[0x40]).0;
    call_f(c, 0x561664, &[noise, 3, 3, got(0x7fcdf8)], &[0.25]); // Noise2DVector4(3, 3, 0.25, RandomFunc)
    w64(got(GOT_NOISE), noise);
    for _ in 0..2 {
        call(c, BLOCK_OPEN, &[r64(wavy)]);
        let (mut y, mut v) = (0.0f32, 0.0f32);
        for row in 0..17u64 {
            let (mut x, mut u) = (0.0f32, 0.0f32);
            for column in 0..17u64 {
                call(c, BLOCK_SET_VERTEX, &[r64(wavy), column, row]);
                call_f(c, BLOCK_SET_POSITION, &[r64(wavy)], &[x, y, 0.0]);
                call_f(c, BLOCK_SET_UV, &[r64(wavy)], &[u, v]);
                call_f(c, BLOCK_SET_NORMAL, &[r64(wavy)], &[0.0, 1.0, 0.0]);
                x += 2.0;
                u += 0.0625;
            }
            y += 2.0;
            v += 0.0625;
        }
        call(c, BLOCK_CLOSE, &[r64(wavy)]);
        call(c, 0x55fc68, &[r64(wavy)]); // FlipBuffers
    }
    with_stack(c, 0x40, |frame| unsafe {
        let (min, max) = (frame + 0x10, frame);
        for (i, v) in [32.0f32, 32.0, 10.0, 0.0, 0.0, 0.0, -10.0, 0.0].iter().enumerate() {
            w32f(frame + 4 * i as u64, *v);
        }
        call(c, 0x55f2b8, &[r64(wavy), min, max]); // SetBoundingBox
    });
    let models = got(GOT_MODELS);
    for (i, alpha) in [0xc8u64, 0xfa, 0xc8, 0x64].iter().enumerate() {
        let block = call(c, OPERATOR_NEW, &[0xa0]).0;
        call(c, 0x55ed1c, &[block, 2, 2, *alpha, 0]);
        w64(models + 8 * i as u64, block);
    }
    for i in 0..4u64 {
        let model = models + 8 * i;
        let size = (32u32 << i) as i32 as f32;
        let far = size * PER_CELL;
        let near = far * 0.0;
        for _ in 0..2 {
            call(c, BLOCK_OPEN, &[r64(model)]);
            let corners: [(u64, u64, f32, f32, f32, f32); 4] = [
                (0, 0, 0.0, 0.0, near, near),
                (0, 1, 0.0, size, near, far),
                (1, 0, size, 0.0, far, near),
                (1, 1, size, size, far, far),
            ];
            for (column, row, x, y, u, v) in corners {
                call(c, BLOCK_SET_VERTEX, &[r64(model), column, row]);
                call_f(c, BLOCK_SET_POSITION, &[r64(model)], &[x, y, 0.0]);
                call_f(c, BLOCK_SET_UV, &[r64(model)], &[u, v]);
            }
            call(c, BLOCK_CLOSE, &[r64(model)]);
            call(c, 0x55fc68, &[r64(model)]);
        }
        with_stack(c, 0x40, |frame| unsafe {
            let (max, min) = (frame, frame + 0x10);
            for (k, v) in [size, size, 1.2, 1.0, 0.0, 0.0, -1.2, 1.0].iter().enumerate() {
                w32f(frame + 4 * k as u64, *v);
            }
            call(c, 0x55f2b8, &[r64(model), min, max]);
        });
    }
});

/// Destroy one of the two elements and its node.
unsafe fn destroy_element(c: *mut Cpu, offset: u64) {
    let element = r64(r64(got(GOT_INST)) + offset);
    let node = r64(element + 8);
    call(c, 0x51eb54, &[element]); // RslElementDestroy
    call(c, 0x519f7c, &[node]); // RslNodeDestroy
}
// Shutdown
effect!(G_4fd5f4, |c, _a| {
    destroy_element(c, 0x5018);
    destroy_element(c, 0x5020);
    for texture in [G + 0x9ca9a0, G + 0x9ca9a8, G + 0x9ca9b0] {
        let t = r64(texture);
        if t != 0 {
            call(c, 0x5181f8, &[t]); // RslTextureDestroy
            w64(texture, 0);
        }
    }
});
// DestroyWavyElement
effect!(G_4fd680, |c, _a| {
    destroy_element(c, 0x5018);
    destroy_element(c, 0x5020);
});
// RandomFunc: -1 to 1
effect!(G_4fd6cc, |c, _a| {
    let r = call(c, 0x2e0b40, &[]).1; // base::RandomReal
    (*c).set_s(0, fma(r, 2.0, -1.0));
});
// Write(writer)
effect!(G_501330, |c, a| {
    const ALLOCATE: u64 = 0x2d2eb8; // cRelocatableChunkWriter::AllocateRaw
    const ADD_PATCH: u64 = 0x2d2ddc;
    let writer = a.x[0];
    let inst = got(GOT_INST);
    call(c, ALLOCATE, &[writer, r64(inst), 0x5028, 8, 0, 1]);
    let w = r64(inst);
    call(c, ALLOCATE, &[writer, r64(w + 8), r32(w).wrapping_shl(2) as u64, 4, 0, 1]);
    let w = r64(inst);
    call(c, ALLOCATE, &[writer, r64(w + 0x10), r32(w).wrapping_shl(4) as u64, 4, 0, 1]);
    for offset in [8, 0x10, 0x5020] {
        call(c, ADD_PATCH, &[writer, r64(inst) + offset]);
    }
    let element = r64(r64(inst) + 0x5020);
    if element != 0 {
        call(c, 0x38339c, &[element, writer]); // SaveResource
    }
});

// ---- flat and wavy squares -----------------------------------------------------------------------------------------

/// A CMatrix on the stack with no rotation.
unsafe fn identity_matrix(m: u64, position: [f32; 3]) {
    let rows: [f32; 16] = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, position[0], position[1], position[2], 1.0,
    ];
    for (i, v) in rows.iter().enumerate() {
        w32f(m + 4 * i as u64, *v);
    }
    w64(m + 0x40, 0);
    w64(m + 0x48, 0);
}
/// ~CMatrix of such a matrix: registering may have attached an RslMatrix.
unsafe fn destroy_matrix(c: *mut Cpu, m: u64) {
    if r8(m + 0x48) & 1 != 0 && r64(m + 0x40) != 0 {
        call(c, MATRIX_DESTROY, &[r64(m + 0x40)]);
    }
}
/// The four RenderOneFlat...WaterPoly: square `size` of msWaterModel at (x, y, z - 0.6), relative to the view offset.
unsafe fn flat_square(c: *mut Cpu, x: f32, y: f32, z: f32, size: u64, allowed: u64) {
    let view = got(GOT_VIEW_OFFSET);
    let position = [
        rf32(view) + x,
        rf32(view + 4) + y,
        (z + f32::from_bits(0xbf19_999a)) + rf32(view + 8),
    ];
    with_stack(c, 0x60, |m| unsafe {
        identity_matrix(m, position);
        if r8(got(allowed) + 0x3d) != 0 {
            call(c, REGISTER_INSTANCE, &[r64(got(GOT_MODELS) + 8 * size), m]);
            destroy_matrix(c, m);
        }
    });
}
// RenderOneFlatHugeWaterPoly(x, y, z, colour)
effect!(G_4fe8fc, |c, a| {
    flat_square(c, a.s(0), a.s(1), a.s(2), 2, 0x7fce58);
});
// RenderOneFlatExtraHugeWaterPoly
effect!(G_4fe9f0, |c, a| {
    flat_square(c, a.s(0), a.s(1), a.s(2), 3, 0x7fce60);
});
// RenderOneFlatSmallWaterPolyBlended
effect!(G_4fff5c, |c, a| {
    flat_square(c, a.s(0), a.s(1), a.s(2), 0, 0x7fcea0);
});
// RenderOneFlatLargeWaterPoly
effect!(G_500050, |c, a| {
    flat_square(c, a.s(0), a.s(1), a.s(2), 1, 0x7fcea8);
});

// RenderOneWavySector(x, y, z, colour, skip): one 32 unit square of the wave mesh; the first of a frame calculates it
effect!(G_4ffcf4, |c, a| {
    let (x, y, z, colour, skip) = (a.s(0), a.s(1), a.s(2), a.x[0], a.w(1));
    count_near_water();
    let done = got(GOT_WAVES_DONE);
    let wavy = got(GOT_WAVY_MODEL);
    if r8(done) == 0 {
        w8(done, 1);
        call(c, CALC_WAVES, &[]);
        call(c, 0x55f15c, &[r64(wavy), 0xff]); // SetAlphaValue
        // a CRGBA of the colour, then every channel halved
        let packed = with_stack(c, 0x20, |rgba| unsafe {
            let channels = [r8(colour), r8(colour + 1), r8(colour + 2), r8(colour + 3)];
            let args = [rgba, channels[0] as u64, channels[1] as u64, channels[2] as u64, channels[3] as u64];
            call(c, 0x46c324, &args); // CRGBA::CRGBA
            let mut packed = 0u32;
            for k in (0..4).rev() {
                packed = (packed << 8) | (r8(rgba + k) >> 1) as u32;
            }
            packed
        });
        call(c, 0x55f164, &[r64(wavy), packed as u64]); // SetColour
        call(c, 0x55f2cc, &[r64(wavy)]); // Begin
    }
    let occluded = with_stack(c, 0x20, |centre| unsafe {
        w32f(centre, x + 16.0);
        w32f(centre + 4, y + 16.0);
        w32f(centre + 8, z + 2.0);
        w32f(centre + 0xc, 1.0);
        call_f(c, 0x48a58c, &[centre], &[32.0, 32.0, 4.0]).0 & 1 != 0 // COcclusion::IsAABoxOccluded
    });
    if occluded || skip & 1 != 0 {
        return;
    }
    let layers = r8(got(GOT_LAYERS));
    if layers <= 6 && (1u32 << layers) & 0x54 != 0 {
        return;
    }
    let view = got(GOT_VIEW_OFFSET);
    let position = [rf32(view) + x, rf32(view + 4) + y, rf32(view + 8) + z];
    with_stack(c, 0x60, |m| unsafe {
        identity_matrix(m, position);
        if r8(got(0x7fce90) + 0x3d) != 0 {
            call(c, REGISTER_INSTANCE, &[r64(wavy), m]);
            w8(got(0x7fce98), 0); // gbDepthEnvOff
            destroy_matrix(c, m);
        } else {
            w8(got(0x7fce98), 0);
        }
    });
});

// ---- the wave mesh -------------------------------------------------------------------------------------------------

// CalcWaves: heights from two crossed sine waves, normals from their slopes plus noise, scrolled texture
effect!(G_50072c, |c, _a| {
    let step = rf32(got(GOT_TIME_STEP)) / 50.0;
    let time = clock() * f32::from_bits(CLOCK_RATE);
    let noise = got(GOT_NOISE);
    let wavy = got(GOT_WAVY_MODEL);
    call_f(c, 0x56167c, &[r64(noise)], &[rf32(got(0x7fceb0))]); // Noise2DVector4::SetTimeStep(gWaterNoiseTimeStep)
    call_f(c, 0x561678, &[r64(noise)], &[step]); // Update
    call(c, 0x55fc78, &[r64(wavy), 0x7f7f7f]); // SetEnvMapColour
    let block = r64(wavy);
    let fade = [rf32(got(0x7fceb8)), rf32(got(0x7fcec0)), rf32(got(0x7fcec8))];
    call_f(c, 0x55fc7c, &[block], &fade); // SetEnvMapFade

    let w = wind();
    let height_x = fma(w, f32::from_bits(0x3ecc_cccd), f32::from_bits(0x3e4c_cccd));
    let height_y = fma(w, f32::from_bits(0x3dcc_cccd), f32::from_bits(0x3d4c_cccd));
    let per_vertex = f32::from_bits(0x3ec9_0e56);
    let mut along_x = [0.0f32; 33];
    let mut along_y = [0.0f32; 33];
    for k in 0..16i32 {
        let k = 2 * k;
        let phase = |n: i32| fma(per_vertex, n as f32, time);
        let (i, j) = (k as usize, k as usize + 1);
        let a1 = sinf(c, phase(k + 1));
        let a0 = sinf(c, phase(k));
        along_x[i & 31] = a0 * height_x;
        along_x[j & 31] = a1 * height_x;
        let b1 = sinf(c, phase(k + 1 - 17));
        let b0 = sinf(c, phase(k - 17));
        along_y[i & 31] = b0 * height_y;
        along_y[j & 31] = b1 * height_y;
    }
    along_x[32] = sinf(c, time + f32::from_bits(0x4149_0e56)) * height_x;
    along_y[32] = sinf(c, time + f32::from_bits(0x40bc_7d71)) * height_y;

    let camera = call(c, 0x5198dc, &[]).0; // RslCameraGetCurrent
    let node = call(c, 0x519660, &[camera]).0; // RslCameraGetNode
    let ltm = call(c, 0x51a5bc, &[node]).0; // RslNodeGetLTM
    let turn = f64::from_bits(0x4019_21ca_c083_126f) / (rf32(got(0x7fced0)) * 16.0) as f64;
    let (at_x, at_y) = (rf32(ltm + 0x20), rf32(ltm + 0x24));
    let difference = at_y - at_x;
    let difference = f32::from_bits(difference.to_bits() & 0x7fff_ffff);
    let w = wind();
    let scale_b = fma(rf32(got(0x7fced8)), difference, rf32(got(0x7fcee0)))
        * fma(w, f32::from_bits(0x3e4c_cccd), f32::from_bits(0x3dcc_cccd));
    let sum = f32::from_bits((at_x + at_y).to_bits() & 0x7fff_ffff);
    let block = r64(wavy);
    let scale_a = fma(rf32(got(0x7fcee8)), sum, rf32(got(0x7fcef0)))
        * fma(w, f32::from_bits(0x3ecc_cccd), f32::from_bits(0x3e4c_cccd));
    let normal_b = (turn * scale_b as f64) as f32;
    let normal_a = scale_a * per_vertex;
    call(c, BLOCK_OPEN, &[block]);

    let mut u = 0.0f32;
    for i in 0..17u64 {
        let wrapped_i = if i == 16 { 0 } else { i as usize };
        let mut v = 0.0f32;
        for j in 0..17u64 {
            call(c, BLOCK_SET_VERTEX, &[r64(wavy), i, j]);
            let wrapped_j = if j == 16 { 0 } else { j as usize };
            let hx = *along_x.get_unchecked(wrapped_j + wrapped_i);
            let hy = *along_y.get_unchecked(17 - wrapped_i + wrapped_j);
            call_f(c, 0x55f26c, &[r64(wavy), 2], &[hx + hy]); // SetPositionComponent(height, z)
            let cx = cosf(c, hx);
            let cy = cosf(c, hy);
            let tilt = cy * normal_b;
            let a = fma(normal_a, cx, -tilt);
            let b = fma(normal_a, cx, tilt);
            let mut n = slope_normal(a, b);
            let len2 = fma(n[2], n[2], fma(n[0], n[0], n[1] * n[1]));
            if !(len2 <= 0.0) {
                let inv = 1.0 / sqrt(len2);
                n = [n[0] * inv, n[1] * inv, n[2] * inv];
            } else {
                n[0] = 1.0;
            }
            with_stack(c, 0x20, |out| unsafe {
                w64(out, 0);
                w64(out + 8, 0);
                let x8 = (*c).x[8];
                (*c).x[8] = out;
                call_f(c, 0x56166c, &[r64(noise)], &[u, v]); // Noise2DVector4::Evaluate
                (*c).x[8] = x8;
                let amplitude = rf32(got(0x7fcf00));
                let ny = fma(amplitude, rf32(out + 4), n[1]);
                let mut normal = [fma(amplitude, rf32(out), n[0]), ny, n[2]];
                let len2 = fma(normal[2], normal[2], fma(normal[0], normal[0], ny * ny));
                if !(len2 <= 0.0) {
                    let inv = 1.0 / sqrt(len2);
                    normal = [normal[0] * inv, normal[1] * inv, normal[2] * inv];
                } else {
                    normal[0] = 1.0;
                }
                call_f(c, BLOCK_SET_NORMAL, &[r64(wavy)], &normal);
                let shake = rf32(got(0x7fcef8)); // gWaterUVAmplitude
                let tu = fma(i as f32, 0.0625, rf32(G + 0x9cab6c));
                let tv = fma(j as f32, 0.0625, rf32(G + 0x9cab70));
                let uv = [fma(shake, rf32(out + 8), tu), fma(shake, rf32(out + 12), tv)];
                call_f(c, BLOCK_SET_UV, &[r64(wavy)], &uv);
            });
            v += 0.0625;
        }
        u += 0.0625;
    }
    call(c, BLOCK_CLOSE, &[r64(wavy)]);
});

// ---- wakes and drawing ---------------------------------------------------------------------------------------------

/// Colour of a wake vertex: grey with the given alpha, halved.
unsafe fn wake_vertex(vertex: u64, alpha: f32) {
    w16(vertex + 8, 0x7f7f);
    w8(vertex + 0xa, 0x7f);
    let a = fcvtzu(alpha);
    w8(vertex + 0xb, ((if a < 255 { a } else { 255 }) >> 1) as u8);
}

// RenderWakeSegment_Strips(a, b, c, d, alphaStart, alphaEnd, height): the quad between the edges a-b and c-d, in 5
// steps, as a triangle strip
effect!(G_500d10, |c, a| {
    let (pa, pb, pc, pd) = (a.x[0], a.x[1], a.x[2], a.x[3]);
    let (alpha_start, alpha_end, base_z) = (a.x[4], a.x[5], a.x[6]);
    let count = got(GOT_VERTEX_COUNT);
    let mut stored = r32(count);
    if (stored.wrapping_add(10) as i32) >= 0x201 {
        call(c, RENDER_AND_EMPTY_STRIPS, &[]);
        stored = r32(count);
    }
    let first = stored.wrapping_add(1);
    let u0 = rf32(UV_OFFSET);
    let ax = [rf32(pa), rf32(pa + 4)];
    w32(count, first);
    let height = fma(wind(), f32::from_bits(0x3ecc_cccd), f32::from_bits(0x3e4c_cccd));
    let v0 = rf32(UV_OFFSET + 4);
    let whole = [floor(ax[0] * 0.25 + u0), floor(ax[1] * 0.25 + u0)];
    let time = clock() * f32::from_bits(CLOCK_RATE);
    let vertices = got(GOT_VERTICES);
    let alphas = got(0x7fcf08); // aAlphaFade
    let at = |i: u32| vertices.wrapping_add((i as i32 as i64 as u64).wrapping_mul(32));
    for i in 0..5u32 {
        let start = rf32(alpha_start);
        let fade = rf32(alphas + 4 * i as u64);
        let base = stored.wrapping_add(2 * i);
        let near = at(base.wrapping_add(1));
        wake_vertex(near, start * fade);
        let far = at(base.wrapping_add(2));
        let end = rf32(alpha_end);
        wake_vertex(far, fade * end);
        let f = i as f32 * 0.25;
        let g = 1.0 - f;
        // the point between a and b, and the one between c and d
        let p: [f32; 2] = core::array::from_fn(|k| fma(rf32(pa + 4 * k as u64), g, rf32(pb + 4 * k as u64) * f));
        let q: [f32; 2] = core::array::from_fn(|k| fma(rf32(pd + 4 * k as u64), g, rf32(pc + 4 * k as u64) * f));
        let ripple = |p: [f32; 2]| {
            let x = (p[0] + 2048.0) * PER_CELL;
            let y = (p[1] + 2048.0) * PER_CELL;
            (x - floor(x)) + (y - floor(y))
        };
        let uv = |p: [f32; 2]| [(u0 + p[0] * 0.25) - whole[0], (v0 + p[1] * 0.25) - whole[1]];
        let phase = fma(ripple(p), f32::from_bits(0x40c9_0fdb), time);
        let t = uv(p);
        w32f(near, t[0]);
        w32f(near + 4, t[1]);
        let t = uv(q);
        w32f(far, t[0]);
        w32f(far + 4, t[1]);
        let z = rf32(base_z);
        let z = fma(height, sinf(c, phase), z);
        w32f(near + 0x14, z);
        let phase = fma(ripple(q), f32::from_bits(0x40c9_0fdb), time);
        w32f(near + 0xc, p[0]);
        w32f(near + 0x10, p[1]);
        let z = rf32(base_z);
        let z = fma(height, sinf(c, phase), z);
        w32f(far + 0xc, q[0]);
        w32f(far + 0x10, q[1]);
        w32f(far + 0x14, z);
        w32(count, base.wrapping_add(3));
    }
    // repeat the first and last vertex, so that the strip joins the others with empty triangles
    let copy = |from: u64, to: u64| unsafe {
        let extra = r64(from + 0x10);
        let (lo, hi) = (r64(from), r64(from + 8));
        w64(to + 0x10, extra);
        w64(to, lo);
        w64(to + 8, hi);
    };
    let vertices = got(GOT_VERTICES);
    let at = |i: u32| vertices.wrapping_add((i as i32 as i64 as u64).wrapping_mul(32));
    copy(vertices.wrapping_add(first as u64 * 32), vertices.wrapping_add(stored as u64 * 32));
    copy(at(stored.wrapping_add(10)), at(stored.wrapping_add(11)));
    w32(count, stored.wrapping_add(12));
});

#[inline]
fn floor(v: f32) -> f32 {
    use core::arch::x86_64::*;
    #[target_feature(enable = "sse4.1")]
    unsafe fn inner(v: f32) -> f32 {
        _mm_cvtss_f32(_mm_floor_ss(_mm_setzero_ps(), _mm_set_ss(v)))
    }
    unsafe { inner(v) }
}

/// What the two RenderAndEmptyRenderBuffer share: constants, Z bias, shader and sampler, the draw call.
unsafe fn water_shader(c: *mut Cpu) {
    with_stack(c, 0x40, |constants| unsafe {
        let (u, v) = (r32(UV_OFFSET), r32(UV_OFFSET + 4));
        w32f(constants, 1.0);
        w32f(constants + 8, 1.0);
        w32(constants + 4, u);
        w32(constants + 0xc, v);
        call(c, 0x5a0538, &[0, 0x19, constants, 4]); // Display::SetShaderConstantF
    });
}

// RenderAndEmptyRenderBuffer(int): the indexed triangles of TempVertexBuffer
effect!(G_4feae4, |c, _a| {
    call(c, RENDER_STATE, &[1, r64(got(0x7fcdc0))]); // gpWaterPixelData
    let (vertex_count, index_count) = (got(GOT_VERTEX_COUNT), got(GOT_INDEX_COUNT));
    let stored = r32(vertex_count);
    if stored != 0
        && r8(got(0x7fce68) + 0x3d) != 0
        && call(c, 0x516fdc, &[got(GOT_VERTICES), stored as u64, 0, 1]).0 != 0 // Draw3DBegin
    {
        water_shader(c);
        call_f(c, 0x59c554, &[], &[rf32(got(0x7fce48) + 0x4c)]); // Display::SetZBias(dv_waterZBias)
        call(c, 0x57dd64, &[got(0x7fce70), 1, 1, 1]); // gShader_Water->Set
        call(c, 0x577084, &[0, 3]); // Display::SetSamplerState
        call(c, 0x517334, &[4, got(0x7fba88), r32(index_count) as u64]); // Draw3DIndexedPrimitive
        call(c, 0x517314, &[]); // Draw3DEnd
        call_f(c, 0x59c554, &[], &[0.0]);
    }
    w32(vertex_count, 0);
    w32(index_count, 0);
});
// RenderAndEmptyRenderBuffer_Strips: the same for a strip
effect!(G_501088, |c, _a| {
    call(c, RENDER_STATE, &[1, r64(got(0x7fcdc0))]);
    let vertex_count = got(GOT_VERTEX_COUNT);
    let stored = r32(vertex_count);
    if stored != 0
        && r8(got(0x7fcf10) + 0x3d) != 0
        && call(c, 0x516fdc, &[got(GOT_VERTICES), stored as u64, 0, 1]).0 != 0
    {
        water_shader(c);
        call(c, 0x57dd64, &[got(0x7fce70), 1, 1, 1]);
        call(c, 0x577084, &[0, 3]);
        call(c, 0x5175fc, &[5]); // Draw3DPrimitive
        call(c, 0x517314, &[]);
    }
    let index_count = got(GOT_INDEX_COUNT);
    w32(vertex_count, 0);
    w32(index_count, 0);
});

/// Do wakes show at this level of water detail? If so set the render states for them.
unsafe fn begin_wakes(c: *mut Cpu) -> bool {
    let layers = r8(got(GOT_LAYERS));
    if !(layers <= 5 && (1u32 << layers) & 0x31 != 0) {
        return false;
    }
    call(c, RENDER_STATE, &[1, r64(got(0x7fcdd0))]); // gpWaterWakePixelData
    for (state, value) in [(0xb, 1), (8, 5), (9, 6)] {
        call(c, RENDER_STATE, &[state, value]);
    }
    true
}

/// A wake's width, alpha and direction between its points `i - 1` and `i`, drawn unless they are too far apart.
/// `frame` holds four CVector2D (+0x00..+0x18), alphaStart +0x20, alphaEnd +0x24 and the height +0x28.
struct Segment {
    previous: [f32; 2],
    point: [f32; 2],
    width: f32,
    previous_width: f32,
    previous_direction: [f32; 2],
    /// the ferry version adds 0.0 to both x coordinates (turning -0.0 into 0.0)
    shifted: bool,
}
unsafe fn wake_segment(c: *mut Cpu, frame: u64, s: &Segment) -> ([f32; 2], bool) {
    let [mut dx, mut dy] = [s.previous[0] - s.point[0], s.previous[1] - s.point[1]];
    let len2 = fma(dx, dx, dy * dy);
    let mut draw = true;
    if len2 > 9.0 {
        let len = sqrt(len2);
        let inv = 1.0 / len;
        dx *= inv;
        dy *= inv;
        draw = !(len > 13.0);
    }
    let (w0, w1) = (s.previous_width, s.width);
    let [px, py] = s.previous;
    let [qx, qy] = s.point;
    let [fx, fy] = s.previous_direction;
    let (px, qx) = if s.shifted { (px + 0.0, qx + 0.0) } else { (px, qx) };
    let a = [fma(-w0, fy, px), fma(w0, fx, py)];
    let b = [fma(w0, fy, px), fma(-w0, fx, py)];
    let e = [fma(w1, dy, qx), fma(-w1, dx, qy)];
    let d = [fma(-w1, dy, qx), fma(w1, dx, qy)];
    for (i, v) in [a, b, e, d].iter().enumerate() {
        w32f(frame + 8 * i as u64, v[0]);
        w32f(frame + 8 * i as u64 + 4, v[1]);
    }
    if draw {
        call(c, WAKE_STRIPS, &[frame, frame + 8, frame + 0x10, frame + 0x18, frame + 0x20, frame + 0x24, frame + 0x28]);
    }
    ([dx, dy], draw)
}

// RenderBoatWakes: up to 4 boats, each a ribbon along the points it left behind
effect!(G_500144, |c, _a| {
    if !begin_wakes(c) {
        return;
    }
    call(c, 0x4e6acc, &[]); // CBoat::FillBoatList
    let lifetime_at = got(0x7fcc00); // CBoat::WAKE_LIFETIME
    let fade_per_second = (f32::from_bits(0xbc23_d70a) / rf32(lifetime_at)) as f64;
    let boats = got(0x7fcc08); // CBoat::apNodeWakeGeneratingBoats
    let interval_at = got(0x7fcbf8); // CBoat::MIN_WAKE_INTERVAL
    with_stack(c, 0x40, |frame| unsafe {
        w32(frame + 0x28, 0x3e4c_cccd);
        for k in 0..4u64 {
            let boat = r64(boats + 8 * k);
            if boat == 0 {
                break;
            }
            let model = ri16(boat + 0x7c) as i64;
            let mut direction = [rf32(boat + 0x20), rf32(boat + 0x24)];
            let info = r64(r64(got(0x7f8fb0)).wrapping_add((model << 3) as u64));
            let col = call(c, 0x469e34, &[info]).0; // CBaseModelInfo::GetColModel
            let mut points = r16(boat + 0x486) as i32;
            let size = rf32(col + 0x20);
            w32(frame + 0x20, 0x437f_0000);
            if points >= 2 {
                let start_width = size * f32::from_bits(0x3f26_6666);
                let mut previous_width = start_width;
                let mut i = 1i32;
                loop {
                    let at = boat.wrapping_add((i as i64 * 4) as u64);
                    let age = rf32(lifetime_at) - rf32(at + 0x588);
                    let widen = fma(i as i16 as f32, f32::from_bits(0x3e42_8f5c), start_width);
                    let widened = fade_per_second.mul_add_fused(fmax(age, 0.0) as f64, widen as f64);
                    let width = widened as f32 / rf32(interval_at);
                    let width = if width < 0.0 { 1.0 } else { width };
                    let mut alpha = 0.0;
                    if points - 1 != i {
                        let v = age * -600.0 / rf32(lifetime_at) + 500.0;
                        alpha = fmax(fmin(v, 255.0), 0.0);
                    }
                    w32f(frame + 0x24, alpha);
                    let p = boat.wrapping_add((i as i64 * 8) as u64);
                    let segment = Segment {
                        previous: [rf32(p + 0x480), rf32(p + 0x484)],
                        point: [rf32(p + 0x488), rf32(p + 0x48c)],
                        width,
                        previous_width,
                        previous_direction: direction,
                        shifted: false,
                    };
                    let (along, drawn) = wake_segment(c, frame, &segment);
                    if drawn {
                        points = r16(boat + 0x486) as i32;
                    }
                    previous_width = width;
                    direction = along;
                    let next = (i as i64 as i32).wrapping_add(1) as i16 as i32;
                    w32f(frame + 0x20, alpha);
                    if next >= points {
                        break;
                    }
                    i = next;
                }
            }
            call(c, RENDER_AND_EMPTY_STRIPS, &[]);
        }
    });
});

trait Fused {
    fn mul_add_fused(self, b: f64, c: f64) -> f64;
}
impl Fused for f64 {
    /// self * b + c with a single rounding.
    #[inline]
    fn mul_add_fused(self, b: f64, c: f64) -> f64 {
        #[target_feature(enable = "fma")]
        unsafe fn inner(a: f64, b: f64, c: f64) -> f64 {
            use core::arch::x86_64::*;
            _mm_cvtsd_f64(_mm_fmadd_sd(_mm_set_sd(a), _mm_set_sd(b), _mm_set_sd(c)))
        }
        unsafe { inner(self, b, c) }
    }
}

// RenderFerryWakes: the same for the two ferries
effect!(G_50045c, |c, _a| {
    if !begin_wakes(c) {
        return;
    }
    let ferries = got(0x7fb4c0); // CFerry::mspInst
    with_stack(c, 0x40, |frame| unsafe {
        for k in 0..4 {
            w64(frame + 8 * k, 0);
        }
        w32(frame + 0x28, 0x3e4c_cccd);
        for f in 0..2u64 {
            let mut inst = r64(ferries);
            let entity = r64(inst + 8 * f + 0x18);
            if entity != 0 {
                w32(frame + 0x20, 0x437f_0000);
                let mut direction = [rf32(entity + 0x20), rf32(entity + 0x24)];
                let mut count = r16(inst + 2 * f + 0x2a) as u32;
                if count >= 2 {
                    let mut previous_width = 0.0f32;
                    let mut i = 1i32;
                    loop {
                        let age = 900.0 - rf32(inst.wrapping_add(0x100 * f).wrapping_add((i as i64 * 4) as u64) + 0x430);
                        let n = i as i16 as f32;
                        let alpha = fmin(fma(-512.0 / count as f32, n, 512.0), 255.0);
                        w32f(frame + 0x24, alpha);
                        let widen = fma(n, f32::from_bits(0x3f98_51ec), 35.0);
                        let age = if age < 0.0 { -age } else { age };
                        let half = fma(age, f32::from_bits(0xb73a_69dc), widen) * 0.5;
                        let width = if half < 0.0 { 1.0 } else { half };
                        let p = inst.wrapping_add(0x200 * f).wrapping_add((i as i64 * 8) as u64);
                        let segment = Segment {
                            previous: [rf32(p + 0x28), rf32(p + 0x2c)],
                            point: [rf32(p + 0x30), rf32(p + 0x34)],
                            width,
                            previous_width,
                            previous_direction: direction,
                            shifted: true,
                        };
                        let (along, drawn) = wake_segment(c, frame, &segment);
                        if drawn {
                            inst = r64(ferries);
                        }
                        w32f(frame + 0x20, alpha);
                        previous_width = width;
                        direction = along;
                        count = r16(inst + 2 * f + 0x2a) as u32;
                        let next = (i as u32).wrapping_add(1) as i16 as i32;
                        if next >= count as i32 {
                            break;
                        }
                        i = next;
                    }
                }
            }
            call(c, RENDER_AND_EMPTY_STRIPS, &[]);
        }
    });
});

// ---- sea birds -----------------------------------------------------------------------------------------------------

// RenderSeaBirds: by day in fair weather, now and then a bird near a camera that stays put
effect!(G_4fec14, |c, _a| {
    let camera = got(0x7f9190); // TheCamera
    let (cx, cy, cz, cw) = (rf32(camera + 0x30), rf32(camera + 0x34), rf32(camera + 0x38), r32(camera + 0x3c));
    let hour = r8(got(0x7f9770)) as u32; // CClock::ms_nGameClockHours
    if call(c, 0x4b8a04, &[]).0 & 1 != 0 || call(c, 0x4b8a18, &[]).0 & 1 != 0 {
        return; // CCullZones::CamNoRain / PlayerNoRain
    }
    if r16(got(0x7fa6e8)) & !4 != 0 || hour.wrapping_sub(7) > 12 {
        return; // CWeather::NewWeatherType
    }
    const LAST_POSITION: u64 = G + 0x9cab7c;
    let (position_guard, time_guard) = (G + 0x9cab88, G + 0x9cab90);
    once(c, position_guard, || unsafe {
        w32(LAST_POSITION, 0);
        w32(LAST_POSITION + 4, 0);
        w32(LAST_POSITION + 8, 0);
    });
    once(c, time_guard, || {});
    let abs = |v: f32| f32::from_bits(v.to_bits() & 0x7fff_ffff);
    let moved = abs(rf32(LAST_POSITION) - cx) + abs(rf32(LAST_POSITION + 4) - cy)
        + abs(rf32(LAST_POSITION + 8) - cz);
    let now = got(GOT_TIME);
    if !(moved <= 1.5) {
        w32f(LAST_POSITION, cx);
        w32f(LAST_POSITION + 4, cy);
        w32f(LAST_POSITION + 8, cz);
        w32(G + 0x9cab98, r32(now)); // since when the camera has been here
        return;
    }
    let t = r32(now);
    if t.wrapping_sub(r32(G + 0x9cab98)) < 5001 || t.wrapping_sub(r32(G + 0x9cab9c)) < 1001 {
        return;
    }
    w32(G + 0x9cab9c, t);
    let random_real = |c: *mut Cpu| unsafe { call(c, 0x2e0b40, &[]).1 };
    let distance = fma(random_real(c), 60.0, 90.0);
    let k = (call(c, 0x2e0ae8, &[]).0 as u32 & 0x3ff) as u64; // base::Random
    let cos = rf32(got(0x7f96b8) + 4 * k); // CParticle::m_CosTable
    let sin = rf32(got(0x7f96b0) + 4 * k);
    with_stack(c, 0x40, |frame| unsafe {
        let (velocity, position) = (frame, frame + 0x10);
        w32f(position, fma(distance, cos - sin, cx));
        w32f(position + 4, fma(distance, cos + sin, cy));
        let z = cz + fma(random_real(c), 20.0, 10.0);
        w32f(position + 8, z);
        w32(position + 0xc, cw);
        let vx = fma(random_real(c), 2.0, -1.0);
        w32f(velocity, vx);
        let vy = fma(random_real(c), 2.0, -1.0);
        w64(velocity + 8, 0x3f80_0000_0000_0000);
        w32f(velocity + 4, vy);
        call_f(c, 0x48bcc8, &[0x4b, position, velocity, 0, 0, 0, 0, 0], &[0.0]); // CParticle::AddParticle
    });
});

extern "C" {
    fn imp___cxa_guard_acquire(c: *mut Cpu);
    fn imp___cxa_guard_release(c: *mut Cpu);
}
/// The initialisation of a function-local static, as the compiler emits it.
unsafe fn once(c: *mut Cpu, guard: u64, init: impl FnOnce()) {
    if r8(guard) & 1 != 0 {
        return;
    }
    let mut cpu: Cpu = *c;
    cpu.x[0] = guard;
    imp___cxa_guard_acquire(&mut cpu);
    if cpu.x[0] as u32 != 0 {
        init();
        cpu = *c;
        cpu.x[0] = guard;
        imp___cxa_guard_release(&mut cpu);
    }
}
