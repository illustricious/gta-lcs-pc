//! Objective, vehicle occupant and fire functions (libGame.so 2.4.379). Their callees run through the guest, so hooks
//! still apply. They are not shadow-verified; `game/porttest_core_3.c` compares them with the originals.

use crate::cpu::Cpu;
use crate::guest::{call, fma};
use crate::mem::*;

macro_rules! single {
    ($name:ident, |$c:ident| $body:block) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name($c: *mut Cpu) {
            $body
        }
    };
}

extern "C" {
    fn porttest_faked(address: u32, c: *mut Cpu) -> i32;
}

const FIND_PLAYER_PED: u64 = 0x354150;
const REGISTER_REFERENCE: u64 = 0x35dc00;
const SET_OBJECTIVE_ENTITY: u64 = 0x43614c;
const IS_PLAYER: u64 = 0x41b1ac;
const REMOVE_PED: u64 = 0x464a98;

// CPed::ClearObjective
single!(G_43709c, |c| {
    if porttest_faked(0x43709c, c) != 0 {
        return;
    }
    let ped = (*c).x[0];
    let in_control = call(c, 0x41b178, &[ped]).0 & 1 != 0;
    let state = r32(ped + 0x3dc);
    let forget = || {
        w32(ped + 0x270, 0);
        w64(ped + 0x278, 0);
        w64(ped + 0x280, 0);
    };
    let later = || w64(ped + 0x1c0, r64(ped + 0x1c0) | 1 << 59);
    // out of control and not driving: only marked for later
    if !in_control && state != 0x32 {
        return later();
    }
    forget();
    if state != 0x32 || r64(ped + 0x610) == 0 {
        call(c, 0x41b988, &[ped]); // SetIdle
        call(c, 0x41ae08, &[ped, 1]); // SetMoveState
        return;
    }
    // in a car: its driver stays, a passenger gets out unless the car goes too fast for that
    if r64(r64(ped + 0x610) + 0x248) == ped {
        w32(ped + 0x3e0, 0);
        return;
    }
    let healthy = rf32(ped + 0x5a0) >= 1.0 || rf32(ped + 0x5a0).is_nan() || {
        (*c).set_s(0, -0.3);
        call(c, 0x44d338, &[ped]).0 & 0xff != 0 // IsPedHeadAbovePos
    };
    if healthy && r64(ped + 0x1c0) & 1 << 21 == 0 {
        call(c, SET_OBJECTIVE_ENTITY, &[ped, 0x10, r64(ped + 0x610)]);
        if call(c, IS_PLAYER, &[ped]).0 & 1 == 0 {
            w64(ped + 0x1c0, r64(ped + 0x1c0) | 1 << 40);
        }
        w32(ped + 0x3e0, 0);
    } else {
        call(c, SET_OBJECTIVE_ENTITY, &[ped, 0x26, r64(ped + 0x610)]);
        let player = call(c, IS_PLAYER, &[ped]).0 & 1 != 0;
        w32(ped + 0x3e0, 0);
        if !player {
            w64(ped + 0x1c0, r64(ped + 0x1c0) & !(1 << 40));
        }
    }
});

// bool CVehicle::CanBeDeleted
single!(G_4f7218, |c| {
    if porttest_faked(0x4f7218, c) != 0 {
        return;
    }
    let vehicle = (*c).x[0];
    let mut can = r8(vehicle + 0x291) == 0 && r8(vehicle + 0x293) == 0;
    // the driver and the eight passengers
    for seat in 0..9 {
        if !can {
            break;
        }
        let ped = r64(vehicle + 0x248 + seat * 8);
        can = ped == 0 || (r8(ped + 0x1d8) != 2 && matches!(r32(ped + 0x3dc), 0x32 | 0x37));
    }
    (*c).x[0] = (can && !matches!(r8(vehicle + 0x2cc), 2 | 4)) as u64;
});

// CVehicle::SetDriver(CPed *)
single!(G_4f8c08, |c| {
    let (vehicle, ped) = ((*c).x[0], (*c).x[1]);
    let flags = vehicle + 0x2cd; // unaligned
    let seat = vehicle + 0x248;
    let old = r32(flags);
    w64(seat, ped);
    w32(flags, old & 0xfeff_bfff);
    call(c, REGISTER_REFERENCE, &[ped, seat]);
    if r8(flags) & 0x80 != 0 && call(c, FIND_PLAYER_PED, &[]).0 == ped {
        let value = r32(flags);
        let model = ri16(vehicle + 0x7c) as i32;
        w32(flags, value & !0x80);
        let infos = got(0x7f9120);
        match model {
            // taxis: the fare money
            0x97 | 0xa6 | 0xb5 => {
                let info = infos + r8(got(0x7f9118)) as u64 * 0x1a0;
                w32(info + 0xe0, r32(info + 0xe0).wrapping_add(12));
            }
            // ambulance: health, up to the maximum
            0x93 => {
                let player = call(c, FIND_PLAYER_PED, &[]).0;
                let most = r8(infos + 0x18f) as f32;
                let mut health = rf32(player + 0x5a0) + 20.0;
                if health > most {
                    health = most;
                }
                let health = (health as u32).min(255) as f32;
                let player = call(c, FIND_PLAYER_PED, &[]).0;
                wf32(player + 0x5a0, health);
            }
            0x9d => {
                call(c, 0x4aa318, &[0x115, 1]); // CStreaming::RequestModel
                w32(flags, r32(flags) | 0x80);
            }
            // police: armour, up to the maximum
            0x9e => {
                let most = r8(infos + 0x190) as f32;
                let armour = rf32(ped + 0x5a4);
                let armour = if armour < most { most } else { armour };
                wf32(ped + 0x5a4, (armour as u32).min(255) as f32);
            }
            _ => {}
        }
    }
    // the weight of the driver getting in
    let push = rf32(ped + 0xf0) * -0.02;
    if r32(vehicle + 0x3a8) == 5 {
        (*c).set_s(0, rf32(vehicle + 0x30) * push);
        (*c).set_s(1, push * rf32(vehicle + 0x34));
        (*c).set_s(2, push * rf32(vehicle + 0x38));
        call(c, 0x348500, &[vehicle]); // CPhysical::ApplyMoveForce
    } else {
        (*c).set_s(0, 0.0);
        (*c).set_s(1, 0.0);
        (*c).set_s(2, push);
        (*c).set_s(3, rf32(ped + 0x40) - rf32(vehicle + 0x40));
        (*c).set_s(4, rf32(ped + 0x44) - rf32(vehicle + 0x44));
        (*c).set_s(5, 0.0);
        call(c, 0x348568, &[vehicle]); // CPhysical::ApplyTurnForce
    }
});

// CPed *CVehicle::SetupPassenger(int seat)
single!(G_4f8f64, |c| {
    let (vehicle, seat) = ((*c).x[0], (*c).x[1] as i32);
    let slot = (vehicle + 0x250).wrapping_add((seat as i64 * 8) as u64);
    let present = r64(slot);
    if present != 0 {
        (*c).x[0] = present;
        return;
    }
    let model = r16(vehicle + 0x7c);
    // the front seat of taxis and of model 0x8c stays empty
    if seat == 0 && matches!(model, 0x8c | 0x97 | 0xa6 | 0xb5) {
        w64(slot, 0);
    } else {
        let ped = call(c, 0x4663b4, &[vehicle, 0]).0; // CPopulation::AddPedInCar
        let ped_model = r16(ped + 0x7c);
        w64(slot, ped);
        w64(ped + 0x610, vehicle);
        let held = r64(slot) + 0x610;
        call(c, REGISTER_REFERENCE, &[r64(held), held]);
        let state = r32(ped + 0x3dc);
        w8(ped + 0x618, 1);
        if state == 0xb {
            let object = r64(ped + 0x448);
            if object != 0 {
                call(c, 0x35dc58, &[object, ped + 0x448]); // CEntity::CleanUpOldReference
                w64(ped + 0x448, 0);
            }
            call(c, 0x42a020, &[ped]); // CPed::ClearFollowPath
        }
        let kind = r32(ped + 0x650) & !1;
        w32(ped + 0x3dc, 0x32);
        // an emergency worker of the same model as one already aboard is taken out again
        if kind == 4 {
            let driver = r64(vehicle + 0x248);
            if driver != 0 && r16(driver + 0x7c) == ped_model {
                w64(slot, 0);
                call(c, REMOVE_PED, &[ped]);
            } else {
                for other in 0..seat.max(0) as u64 {
                    let other = r64(vehicle + 0x250 + other * 8);
                    if other != 0 && r64(slot) != 0 && r32(other + 0x650) & !1 == 4 && r16(other + 0x7c) == ped_model {
                        w64(slot, 0);
                        call(c, REMOVE_PED, &[ped]);
                    }
                }
            }
        }
    }
    if r8(vehicle + 0x2ce) & 2 != 0 {
        let ped = r64(slot);
        if ped != 0 {
            w64(ped + 0x1c0, r64(ped + 0x1c0) & !0x40000);
        }
    }
    w8(vehicle + 0x290, r8(vehicle + 0x290).wrapping_add(1));
    (*c).x[0] = r64(slot);
});

// bool CFireManager::ExtinguishPointWithWater(CVector, float radius): weakens the first fire in range
single!(G_33a1f8, |c| {
    let (manager, at) = ((*c).x[0], (*c).x[1]);
    let radius = (*c).s(0);
    let reach = radius * radius;
    let mut found = false;
    for i in 0..40u64 {
        let fire = manager + 8 + i * 0x40;
        if r8(fire) == 0 {
            continue;
        }
        let (x, y, z) = (rf32(fire + 4), rf32(fire + 8), rf32(fire + 12));
        let dy = rf32(at + 4) - y;
        let dx = rf32(at) - x;
        let dz = rf32(at + 8) - z;
        let distance = fma(dz, dz, fma(dx, dx, dy * dy));
        if !(distance < reach) {
            continue;
        }
        let strength = fire + 0x38;
        let step = rf32(got(0x7f91e8));
        wf32(strength, fma(step, f32::from_bits(0xbc44_9ba6), rf32(strength)));
        let w = r32(fire + 16);
        // on the guest stack: the velocity, then the position
        let saved = *c;
        let sp = saved.x[31] - 0x80;
        (*c).x[31] = sp;
        let (velocity, position) = (sp, sp + 0x18);
        let jitter = f32::from_bits(0x3c75_c28f);
        let random = |c: *mut Cpu| (call(c, 0x2e0ae8, &[]).0 & 0xff) as i32;
        wf32(position, fma((random(c) - 128) as f32, jitter, x));
        wf32(position + 4, fma((random(c) - 128) as f32, jitter, y));
        wf32(position + 8, fma(random(c) as f32, f32::from_bits(0x3ba3_d70a), z));
        w32(position + 12, w);
        for (rise, size) in [(0.2f32, 0.5f32), (0.1, 0.8)] {
            w64(velocity, 0);
            w32(velocity + 8, rise.to_bits());
            w32(velocity + 12, 1.0f32.to_bits());
            (*c).set_s(0, size);
            call(c, 0x48bcc8, &[0x1f, position, velocity, 0, 0, 0, 0, 0]); // CParticle::AddParticle
        }
        *c = saved;
        let left = rf32(strength);
        w8(strength + 4, 1);
        if left < 0.6 {
            call(c, 0x33a08c, &[fire]); // CFire::Extinguish
        }
        found = true;
        break;
    }
    (*c).x[0] = found as u64;
});
