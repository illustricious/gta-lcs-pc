//! CPhysical forces and CEntity queries, rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! CEntity: +0x10 CMatrix (right +0x10, forward +0x20, up +0x30, position +0x40), +0x58 u64 flags (bits 1..3 type),
//! +0x60 reference list, +0x7c i16 model index.
//! CPhysical: +0x90 move speed, +0xa0 turn speed, +0xb0 friction move speed, +0xc0 friction turn speed (CVectors),
//! +0xf0 mass, +0xf4 turn mass, +0xfc air resistance, +0x108 centre of mass, +0x12a u8 collision record count,
//! +0x130 collision records, +0x182 u16 flags (bit 8: frozen).

use crate::cpu::Cpu;
use crate::guest::{call, call_f, fma, fmin, sqrt};
use crate::math::{cross, load, rotate_vector, store, transform};
use crate::mem::*;
use crate::verify::{self, Ret};

const GET_COL_MODEL: u64 = 0x469e34; // CBaseModelInfo::GetColModel
const POWF: u64 = 0x7c91c0; // PLT
const GOT_MODEL_INFO: u64 = 0x7f8fb0; // CModelInfo::ms_modelInfoPtrs
const GOT_TIME_STEP: u64 = 0x7f91e8; // CTimer::ms_fTimeStep
const GOT_EMPTY_REFS: u64 = 0x7fa1f8; // CReferences::pEmptyList

extern "C" {
    fn G_348500_orig(c: *mut Cpu);
    fn G_348568_orig(c: *mut Cpu);
    fn G_3487c4_orig(c: *mut Cpu);
    fn G_348afc_orig(c: *mut Cpu);
    fn G_348b4c_orig(c: *mut Cpu);
    fn G_348c4c_orig(c: *mut Cpu);
    fn G_348c80_orig(c: *mut Cpu);
    fn G_34a078_orig(c: *mut Cpu);
    fn G_34de84_orig(c: *mut Cpu);
    fn G_34e374_orig(c: *mut Cpu);
    fn G_34e3d8_orig(c: *mut Cpu);
    fn G_350064_orig(c: *mut Cpu);
    fn G_34de44_orig(c: *mut Cpu);
    fn G_3319b0_orig(c: *mut Cpu);
    fn G_331afc_orig(c: *mut Cpu);
    fn G_3ed78c_orig(c: *mut Cpu);
    fn G_35dc00_orig(c: *mut Cpu);
    fn G_35dc58_orig(c: *mut Cpu);
    fn G_35dc9c_orig(c: *mut Cpu);
    fn G_35dd0c_orig(c: *mut Cpu);
}

pub(crate) fn addr<T>(v: &T) -> u64 {
    v as *const T as u64
}

pub(crate) unsafe fn time_step() -> f32 {
    rf32(got(GOT_TIME_STEP))
}

/// Speed limit of the force functions: [-4, 4], NaN passes through.
pub(crate) fn limit(v: f32) -> f32 {
    if v < -4.0 {
        -4.0
    } else {
        fmin(v, 4.0)
    }
}

/// field += v * scale, optionally limited.
pub(crate) unsafe fn add_scaled(field: u64, v: [f32; 3], scale: f32, limited: bool) {
    let old: [f32; 3] = load(field);
    let new: [f32; 3] = core::array::from_fn(|i| {
        let sum = v[i] * scale + old[i];
        if limited { limit(sum) } else { sum }
    });
    store(field, &new);
}

pub(crate) unsafe fn move_force(p: u64, force: [f32; 3]) {
    add_scaled(p + 0x90, force, 1.0 / rf32(p + 0xf0), true);
}

unsafe fn friction_move_force(p: u64, force: [f32; 3]) {
    add_scaled(p + 0xb0, force, 1.0 / rf32(p + 0xf0), false);
}

/// Torque of `force` applied at `point` (relative to the entity), about the centre of mass.
pub(crate) unsafe fn torque(p: u64, force: [f32; 3], point: [f32; 3]) -> [f32; 3] {
    let mut com = [0.0f32; 4];
    rotate_vector(p + 0x10, p + 0x108, core::ptr::addr_of_mut!(com) as u64);
    let com = core::ptr::read_volatile(&com);
    let arm = [point[0] - com[0], point[1] - com[1], point[2] - com[2], 1.0];
    let force = [force[0], force[1], force[2], 1.0];
    let mut out = [0.0f32; 4];
    cross(addr(&arm), addr(&force), core::ptr::addr_of_mut!(out) as u64);
    let out = core::ptr::read_volatile(&out);
    [out[0], out[1], out[2]]
}

pub(crate) unsafe fn turn_force(p: u64, force: [f32; 3], point: [f32; 3]) {
    let t = torque(p, force, point);
    add_scaled(p + 0xa0, t, 1.0 / rf32(p + 0xf4), true);
}

unsafe fn friction_turn_force(p: u64, force: [f32; 3], point: [f32; 3]) {
    let t = torque(p, force, point);
    add_scaled(p + 0xc0, t, 1.0 / rf32(p + 0xf4), false);
}

unsafe fn frozen(p: u64) -> bool {
    r16(p + 0x182) & 0x100 != 0
}

unsafe fn apply_move_speed(p: u64) {
    let v: [f32; 3] = load(p + 0x90);
    if frozen(p) || v[0].is_nan() {
        store(p + 0x90, &[0.0; 3]);
        return;
    }
    let ts = time_step();
    let pos: [f32; 3] = load(p + 0x40);
    store(p + 0x40, &[fma(v[0], ts, pos[0]), fma(v[1], ts, pos[1]), fma(v[2], ts, pos[2])]);
}

/// Fold the friction speeds into the speeds and clear them.
unsafe fn apply_friction(p: u64) {
    let v: [f32; 3] = load(p + 0x90);
    let t: [f32; 3] = load(p + 0xa0);
    let fv: [f32; 3] = load(p + 0xb0);
    let ft: [f32; 3] = load(p + 0xc0);
    store(p + 0x90, &[fv[0] + v[0], fv[1] + v[1], fv[2] + v[2]]);
    store(p + 0xa0, &[ft[0] + t[0], ft[1] + t[1], ft[2] + t[2]]);
    store(p + 0xb0, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
}

unsafe fn air_resistance(c: *mut Cpu, p: u64) {
    let drag = rf32(p + 0xfc);
    let v: [f32; 3] = load(p + 0x90);
    let t: [f32; 3] = load(p + 0xa0);
    let (move_k, turn_k) = if drag > f32::from_bits(0x3dcc_cccd) {
        // strong drag: a plain per-tick factor for both
        let k = call_f(c, POWF, &[], &[drag, time_step()]).1;
        (k, k)
    } else {
        let speed = sqrt(fma(v[2], v[2], fma(v[0], v[0], v[1] * v[1])));
        let k = call_f(c, POWF, &[], &[1.0 - drag * speed, time_step()]).1;
        (k, f32::from_bits(0x3f7d_70a4)) // 0.99
    };
    store(p + 0x90, &[v[0] * move_k, v[1] * move_k, v[2] * move_k]);
    store(p + 0xa0, &[t[0] * turn_k, t[1] * turn_k, t[2] * turn_k]);
}

/// Velocity of the point at `point`: turn x point + move, friction speeds included.
pub(crate) unsafe fn get_speed(p: u64, point: u64, out: u64) {
    let t: [f32; 3] = load(p + 0xa0);
    let ft: [f32; 3] = load(p + 0xc0);
    let turn = [t[0] + ft[0], t[1] + ft[1], t[2] + ft[2], 1.0];
    let [x, y, z]: [f32; 3] = load(point);
    let point = [x, y, z, 1.0];
    let mut r = [0.0f32; 4];
    cross(addr(&turn), addr(&point), core::ptr::addr_of_mut!(r) as u64);
    let r = core::ptr::read_volatile(&r);
    w32(out + 0xc, 0x3f80_0000);
    let v: [f32; 3] = load(p + 0x90);
    let fv: [f32; 3] = load(p + 0xb0);
    store(out, &[r[0] + v[0] + fv[0], r[1] + v[1] + fv[1], r[2] + v[2] + fv[2]]);
}

/// Rotate the matrix axes by the turn speed over one tick.
unsafe fn apply_turn_speed(p: u64) {
    if frozen(p) {
        store(p + 0xa0, &[0.0; 3]);
        return;
    }
    let t: [f32; 3] = load(p + 0xa0);
    if t == [0.0; 3] {
        return;
    }
    let ts = time_step();
    let step = [t[0] * ts, ts * t[1], ts * t[2], 1.0];
    for row in [p + 0x10, p + 0x20, p + 0x30] {
        let mut d = [0.0f32; 4];
        cross(addr(&step), row, core::ptr::addr_of_mut!(d) as u64);
        let d = core::ptr::read_volatile(&d);
        let a: [f32; 3] = load(row);
        store(row, &[d[0] + a[0], d[1] + a[1], d[2] + a[2]]);
    }
}

unsafe fn has_collided_with(p: u64, other: u64) -> bool {
    if r8(p + 0x5a) & 1 == 0 {
        return false;
    }
    (0..r8(p + 0x12a) as u64).any(|i| r64(p + 0x130 + 8 * i) == other)
}

pub(crate) unsafe fn col_model(c: *mut Cpu, entity: u64) -> u64 {
    let index = ri16(entity + 0x7c) as i64;
    let info = r64(r64(got(GOT_MODEL_INFO)).wrapping_add((index * 8) as u64));
    call(c, GET_COL_MODEL, &[info]).0
}

/// World position of the centre of the entity's bounding sphere.
unsafe fn bound_centre(c: *mut Cpu, entity: u64, out: u64) {
    let col = col_model(c, entity);
    let [x, y, z]: [f32; 3] = load(col);
    let centre = [x, y, z];
    transform(entity + 0x10, addr(&centre), out);
}

unsafe fn centre_of(c: *mut Cpu, entity: u64) -> [f32; 3] {
    let mut out = [0.0f32; 4];
    bound_centre(c, entity, core::ptr::addr_of_mut!(out) as u64);
    let out = core::ptr::read_volatile(&out);
    [out[0], out[1], out[2]]
}

fn within(a: [f32; 3], b: [f32; 3], radius: f32) -> bool {
    let (x, y, z) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    fma(z, z, fma(x, x, y * y)) < radius * radius
}

unsafe fn touching_entity(c: *mut Cpu, a: u64, b: u64) -> bool {
    let ca = centre_of(c, a);
    let cb = centre_of(c, b);
    let ra = rf32(col_model(c, a) + 0xc);
    let rb = rf32(col_model(c, b) + 0xc);
    within(ca, cb, ra + rb)
}

unsafe fn touching_sphere(c: *mut Cpu, entity: u64, point: u64, radius: f32) -> bool {
    let centre = centre_of(c, entity);
    let r = rf32(col_model(c, entity) + 0xc);
    within(centre, load(point), r + radius)
}

// References: nodes { +0 next, +8 CEntity** } taken from a shared free list.

unsafe fn register_reference(entity: u64, slot: u64) {
    if r64(entity + 0x58) & 0xe == 2 {
        return; // buildings never move or die
    }
    let head = r64(entity + 0x60);
    let mut n = head;
    while n != 0 {
        if r64(n + 8) == slot {
            return;
        }
        n = r64(n);
    }
    let empty = got(GOT_EMPTY_REFS);
    let free = r64(empty);
    if free == 0 {
        return;
    }
    w64(empty, r64(free));
    w64(free, head);
    w64(entity + 0x60, free);
    w64(free + 8, slot);
}

/// Move the node that `link` points at to the free list.
unsafe fn release(link: u64) {
    let empty = got(GOT_EMPTY_REFS);
    let n = r64(link);
    w64(link, r64(n));
    w64(n, r64(empty));
    w64(empty, n);
}

/// The link (a next field) that points at the node for `slot`, or 0.
unsafe fn find_link(entity: u64, slot: u64) -> u64 {
    let mut link = entity + 0x60;
    loop {
        let n = r64(link);
        if n == 0 {
            return 0;
        }
        if r64(n + 8) == slot {
            return link;
        }
        link = n;
    }
}

/// Clear every pointer still referring to the entity and free the whole list.
unsafe fn resolve_references(entity: u64) {
    if r64(entity + 0x58) & 0xe == 0xa {
        return;
    }
    let head = r64(entity + 0x60);
    if head == 0 {
        return;
    }
    let mut n = head;
    while n != 0 {
        let slot = r64(n + 8);
        if r64(slot) == entity {
            w64(slot, 0);
        }
        n = r64(n);
    }
    let mut tail = r64(entity + 0x60);
    while r64(tail) != 0 {
        tail = r64(tail);
    }
    let empty = got(GOT_EMPTY_REFS);
    w64(tail, r64(empty));
    let head = r64(entity + 0x60);
    w64(entity + 0x60, 0);
    w64(empty, head);
}

/// Drop the references whose pointer no longer refers to the entity.
unsafe fn prune_references(entity: u64) {
    let mut link = entity + 0x60;
    let mut n = r64(link);
    while n != 0 {
        let next = r64(n);
        if r64(r64(n + 8)) != entity {
            release(link);
        } else {
            link = n;
        }
        n = next;
    }
}

/// Verify a list walk: every node and every pointer it refers to may be written. Long lists are not verified.
unsafe fn port_list(c: *mut Cpu, original: unsafe extern "C" fn(*mut Cpu), f: unsafe fn(u64)) {
    let entity = (*c).x[0];
    let mut regions = [(0u64, 8usize); 40];
    regions[0].0 = entity + 0x60;
    regions[1].0 = got(GOT_EMPTY_REFS);
    let (mut used, mut n) = (2, r64(entity + 0x60));
    while n != 0 && used + 2 <= regions.len() && verify::enabled() {
        regions[used].0 = n;
        regions[used + 1].0 = r64(n + 8);
        used += 2;
        n = r64(n);
    }
    if n != 0 {
        f(entity);
        return;
    }
    verify::port_regions(c, original, Ret::None, &regions[..used], |c| unsafe { f(c.x[0]) });
}

unsafe fn floats3(c: &Cpu, first: usize) -> [f32; 3] {
    [c.s(first), c.s(first + 1), c.s(first + 2)]
}

/// A function that only writes `len` bytes of the CPhysical in x0, starting at `from`.
macro_rules! physical {
    ($name:ident, $orig:ident, $from:expr, $len:expr, |$c:ident| $body:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            let p = (*c).x[0];
            verify::port_regions(c, $orig, Ret::None, &[(p + $from, $len)], |$c| unsafe { $body });
        }
    };
}

physical!(G_348500, G_348500_orig, 0x90, 12, |c| move_force(c.x[0], floats3(c, 0)));
physical!(G_34e374, G_34e374_orig, 0x90, 12, |c| move_force(c.x[0], load(c.x[1])));
physical!(G_348c4c, G_348c4c_orig, 0xb0, 12, |c| friction_move_force(c.x[0], floats3(c, 0)));
physical!(G_348568, G_348568_orig, 0xa0, 12, |c| turn_force(c.x[0], floats3(c, 0), floats3(c, 3)));
physical!(G_34e3d8, G_34e3d8_orig, 0xa0, 12, |c| turn_force(c.x[0], load(c.x[1]), load(c.x[2])));
physical!(G_348c80, G_348c80_orig, 0xc0, 12, |c| friction_turn_force(c.x[0], floats3(c, 0), floats3(c, 3)));
physical!(G_350064, G_350064_orig, 0xc0, 12, |c| friction_turn_force(c.x[0], load(c.x[1]), load(c.x[2])));
physical!(G_3487c4, G_3487c4_orig, 0x40, 0x5c, |c| apply_move_speed(c.x[0]));
physical!(G_348afc, G_348afc_orig, 0x90, 0x40, |c| apply_friction(c.x[0]));
physical!(G_348b4c, G_348b4c_orig, 0x90, 0x20, |c| {
    let p = c.x[0];
    air_resistance(c, p)
});
physical!(G_34de84, G_34de84_orig, 0x10, 0x9c, |c| apply_turn_speed(c.x[0]));

#[no_mangle]
pub unsafe extern "C" fn G_34a078(c: *mut Cpu) {
    let out = (*c).x[8];
    verify::port_regions(c, G_34a078_orig, Ret::None, &[(out, 16)], |c| unsafe { get_speed(c.x[0], c.x[1], c.x[8]) });
}

#[no_mangle]
pub unsafe extern "C" fn G_34de44(c: *mut Cpu) {
    verify::port(c, G_34de44_orig, Ret::W0, |c| unsafe {
        let hit = has_collided_with(c.x[0], c.x[1]);
        c.set_w(0, hit as u32);
    });
}

#[no_mangle]
pub unsafe extern "C" fn G_3319b0(c: *mut Cpu) {
    verify::port(c, G_3319b0_orig, Ret::W0, |c| unsafe {
        let (a, b) = (c.x[0], c.x[1]);
        let hit = touching_entity(c, a, b);
        c.set_w(0, hit as u32);
    });
}

#[no_mangle]
pub unsafe extern "C" fn G_331afc(c: *mut Cpu) {
    verify::port(c, G_331afc_orig, Ret::W0, |c| unsafe {
        let (e, point, radius) = (c.x[0], c.x[1], c.s(0));
        let hit = touching_sphere(c, e, point, radius);
        c.set_w(0, hit as u32);
    });
}

#[no_mangle]
pub unsafe extern "C" fn G_3ed78c(c: *mut Cpu) {
    let out = (*c).x[8];
    verify::port_regions(c, G_3ed78c_orig, Ret::None, &[(out, 16)], |c| unsafe {
        let (e, out) = (c.x[0], c.x[8]);
        bound_centre(c, e, out);
    });
}

#[no_mangle]
pub unsafe extern "C" fn G_35dc00(c: *mut Cpu) {
    if porttest_faked(0x35dc00, c) != 0 {
        return;
    }
    let entity = (*c).x[0];
    let empty = got(GOT_EMPTY_REFS);
    let regions = [(entity + 0x60, 8), (empty, 8), (r64(empty), 16)];
    verify::port_regions(c, G_35dc00_orig, Ret::None, &regions, |c| unsafe { register_reference(c.x[0], c.x[1]) });
}

#[no_mangle]
pub unsafe extern "C" fn G_35dc58(c: *mut Cpu) {
    if porttest_faked(0x35dc58, c) != 0 {
        return;
    }
    let link = find_link((*c).x[0], (*c).x[1]);
    let node = if link != 0 { r64(link) } else { 0 };
    let empty = got(GOT_EMPTY_REFS);
    let regions = [(link, 8), (node, 8), (empty, 8)];
    verify::port_regions(c, G_35dc58_orig, Ret::None, &regions, |c| unsafe {
        let link = find_link(c.x[0], c.x[1]);
        if link != 0 {
            release(link);
        }
    });
}

#[no_mangle]
pub unsafe extern "C" fn G_35dc9c(c: *mut Cpu) {
    port_list(c, G_35dc9c_orig, resolve_references);
}

#[no_mangle]
pub unsafe extern "C" fn G_35dd0c(c: *mut Cpu) {
    port_list(c, G_35dd0c_orig, prune_references);
}

extern "C" {
    fn porttest_faked(address: u32, c: *mut Cpu) -> i32;
}
