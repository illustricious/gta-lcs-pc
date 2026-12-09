//! Fading peds and cars in and out.
//!
//! `CEntity::UpdateDistanceFade` is rewritten from libGame.so 2.4.379. It adds a fixed amount of alpha every frame
//! (dv_fadeInRate 32, dv_fadeOutRate 16): about a quarter of a second at the phone's 30 fps, but 8 frames, which reads
//! as popping in, at 120 fps. Here the amounts follow the time step instead.
//!
//! The game also starts the alpha at 0 for random cars and road blocks but not for random peds, which therefore appear
//! solid, often on screen. Peds created by `CPopulation::AddToPopulation` now start at 0 as well.
//!
//! lcs.ini `spawn_fade` is the length of the fade-in in seconds; 0 restores the original behaviour.

use crate::cpu::Cpu;
use crate::guest::call;
use crate::mem::*;
use crate::verify;
use core::sync::atomic::{AtomicU32, Ordering};

const GET_ALPHA: u64 = 0x4bd84c; // CVisibilityComponents::GetObjectDistanceAlpha
const SET_ALPHA: u64 = 0x4bdd18; // CVisibilityComponents::SetObjectDistanceAlpha
const GOT_CUTSCENE_RUNNING: u64 = 0x7f9010;
const GOT_CAMERA: u64 = 0x7f9190;
const GOT_FADE_IN_RATE: u64 = 0x7f9890;
const GOT_FADE_OUT_RATE: u64 = 0x7f9898;
const GOT_TIME_STEP: u64 = 0x7f91e8; // CTimer::ms_fTimeStep, in 1/50 s

static SPAWN_FADE: AtomicU32 = AtomicU32::new(0); // seconds, as f32 bits
static POPULATING: AtomicU32 = AtomicU32::new(0);

/// Host setting, set every frame.
#[no_mangle]
pub extern "C" fn lcs_set_spawn_fade(seconds: f32) {
    let s = if seconds.is_finite() && seconds > 0.0 { seconds.min(3.0) } else { 0.0 };
    SPAWN_FADE.store(s.to_bits(), Ordering::Relaxed);
}

fn spawn_fade() -> f32 {
    if verify::enabled() { 0.0 } else { f32::from_bits(SPAWN_FADE.load(Ordering::Relaxed)) }
}

extern "C" {
    fn G_331460_orig(c: *mut Cpu);
    fn G_463948_orig(c: *mut Cpu);
    fn G_46585c_orig(c: *mut Cpu);
}

unsafe fn rate(slot: u64) -> i32 {
    ri32(got(slot) + 0x4c)
}

/// Alpha added per frame for fading in and removed per frame for fading out.
unsafe fn steps() -> (i32, i32) {
    let (fade_in, fade_out) = (rate(GOT_FADE_IN_RATE), rate(GOT_FADE_OUT_RATE));
    let seconds = spawn_fade();
    if seconds <= 0.0 {
        return (fade_in, fade_out);
    }
    let frame = rf32(got(GOT_TIME_STEP)) / 50.0; // seconds
    let in_step = (255.0 * frame / seconds + 0.5) as i32;
    // the fade-out keeps the speed it has at 30 fps
    let out_step = (fade_out as f32 * frame * 30.0 + 0.5) as i32;
    (in_step.max(1), out_step.max(1))
}

unsafe fn next_alpha(entity: u64, alpha: i32) -> i32 {
    if r8(got(GOT_CUTSCENE_RUNNING)) != 0 || r8(got(GOT_CAMERA) + 0x85) != 0 {
        return 0xff;
    }
    let (fade_in, fade_out) = steps();
    if r8(entity + 0x5d) & 1 != 0 {
        alpha.saturating_sub(fade_out).max(0)
    } else if alpha < 0xff {
        alpha.saturating_add(fade_in).min(0xff)
    } else {
        alpha
    }
}

/// CEntity::UpdateDistanceFade
#[no_mangle]
pub unsafe extern "C" fn G_331460(c: *mut Cpu) {
    let entity = (*c).x[0];
    let object = r64(entity + 0x70);
    let alpha = call(c, GET_ALPHA, &[object]).0 as i32;
    let ours = next_alpha(entity, alpha);
    if verify::enabled() {
        // the original changes the object, so let only it write and compare what it wrote
        G_331460_orig(c);
        if object != 0 {
            let theirs = call(c, GET_ALPHA, &[object]).0 as i32;
            verify::record(G_331460_orig, ours as u64, theirs as u64);
        }
        return;
    }
    call(c, SET_ALPHA, &[object, ours as u32 as u64]);
}

/// CPopulation::AddToPopulation: the random peds around the player.
#[no_mangle]
pub unsafe extern "C" fn G_463948(c: *mut Cpu) {
    POPULATING.fetch_add(1, Ordering::Relaxed);
    G_463948_orig(c);
    POPULATING.fetch_sub(1, Ordering::Relaxed);
}

/// CPopulation::AddPed: start random peds transparent so UpdateDistanceFade brings them in.
#[no_mangle]
pub unsafe extern "C" fn G_46585c(c: *mut Cpu) {
    G_46585c_orig(c);
    let ped = (*c).x[0];
    if ped != 0 && POPULATING.load(Ordering::Relaxed) != 0 && spawn_fade() > 0.0 {
        let object = r64(ped + 0x70);
        if object != 0 {
            call(c, SET_ALPHA, &[object, 0]);
        }
    }
}
