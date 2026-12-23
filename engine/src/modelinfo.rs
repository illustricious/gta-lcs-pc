//! CModelInfo (libGame.so 2.4.379).
//!
//! `ms_modelInfoPtrs` is an array of `msNumModelInfos` CBaseModelInfo pointers. The objects themselves come from
//! fixed stores: an i32 count followed, at +8, by the objects. CBaseModelInfo: +0 vtable, +0x18 name hash, +0x28 u8
//! type (6: vehicle), +0x2a u8 owns the collision model, +0x30 collision model; vehicles keep their kind at +0x5c.

use crate::cpu::Cpu;
use crate::guest::{call, call_ptr};
use crate::mem::*;

// globals, as GOT slots
const NUM_MODELS: u64 = 0x7f8fa0; // CModelInfo::msNumModelInfos
const MODELS: u64 = 0x7f8fb0; // CModelInfo::ms_modelInfoPtrs
const EFFECT_STORE: u64 = 0x7fbfd8; // ms_2dEffectStore
const EFFECTS: u64 = 0x7fb4f8; // gp2dEffects

// the model stores: (GOT slot, object size)
const SIMPLE: (u64, u64) = (0x7fbff8, 0x60);
const TIME: (u64, u64) = (0x7fbfe0, 0x70);
const WEAPON: (u64, u64) = (0x7fbfe8, 0x68);
const ELEMENT_GROUP: (u64, u64) = (0x7fbff0, 0x50);
const VEHICLE: (u64, u64) = (0x7fc000, 0x2b0);
const PED: (u64, u64) = (0x7fc008, 0x70);

const GENERIC: u64 = 0x1ff7af; // "generic"
// GOT slots of the temporary collision models of the eight vehicle part models 240..247
const PART_COLLISION: [u64; 8] = [0x7fade8, 0x7fadf0, 0x7fadf8, 0x7fae00, 0x7fae08, 0x7f9358, 0x7fae10, 0x7fae18];

const NEW_ARRAY: u64 = 0x2e1d20;
const SIMPLE_INIT: u64 = 0x496cc8;
const WEAPON_INIT: u64 = 0x4b5834;
const SET_TEXLIST: u64 = 0x469f60;
const INIT_EFFECTS: u64 = 0x469f14;
const TEXTURE_DESTROY: u64 = 0x5181f8;
const UPPERCASE_KEY: u64 = 0x383ca8;
const ALLOCATE: u64 = 0x2d2eb8; // cRelocatableChunkWriter::AllocateRaw
const ADD_PATCH: u64 = 0x2d2ddc;
const RENDER_CALLBACKS: u64 = 0x4b11f0; // CVehicleModelInfo::SetElementRenderCallbacks

/// The next object of a store.
unsafe fn take(store: (u64, u64)) -> u64 {
    let base = got(store.0);
    let n = ri32(base);
    w32(base, n.wrapping_add(1) as u32);
    base.wrapping_add((n as i64 as u64).wrapping_mul(store.1)).wrapping_add(8)
}
/// The object `take` will hand out.
unsafe fn upcoming(store: (u64, u64)) -> u64 {
    let base = got(store.0);
    base.wrapping_add((ri32(base) as i64 as u64).wrapping_mul(store.1)).wrapping_add(8)
}
/// The entry of model `id` in ms_modelInfoPtrs.
unsafe fn model_slot(id: u32) -> u64 {
    r64(got(MODELS)).wrapping_add((id as i32 as i64 as u64).wrapping_mul(8))
}
unsafe fn set_model(id: u32, info: u64) {
    w64(model_slot(id), info);
}
unsafe fn virtual_call(c: *mut Cpu, object: u64, offset: u64, args: &[u64]) -> u64 {
    call_ptr(c, r64(r64(object) + offset), args).0
}

// Initialise
effect!(G_48749c, |c, a| {
    let ptrs = call(c, NEW_ARRAY, &[0x9920]).0;
    let effects = got(EFFECT_STORE);
    let models = got(MODELS);
    w64(models, ptrs);
    w32(got(NUM_MODELS), 0x1324);
    w64(got(EFFECTS), effects + 8);
    w64(ptrs, 0);
    for i in 1..0x1324u64 {
        w64(r64(models) + 8 * i, 0);
    }
    for store in [TIME, WEAPON, ELEMENT_GROUP] {
        w32(got(store.0), 0);
    }
    w32(effects, 0);
    w32(got(VEHICLE.0), 0);
    w32(got(PED.0), 0);
    // the simple models 240..247: generic bumpers, doors, wheels and so on
    let store = got(SIMPLE.0);
    let first = store + 8;
    w32(store, 1);
    for (k, col) in PART_COLLISION.iter().enumerate() {
        let info = if k == 0 {
            first
        } else {
            let n = ri32(store);
            w32(store, n.wrapping_add(1) as u32);
            first.wrapping_add((n as i64 as u64).wrapping_mul(SIMPLE.1))
        };
        call(c, SIMPLE_INIT, &[info]);
        w64(r64(models) + 8 * (240 + k as u64), info);
        w8(info + 0x2a, 0);
        w64(info + 0x30, got(*col));
        call(c, SET_TEXLIST, &[info, G + GENERIC]);
        w8(info + 0x54, 1);
        w32(info + 0x48, 80.0f32.to_bits());
    }
});

// AddSimpleModel(id)
effect!(G_4877c4, |c, a| {
    let info = take(SIMPLE);
    call(c, SIMPLE_INIT, &[info]);
    set_model(a.w(0), info);
    (*c).x[0] = info;
});

// AddTimeModel(id)
effect!(G_487c14, |c, a| {
    let info = take(TIME);
    call(c, SIMPLE_INIT, &[info]);
    set_model(a.w(0), info);
    (*c).x[0] = info;
});

// AddWeaponModel(id)
effect!(G_487c70, |c, a| {
    let info = take(WEAPON);
    call(c, WEAPON_INIT, &[info]);
    set_model(a.w(0), info);
    (*c).x[0] = info;
});

// AddElementGroupModel(id)
change!(G_487ccc, G_487ccc_orig, X0,
    |a| [(got(ELEMENT_GROUP.0), 4), (upcoming(ELEMENT_GROUP) + 0x40, 8), (model_slot(a.w(0)), 8)], |c| {
    let id = c.w(0);
    let info = take(ELEMENT_GROUP);
    let slot = model_slot(id);
    w64(info + 0x40, 0);
    w64(slot, info);
    c.x[0] = info;
});

// AddVehicleModel(id)
change!(G_487d0c, G_487d0c_orig, X0,
    |a| [(got(VEHICLE.0), 4), (upcoming(VEHICLE), 0x200), (model_slot(a.w(0)), 8)], |c| {
    let id = c.w(0);
    let info = take(VEHICLE);
    w32(info + 0x5c, u32::MAX);
    w16(info + 0x64, 0xffff);
    w64(info + 0x40, 0);
    w32(info + 0xf4, 0x4479_ff5c); // 999.99
    w64(info + 0xf8, 0);
    let slot = model_slot(id);
    w64(info + 0x1c0, 0);
    w64(slot, info);
    c.x[0] = info;
});

// AddPedModel(id)
change!(G_487d70, G_487d70_orig, X0,
    |a| [(got(PED.0), 4), (upcoming(PED) + 0x40, 8), (model_slot(a.w(0)), 8)], |c| {
    let id = c.w(0);
    let info = take(PED);
    let slot = model_slot(id);
    w64(info + 0x40, 0);
    w64(slot, info);
    c.x[0] = info;
});

// ReInit2dEffects
effect!(G_487820, |c, a| {
    let count = got(NUM_MODELS);
    let mut n = ri32(count);
    w32(got(EFFECT_STORE), 0);
    if n < 1 {
        return;
    }
    let models = got(MODELS);
    let mut ptrs = r64(models);
    let mut i = 0i64;
    loop {
        let info = r64(ptrs.wrapping_add(8 * i as u64));
        if info != 0 {
            call(c, INIT_EFFECTS, &[info]);
            ptrs = r64(models);
            n = ri32(count);
        }
        i += 1;
        if i >= n as i64 {
            break;
        }
    }
});

/// Call the Shutdown virtual of every object of a store.
unsafe fn shut_down(c: *mut Cpu, store: (u64, u64)) {
    let base = got(store.0);
    let mut n = ri32(base) as i64;
    if n < 1 {
        return;
    }
    let mut info = base + 8;
    let mut i = 0i64;
    loop {
        virtual_call(c, info, 0x10, &[info]);
        n = ri32(base) as i64;
        i += 1;
        info += store.1;
        if i >= n {
            break;
        }
    }
}

// ShutDown
effect!(G_487898, |c, a| {
    const STORES: [(u64, u64); 6] = [SIMPLE, TIME, WEAPON, ELEMENT_GROUP, VEHICLE, PED];
    for store in STORES {
        shut_down(c, store);
    }
    // the 2d effects (0x40 bytes each) of type 0, lights, hold two textures at +0x30 and +0x38
    let effects = got(EFFECT_STORE);
    let mut n = ri32(effects);
    if n >= 1 {
        let mut entry = effects + 8;
        let mut i = 0i64;
        loop {
            if r8(entry + 0x14) == 0 {
                let first = r64(entry + 0x30);
                if first != 0 {
                    call(c, TEXTURE_DESTROY, &[first]);
                }
                let second = r64(entry + 0x38);
                w64(entry + 0x30, 0);
                if second != 0 {
                    call(c, TEXTURE_DESTROY, &[second]);
                }
                w64(entry + 0x38, 0);
                n = ri32(effects);
            }
            i += 1;
            entry += 0x40;
            if i >= n as i64 {
                break;
            }
        }
    }
    for store in STORES {
        w32(got(store.0), 0);
    }
    w32(effects, 0);
});

/// The first model in `from..count` with this name hash; its index goes to `out` when that is not null.
unsafe fn find(key: u32, out: u64) -> u64 {
    let n = ri32(got(NUM_MODELS));
    if n < 1 {
        return 0;
    }
    let ptrs = r64(got(MODELS));
    for i in 0..n as u64 {
        let info = r64(ptrs + 8 * i);
        if info != 0 && r32(info + 0x18) == key {
            if out != 0 {
                w32(out, i as u32);
            }
            return info;
        }
    }
    0
}

// GetModelInfo(name, out index)
change!(G_487acc, G_487acc_orig, X0, |a| [(a.x[1], 4)], |c| {
    let out = c.x[1];
    let key = call(c, UPPERCASE_KEY, &[c.x[0]]).0 as u32;
    c.x[0] = find(key, out);
});

// GetModelInfo(name, first, last)
change!(G_487b48, G_487b48_orig, X0, |a| [], |c| {
    let (mut i, last) = (c.w(1) as i32, c.w(2) as i32);
    let key = call(c, UPPERCASE_KEY, &[c.x[0]]).0 as u32;
    let mut found = 0;
    if i <= last {
        let ptrs = r64(got(MODELS));
        loop {
            let info = r64(ptrs.wrapping_add((i as i64 as u64).wrapping_mul(8)));
            if info != 0 && r32(info + 0x18) == key {
                found = info;
                break;
            }
            i = i.wrapping_add(1);
            if i > last {
                break;
            }
        }
    }
    c.x[0] = found;
});

// GetModelInfoFromHashKey(key, out index)
change!(G_487bb0, G_487bb0_orig, X0, |a| [(a.x[1], 4)], |c| {
    c.x[0] = find(c.w(0), c.x[1]);
});

// Get2dEffectStore
change!(G_487db0, G_487db0_orig, X0, |a| [], |c| {
    c.x[0] = got(EFFECT_STORE);
});

// Load2dEffects(count, effects)
change!(G_487dbc, G_487dbc_orig, None, |a| [(got(EFFECT_STORE), 4), (got(EFFECTS), 8)], |c| {
    w32(got(EFFECT_STORE), c.w(0));
    w64(got(EFFECTS), c.x[1]);
});

// Tidy
change!(G_487dd8, G_487dd8_orig, None, |a| [], |c| {});

/// Is model `id` a vehicle of this kind?
unsafe fn vehicle_kind(id: u32, kind: u32) -> u32 {
    if (id as i32) < 0 || ri32(got(NUM_MODELS)) <= id as i32 {
        return 0;
    }
    let info = r64(r64(got(MODELS)) + 8 * id as u64);
    (info != 0 && r8(info + 0x28) == 6 && r32(info + 0x5c) == kind) as u32
}
macro_rules! is_model {
    ($name:ident, $orig:ident, $kind:expr) => {
        change!($name, $orig, W0, |a| [], |c| {
            let is = vehicle_kind(c.w(0), $kind);
            c.set_w(0, is);
        });
    };
}
is_model!(G_487ddc, G_487ddc_orig, 1); // boat
is_model!(G_487e38, G_487e38_orig, 0); // car
is_model!(G_487e90, G_487e90_orig, 2); // train
is_model!(G_487eec, G_487eec_orig, 3); // helicopter
is_model!(G_487f48, G_487f48_orig, 4); // plane
is_model!(G_487fa4, G_487fa4_orig, 5); // bike

// Write(writer): the table up to its last model, then each model; returns the count and the table in x0, x1
effect!(G_488000, |c, a| {
    let writer = a.x[0];
    let n = r32(got(NUM_MODELS));
    let models = got(MODELS);
    let mut ptrs = r64(models);
    // the original has no lower bound either: there is always a model
    let mut count = n.wrapping_add(1);
    let mut size = (n << 3).wrapping_add(8);
    loop {
        let last = count.wrapping_sub(2);
        count = count.wrapping_sub(1);
        size = size.wrapping_sub(8);
        if r64(ptrs.wrapping_add(8 * last as u64)) != 0 {
            break;
        }
    }
    call(c, ALLOCATE, &[writer, ptrs, size as u64, 8, 0, 1]);
    ptrs = r64(models);
    let mut i = 0u64;
    while i < count as u64 {
        if r64(ptrs + 8 * i) != 0 {
            call(c, ADD_PATCH, &[writer, ptrs + 8 * i]);
            let info = r64(r64(models) + 8 * i);
            virtual_call(c, info, 0x60, &[info, writer]);
            ptrs = r64(models);
        }
        i += 1;
    }
    (*c).x[0] = count as u64;
    (*c).x[1] = ptrs;
});

// Load(count, table): adopt a table from a chunk file and set the vehicles' render callbacks up
effect!(G_4880d8, |c, a| {
    let count = got(NUM_MODELS);
    let models = got(MODELS);
    w32(count, a.w(0));
    w64(models, a.x[1]);
    if a.w(0) == 0 {
        return;
    }
    let mut info = r64(a.x[1]);
    let mut i = 0u64;
    loop {
        if info != 0 && r8(info + 0x28) == 6 && virtual_call(c, info, 0x30, &[info]) != 0 {
            let info = r64(r64(models) + 8 * i);
            call(c, RENDER_CALLBACKS, &[info]);
        }
        let n = r32(count) as u64;
        i += 1;
        if i >= n {
            break;
        }
        info = r64(r64(models) + 8 * i);
    }
});
