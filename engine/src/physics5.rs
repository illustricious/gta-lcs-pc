//! CPhysical::ApplyGravity (0x348810), rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! Plain case: the z speed loses 0.008 per time step. With `gGravityCheat` on, the player's vehicle instead falls
//! towards the surface under it: a probe two units down its own up axis gives a normal, a function-local static
//! vector is eased towards that normal (straight up without a hit), and gravity pulls against that vector.
//!
//! Both cases are shadow-verified: the probe writes only locals (and advances the world's scan code, which no
//! result depends on), and the statics and their guards are restored between the two runs.

use crate::cpu::Cpu;
use crate::guest::{call, fma, fmin, sqrt};
use crate::math::{load, store};
use crate::mem::*;
use crate::physics::time_step;
use crate::verify::{self, Ret};

const FIND_PLAYER_VEHICLE: u64 = 0x354114;
const PROCESS_LINE_OF_SIGHT: u64 = 0x3749dc; // CWorld::ProcessLineOfSight
const GOT_GRAVITY_CHEAT: u64 = 0x7f9b20; // gGravityCheat (u8)
const GRAVITY_UP: u64 = 0x85543c; // static CVector of ApplyGravity
const UP_GUARD: u64 = 0x855448; // its guard
const PROBE_GUARD: u64 = 0x855450; // guard of a second static without a constructor body

extern "C" {
    fn G_348810_orig(c: *mut Cpu);
    fn imp___cxa_guard_acquire(c: *mut Cpu);
    fn imp___cxa_guard_release(c: *mut Cpu);
}

unsafe fn import(c: *mut Cpu, f: unsafe extern "C" fn(*mut Cpu), x0: u64) -> u32 {
    let mut cpu: Cpu = *c;
    cpu.x[0] = x0;
    f(&mut cpu);
    cpu.x[0] as u32
}

/// The initialisation of a function-local static, as the compiler emits it.
unsafe fn once(c: *mut Cpu, guard: u64, init: impl FnOnce()) {
    if r8(guard) & 1 == 0 && import(c, imp___cxa_guard_acquire, guard) != 0 {
        init();
        import(c, imp___cxa_guard_release, guard);
    }
}

#[repr(C, align(16))]
struct ColPoint([f32; 32]);

/// ProcessLineOfSight against buildings only. Its last five flags are passed on the guest stack.
unsafe fn probe(c: *mut Cpu, start: u64, end: &[f32; 4], col: &mut ColPoint) -> bool {
    let mut entity = 0u64;
    let sp = (*c).x[31];
    let args = (sp - 0x200) & !0xf;
    for i in 0..5 {
        w64(args + 8 * i, 0);
    }
    (*c).x[31] = args;
    let found = call(
        c,
        PROCESS_LINE_OF_SIGHT,
        &[start, end.as_ptr() as u64, col.0.as_mut_ptr() as u64, core::ptr::addr_of_mut!(entity) as u64, 1, 0, 0, 0],
    )
    .0;
    (*c).x[31] = sp;
    found & 1 != 0
}

unsafe fn towards_surface(c: *mut Cpu, p: u64) {
    once(c, G + UP_GUARD, || unsafe { store(G + GRAVITY_UP, &[0.0, 0.0, 1.0]) });
    once(c, G + PROBE_GUARD, || {});
    let (pos, up): ([f32; 3], [f32; 3]) = (load(p + 0x40), load(p + 0x30));
    let end = [pos[0] - (up[0] + up[0]), pos[1] - (up[1] + up[1]), pos[2] - (up[2] + up[2]), 1.0];
    let mut col = ColPoint([0.0; 32]);
    col.0[3] = 1.0; // point (+0)
    col.0[8] = 1.0; // normal (+0x14)
    let n = if probe(c, p + 0x40, &end, &mut col) { [col.0[5], col.0[6], col.0[7]] } else { [0.0, 0.0, 1.0] };

    let ts = time_step();
    let half = ts * 0.5;
    let a = if half < 0.05 { 0.05 } else { fmin(half, 0.8) };
    let b = 1.0 - a;
    let old: [f32; 3] = load(G + GRAVITY_UP);
    let x = n[0] * a + old[0] * b;
    let y = old[1] * b + a * n[1];
    let z = old[2] * b + a * n[2];
    let len2 = fma(z, z, fma(x, x, y * y));
    let dir = if len2 < 0.1 {
        [0.0, 0.0, 1.0]
    } else {
        let inv = 1.0 / sqrt(len2);
        [x * inv, y * inv, z * inv]
    };
    store(G + GRAVITY_UP, &dir);
    let pull = f32::from_bits(0x3c03126f); // 0.008
    let v: [f32; 3] = load(p + 0x90);
    store(p + 0x90, &[v[0] - (dir[0] * pull) * ts, v[1] - (dir[1] * pull) * ts, v[2] - ts * (dir[2] * pull)]);
}

unsafe fn apply_gravity(c: *mut Cpu, p: u64) {
    if r16(p + 0x182) & 2 == 0 {
        return;
    }
    if r8(got(GOT_GRAVITY_CHEAT)) != 0 && call(c, FIND_PLAYER_VEHICLE, &[]).0 == p {
        towards_surface(c, p);
    } else {
        w32f(p + 0x98, fma(time_step(), f32::from_bits(0xbc03126f), rf32(p + 0x98))); // -0.008
    }
}

#[no_mangle]
pub unsafe extern "C" fn G_348810(c: *mut Cpu) {
    let p = (*c).x[0];
    let regions = [(p + 0x90, 12), (G + GRAVITY_UP, 12), (G + UP_GUARD, 8), (G + PROBE_GUARD, 8)];
    verify::port_regions(c, G_348810_orig, Ret::None, &regions, |c| unsafe { apply_gravity(c, c.x[0]) });
}
