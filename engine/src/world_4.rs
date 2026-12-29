//! CCam helpers, camera fades and the CEntity / CPhysical / CObject constructors (libGame.so 2.4.379).

use crate::cpu::Cpu;
use crate::guest::{call, call_f, fcvtzu, fma, fmax, sqrt};
use crate::mem::*;

const TIME_STEP: u64 = 0x7f91e8; // GOT
const TIME_MS: u64 = 0x7f9208; // GOT
const CAMERA: u64 = 0x7f9190; // GOT: TheCamera
const PLAYER_INDEX: u64 = 0x7f9118; // GOT
const PLAYER_INFOS: u64 = 0x7f9120; // GOT
const RSL_CAMERA: u64 = 0x7f9330; // GOT: RslCamera *
const DM_AUDIO: u64 = 0x7f9098; // GOT
const FADE_ALPHA: u64 = 0x7f9710; // GOT
const MUSIC_FADE_LEFT: u64 = 0x7f96a8; // GOT: float
const PED_VIEW_POINT: u64 = 0x7f93a0; // GOT: CVector
const STREAMING: u64 = 0x7f9060; // GOT
const ENTITY_VTABLE: u64 = 0x7f9850; // GOT
const PHYSICAL_VTABLE: u64 = 0x7f9e00; // GOT
const OBJECT_VTABLE: u64 = 0x7fb548; // GOT
const UNIT_W: u64 = 0x235bc0; // 16 bytes: the default 4th vector column

const ATAN2F: u64 = 0x7c9280;
const SINCOSF: u64 = 0x7c9270;
const LIMIT_ANGLE: u64 = 0x7cbf70;
const SET_NEAR_CLIP: u64 = 0x7cbfa0;
const GET_NEAR_CLIP: u64 = 0x7cc080;
const WATER_NO_WAVES: u64 = 0x7cc2a0;
const WATER_LEVEL: u64 = 0x7cc040;
const TEST_SPHERE: u64 = 0x7cc090;
const VECTORS_FOR_RSL: u64 = 0x7cc000;
const CROSS: u64 = 0x7cc010;
const FIND_PLAYER_PED: u64 = 0x7c9de0;
const CLEAR_RENDER_LISTS: u64 = 0x7cc870;
const EFFECTS_VOLUME: u64 = 0x7cb760;
const MUSIC_VOLUME: u64 = 0x7cb770;
const DIRECTORY_DTOR: u64 = 0x7c9d40;
const DELETE: u64 = 0x7c8b50;
const LOAD_COLLISION: u64 = 0x7d19c0;
const LOAD_ALL: u64 = 0x7c9e20;
const PLACEABLE_CTOR: u64 = 0x7cbf00;
const RANDOM: u64 = 0x7c9330;
const DELETE_RSL_OBJECT: u64 = 0x7ccbe0;
const RESOLVE_REFERENCES: u64 = 0x7ccc00;
const MATRIX_DESTROY: u64 = 0x7caa70;
const ENTITY_CTOR: u64 = 0x7ccb10;
const ENTITY_DTOR: u64 = 0x7ccb30;
const FLUSH_ENTRIES: u64 = 0x7ccfc0;
const PHYSICAL_CTOR: u64 = 0x7ced80;
const SET_MODEL: u64 = 0x7ccbc0;
const SET_MODEL_NO_CREATE: u64 = 0x7ccbd0;
const OBJECT_INIT: u64 = 0x7d4020;
const OBJECT_DTOR: u64 = 0x7d3fe0;

#[inline]
unsafe fn words(at: u64, values: &[u32]) {
    for (i, v) in values.iter().enumerate() {
        w32(at + 4 * i as u64, *v);
    }
}
unsafe fn copy16(from: u64, to: u64) {
    let (a, b) = (r64(from), r64(from + 8));
    w64(to, a);
    w64(to + 8, b);
}
unsafe fn zero16(to: u64) {
    w64(to, 0);
    w64(to + 8, 0);
}
/// atan2 brought to 0..2pi.
unsafe fn heading(c: *mut Cpu, y: f32, x: f32) -> f32 {
    let a = call_f(c, ATAN2F, &[], &[y, x]).1;
    if a < 0.0 { a + f32::from_bits(0x40c9_0fdb) } else { a }
}

/// void CCam::Process_1rstPersonPedOnPC: empty.
#[no_mangle]
pub unsafe extern "C" fn G_31efac(_c: *mut Cpu) {}

/// void CCam::ClipIfPedInFrontOfPlayer: pulls the near plane in when a ped stands close ahead.
#[no_mangle]
pub unsafe extern "C" fn G_3134a4(c: *mut Cpu) {
    let camera = got(CAMERA);
    let (fx, fy) = (rf32(camera + 0x10), rf32(camera + 0x14));
    let (x, y) = (rf32(camera + 0xaa0), rf32(camera + 0xaa4));
    let forward = heading(c, fy, fx);
    let player = r64(got(PLAYER_INFOS) + r8(got(PLAYER_INDEX)) as u64 * 0x1a0);
    let count = r16(player + 0x898) as u64;
    let near = (0..count).map(|i| r64(player + 0x848 + 8 * i)).position(|p| p != 0 && unsafe { r32(p + 0x3dc) } != 0x37);
    let Some(i) = near else { return };
    let ped = r64(player + 0x848 + 8 * i as u64);
    let dx = rf32(ped + 0x40) - x;
    let dy = rf32(ped + 0x44) - y;
    let angle = heading(c, dy, dx);
    let apart = call_f(c, LIMIT_ANGLE, &[], &[forward - angle]).1;
    if !(f32::from_bits(apart.to_bits() & 0x7fff_ffff) < f32::from_bits(0x3fc9_0fdb)) {
        return;
    }
    let distance = sqrt(fma(dx, dx, dy * dy));
    if !(distance < 1.25) {
        return;
    }
    let plane = fmax(distance + -1.25 + f32::from_bits(0x3f66_6666), f32::from_bits(0x3d4c_cccd));
    (*c).x[0] = call_f(c, SET_NEAR_CLIP, &[r64(got(RSL_CAMERA))], &[plane]).0;
}

/// void CCam::FixSourceAboveWaterLevel(const CVector &)
#[no_mangle]
pub unsafe extern "C" fn G_322ae8(c: *mut Cpu) {
    let (this, target) = ((*c).x[0], (*c).x[1]);
    if rf32(target + 8) < -2.0 {
        return;
    }
    let mut level = -6000.0f32;
    let out = &mut level as *mut f32 as u64;
    let source = [rf32(this + 0x1ac), rf32(this + 0x1b0), rf32(this + 0x1b4)];
    if call_f(c, WATER_NO_WAVES, &[out], &source).0 & 1 != 0 && rf32(this + 0x1b4) < rf32(out) {
        w32(this + 0x1b4, r32(out));
    }
}

/// void CCam::MakePedsCloseToCamVanish
#[no_mangle]
pub unsafe extern "C" fn G_322b74(c: *mut Cpu) {
    let this = (*c).x[0];
    let mut at = [r32(this + 0x1ac), r32(this + 0x1b0), r32(this + 0x1b4), r32(this + 0x1b8)];
    // the last two flags of TestSphereAgainstWorld go on the stack
    let stack = (*c).x[31];
    (*c).x[31] = stack - 16;
    w8(stack - 8, 0);
    w8(stack - 16, 0);
    let hit = call_f(c, TEST_SPHERE, &[at.as_mut_ptr() as u64, 0, 0, 0, 1, 0, 0, 0], &[1.0]).0;
    (*c).x[31] = stack;
    if hit == 0 || r64(hit + 0x58) & 0xe != 6 {
        return;
    }
    if hit == call(c, FIND_PLAYER_PED, &[]).0 {
        let view = got(PED_VIEW_POINT);
        let dy = rf32(view + 4) - rf32(this + 0x1b0);
        let dx = rf32(view) - rf32(this + 0x1ac);
        let camera = got(RSL_CAMERA);
        let dz = rf32(view + 8) - rf32(this + 0x1b4);
        let distance = sqrt(fma(dz, dz, fma(dx, dx, dy * dy)));
        let near = call(c, GET_NEAR_CLIP, &[r64(camera)]).1 + f32::from_bits(0x3dcc_cccd);
        if !(distance < near) {
            return;
        }
    }
    w64(hit + 0x58, r64(hit + 0x58) & 0xfff7_ffff_fff7_ffff | 0x0008_0000_0000_0000);
}

/// void CCam::Process_Player_Fallen_Water(const CVector &, float, float, float)
#[no_mangle]
pub unsafe extern "C" fn G_31b00c(c: *mut Cpu) {
    let (this, target) = ((*c).x[0], (*c).x[1]);
    let camera = got(CAMERA);
    let height = rf32(this + 0x184);
    w32(this + 0xc4, 0x428c_0000);
    let (x, y) = (rf32(this + 0x17c), rf32(this + 0x180));
    w8(camera + 0xa1, 0);
    let z = height + 4.0;
    let w = r32(this + 0x188);
    wf32(this + 0x1ac, x);
    wf32(this + 0x1b0, y);
    w32(this + 0x1b8, w);
    wf32(this + 0x1b4, z);
    let dy = rf32(target + 4) - y;
    let dx = rf32(target) - x;
    let tz = rf32(target + 8);
    w32(this + 0x1a8, 0x3f80_0000);
    let dz = tz - z;
    wf32(this + 0x1a0, dy);
    wf32(this + 0x1a4, dz);
    let square = fma(dz, dz, fma(dx, dx, dy * dy));
    if !(square <= 0.0) {
        let inverse = 1.0 / sqrt(square);
        wf32(this + 0x19c, dx * inverse);
        wf32(this + 0x1a0, dy * inverse);
        wf32(this + 0x1a4, dz * inverse);
    } else {
        w32(this + 0x19c, 0x3f80_0000);
    }
    (*c).x[0] = call(c, VECTORS_FOR_RSL, &[this]).0;
}

/// void CCam::Process_Circle(const CVector &, float, float, float): the camera goes around the target.
#[no_mangle]
pub unsafe extern "C" fn G_31b2d4(c: *mut Cpu) {
    let (this, target) = ((*c).x[0], (*c).x[1]);
    let angle = (r32(got(TIME_MS)) & 0xfff) as f32 * f32::from_bits(0x3ac9_0fdb);
    w32(this + 0xc4, 0x428c_0000);
    let mut out = [0.0f32; 2]; // sine, cosine
    let p = out.as_mut_ptr() as u64;
    call_f(c, SINCOSF, &[p, p + 4], &[angle]);
    let scale = f32::from_bits(0x3f43_ccb3);
    let (vx, vy) = (rf32(p) * scale, rf32(p + 4) * scale);
    w64(this + 0x1a4, r64(G + 0x232648));
    wf32(this + 0x19c, vx);
    wf32(this + 0x1a0, vy);
    let (mx, my) = (vx * -4.0, vy * -4.0);
    let tz = rf32(target + 8);
    let (tx, ty) = (rf32(target), rf32(target + 4));
    let z = tz + f32::from_bits(0x4024_eb73);
    w32(this + 0x1b8, 0x3f80_0000);
    wf32(this + 0x1ac, tx + mx);
    wf32(this + 0x1b0, ty + my);
    wf32(this + 0x1b4, z + 1.0);
    (*c).x[0] = call(c, VECTORS_FOR_RSL, &[this]).0;
}

/// Calls CrossProduct, whose result goes through x8.
unsafe fn cross(c: *mut Cpu, out: u64, a: u64, b: u64) {
    let keep = (*c).x[8];
    (*c).x[8] = out;
    call(c, CROSS, &[a, b]);
    (*c).x[8] = keep;
}

/// void CCam::GetVectorsReadyForRsl: normalizes the view direction and makes the up vector square to it.
#[no_mangle]
pub unsafe extern "C" fn G_31393c(c: *mut Cpu) {
    let this = (*c).x[0];
    let (up, front) = (this + 0x1cc, this + 0x19c);
    let y = rf32(this + 0x1a0);
    let x = rf32(this + 0x19c);
    copy16(G + 0x233bd0, up);
    let z = rf32(this + 0x1a4);
    let square = fma(z, z, fma(x, x, y * y));
    if !(square <= 0.0) {
        let inverse = 1.0 / sqrt(square);
        let (x, y, z) = (x * inverse, y * inverse, z * inverse);
        wf32(front, x);
        wf32(front + 4, y);
        wf32(front + 8, z);
        if x == 0.0 && y == 0.0 {
            w64(front, 0x38d1_b717_38d1_b717);
        }
    } else {
        w32(front, 0x3f80_0000);
    }
    let mut result = [0.0f32; 4];
    let r = result.as_mut_ptr() as u64;
    cross(c, r, front, up);
    let (x, y) = (rf32(r), rf32(r + 4));
    let mut right = [0.0f32, y, rf32(r + 8), rf32(r + 12)];
    let square = fma(right[2], right[2], fma(x, x, y * y));
    if !(square <= 0.0) {
        let inverse = 1.0 / sqrt(square);
        right[0] = x * inverse;
        right[1] = y * inverse;
        right[2] *= inverse;
    } else {
        right[0] = 1.0;
    }
    cross(c, r, right.as_ptr() as u64, front);
    copy16(r, up);
}

/// bool CCam::IsTargetInWater(const CVector &)
#[no_mangle]
pub unsafe extern "C" fn G_313ba4(c: *mut Cpu) {
    let this = (*c).x[0];
    let target = r64(this + 0x250);
    if target == 0 {
        (*c).x[0] = 0;
        return;
    }
    let z = rf32(target + 0x48);
    let mut level = -6000.0f32;
    let out = &mut level as *mut f32 as u64;
    let at = [rf32(target + 0x40), rf32(target + 0x44), z];
    if call_f(c, WATER_LEVEL, &[out, 0], &at).0 & 1 == 0 {
        wf32(out, -6000.0);
    }
    let target = r64(this + 0x250);
    let under_flag = if r64(target + 0x58) & 0xe == 6 {
        r32(target + 0x1c8) & 0x10000 != 0
    } else {
        r16(target + 0x2d2) & 0x100 != 0
    };
    if under_flag || (r16(target + 0x182) & 0x10 != 0 && z < rf32(out)) {
        (*c).x[0] = 1;
        return;
    }
    copy16(this + 0x1ac, this + 0x17c);
    (*c).x[0] = 0;
}

/// CCam::CCam()
#[no_mangle]
pub unsafe extern "C" fn G_32e660(c: *mut Cpu) {
    let t = (*c).x[0];
    let a = t + 0x10c;
    let unit = G + UNIT_W;
    w8(t + 0x1b, 0);
    w16(t + 0x1c, 4);
    copy16(unit, t + 0x284);
    copy16(unit, a + 0x80);
    copy16(G + 0x2347d0, a + 0x90);
    copy16(unit, a);
    copy16(unit, a + 0x10);
    w64(t + 0x24, r64(G + 0x232e00));
    copy16(G + 0x233bd0, a + 0xc0);
    copy16(unit, a + 0xd0);
    w16(t + 0x13, 1);
    w64(t + 0xd0, r64(G + 0x232820));
    w32(t + 0x17, 0x0100_0000);
    copy16(unit, a + 0x20);
    copy16(unit, a + 0x30);
    zero16(t + 0x268);
    copy16(unit, a + 0x40);
    copy16(unit, a + 0x50);
    w64(t + 0xa4, 0);
    let d2 = r64(G + 0x232c00);
    w64(t + 0xdc, 0);
    w64(t + 0x40, 0);
    w64(t + 0x58, 0);
    copy16(unit, a + 0x60);
    copy16(unit, a + 0x70);
    w64(t + 0x38, 0x3d0e_fa35_0000_0003);
    copy16(unit, a + 0xa0);
    copy16(unit, a + 0xb0);
    copy16(unit, t);
    w32(t + 0x2c, 0);
    w64(t + 0x98, 0);
    words(t + 0xc0, &[0]);
    w32(t + 0xd8, 0);
    w32(t + 0xcc, 0);
    w32(t + 0x48, 0x3f00_0000);
    w64(t + 0x90, d2);
    w8(t + 0x16, 0);
    w32(t + 0x8c, 0);
    w32(t + 0x60, 0);
    w64(t + 0x74, 0);
    w64(t + 0x6c, 0);
    w32(t + 0x7c, 0);
    copy16(unit, a + 0xe0);
    copy16(unit, a + 0xf0);
    w64(a + 0x130, 0);
    copy16(unit, a + 0x100);
    copy16(unit, a + 0x110);
    w32(t + 0x244, 0);
    copy16(unit, a + 0x120);
    w64(t + 0x248, 0);
    w64(t + 0x27c, 0);
}

/// `value` as the alpha of the screen fade.
unsafe fn set_alpha(value: f32) {
    let alpha = fcvtzu(value).min(255);
    w8(got(FADE_ALPHA), alpha as u8);
}

unsafe fn step_of(seconds_per: f32) -> f32 {
    rf32(got(TIME_STEP)) / seconds_per * 255.0
}

/// void CCamera::ProcessFade
#[no_mangle]
pub unsafe extern "C" fn G_32bcb8(c: *mut Cpu) {
    let this = (*c).x[0];
    let fading = this + 0x1980;
    if r8(fading) == 0 {
        w8(fading + 1, 0);
        return;
    }
    let direction = r16(this + 0x1a90);
    let amount = this + 0x1984;
    let value;
    let mut clear = false;
    if direction == 0 {
        let seconds = rf32(this + 0x1a68);
        let mut full = seconds == 0.0;
        let mut now = 0.0;
        if !full {
            now = rf32(amount) + step_of(50.0) / seconds;
            wf32(amount, now);
            full = !(now < 255.0) && !now.is_nan();
        }
        if full {
            w8(fading, 0);
            wf32(amount, 255.0);
            now = 255.0;
        }
        value = now;
    } else if direction == 1 {
        let seconds = rf32(this + 0x1a68);
        if seconds == 0.0 {
            w32(amount, 0);
            clear = true;
            value = 0.0;
        } else {
            let step = rf32(got(TIME_STEP)) / 50.0;
            let now = rf32(amount);
            if now == 255.0 && rf32(got(MUSIC_FADE_LEFT)) > 0.0 {
                let left = got(MUSIC_FADE_LEFT);
                wf32(left, rf32(left) - step);
                value = 255.0;
            } else {
                let next = now + step * -255.0 / seconds;
                wf32(amount, next);
                clear = next <= 0.0;
                value = if clear { 0.0 } else { next };
            }
        }
    } else {
        value = rf32(amount);
    }
    if clear {
        call(c, CLEAR_RENDER_LISTS, &[]);
        w8(fading, 0);
        w32(amount, 0);
    }
    set_alpha(value);
}

/// void CCamera::ProcessMusicFade
#[no_mangle]
pub unsafe extern "C" fn G_32be14(c: *mut Cpu) {
    let this = (*c).x[0];
    let active = this + 0x198b;
    let amount = this + 0x1a64;
    let level;
    if r8(active) != 0 {
        if r16(this + 0x1a9a) == 1 {
            let seconds = rf32(this + 0x1a6c);
            let mut now = 0.0;
            let mut done = seconds == 0.0;
            if !done {
                now = rf32(amount) + step_of(-50.0) / seconds;
                wf32(amount, now);
                done = now <= 0.0;
            }
            if done {
                now = 0.0;
                w8(active, 0);
                w32(amount, 0);
            }
            level = Some(now);
        } else if r16(this + 0x1a90) != 0 {
            level = Some(rf32(amount));
        } else {
            let seconds = rf32(this + 0x1a6c);
            let mut now = 0.0;
            let mut full = seconds == 0.0;
            if !full {
                now = rf32(amount) + step_of(50.0) / seconds;
                wf32(amount, now);
                full = now >= 255.0;
            }
            if full {
                w8(active, 0);
                now = 255.0;
                wf32(amount, 255.0);
            }
            level = Some(now);
        }
    } else if r8(active + 1) != 0 {
        w8(active + 1, 0);
        w8(this + 0x6d, 1);
        level = None;
    } else {
        return;
    }
    let volume = match level {
        Some(v) => fma(v / 255.0, -127.0, 127.0) as i32 as u32 as u64,
        None => 127,
    };
    let audio = got(DM_AUDIO);
    call(c, EFFECTS_VOLUME, &[audio, volume]);
    (*c).x[0] = call(c, MUSIC_VOLUME, &[audio, volume]).0;
}

/// void CStreaming::Shutdown
#[no_mangle]
pub unsafe extern "C" fn G_4a6750(c: *mut Cpu) {
    let at = r64(got(STREAMING)) + 0x3046c;
    let directory = r64(at + 4);
    w32(at, 0);
    if directory != 0 {
        call(c, DIRECTORY_DTOR, &[directory]);
        (*c).x[0] = call(c, DELETE, &[directory]).0;
    }
}

/// void CStreaming::LoadSceneCollision(const CVector &)
#[no_mangle]
pub unsafe extern "C" fn G_4af898(c: *mut Cpu) {
    call(c, LOAD_COLLISION, &[(*c).x[0], 0]);
    (*c).x[0] = call(c, LOAD_ALL, &[0]).0;
}

/// CEntity::CEntity()
#[no_mangle]
pub unsafe extern "C" fn G_32fcbc(c: *mut Cpu) {
    let this = (*c).x[0];
    call(c, PLACEABLE_CTOR, &[this + 0x10]);
    let vtable = got(ENTITY_VTABLE);
    w16(this + 0x78, 0);
    let flags = r64(this + 0x58);
    w64(this + 0x70, 0);
    w8(this + 0x7f, 0);
    w16(this + 0x7c, 0xffff);
    // bits 1..51 of the flags take the start value
    let field = ((1u64 << 51) - 1) << 1;
    w64(this, vtable + 0x10);
    w64(this + 0x58, flags & !field | (0x4_0020u64 << 1) & field);
    let random = call(c, RANDOM, &[]).0;
    w16(this + 0x7a, random as u16);
    w64(this + 0x60, 0);
}

/// CEntity::~CEntity()
#[no_mangle]
pub unsafe extern "C" fn G_32fd3c(c: *mut Cpu) {
    let this = (*c).x[0];
    w64(this, got(ENTITY_VTABLE) + 0x10);
    call(c, DELETE_RSL_OBJECT, &[this]);
    call(c, RESOLVE_REFERENCES, &[this]);
    if r8(this + 0x58) & 1 != 0 {
        let matrix = r64(this + 0x50);
        if matrix != 0 {
            call(c, MATRIX_DESTROY, &[matrix]);
        }
    }
}

/// CEntity::~CEntity(), deleting
#[no_mangle]
pub unsafe extern "C" fn G_32fda0(c: *mut Cpu) {
    let this = (*c).x[0];
    call(c, ENTITY_DTOR, &[this]);
    (*c).x[0] = call(c, DELETE, &[this]).0;
}

/// CPhysical::CPhysical()
#[no_mangle]
pub unsafe extern "C" fn G_3478f4(c: *mut Cpu) {
    let t = (*c).x[0];
    call(c, ENTITY_CTOR, &[t]);
    let vtable = got(PHYSICAL_VTABLE);
    zero16(t + 0x118);
    w32(t + 0xf8, 0x3f80_0000);
    w32(t + 0x17c, 0x3f80_0000);
    let kind = r16(t + 0x182);
    let flags = r64(t + 0x58);
    w64(t + 0xf0, 0x3dcc_cccd_3dcc_cccd);
    w64(t, vtable + 0x10);
    w16(t + 0x129, 0);
    for at in [0x90, 0xa0, 0xb0, 0xc0, 0xd0, 0xe0] {
        copy16(G + UNIT_W, t + at);
    }
    zero16(t + 0x16c);
    w64(t + 0x164, 0);
    for at in [0x130, 0x140, 0x150] {
        zero16(t + at);
    }
    w8(t + 0x184, 1);
    w16(t + 0x180, 0);
    w64(t + 0x58, flags | 0x200);
    w8(t + 0x128, 0);
    w32(t + 0x160, 0);
    w64(t + 0x84, 0x42c8_0000_ffff_fffb);
    w16(t + 0x186, 0);
    copy16(G + UNIT_W, t + 0x108);
    w16(t + 0x182, kind & 0xf000 | 2);
}

/// The vtable and the collision list of a physical object being destroyed.
unsafe fn destroy_physical(c: *mut Cpu, this: u64) {
    w64(this, got(PHYSICAL_VTABLE) + 0x10);
    call(c, FLUSH_ENTRIES, &[this + 0x118]);
    (*c).x[0] = call(c, ENTITY_DTOR, &[this]).0;
}

/// CPhysical::~CPhysical()
#[no_mangle]
pub unsafe extern "C" fn G_3479c4(c: *mut Cpu) {
    destroy_physical(c, (*c).x[0]);
}

/// CPhysical::~CPhysical(), deleting
#[no_mangle]
pub unsafe extern "C" fn G_347a00(c: *mut Cpu) {
    let this = (*c).x[0];
    destroy_physical(c, this);
    (*c).x[0] = call(c, DELETE, &[this]).0;
}

/// CObject::CObject()
#[no_mangle]
pub unsafe extern "C" fn G_40b9c0(c: *mut Cpu) {
    let t = (*c).x[0];
    call(c, PHYSICAL_CTOR, &[t]);
    let vtable = got(OBJECT_VTABLE);
    w32(t + 0x1f0, 0);
    let a = r64(t + 0x1d8);
    w32(t + 0x200, 0);
    let flags = r64(t + 0x58);
    w8(t + 0x1f4, 0);
    w32(t + 0x208, 0);
    w16(t + 0x238, 0);
    w64(t, vtable + 0x10);
    w64(t + 0x1d0, 0);
    w64(t + 0x1d8, a & !1);
    w8(t + 0x1f7, 0);
    copy16(G + UNIT_W, t + 0x228);
    let kind = r16(t + 0x1f5);
    w64(t + 0x58, flags & 0xffff_ffff_ffff_fff1 | 8);
    w16(t + 0x1fa, 0);
    w16(t + 0x20c, 0xffff);
    w64(t + 0x220, 0);
    w16(t + 0x1f5, kind & 0xfd02);
    zero16(t + 0x210);
    w8(t + 0x7f, 0xd);
}

/// CObject::CObject(int model, bool create)
#[no_mangle]
pub unsafe extern "C" fn G_40ba68(c: *mut Cpu) {
    let (t, model, create) = ((*c).x[0], (*c).x[1], (*c).x[2]);
    call(c, PHYSICAL_CTOR, &[t]);
    let vtable = got(OBJECT_VTABLE);
    let a = r64(t + 0x1d8);
    copy16(G + UNIT_W, t + 0x228);
    w64(t, vtable + 0x10);
    w64(t + 0x1d0, 0);
    w64(t + 0x1d8, a & !1);
    call(c, if create & 1 != 0 { SET_MODEL } else { SET_MODEL_NO_CREATE }, &[t, model]);
    (*c).x[0] = call(c, OBJECT_INIT, &[t]).0;
}

/// CObject::~CObject(), deleting: the pool slot is freed by operator delete.
#[no_mangle]
pub unsafe extern "C" fn G_40c034(c: *mut Cpu) {
    let this = (*c).x[0];
    call(c, OBJECT_DTOR, &[this]);
    (*c).x[0] = this;
    crate::world_3::G_40c0a0(c);
}
