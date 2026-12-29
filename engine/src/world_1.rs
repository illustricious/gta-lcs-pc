//! Small CCamera and CCam functions (libGame.so 2.4.379).

use crate::cpu::Cpu;
use crate::guest::{call, call_f, fma, fmax, fmin, sqrt};
use crate::mem::*;

const TIME_MS: u64 = 0x7f9208; // GOT: CTimer::m_snTimeInMilliseconds
const CAMERA: u64 = 0x7f9190; // GOT: TheCamera
const PLAYER_INDEX: u64 = 0x7f9118; // GOT
const PLAYER_INFOS: u64 = 0x7f9120; // GOT
const PAUSED: u64 = 0x7f9498; // GOT
const WEAPON_FLAG: u64 = 0x7f9688; // GOT
const WEAPON_FLAG_2: u64 = 0x7f9690; // GOT
const FADE_SOURCE: u64 = 0x7f96a0; // GOT
const FADE_TARGET: u64 = 0x7f96a8; // GOT
const MOUSE_CAM: u64 = 0x7f9488; // GOT
const FADE_DONE: u64 = 0x7f9710; // GOT
const FADE_RED: u64 = 0x7f9738; // GOT
const FADE_GREEN: u64 = 0x7f9748; // GOT
const FADE_BLUE: u64 = 0x7f9740; // GOT
const SHAKE_SCALE: u64 = 0x2331c8; // a double
const NO_AVERAGE: u64 = 0x232710; // 8 bytes
const APPEARANCE_ZOOMS: u64 = 0x2333b0; // appearance 2..5 -> row
const ZOOM_ROWS: u64 = 0x7ed1e8; // 3 pointers to rows of floats
const PED_ZOOMS: u64 = 0x23a35c; // 3 floats

const FIND_PLAYER_PED: u64 = 0x7c9de0;
const FIND_PLAYER_VEHICLE: u64 = 0x7ca670;
const ATAN2F: u64 = 0x7c9280;
const ASINF: u64 = 0x7cc2e0;
const DELETE_ARRAY: u64 = 0x7c90b0;
const TIMER_SUSPEND: u64 = 0x7ca180;
const TIMER_RESUME: u64 = 0x7ca1a0;
const CAMERA_PROCESS: u64 = 0x7cbea0;
const LOAD_SCENE: u64 = 0x7cc6c0;
const MOTION_BLUR_RENDER: u64 = 0x7cc8c0;
const MOTION_BLUR_OPEN: u64 = 0x7cc930;
const VEHICLE_APPEARANCE: u64 = 0x7ca930;
const VIEW_MATRIX: u64 = 0x7cc920;
const MATRIX_DESTROY: u64 = 0x7caa70;

/// The CCam at `index` of the camera's array, as an offset base.
#[inline]
unsafe fn cam_of(camera: u64, index: u64) -> u64 {
    camera + index * 0x298
}

unsafe fn copy_words(from: u64, to: u64, count: u64) {
    for i in 0..count {
        w32(to + 4 * i, r32(from + 4 * i));
    }
}

/// void CCamera::SetCamPositionForFixedMode(const CVector &, const CVector &)
#[no_mangle]
pub unsafe extern "C" fn G_326ec0(c: *mut Cpu) {
    let (this, source, up) = ((*c).x[0], (*c).x[1], (*c).x[2]);
    copy_words(source, this + 0x9d0, 4);
    copy_words(up, this + 0x9e0, 4);
    w8(this + 0x1988, 0);
}

/// The heading of the player ped in 0..2pi goes into the camera.
unsafe fn face_like_player(c: *mut Cpu, flag: u64) {
    let this = (*c).x[0];
    w8(this + flag, 1);
    let ped = call(c, FIND_PLAYER_PED, &[]).0;
    if ped != 0 {
        let mut angle = call_f(c, ATAN2F, &[], &[rf32(ped + 0x24), rf32(ped + 0x20)]).1;
        if angle < 0.0 {
            angle += f32::from_bits(0x40c9_0fdb);
        }
        wf32(this + 0x120, angle);
    }
}

/// void CCamera::SetCameraDirectlyBehindForFollowPed_CamOnAString
#[no_mangle]
pub unsafe extern "C" fn G_326f0c(c: *mut Cpu) {
    face_like_player(c, 0x62);
}

/// void CCamera::SetCameraDirectlyInFrontForFollowPed_CamOnAString
#[no_mangle]
pub unsafe extern "C" fn G_32e0a4(c: *mut Cpu) {
    face_like_player(c, 0x63);
}

/// void CCamera::DeleteCutSceneCamDataMemory
#[no_mangle]
pub unsafe extern "C" fn G_327f00(c: *mut Cpu) {
    let this = (*c).x[0];
    for i in 0..4 {
        let at = this + 0xaf0 + 8 * i;
        let data = r64(at);
        if data != 0 {
            call(c, DELETE_ARRAY, &[data]);
            w64(at, 0);
        }
    }
}

/// void CCamera::Fade(float seconds, short direction)
#[no_mangle]
pub unsafe extern "C" fn G_328094(c: *mut Cpu) {
    let (this, direction, seconds) = ((*c).x[0], (*c).x[1] as u32, (*c).s(0));
    if direction & 0xffff != 0 && rf32(this + 0x1984) == 255.0 {
        call(c, TIMER_SUSPEND, &[]);
        call(c, CAMERA_PROCESS, &[this]);
        call(c, LOAD_SCENE, &[this + 0x30]);
        call(c, TIMER_RESUME, &[]);
    }
    w16(this + 0x1a90, direction as u16);
    wf32(this + 0x1a68, seconds);
    w16(this + 0x1980, 0x101);
    if seconds > 0.0 {
        w32(got(FADE_TARGET), r32(got(FADE_SOURCE) + 0x4c));
    }
    let time = got(TIME_MS);
    let in_script = r8(this + 0x6d);
    let now = r32(time);
    w32(this + 0x1aa0, now);
    if in_script == 0 {
        w16(this + 0x1a9a, direction as u16);
        wf32(this + 0x1a6c, seconds);
        w32(this + 0x1aa4, now);
        w8(this + 0x198b, 1);
    }
}

/// void CCamera::CamShake(float strength, float x, float y, float z)
#[no_mangle]
pub unsafe extern "C" fn G_327df8(c: *mut Cpu) {
    if crate::porttest_hook(0x327df8, c) {
        return;
    }
    let this = (*c).x[0];
    let (strength, x, y, z) = ((*c).s(0), (*c).s(1), (*c).s(2), (*c).s(3));
    let cam = cam_of(this, r8(this + 0x8f) as u64);
    let dy = rf32(cam + 0x350) - y;
    let dx = rf32(cam + 0x34c) - x;
    let flat = sqrt(fma(dx, dx, dy * dy));
    let dz = rf32(cam + 0x354) - z;
    let start = r32(this + 0x90);
    let now = r32(got(TIME_MS));
    let distance = fmin(sqrt(fma(flat, flat, dz * dz)), 100.0);
    let k = rf64(G + SHAKE_SCALE);
    let near = fma64(distance as f64, k, 1.0) as f32;
    let elapsed = now.wrapping_sub(start) as f32;
    let left = fma(elapsed, f32::from_bits(0xba83_126f), rf32(this + 0x12c)) * near;
    let new = near * strength;
    let old = fmax_nm(fmin_nm(left, 2.0), 0.0);
    if new > old {
        wf32(this + 0x12c, new);
        w32(this + 0x90, now);
    }
}

/// ARM64 fminnm / fmaxnm against a constant: a NaN gives the other operand.
fn fmin_nm(a: f32, b: f32) -> f32 {
    if a.is_nan() { b } else { fmin(a, b) }
}
fn fmax_nm(a: f32, b: f32) -> f32 {
    if a.is_nan() { b } else { fmax(a, b) }
}

/// ARM64 fmadd on doubles.
fn fma64(a: f64, b: f64, c: f64) -> f64 {
    #[target_feature(enable = "fma")]
    unsafe fn inner(a: f64, b: f64, c: f64) -> f64 {
        use core::arch::x86_64::*;
        _mm_cvtsd_f64(_mm_fmadd_sd(_mm_set_sd(a), _mm_set_sd(b), _mm_set_sd(c)))
    }
    unsafe { inner(a, b, c) }
}

/// The active CCam if it is in the fly-by mode (0x11), else the other one if it is.
unsafe fn flyby_cam(this: u64) -> Option<u64> {
    let active = r8(this + 0x8f) as u64;
    [cam_of(this, active), cam_of(this, !active & 1)].into_iter().find(|&cam| unsafe { r16(cam + 0x1bc) } == 0x11)
}

/// void CCamera::FinishCutscene
#[no_mangle]
pub unsafe extern "C" fn G_329914(c: *mut Cpu) {
    let this = (*c).x[0];
    if let Some(cam) = flyby_cam(this) {
        wf32(cam + 0x240, r32(cam + 0x1c0) as f32);
    }
    w32(this + 0x150, 0x3f80_0000);
    w8(this + 0x65, 1);
}

/// float CCamera::Find3rdPersonQuickAimPitch
#[no_mangle]
pub unsafe extern "C" fn G_329d04(c: *mut Cpu) {
    let this = (*c).x[0];
    let above = (0.5 - rf32(this + 0x198)) * f32::from_bits(0x3fe6_6666);
    let cam = cam_of(this, r8(this + 0x8f) as u64);
    let part = rf32(cam + 0x264) * (above * 0.5);
    let offset = part * f32::from_bits(0x4049_0fdb) / 180.0;
    let up = fmax(fmin(rf32(cam + 0x344), 1.0), -1.0);
    let angle = call_f(c, ASINF, &[], &[up]).1;
    (*c).set_s(0, -(angle + offset));
}

/// unsigned CCamera::GetCutSceneFinishTime
#[no_mangle]
pub unsafe extern "C" fn G_329d8c(c: *mut Cpu) {
    let this = (*c).x[0];
    (*c).x[0] = match flyby_cam(this) {
        Some(cam) => r32(cam + 0x1c0) as u64,
        None => 0,
    };
}

/// void CCamera::TakeControl(CEntity *, short mode, short transition, int controller)
#[no_mangle]
pub unsafe extern "C" fn G_32b89c(c: *mut Cpu) {
    let (this, mut target) = ((*c).x[0], (*c).x[1]);
    let (mut mode, transition, who) = ((*c).x[2] as u32, (*c).x[3] as u32, (*c).x[4] as u32);
    if who == 2 && r32(this + 0xd0) == 1 {
        return;
    }
    let camera = got(CAMERA);
    w32(this + 0xd0, who);
    if target != 0 {
        if mode & 0xffff == 0 {
            let flags = r64(r64(camera + 0xae8) + 0x58) & 0xe;
            mode = if flags == 6 { 4 } else if flags == 4 { 0x12 } else { 0 };
        }
    } else if call(c, FIND_PLAYER_VEHICLE, &[]).0 != 0 {
        target = call(c, FIND_PLAYER_VEHICLE, &[]).0;
    } else {
        target = r64(got(PLAYER_INFOS) + r8(got(PLAYER_INDEX)) as u64 * 0x1a0);
    }
    w8(this + 0x74, 0);
    w64(camera + 0xae8, target);
    w16(this + 0x1a98, mode as u16);
    w16(this + 0x1a9c, transition as u16);
    w8(this + 0x73, 0);
    w8(this + 0x7a, 1);
    (*c).x[0] = call(c, FIND_PLAYER_PED, &[]).0;
}

/// void CCamera::TakeControlNoEntity(const CVector &, short transition, int controller)
#[no_mangle]
pub unsafe extern "C" fn G_32e014(c: *mut Cpu) {
    let (this, at, transition, who) = ((*c).x[0], (*c).x[1], (*c).x[2] as u16, (*c).x[3] as u32);
    if who == 2 && r32(this + 0xd0) == 1 {
        return;
    }
    w32(this + 0xd0, who);
    w16(this + 0x1a98, 0xf);
    w16(this + 0x73, 0x100);
    copy_words(at, this + 0x9c0, 3);
    let w = r32(at + 0xc);
    w16(this + 0x1a9c, transition);
    w8(this + 0x7a, 1);
    w32(this + 0x9cc, w);
}

/// void CCamera::RenderMotionBlur
#[no_mangle]
pub unsafe extern "C" fn G_32e06c(c: *mut Cpu) {
    let this = (*c).x[0];
    call(c, MOTION_BLUR_RENDER, &[this + 0x1aa8, r64(this + 0xae0)]);
}

/// void CCamera::SetFadeColour(unsigned char, unsigned char, unsigned char)
#[no_mangle]
pub unsafe extern "C" fn G_32e0f4(c: *mut Cpu) {
    let (this, red, green, blue) = ((*c).x[0], (*c).x[1] as u8, (*c).x[2] as u8, (*c).x[3] as u8);
    if r8(this + 0x1980) != 0 || r8(got(FADE_DONE)) == 0xff {
        return;
    }
    let to_red = got(FADE_RED);
    w8(this + 0x8d, (red == 2 && green == 2 && blue == 2) as u8);
    let (to_green, to_blue) = (got(FADE_GREEN), got(FADE_BLUE));
    w8(to_red, red);
    w8(to_green, green);
    w8(to_blue, blue);
}

/// void CCamera::SetNewPlayerWeaponMode(short mode, short minimum, short maximum)
#[no_mangle]
pub unsafe extern "C" fn G_32e16c(c: *mut Cpu) {
    let (this, mode, low, high) = ((*c).x[0], (*c).x[1] as u32, (*c).x[2] as u16, (*c).x[3] as u16);
    if r8(got(PAUSED)) != 0 {
        return;
    }
    let flag = got(WEAPON_FLAG);
    w16(this + 0x984, mode as u16);
    let in_script = r8(this + 0x6e);
    w16(this + 0x98e, high);
    w16(this + 0x98c, low);
    let flagged = r8(flag);
    w32(this + 0x988, 0);
    if in_script | flagged != 0 || r16(cam_of(this, r8(this + 0x8f) as u64) + 0x1bc) == 0xf {
        return;
    }
    let mode = mode & 0xffff;
    if mode <= 0x2e && (1u64 << mode) & 0x4004_0000_0180 != 0 {
        w8(got(WEAPON_FLAG_2), 1);
    }
}

/// void CCamera::SetZoomValueCamStringScript(short)
#[no_mangle]
pub unsafe extern "C" fn G_32e33c(c: *mut Cpu) {
    let (this, zoom) = ((*c).x[0], (*c).x[1] as u32);
    let target = r64(this + 0x3f0);
    let index = zoom as u16 as i16 as i64 as u64;
    if r64(target + 0x58) & 0xe == 4 {
        let appearance = call(c, VEHICLE_APPEARANCE, &[target]).0 as u32;
        let step = appearance.wrapping_sub(2);
        let row = if step <= 3 { r64(G + APPEARANCE_ZOOMS + 8 * step as u64) } else { 0 };
        if zoom & 0xffff <= 2 {
            let floats = r64(G + ZOOM_ROWS + 8 * index);
            w32(this + 0x130, r32(floats.wrapping_add(row.wrapping_mul(4))));
        }
        w8(this + 0x81, 1);
    } else {
        let camera = got(CAMERA);
        if zoom & 0xffff <= 2 {
            w32(camera + 0x148, r32(G + PED_ZOOMS + 4 * index));
        }
        w8(camera + 0x80, 1);
    }
}

/// Copies the right, forward, up and position rows of a matrix into the camera's view matrix.
unsafe fn copy_view(from: u64, this: u64) {
    for row in 0..4 {
        copy_words(from + 0x10 * row, this + 0x1990 + 0x10 * row, 3);
    }
}

/// void CCamera::UpdateViewMatrix
#[no_mangle]
pub unsafe extern "C" fn G_32e45c(c: *mut Cpu) {
    let this = (*c).x[0];
    copy_view(r64(this + 0x19d0), this);
}

/// void CCamera::SetRslCamera(RslCamera *)
#[no_mangle]
pub unsafe extern "C" fn G_32e24c(c: *mut Cpu) {
    let (this, camera) = ((*c).x[0], (*c).x[1]);
    w64(this + 0xae0, camera);
    let matrix = call(c, VIEW_MATRIX, &[camera]).0;
    let old = r64(this + 0x19d0);
    if old != 0 && r8(this + 0x19d8) & 1 != 0 {
        call(c, MATRIX_DESTROY, &[old]);
    }
    let flags = r64(this + 0x19d8);
    w64(this + 0x19d0, matrix);
    let camera = r64(this + 0xae0);
    w64(this + 0x19d8, flags & !1);
    copy_view(matrix, this);
    (*c).x[0] = call(c, MOTION_BLUR_OPEN, &[this + 0x1aa8, camera]).0;
}

/// CVector CCam::DoAverageOnVector(const CVector &): the mean of the last vectors; the result goes through x8.
#[no_mangle]
pub unsafe extern "C" fn G_313604(c: *mut Cpu) {
    let (this, new, out) = ((*c).x[0], (*c).x[1], (*c).x[8]);
    let count = this + 0x34;
    let history = this + 0x1dc;
    let mut plain = true;
    if r8(this + 0x1a) != 0 {
        w64(this + 0x30, r64(G + NO_AVERAGE));
    } else if r32(count) == 3 {
        // full: the two newer entries move down
        let a: [u32; 4] = core::array::from_fn(|i| r32(history + 0x10 + 4 * i as u64));
        let b: [u32; 4] = core::array::from_fn(|i| r32(new + 4 * i as u64));
        for i in 0..4 {
            w32(history + 4 * i, a[i as usize]);
            w32(history + 0x10 + 4 * i, b[i as usize]);
        }
        plain = false;
    }
    if plain {
        let index = r32(this + 0x30) as i32 as i64;
        copy_words(new, history.wrapping_add((index * 16) as u64), 4);
    }
    let last = r32(this + 0x30) as i32;
    let (mut x, mut y, mut z) = (0.0f32, 0.0f32, 0.0f32);
    let mut n = 0i32;
    if last >= 0 {
        loop {
            let at = history.wrapping_add((n as i64 * 16) as u64);
            n += 1;
            x = rf32(at) + x;
            y = rf32(at + 4) + y;
            z = rf32(at + 8) + z;
            if n > last {
                break;
            }
        }
    }
    let inverse = 1.0 / n as f32; // infinite (and a NaN mean) for a negative index, as the original
    let filled = r32(count) as i32;
    w32(out + 0xc, 0x3f80_0000);
    let filled = filled.wrapping_add(1);
    w32(this + 0x30, last.wrapping_add(1) as u32);
    w32(count, filled as u32);
    wf32(out, x * inverse);
    wf32(out + 4, y * inverse);
    wf32(out + 8, inverse * z);
    if last >= 1 {
        w32(this + 0x30, 1);
    }
    if filled >= 4 {
        w32(count, 3);
    }
}

/// bool CCam::Using3rdPersonMouseCam
#[no_mangle]
pub unsafe extern "C" fn G_322c98(c: *mut Cpu) {
    let this = (*c).x[0];
    let mut result = false;
    if r8(got(MOUSE_CAM)) != 0 {
        if r16(this + 0x1c) == 4 {
            result = true;
        } else if r8(got(CAMERA) + 0x6e) != 0
            && call(c, FIND_PLAYER_PED, &[]).0 != 0
            && r32(call(c, FIND_PLAYER_PED, &[]).0 + 0x3dc) != 0x32
            && r16(this + 0x1c) != 1
        {
            let target = r64(this + 0x250);
            result = target == call(c, FIND_PLAYER_PED, &[]).0;
        }
    }
    (*c).x[0] = result as u64;
}

/// The camera follows the player again, in the vehicle or on foot. Returns nothing.
unsafe fn follow_player(c: *mut Cpu, this: u64) {
    let vehicle = call(c, FIND_PLAYER_VEHICLE, &[]).0;
    let camera = got(CAMERA);
    let infos = got(PLAYER_INFOS);
    let index;
    if vehicle != 0 {
        w16(this + 0x1a98, 0x12);
        let vehicle = call(c, FIND_PLAYER_VEHICLE, &[]).0;
        let at = got(PLAYER_INDEX);
        w64(camera + 0xae8, vehicle);
        index = r8(at) as u64;
    } else {
        let at = got(PLAYER_INDEX);
        w16(this + 0x1a98, 4);
        index = r8(at) as u64;
        w64(camera + 0xae8, r64(infos + index * 0x1a0));
    }
    let slot = infos + index * 0x1a0;
    let state = r32(r64(slot) + 0x3dc);
    if state == 0x3a || state == 0x38 || state == 0x35 {
        w16(this + 0x1a98, 0x12);
        w64(camera + 0xae8, r64(r64(slot) + 0x608));
    }
    if state == 0x3c {
        w16(this + 0x1a98, 4);
        w64(camera + 0xae8, r64(slot));
    }
}

/// void CCamera::RestoreWithJumpCut(bool)
#[no_mangle]
pub unsafe extern "C" fn G_327c64(c: *mut Cpu) {
    let (this, force) = ((*c).x[0], (*c).x[1]);
    if r8(this + 0x1ae4) != 0 && force & 1 == 0 {
        return;
    }
    w32(this + 0xd0, 0);
    w16(this + 0x1a9c, 2);
    w16(this + 0x78, 1);
    w16(this + 0x73, 1);
    w8(this + 0x1ae4, 0);
    w32(this + 0x150, 0);
    w8(this + 0x7b, 0);
    w32(this + 0x1a94, 0x15);
    w8(this + 0x198a, 0);
    w8(this + 0x64, 1);
    w16(this + 0x89, 0);
    follow_player(c, this);
    w16(this + 0x80, 0);
}

/// void CCamera::Restore
#[no_mangle]
pub unsafe extern "C" fn G_3268dc(c: *mut Cpu) {
    let this = (*c).x[0];
    if r8(this + 0x1ae4) != 0 {
        return;
    }
    w8(this + 0x79, 0);
    w16(this + 0x73, 1);
    w16(this + 0x1a9c, 1);
    w32(this + 0x1a94, 0x15);
    w32(this + 0x150, 0);
    w8(this + 0x7b, 0);
    w8(this + 0x198a, 0);
    w32(this + 0xd0, 0);
    follow_player(c, this);
    w16(this + 0x89, 0);
    w16(this + 0x80, 0);
    w32(this + 0x17c, 0);
    w8(this + 0x7a, 1);
    w8(this + 0x64, 1);
}
