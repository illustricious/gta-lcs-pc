//! CWeather (libGame.so 2.4.379): weather types, lightning, rain and the values the renderer reads.
//! RenderRainStreaks is not ported.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, fma, fmax, fmin};
use crate::mem::*;
use crate::pathfind::push;

// globals, as GOT slots
const NEW_TYPE: u64 = 0x7fa6e8;
const OLD_TYPE: u64 = 0x7fa6f0;
const INTERPOLATION: u64 = 0x7fa6f8;
const FORCED_TYPE: u64 = 0x7fc788;
const LIST_INDEX: u64 = 0x7fc790;
const TYPES_LIST: u64 = 0x7fc7a8; // 64 u16
const LIGHTNING_SOUND_TIME: u64 = 0x7fc798;
const LIGHTNING_FLASH: u64 = 0x7fc7b0;
const LIGHTNING_BURST: u64 = 0x7fc7b8;
const LIGHTNING_DURATION: u64 = 0x7fc7c0;
const FLASH_LAST_CHANGE: u64 = 0x7fc818;
const LIGHTNING_START: u64 = 0x7fc820;
const SCRIPTS_FORCE_RAIN: u64 = 0x7fa788;
const SOUND_HANDLE: u64 = 0x7fc7a0;
const LIGHT_DIR: u64 = 0x7fa790; // ExtraColourLightDir
const WET_ROADS: u64 = 0x7f9278;
const RAIN: u64 = 0x7f9230;
const SNOW: u64 = 0x7fb580;
const CLOUDS: u64 = 0x7fb960;
const FOG: u64 = 0x7fb968;
const SUNNYNESS: u64 = 0x7fb980; // ExtraSunnyness
const RAINBOW: u64 = 0x7fc800;
const SUN_GLARE: u64 = 0x7fbaa8;
const WINDINESS: u64 = 0x7fc808; // f32 per weather type
const WIND: u64 = 0x7f9238;
const WIND_CLIPPED: u64 = 0x7fc810;
const TRAFFIC_LIGHTS: u64 = 0x7fb500;
const STREAM_TIMER: u64 = 0x7fc828; // StreamAfterRainTimer
const STORED_OLD: u64 = 0x7fc850;
const STORED_INTERPOLATION: u64 = 0x7fc858;
const STORED_RAIN: u64 = 0x7fc860;
const STORED_NEW: u64 = 0x7fc868;
const STORED_STATE: u64 = 0x7fc870;
const STORED_SNOW: u64 = 0x7fc878;

const SECONDS: u64 = 0x7f9790;
const MINUTES: u64 = 0x7f9788;
const HOURS: u64 = 0x7f9770;
const TIME: u64 = 0x7f9208;
const FRAME: u64 = 0x7f96c0;
const CAMERA: u64 = 0x7f9190;
const TIME_CYCLE: u64 = 0x7f90a0; // pTimeCycle
const CURRENT_AREA: u64 = 0x7f9220;
const CUTSCENE_RUNNING: u64 = 0x7f9010;
const DM_AUDIO: u64 = 0x7f9098;
const FOG_BACKGROUND: u64 = 0x7fc7c8; // dvClearBackgroundToFog
const FOG_COLOUR: u64 = 0x7fc7d0;
const CLEAR_DVARS: [u64; 4] = [0x7fc7d8, 0x7fc7e0, 0x7fc7e8, 0x7fc7f0]; // dvClearColour red, green, blue, alpha
const CLEAR_COLOUR: u64 = 0x7fc7f8; // gClearColour
const SNAPSHOT: u64 = 0x7f9498;
const COS_TABLE: u64 = 0x7f96b8;
const SIN_TABLE: u64 = 0x7f96b0;
const STEAM_PARTICLES: u64 = 0x7fc830; // CMenuManager::m_PrefsMaxSteamParticles
const SPRITE_SHADER: u64 = 0x7fc4e8; // gShader_ProjectedSpriteAlpha
const SMOKE_PIXELS: u64 = 0x7fc1a8;

// static data of libGame
const LIGHT_DIR_VALUE: u64 = 0x235620;
const STREAM_UP: u64 = 0x234dd0; // velocity of the steam after rain
const SPLASH_UP: u64 = 0x236020; // velocity of the hurricane splashes
const RAIN_AFTER_STREAM: u64 = 0x9b_edf0; // AddRain's static "it was raining"
const SNOW_PRIMED: u64 = 0x9c_1374; // AddSnow's static "random numbers drawn"

const CREATE_ENTITY: u64 = 0x30f924;
const SET_ENTITY_STATUS: u64 = 0x30f948;
const PLAY_ONE_SHOT: u64 = 0x30f954;
const GET_PAD: u64 = 0x343870;
const START_SHAKE: u64 = 0x3438b8;
const RANDOM: u64 = 0x2e0ae8;
const RANDOM_REAL: u64 = 0x2e0b40;
const CAM_NO_RAIN: u64 = 0x4b8a04;
const PLAYER_NO_RAIN: u64 = 0x4b8a18;
const FIND_PLAYER_VEHICLE: u64 = 0x354114;
const FIND_PLAYER_PED: u64 = 0x354150;
const IN_THE_AIR: u64 = 0x426f10; // CPed::CheckIfInTheAir
const HAS_ROOF: u64 = 0x4f9dfc; // CVehicle::CarHasRoof
const LOOKING_FIRST_PERSON: u64 = 0x329e18; // CCamera::GetLookingLRBFirstPerson
const REMOVE_SYSTEM: u64 = 0x48e0d4; // CParticle::RemovePSystem
const ADD_PARTICLE: u64 = 0x48bcc8; // (type, pos, vel, entity, scale, i, i, i, i)
const ADD_PARTICLE_COLOUR: u64 = 0x48be80; // (type, pos, vel, entity, scale, colour, i, i, i, i on the stack)
const FIND_GROUND: u64 = 0x37ba70; // CWorld::FindGroundZFor3DCoord
const SINCOSF: u64 = 0x7c9270;
const SHADER_SET: u64 = 0x57dd64;
const RENDER_STATE: u64 = 0x515b50;
const ADD_RAIN: u64 = 0x4b62a4;
const ADD_BEASTIE: u64 = 0x4b65e0;
const ADD_STREAM: u64 = 0x4b6774;
const ADD_SPLASHES: u64 = 0x4b699c;

/// Weather types 2, 5 and 7 leave the roads wet.
fn wet_type(t: u16) -> bool {
    t <= 7 && (0xa4u32 >> t) & 1 != 0
}

fn bits(v: u32) -> f32 {
    f32::from_bits(v)
}

unsafe fn random(c: *mut Cpu) -> u32 {
    call(c, RANDOM, &[]).0 as u32
}

unsafe fn random_real(c: *mut Cpu) -> f32 {
    call(c, RANDOM_REAL, &[]).1
}

unsafe fn rain_forbidden(c: *mut Cpu) -> bool {
    call(c, CAM_NO_RAIN, &[]).0 & 1 != 0 || call(c, PLAYER_NO_RAIN, &[]).0 & 1 != 0
}

/// The time cycle's value that keeps rain and snow away when above zero.
unsafe fn shelter() -> f32 {
    rf32(r64(got(TIME_CYCLE)) + 0x2be8)
}

/// Thunder: a burst makes the sky flash, and its end schedules the sound.
unsafe fn lightning(c: *mut Cpu) {
    let burst = r8(got(LIGHTNING_BURST));
    let r = random(c);
    if burst == 0 {
        if r & 0xffff > 199 {
            w8(got(LIGHTNING_FLASH), 0);
        } else {
            w8(got(LIGHTNING_BURST), 1);
            let frame = r32(got(FRAME));
            let time = r32(got(TIME));
            w8(got(LIGHTNING_FLASH), 1);
            w32(got(LIGHTNING_START), frame);
            w32(got(FLASH_LAST_CHANGE), time);
        }
    } else if r & 0xe0 == 0 {
        let duration = r32(got(FRAME)).wrapping_sub(r32(got(LIGHTNING_START))).min(20);
        let when = (20 - duration).wrapping_mul(150).wrapping_add(r32(got(TIME)));
        w32(got(LIGHTNING_DURATION), duration);
        w8(got(LIGHTNING_BURST), 0);
        w32(got(LIGHTNING_SOUND_TIME), when);
        w8(got(LIGHTNING_FLASH), 0);
    } else if r32(got(TIME)).wrapping_sub(r32(got(FLASH_LAST_CHANGE))) >= 0x33 {
        let before = r8(got(LIGHTNING_FLASH));
        let flash = (random(c) & 1) as u8;
        w8(got(LIGHTNING_FLASH), flash);
        if flash != before {
            w32(got(FLASH_LAST_CHANGE), r32(got(TIME)));
        }
    }
}

/// The thunder of an ended burst, with a shake of the pad.
unsafe fn thunder(c: *mut Cpu) {
    let when = r32(got(LIGHTNING_SOUND_TIME));
    if when == 0 || r32(got(TIME)) <= when {
        return;
    }
    let duration = r32(got(LIGHTNING_DURATION));
    call_f(c, PLAY_ONE_SHOT, &[got(DM_AUDIO), r32(got(SOUND_HANDLE)) as u64, 0xb7], &[duration as f32]);
    let pad = call(c, GET_PAD, &[0]).0;
    let duration = r32(got(LIGHTNING_DURATION));
    let length = duration.wrapping_mul(40).wrapping_add(100);
    let strength = (duration << 1).wrapping_add(80);
    call(c, START_SHAKE, &[pad, length as u64, strength as u64]);
    w32(got(LIGHTNING_SOUND_TIME), 0);
}

/// The clear colour of the screen: the fog's colour in fog, if the game is set to do so.
unsafe fn clear_colour(fog: f32) {
    let bytes = if r8(got(FOG_BACKGROUND) + 0x3d) != 0 && fog > 0.0 {
        r32(got(FOG_COLOUR)) & 0x00ff_ffff
    } else {
        let part = |i: usize| r32(got(CLEAR_DVARS[i]) + 0x4c) & 0xff;
        part(0) | part(1) << 8 | part(2) << 16 | part(3) << 24
    };
    w32(got(CLEAR_COLOUR), bytes);
}

unsafe fn update(c: *mut Cpu) {
    let t = (r8(got(SECONDS)) as f32 / 60.0 + r8(got(MINUTES)) as f32) / 60.0;
    let interpolation = got(INTERPOLATION);
    let (new, old) = (got(NEW_TYPE), got(OLD_TYPE));
    // the hour is over: take the next type from the list
    if t < rf32(interpolation) {
        let forced = ri16(got(FORCED_TYPE));
        w16(old, r16(new));
        if forced < 0 {
            let next = ri32(got(LIST_INDEX)).wrapping_add(1) % 64;
            w32(got(LIST_INDEX), next as u32);
            w16(new, r16(got(TYPES_LIST).wrapping_add((next as i64 * 2) as u64)));
        } else {
            w16(new, forced as u16);
        }
    }
    w32f(interpolation, t);

    // a debug key combination steps through the types
    let pad = call(c, GET_PAD, &[1]).0;
    if r16(pad + 0x30) != 0 && r16(pad + 0x64) == 0 {
        let pad = call(c, GET_PAD, &[1]).0;
        if r8(pad + 0xdd) == 0 && r16(pad + 0x2a) != 0 && r16(pad + 0x5e) == 0 {
            let next = ((ri16(new) as i32 + 1) % 5) as u16;
            w16(new, next);
            w16(old, next);
        }
    }

    if r16(new) == 2 && r16(old) == 2 && !rain_forbidden(c) && !(shelter() > 0.0) {
        lightning(c);
    } else {
        w8(got(LIGHTNING_FLASH), 0);
        w8(got(LIGHTNING_BURST), 0);
    }
    thunder(c);

    let (o, n) = (r16(old), r16(new));
    let interp = rf32(interpolation);
    let wet = if wet_type(o) {
        if wet_type(n) { 1.0 } else { 1.0 - interp }
    } else if wet_type(n) {
        interp
    } else {
        0.0
    };
    w32f(got(WET_ROADS), wet);

    let mut snow = 0.0f32;
    if n == 5 || n == 2 {
        let pulse = ((r32(got(TIME)) >> 14) & 1) as f32;
        let mut rain = pulse * bits(0x3ea8_f5c3);
        if o == 2 || o == 5 {
            rain = if rain < 0.5 { 0.5 } else { rain };
        } else if rf32(interpolation) < bits(0x3ecc_cccd) {
            rain = 0.5;
        } else {
            rain = fma(pulse, 0.25, 0.25);
            rain = if rain < 0.5 { 0.5 } else { rain };
        }
        w32f(got(RAIN), rain);
    } else {
        w32(got(RAIN), 0);
        if n == 7 {
            let ramp = rf32(interpolation) * 4.0;
            snow = if ramp > 2.0 { fma(ramp + -2.0, -2.0, ramp) } else { ramp };
            if snow > 1.0 {
                snow = 1.0;
            }
        }
    }

    let interp = rf32(interpolation);
    let remaining = 1.0 - interp;
    let (old_class, new_class) = (o as u32 & !4, n as u32 & !4);
    let mut clouds = if old_class == 0 { 0.0 } else { remaining };
    w32f(got(SNOW), snow);
    w32f(got(CLOUDS), clouds);
    let fog_old = if old_class == 3 { remaining } else { 0.0 };
    let fog = if new_class != 0 {
        clouds += interp;
        w32f(got(CLOUDS), clouds);
        w32f(got(FOG), fog_old);
        if new_class == 3 {
            let fog = interp + fog_old;
            w32f(got(FOG), fog);
            fog
        } else {
            fog_old
        }
    } else {
        w32f(got(FOG), fog_old);
        fog_old
    };

    clear_colour(fog);

    let interp = rf32(interpolation);
    let (o, n) = (r16(old), r16(new));
    let remaining = 1.0 - interp;
    let sunny = if o == 4 { remaining } else { 0.0 };
    w32f(got(SUNNYNESS), sunny);
    if n == 4 {
        w32f(got(SUNNYNESS), interp + sunny);
    }
    let mut rainbow = 0.0f32;
    if o == 1 && n & !4 == 0 && interp < 0.5 && (r8(got(HOURS)) as u32).wrapping_sub(7) <= 13 {
        let mut d = interp + -0.25;
        if d < 0.0 {
            d = -d;
        }
        rainbow = fma(d, -4.0, 1.0);
    }
    w32f(got(RAINBOW), rainbow);
    let glare = sunny + if n == 4 { interp } else { -0.0 };
    w32f(got(SUN_GLARE), glare);
    let (mut o, mut n, mut interp) = (o, n, interp);
    let mut remaining = remaining;
    if !(glare <= 0.0) {
        let cycle = r64(got(TIME_CYCLE));
        let index = r32(cycle + 0x2bd8) as u64;
        let height = fmin(rf32(cycle + index * 16 + 8) * 7.0, 1.0);
        let glare = fmin(fmax(glare * height, 0.0), 1.0);
        w32f(got(SUN_GLARE), glare);
        if r8(got(SNAPSHOT)) == 0 {
            let flicker = fma((random(c) & 0x1f) as f32, bits(0xbbe5_6042), 1.0);
            let glare = rf32(got(SUN_GLARE));
            (o, n) = (r16(old), r16(new));
            interp = rf32(interpolation);
            remaining = 1.0 - interp;
            w32f(got(SUN_GLARE), glare * flicker);
        }
    }

    let windiness = |t: u16| rf32(got(WINDINESS).wrapping_add((t as i16 as i64 * 4) as u64));
    let hours = r8(got(HOURS));
    let wind = fma(remaining, windiness(o), windiness(n) * interp);
    w32f(got(WIND), wind);
    w32f(got(WIND_CLIPPED), fmin(wind, 1.0));

    let night = if hours > 20 {
        1.0
    } else if hours == 20 {
        r8(got(MINUTES)) as f32 / 60.0
    } else if hours > 6 {
        0.0
    } else if hours == 6 {
        r8(got(MINUTES)) as f32 / -60.0 + 1.0
    } else {
        1.0
    };
    let mut lights: f32 = night;
    for value in [got(WET_ROADS), got(FOG), got(RAIN), got(SNOW)] {
        let v = rf32(value);
        lights = if lights > v { lights } else { v };
    }
    w32f(got(TRAFFIC_LIGHTS), lights);

    call(c, ADD_RAIN, &[]);
    let outside = |t: u16| t & !4 == 0 && r32(got(CURRENT_AREA)) == 0 && r8(got(CUTSCENE_RUNNING)) == 0;
    if outside(r16(new)) && r8(got(FRAME)) & 7 == 0 {
        // the results are unused: what was done with them is not in the game any more
        let ped = call(c, FIND_PLAYER_PED, &[]).0;
        if call(c, IN_THE_AIR, &[ped]).0 & 1 != 0 {
            let ped = call(c, FIND_PLAYER_PED, &[]).0;
            if call(c, IN_THE_AIR, &[ped]).0 & 1 != 0 {
                call(c, FIND_PLAYER_PED, &[]);
            }
        }
    }
    if outside(r16(new)) {
        call(c, ADD_BEASTIE, &[]);
    }
}

/// A guest stack buffer, filled with zeros.
unsafe fn buffer(c: *mut Cpu, size: u64) -> (u64, u64) {
    let (sp, old) = push(c, size);
    core::ptr::write_bytes(sp as *mut u8, 0, size as usize);
    (sp, old)
}

unsafe fn vector(at: u64, v: [f32; 4]) {
    for (i, v) in v.into_iter().enumerate() {
        w32f(at + 4 * i as u64, v);
    }
}

/// Rain drops in front of the screen, puddle steam afterwards and splashes in a hurricane.
unsafe fn add_rain(c: *mut Cpu) {
    if rain_forbidden(c) || shelter() > 0.0 {
        return;
    }
    if call(c, LOOKING_FIRST_PERSON, &[got(CAMERA)]).0 & 1 != 0 {
        let vehicle = call(c, FIND_PLAYER_VEHICLE, &[]).0;
        if vehicle != 0 && call(c, HAS_ROOF, &[vehicle]).0 & 0xff != 0 {
            call(c, REMOVE_SYSTEM, &[0x4e]);
            return;
        }
    }
    let was_raining = G + RAIN_AFTER_STREAM;
    let timer = got(STREAM_TIMER);
    if rf32(got(RAIN)) > 0.0 {
        w8(was_raining, 1);
        w32(timer, 800);
    } else if r8(was_raining) == 1 {
        if ri32(timer) >= 1 {
            call(c, ADD_STREAM, &[]);
            w32(timer, r32(timer).wrapping_sub(1));
        } else {
            w8(was_raining, 0);
            w32(timer, 800);
        }
    }
    if rf32(got(WIND)) > bits(0x3f8c_cccd) {
        call(c, ADD_SPLASHES, &[]);
    }
    let rain = rf32(got(RAIN));
    if rain <= bits(0x3dcc_cccd) {
        return;
    }
    let count = (rain * 5.0) as i32;
    if count < 1 {
        return;
    }
    let (sp, old) = buffer(c, 0x50);
    let (velocity, position, colour) = (sp + 0x10, sp + 0x20, sp + 0x30);
    vector(velocity, [0.0, 0.0, 0.0, 1.0]);
    vector(position, [0.0, 0.0, 0.0, 1.0]);
    for _ in 0..count {
        for drop in 0..3 {
            let x = ((random(c) as u64 * 640) >> 31) as i32 as f32;
            let y = match drop {
                0 => ((random(c) as u64 * 89) >> 31) as i32 as f32,
                1 => (((random(c) as u64 * 135) >> 31) as u32).wrapping_add(89) as i32 as f32,
                _ => 0.0,
            };
            w32f(position, x);
            w32f(position + 4, y);
            w32(position + 8, 0);
            w32(velocity, 0);
            let fall = fma(random_real(c), 10.0, 30.0);
            let frame = (rf32(got(RAIN)) as i32 & 3) as u64;
            w32f(velocity + 4, fall);
            w32(velocity + 8, 0);
            let scale = fma(random_real(c), bits(0x3f26_6666), bits(0x3dcc_cccd));
            call_f(c, ADD_PARTICLE_COLOUR, &[0x4e, position, velocity, 0, colour, 0, 0, frame], &[scale]);
        }
    }
    (*c).x[31] = old;
}

/// Now and then a creature in the sky, when the player is on foot.
unsafe fn add_beastie(c: *mut Cpu) {
    if call(c, FIND_PLAYER_VEHICLE, &[]).0 != 0 || r32(got(FRAME)) % 10 != 0 || random(c) & 5 == 0 {
        return;
    }
    let cam = got(CAMERA);
    let (cx, cy, cz, cw) = (rf32(cam + 0x30), rf32(cam + 0x34), rf32(cam + 0x38), r32(cam + 0x3c));
    let distance = fma(random_real(c), 60.0, 90.0);
    let angle = (random(c) & 0x3ff) as u64;
    let cos = rf32(got(COS_TABLE) + angle * 4);
    let sin = rf32(got(SIN_TABLE) + angle * 4);
    let (sp, old) = buffer(c, 0x30);
    let position = sp + 0x18;
    w32f(position, fma(distance, cos - sin, cx));
    w32f(position + 4, fma(distance, cos + sin, cy));
    w32(position + 0xc, cw);
    let height = fma(random_real(c), bits(0x41b4_0000), 7.5);
    vector(sp, [0.0, 0.0, 0.0, 1.0]);
    w32f(position + 8, cz + height);
    call_f(c, ADD_PARTICLE, &[0x4d, position, sp, 0, 0, 0, 0, 0], &[0.0]);
    (*c).x[31] = old;
}

/// Particles on the ground around the camera: steam after rain, splashes in a hurricane.
unsafe fn ground_particles(c: *mut Cpu, colour_word: u32, indoor_lift: f32, lift: f32, velocity_at: u64, only_on_ground: bool) {
    let cam = got(CAMERA);
    let (sp, old) = buffer(c, 0x70);
    // stack: +0 stack argument, +0x10 found, +0x18 cos, +0x1c sin, +0x20 position, +0x30 velocity, +0x40 colour
    let (found, cos, sin, position, velocity, colour) = (sp + 0x10, sp + 0x18, sp + 0x1c, sp + 0x20, sp + 0x30, sp + 0x40);
    w32(colour, colour_word);
    let focus = r64(cam + 0xae8);
    let source = if focus != 0 { focus + 0x40 } else { cam + 0x30 };
    core::ptr::copy_nonoverlapping(source as *const u8, position as *mut u8, 16);
    let z = rf32(position + 8);
    let ground = call_f(c, FIND_GROUND, &[found], &[rf32(position), rf32(position + 4), z]).1;
    let height = if r8(found) == 0 { z + indoor_lift } else { ground + lift };
    let count = got(STEAM_PARTICLES);
    let mut i = 0;
    while i < ri32(count) {
        let real = random_real(c);
        let size = random(c);
        let pick = random(c);
        let angle = if pick & 1 == 0 {
            fma(((pick & 0xff) as i32 - 0x80) as f32, bits(0x3bcc_cccd), rf32(cam + 0x160))
        } else {
            (random(c) & 0xff) as f32 * bits(0x3cc8_f5c3)
        };
        let base = rf32(cam + 0x30);
        let distance = fma((size & 0xff) as f32, bits(0x3b80_8081), fma(real, 40.0, -10.0));
        call_f(c, SINCOSF, &[sin, cos], &[angle]);
        let y = fma(distance, rf32(cos), rf32(cam + 0x34));
        let x = fma(distance, rf32(sin), base);
        w32f(position, x);
        w32f(position + 4, y);
        w32f(position + 8, height);
        if !only_on_ground || r8(found) != 0 {
            core::ptr::copy_nonoverlapping((G + velocity_at) as *const u8, velocity as *mut u8, 16);
            call_f(c, ADD_PARTICLE_COLOUR, &[0x20, position, velocity, 0, colour, 0, 0, 0], &[0.0]);
        }
        i += 1;
    }
    (*c).x[31] = old;
}

unsafe fn add_snow(c: *mut Cpu) {
    if rain_forbidden(c) || shelter() > 0.0 || !(rf32(got(SNOW)) > 0.0) {
        return;
    }
    let primed = G + SNOW_PRIMED;
    if r8(primed) & 1 == 0 {
        w8(primed, 1);
        for _ in 0..3 * 400 {
            random_real(c);
        }
    }
    call(c, SHADER_SET, &[got(SPRITE_SHADER), 1, 1, 1]);
    let pixels = r64(got(SMOKE_PIXELS));
    for (state, value) in [(0xb, 0), (1, pixels), (4, 1), (6, 0), (0xa, 1), (8, 5), (9, 6), (4, 1), (6, 1)] {
        call(c, RENDER_STATE, &[state, value]);
    }
}

// Init
effect!(G_4b5988, |c, a| {
    w16(got(NEW_TYPE), 4);
    w16(got(OLD_TYPE), 4);
    w32(got(INTERPOLATION), 0);
    w16(got(FORCED_TYPE), 0xffff);
    w32(got(LIST_INDEX), 0);
    w32(got(LIGHTNING_SOUND_TIME), 0);
    w8(got(SCRIPTS_FORCE_RAIN), 0);
    let handle = call(c, CREATE_ENTITY, &[got(DM_AUDIO), 3, 1]).0 as u32;
    w32(got(SOUND_HANDLE), handle);
    if handle as i32 >= 0 {
        call(c, SET_ENTITY_STATUS, &[got(DM_AUDIO), handle as u64, 1]);
    }
    core::ptr::copy_nonoverlapping((G + LIGHT_DIR_VALUE) as *const u8, got(LIGHT_DIR) as *mut u8, 16);
});

// Update
effect!(G_4b5a40, |c, a| {
    update(c);
});

// AddRain
effect!(G_4b62a4, |c, a| {
    add_rain(c);
});

// AddHeatHaze
effect!(G_4b65dc, |c, a| {});

// AddBeastie
effect!(G_4b65e0, |c, a| {
    add_beastie(c);
});

// ForceWeather(type)
change!(G_4b6728, G_4b6728_orig, None, |a| [(got(FORCED_TYPE), 2)], |c| {
    w16(got(FORCED_TYPE), c.w(0) as u16);
});

// ForceWeatherNow(type)
change!(G_4b6738, G_4b6738_orig, None, |a| [(got(FORCED_TYPE), 2), (got(OLD_TYPE), 2), (got(NEW_TYPE), 2)], |c| {
    for slot in [FORCED_TYPE, OLD_TYPE, NEW_TYPE] {
        w16(got(slot), c.w(0) as u16);
    }
});

// ReleaseWeather
change!(G_4b6760, G_4b6760_orig, None, |a| [(got(FORCED_TYPE), 2)], |c| {
    w16(got(FORCED_TYPE), 0xffff);
});

// AddStreamAfterRain
effect!(G_4b6774, |c, a| {
    if (r8(got(HOURS)) as u32).wrapping_sub(7) > 10 {
        w8(G + RAIN_AFTER_STREAM, 0);
        w32(got(STREAM_TIMER), 800);
        return;
    }
    ground_particles(c, 0x18ff_ffff, 0.75, bits(0x3e4c_cccd), STREAM_UP, false);
});

// AddSplashesDuringHurricane
effect!(G_4b699c, |c, a| {
    ground_particles(c, 0x20ff_ffff, 0.5, bits(0x3dcc_cccd), SPLASH_UP, true);
});

// AddSnow
effect!(G_4b6b9c, |c, a| {
    add_snow(c);
});

// StoreWeatherState
change!(G_4b758c, G_4b758c_orig, None, |a| [(got(STORED_INTERPOLATION), 4), (got(STORED_OLD), 2), (got(STORED_RAIN), 4),
    (got(STORED_NEW), 2), (got(STORED_SNOW), 4), (got(STORED_STATE), 1)], |c| {
    w32(got(STORED_INTERPOLATION), r32(got(INTERPOLATION)));
    w16(got(STORED_OLD), r16(got(OLD_TYPE)));
    w32(got(STORED_RAIN), r32(got(RAIN)));
    w16(got(STORED_NEW), r16(got(NEW_TYPE)));
    w32(got(STORED_SNOW), r32(got(SNOW)));
    w8(got(STORED_STATE), 1);
});

// RestoreWeatherState
change!(G_4b7618, G_4b7618_orig, None, |a| [(got(INTERPOLATION), 4), (got(OLD_TYPE), 2), (got(RAIN), 4), (got(NEW_TYPE), 2),
    (got(SNOW), 4)], |c| {
    w16(got(OLD_TYPE), r16(got(STORED_OLD)));
    w32(got(INTERPOLATION), r32(got(STORED_INTERPOLATION)));
    w32(got(RAIN), r32(got(STORED_RAIN)));
    w16(got(NEW_TYPE), r16(got(STORED_NEW)));
    w32(got(SNOW), r32(got(STORED_SNOW)));
});
