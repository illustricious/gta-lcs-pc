//! CTrafficLights (libGame.so 2.4.379): the light cycle and whether a car should stop.
//! Not ported: ScanForLightsOnMap, DisplayActualLight.

use crate::cpu::Cpu;
use crate::guest::{call_f, fma};
use crate::mem::*;

const TIME: u64 = 0x7f9208; // CTimer::m_snTimeInMilliseconds
const WIND: u64 = 0x7f9238; // CWeather::Wind
const GREEN_CHEAT: u64 = 0x7f9ba0;
const PATHS: u64 = 0x7f9338; // gpThePaths
const ATAN2F: u64 = 0x7c9280; // PLT

const GREEN: u32 = 0;
const AMBER: u32 = 1;
const RED: u32 = 2;

unsafe fn time() -> u32 {
    r32(got(TIME))
}

/// In a storm the lights blink.
unsafe fn storm() -> bool {
    rf32(got(WIND)) > 1.1
}

unsafe fn cars1_cycle() -> u32 {
    let t = time();
    if (t >> 4) & 0x7ff < 0x271 { GREEN } else if (t >> 5) & 0x3ff < 0x177 { AMBER } else { RED }
}

unsafe fn cars2_cycle() -> u32 {
    let t = time();
    let half = (t >> 1) & 0x3fff;
    if (t >> 5) & 0x3ff < 0x177 {
        RED
    } else if half >> 3 < 0x55f {
        GREEN
    } else if half >> 5 < 0x177 {
        AMBER
    } else {
        RED
    }
}

unsafe fn light(cycle: unsafe fn() -> u32) -> u32 {
    if storm() || r8(got(GREEN_CHEAT)) != 0 { GREEN } else { cycle() }
}

unsafe fn visual(cycle: unsafe fn() -> u32) -> u32 {
    if storm() {
        if r8(got(TIME) + 1) & 4 != 0 { 3 } else { 1 }
    } else if r8(got(GREEN_CHEAT)) != 0 {
        GREEN
    } else {
        cycle()
    }
}

/// One of the car's path links: does its stop line lie just ahead of or behind the car while the light is against it?
/// `window` is how far (in metres) the car may be from the line.
unsafe fn stops_at(vehicle: u64, link: u64, current: u64, side: u64, window: f32, ignore_colour: bool) -> bool {
    let kind = r8(link + 9) & 3;
    if kind == 0 {
        return false;
    }
    let same = r32(vehicle + current) == ri16(link + 4) as i32 as u32;
    if same == (r8(link + 8) & 0x40 != 0) {
        return false;
    }
    if !ignore_colour {
        let red = match kind {
            1 => light(cars1_cycle) != GREEN,
            2 => light(cars2_cycle) != GREEN,
            _ => false,
        };
        if !red {
            return false;
        }
    }
    let dy = rf32(vehicle + 0x44) - ri16(link + 2) as f32 * 0.125;
    let dx = rf32(vehicle + 0x40) - ri16(link) as f32 * 0.125;
    let diry = ri8(link + 7) as f32 * 0.01;
    let dirx = ri8(link + 6) as f32 * 0.01;
    let ahead = fma(dx, dirx, dy * diry);
    if r8(vehicle + side) == 0xff {
        ahead > 0.0 && ahead < window
    } else {
        ahead < 0.0 && ahead > -window
    }
}

// FindTrafficLightType(CEntity *)
effect!(G_408a98, |c, a| {
    let entity = a.x[0];
    let mut angle = call_f(c, ATAN2F, &[], &[rf32(entity + 0x24), rf32(entity + 0x20)]).1;
    if angle < 0.0 {
        angle += f32::from_bits(0x40c9_0fdb);
    }
    angle *= f32::from_bits(0x4265_2ee0);
    let first = (angle > 60.0 && angle < 150.0) || (angle > 240.0 && angle < 330.0);
    (*c).set_w(0, if first { 1 } else { 2 });
});
// ShouldCarStopForLight(CVehicle *, bool)
change!(G_408b30, G_408b30_orig, W0, |a| [], |c| {
    let (v, ignore) = (c.x[0], c.w(1) & 1 != 0);
    let stop = v != 0 && {
        let nodes = [r32(v + 0x1b0), r32(v + 0x1ac), r32(v + 0x1b4)];
        nodes.iter().all(|&n| n <= 0xdab) && {
            let links = r64(r64(got(PATHS)) + 8);
            let link = |n: u32| links + n as u64 * 0xc;
            stops_at(v, link(nodes[0]), 0x19c, 0x1c2, 8.0, ignore)
                || stops_at(v, link(nodes[1]), 0x198, 0x1c1, 8.0, ignore)
                || (r64(v + 0x58) & 0x1f0 == 0x30 && stops_at(v, link(nodes[2]), 0x1a0, 0x1c0, 6.0, ignore))
        }
    };
    c.set_w(0, stop as u32);
});
// LightForCars1, LightForCars2
change!(G_408f90, G_408f90_orig, W0, |a| [], |c| { c.set_w(0, light(cars1_cycle)) });
change!(G_409004, G_409004_orig, W0, |a| [], |c| { c.set_w(0, light(cars2_cycle)) });
// LightForCars1_Visual, LightForCars2_Visual
change!(G_40908c, G_40908c_orig, W0, |a| [], |c| { c.set_w(0, visual(cars1_cycle)) });
change!(G_40911c, G_40911c_orig, W0, |a| [], |c| { c.set_w(0, visual(cars2_cycle)) });
// LightForPeds
change!(G_4091c0, G_4091c0_orig, W0, |a| [], |c| {
    let t = time() >> 1;
    let state = if (t >> 5) & 0x1ff < 0x177 { 2 } else { ((t >> 3) & 0x7ff > 0x782) as u32 };
    c.set_w(0, state);
});
// ShouldCarStopForBridge(CVehicle *)
change!(G_40a488, G_40a488_orig, W0, |a| [], |c| {
    let v = c.x[0];
    let links = r64(r64(got(PATHS)) + 8);
    let bridge = |at: u64| r8(links.wrapping_add((ri32(v + at) as i64 * 0xc) as u64) + 9) & 4 != 0;
    c.set_w(0, (bridge(0x1b0) && !bridge(0x1ac)) as u32);
});
