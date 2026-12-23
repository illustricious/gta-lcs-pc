//! CRadar (libGame.so 2.4.379): loading the sprites, the radar's frame update, the blips, the map legend and the tiles
//! of the map. DrawRadarMap, DrawRadarMask and TransformRadarPointToScreenSpace belong to hud.rs.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, fcvtzu, fma, screen_size, sqrt};
use crate::mem::*;
use crate::pathfind::push;
use crate::radar_state::{cache_angle, trace_colour};

// GOT slots
const BLIPS: u64 = 0x7f9f48;
const RANGE: u64 = 0x7f9f50;
const ALPHA: u64 = 0x7f9f58; // u8
const TILE_IDS: u64 = 0x7f9f60;
const SHOW_PLAYER: u64 = 0x7f9f70; // u8
const FIRST_SPRITE: u64 = 0x7f9f80; // 62 sprites in a row
const LAST_SPRITE: u64 = 0x7fa168;
const CENTRE_SPRITE: u64 = 0x7f9f80;
const RADAR_MAP: u64 = 0x7fa170; // RadarMap *
const HUD_ALPHA: u64 = 0x7fa178; // u8
const PREFS_DRAW_HUD: u64 = 0x7fa180;
const PREFS_RADAR_MODE: u64 = 0x7fa188;
const LEGEND: u64 = 0x7fa190; // 75 x {i16 sprite, colour at +4}
const LEGEND_COUNT: u64 = 0x7fa198; // u16
const ARROW_COLOUR_1: u64 = 0x7fa1a0;
const ARROW_COLOUR_2: u64 = 0x7fa1a8;
const DEBUG_BLIPS: u64 = 0x7fa1b0; // CTheScripts::DbgFlag
const ASPECT_SCALING: u64 = 0x7fa1b8; // CSprite2d::mbAspectScalingEnabled
const SPRITES: u64 = 0x7fa1c0; // CSprite2d *[]
const LEGEND_DRAWN: u64 = 0x7fa1c8;
const TIME_PAUSE_MODE: u64 = 0x7fa1d0;
const IN_STADIUM: u64 = 0x7fa1d8;
const CURRENT_TEXLIST_NAME: u64 = 0x7fa1e0;
const VERTICES: u64 = 0x7fa1e8;
const WANTS_HUD: u64 = 0x7f9640;
const CAMERA: u64 = 0x7f9190;
const MENU: u64 = 0x7f92c0;
const MODEL_INFOS: u64 = 0x7f8fb0;
const TEXLIST_POOL: u64 = 0x7f99d8;
const VEHICLE_POOL: (u64, u64) = (0x7f9720, 0x7b0);
const PED_POOL: (u64, u64) = (0x7f9a38, 0xdc0);
const OBJECT_POOL: (u64, u64) = (0x7f9a40, 0x270);
const PLAYERS: u64 = 0x7f9120;
const PLAYER_IN_FOCUS: u64 = 0x7f9118;

// static data
const TILE_NAMES: u64 = 0x7ed498;
const ORIGIN: u64 = 0x8577a8;
const COS: u64 = 0x857904;
const SIN: u64 = 0x857900;
const ANGLE: u64 = 0x8578fc;

// callees
const NEW: u64 = 0x2e1c9c;
const RADAR_MAP_NEW: u64 = 0x54e530;
const ZOOM: u64 = 0x54f810;
const ON_MISSION: u64 = 0x3df41c;
const PLAYER_PED: u64 = 0x354150;
const PLAYER_VEHICLE: u64 = 0x354114;
const PLAYER_SPEED: u64 = 0x3545a8;
const PLAYER_HEADING: u64 = 0x35477c;
const PLAYER_CENTRE: u64 = 0x3546fc;
const ANGLE_BETWEEN: u64 = 0x33c88c;
const LIMIT_ANGLE: u64 = 0x33c914;
const THE_TEXT: u64 = 0x340ba0;
const TEXT_GET: u64 = 0x4c3728;
const PRINT_STRING: u64 = 0x4772fc;
const RENDER_STATE: u64 = 0x515b50;
const DRAW_PRIMITIVE: u64 = 0x516a40;
const SPRITE_SHADER: u64 = 0x4a27e0;
const SPRITE_DELETE: u64 = 0x4a2868;
const SET_TEXTURE: u64 = 0x4a28b4;
const SET_TEXTURE_NO_DICTIONARY: u64 = 0x4a2950;
const SCALE_VALUES: u64 = 0x4a3220;
const SPRITE_DRAW_RECT_ARG: u64 = 0x4a3c40;
const SPRITE_DRAW_CORNERS: u64 = 0x4a45f4;
const DRAW_POLYGON: u64 = 0x4a4c18;
const SET_VERTICES: u64 = 0x4a4e58;
const DRAW_RECT: u64 = 0x4a50a0;
const RECT: u64 = 0x3a5bfc;
const RGBA: u64 = 0x46c324;
const PUSH_TEXLIST: u64 = 0x4bbb78;
const SET_TEXLIST: u64 = 0x4bbb30;
const POP_TEXLIST: u64 = 0x4bbba4;
const FIND_TEXLIST: u64 = 0x4bb674;
const FIRST_TEXTURE: u64 = 0x4b8eac;
const ADDRESSING: u64 = 0x580868;
const ADDRESSING_END: u64 = 0x580880;
const PLACE_MARKER: u64 = 0x49ce58;
const PLACE_MARKER_SET: u64 = 0x49debc;
const COL_MODEL: u64 = 0x469e34;
const WIDE_SCREEN: u64 = 0x35a400;
const REMOVE_SECTIONS: u64 = 0x35789c;
const DRAW_RADAR_MAP: u64 = 0x35810c;
const TO_SCREEN: u64 = 0x358c84;
const DRAW_COORD_BLIP: u64 = 0x358514;
const DRAW_ENTITY_BLIP: u64 = 0x3595e4;
const TRACE_WITH_HEIGHT: u64 = 0x358dc8;
const DRAW_SPRITE: u64 = 0x359264;
const DRAW_ROTATING: u64 = 0x35abb8;
const DRAW_YOU_ARE_HERE: u64 = 0x35ada8;
const CLIP_POLY: u64 = 0x35c1a0;
const ATAN2F: u64 = 0x7c9280; // PLT
const SINCOSF: u64 = 0x7c9270; // PLT

/// The 62 textures of the radar in the order of their sprites: (name, looked up without a dictionary).
const TEXTURES: [(u64, bool); 62] = [
    (0x215bc5, true), (0x215bd9, false), (0x225667, true), (0x1f5bf3, false), (0x22eed3, false), (0x1fc16b, false),
    (0x1d1600, false), (0x202d6e, false), (0x215bdf, false), (0x1d160b, true), (0x1d6c5a, false), (0x1d9d62, false),
    (0x22eedf, false), (0x1d1616, false), (0x215bec, false), (0x1d9d6b, true), (0x218f1c, false), (0x215bf7, false),
    (0x22bb3c, true), (0x1ce273, false), (0x1d4253, false), (0x22eee4, false), (0x1dcad7, false), (0x21f367, false),
    (0x1e0879, true), (0x1e3552, false), (0x1f8d55, true), (0x20f5e3, false), (0x1e9a36, false), (0x1d9d75, false),
    (0x1d161d, true), (0x1d1629, false), (0x1f01ab, true), (0x1e9a3c, true), (0x1e0888, true), (0x212dfa, true),
    (0x206656, true), (0x1ce27f, true), (0x1d425c, true), (0x1fc178, true), (0x1ce28b, false), (0x202d79, false),
    (0x225673, false), (0x209196, true), (0x22288e, false), (0x1e355a, false), (0x2289a1, true), (0x1d426a, false),
    (0x1d4274, false), (0x1f5bff, false), (0x1e0895, false), (0x1f8d61, false), (0x2091a1, false), (0x225683, true),
    (0x22bb47, true), (0x22289c, true), (0x1d9d7b, true), (0x21be33, true), (0x1d9d8a, true), (0x1d1636, true),
    (0x206662, true), (0x1fc187, true),
];
const TEXLIST_NAME: u64 = 0x215bc1;

unsafe fn blip(index: u64) -> u64 {
    got(BLIPS).wrapping_add(index.wrapping_mul(0x3c))
}
unsafe fn camera_scripted() -> bool {
    r8(got(CAMERA) + 0x85) != 0
}
unsafe fn full_map() -> bool {
    r8(got(MENU) + 0x11) != 0
}
unsafe fn in_stadium() -> bool {
    r8(got(IN_STADIUM)) != 0
}
unsafe fn aspect(c: *mut Cpu) -> f32 {
    let (w, h) = screen_size(c);
    w as f32 / h as f32
}
unsafe fn rgba(c: *mut Cpu, at: u64, r: u64, g: u64, b: u64, a: u64) {
    call(c, RGBA, &[at, r, g, b, a]);
}
unsafe fn rect(c: *mut Cpu, at: u64, sides: [f32; 4]) {
    call_f(c, RECT, &[at], &sides);
}
unsafe fn scaling(c: *mut Cpu, on: u8) {
    w8(got(ASPECT_SCALING), on);
    call(c, SCALE_VALUES, &[]);
}
/// `from` is where the original calls it: the modern HUD (hud.rs) tells blips from map corners by that address.
unsafe fn to_screen(c: *mut Cpu, out: u64, point: u64, from: u64) {
    let link = (*c).x[30];
    (*c).x[30] = G + from;
    call(c, TO_SCREEN, &[out, point, 0]);
    (*c).x[30] = link;
}

/// Turn an offset from the radar's centre (already divided by the range) by the camera angle.
unsafe fn turned(x: f32, y: f32) -> (f32, f32) {
    let (cos, sin) = (rf32(G + COS), rf32(G + SIN));
    (fma(cos, x, sin * y), fma(-sin, x, cos * y))
}
/// A world position on the radar.
unsafe fn on_radar(x: f32, y: f32) -> (f32, f32) {
    let inverse = 1.0 / rf32(got(RANGE));
    let dy = y - rf32(G + ORIGIN + 4);
    let dx = x - rf32(G + ORIGIN);
    turned(dx * inverse, dy * inverse)
}
fn length(x: f32, y: f32) -> f32 {
    sqrt(fma(x, x, y * y))
}
/// Pull a point outside the round radar back onto its edge.
fn onto_edge(x: f32, y: f32) -> (f32, f32) {
    let l = length(x, y);
    if l > 1.0 { let s = 1.0 / l; (x * s, y * s) } else { (x, y) }
}

unsafe fn pooled(pool: (u64, u64), handle: u32) -> u64 {
    if (handle as i32) < 1 || handle < 0x100 {
        return 0;
    }
    let p = r64(got(pool.0));
    let slot = (handle >> 8) as u64;
    if r8(r64(p + 8) + slot) != handle as u8 {
        return 0;
    }
    r64(p) + slot * pool.1
}

/// The alpha of a blip that is `distance` radar radii away.
unsafe fn faded(distance: f32) -> u32 {
    if distance > 10.0 {
        return 0x80;
    }
    let t = (distance + -1.0) / 9.0;
    let alpha = r8(got(ALPHA));
    let near = fcvtzu(t * 128.0).min(0xff);
    let far = fcvtzu((1.0 - t) * 255.0).min(0xff);
    let mix = (near + far) & 0xff;
    fcvtzu(alpha as f32 / 255.0 * mix as f32).min(0xff)
}

/// A blip that blinks: its radius shrinks and starts over.
unsafe fn pulse(b: u64) {
    let radius = rf32(b + 0x30) + -0.1;
    wf32(b + 0x30, radius);
    if radius < 1.0 {
        wf32(b + 0x30, 5.0);
    }
}
/// Whether the blip's display mode shows it on the radar; pulses its radius first.
unsafe fn shown(b: u64) -> bool {
    let display = r16(b + 0x36);
    let debug = r8(got(DEBUG_BLIPS)) != 0;
    if display == 3 && !debug {
        return true;
    }
    if (display == 3 || display == 1) && debug {
        pulse(b);
    }
    display & 0xfffe == 2
}

/// Add a coloured legend entry of kind `mark` (-1 places, -2 entities), once per colour.
unsafe fn legend_colour(c: *mut Cpu, sp: u64, mark: i16, colour: u32, arrow: u64) {
    let list = got(LEGEND);
    let rgb = colour >> 8;
    let found = (0..75).any(|k| {
        let e = list + 8 * k;
        ri16(e) == mark && ((r8(e + 4) as u32) << 16 | (r8(e + 5) as u32) << 8 | r8(e + 6) as u32) == rgb
    });
    if found {
        return;
    }
    rgba(c, sp, (colour >> 24) as u64, (colour >> 16) as u64, (colour >> 8) as u64, r8(got(ALPHA)) as u64);
    let count = r16(got(LEGEND_COUNT));
    let at = got(arrow);
    let e = list + 8 * count as u64;
    for i in 0..4 {
        w8(at + i, r8(sp + i));
    }
    w16(e, mark as u16);
    for i in 0..4 {
        w8(e + 4 + i, r8(sp + i));
    }
    w16(got(LEGEND_COUNT), count.wrapping_add(1));
}

/// The square or triangle of a blip without a sprite, pointing up or down by the height difference to the player.
unsafe fn trace(c: *mut Cpu, out: u64, b: u64, z: f32, colour: u32) {
    let player = call(c, PLAYER_CENTRE, &[]).0;
    let pz = rf32(player + 8);
    let kind = if pz < z + -2.0 { 0 } else if pz > z + 4.0 { 1 } else { 2 };
    let size = ri16(b + 0x34) as f32;
    let (r, g, bl) = ((colour >> 24) as u64, (colour >> 16) as u64, (colour >> 8) as u64);
    call_f(c, TRACE_WITH_HEIGHT, &[r, g, bl, 0, kind], &[rf32(out), rf32(out + 4), size]);
}

unsafe fn draw_coord_blip(c: *mut Cpu, index: i32, sp: u64) {
    let b = blip(index as i64 as u64);
    let (scratch, out, point) = (sp, sp + 8, sp + 0x10);
    w64(out, 0);
    if r32(b + 4) == 5 && call(c, ON_MISSION, &[]).0 & 0xff != 0 {
        return;
    }
    let colour = trace_colour(r32(b), r8(b + 0x2a) != 0);
    if !shown(b) {
        return;
    }
    let (mut x, mut y) = on_radar(rf32(b + 0xc), rf32(b + 0x10));
    let distance = length(x, y);
    if !full_map() {
        (x, y) = onto_edge(x, y);
    }
    wf32(point, x);
    wf32(point + 4, y);
    let mut alpha = 0xff;
    let mut in_front = false;
    if call(c, PLAYER_PED, &[]).0 != 0 {
        let ped = call(c, PLAYER_PED, &[]).0;
        let (px, py) = (rf32(ped + 0x40), rf32(ped + 0x44));
        let angle = call_f(c, ANGLE_BETWEEN, &[], &[0.0, 0.0, rf32(b + 0xc) - px, rf32(b + 0x10) - py]).1;
        // no fading behind the player (beyond 170 degrees), and never for sprite 0x31
        in_front = angle < -170.0 || angle > 170.0 || r16(b + 0x38) == 0x31;
    }
    if !in_front && !(distance <= 1.0) && !full_map() {
        alpha = faded(distance);
    }
    to_screen(c, out, point, 0x358884);
    if r8(b + 0x2c) != 0 && distance > 1.0 && !full_map() {
        return;
    }
    let sprite = r16(b + 0x38);
    if sprite == 0 {
        let z = rf32(b + 0x14);
        trace(c, out, b, z, colour);
        if full_map() {
            legend_colour(c, scratch, -1, colour, ARROW_COLOUR_1);
        }
        return;
    }
    let (r, g, bl) = if sprite == 0x31 {
        ((colour >> 24) as u64, (colour >> 16) as u64, (colour >> 8) as u64)
    } else {
        (0xff, 0xff, 0xff)
    };
    call_f(c, DRAW_SPRITE, &[sprite as u64, alpha as u64, r, g, bl], &[rf32(out), rf32(out + 4)]);
}

unsafe fn draw_entity_blip(c: *mut Cpu, index: i32, sp: u64) {
    let b = blip(index as i64 as u64);
    let (scratch, out, point) = (sp, sp + 8, sp + 0x10);
    w64(out, 0);
    let pool = match r32(b + 4) {
        1 => VEHICLE_POOL,
        2 => PED_POOL,
        3 => OBJECT_POOL,
        _ => return,
    };
    let mut entity = pooled(pool, r32(b + 8));
    if entity != 0 && pool == PED_POOL && r8(entity + 0x618) != 0 {
        entity = r64(entity + 0x610); // a ped in a vehicle is where the vehicle is
    }
    if entity == 0 {
        return;
    }
    let z = rf32(entity + 0x48);
    let (ex, ey) = (rf32(entity + 0x40), rf32(entity + 0x44));
    let colour = trace_colour(r32(b), r8(b + 0x2a) != 0);
    if !shown(b) {
        return;
    }
    let (mut x, mut y) = on_radar(ex, ey);
    let distance = length(x, y);
    if !full_map() {
        (x, y) = onto_edge(x, y);
    }
    wf32(point, x);
    wf32(point + 4, y);
    let mut alpha = 0xff;
    if !full_map() && !(distance <= 1.0) {
        alpha = faded(distance);
    }
    to_screen(c, out, point, 0x3599d0);
    if distance > 1.0 && r8(b + 0x2c) != 0 && !full_map() {
        return;
    }
    let sprite = r16(b + 0x38);
    if sprite != 0 {
        call_f(c, DRAW_SPRITE, &[sprite as u64, alpha as u64, 0xff, 0xff, 0xff], &[rf32(out), rf32(out + 4)]);
        return;
    }
    trace(c, out, b, z, colour);
    if full_map() {
        legend_colour(c, scratch, -2, colour, ARROW_COLOUR_2);
    }
}

unsafe fn trace_with_height(c: *mut Cpu, a: &Cpu, sp: u64) {
    let (x, y) = (a.s(0), a.s(1));
    let (r, g, b, kind) = (a.x[0], a.x[1], a.x[2], a.w(4) & 0xff);
    if r8(got(WANTS_HUD)) == 0 || camera_scripted() {
        return;
    }
    let size = (a.s(2) * f32::from_bits(0x3f59_999a)).max(2.0);
    scaling(c, 0);
    let k = f32::from_bits(0x3fb6_db6e);
    let (colour, black, area) = (sp, sp + 8, sp + 0x10);
    match kind {
        0 => {
            // pointing down
            let s = size + 1.0;
            let width = (s + 3.0) * k;
            let low = s + y;
            let tip = low + 2.0;
            let right = width / aspect(c) + x;
            let high = y - s;
            let top = high + -3.0;
            let left = x - width / aspect(c);
            rgba(c, colour, 0, 0, 0, 0xff);
            call_f(c, DRAW_POLYGON, &[colour], &[right, tip, left, tip, x, top, x, top]);
            let width = (s + 1.0) * k;
            let low = low + 1.0;
            let right = width / aspect(c) + x;
            let top = high + -1.0;
            let left = x - width / aspect(c);
            rgba(c, colour, r, g, b, 0xff);
            call_f(c, DRAW_POLYGON, &[colour], &[right, low, left, low, x, top, x, top]);
        }
        1 => {
            // pointing up
            let s = size + 1.0;
            let base = s + y;
            let width = (s + 3.0) * k;
            let tip = base + 3.0;
            let above = y - s;
            let low = above + -2.0;
            let right = width / aspect(c) + x;
            let left = x - width / aspect(c);
            rgba(c, colour, 0, 0, 0, 0xff);
            call_f(c, DRAW_POLYGON, &[colour], &[x, tip, x, tip, right, low, left, low]);
            let base = base + 1.0;
            let width = (s + 1.0) * k;
            let low = above + -1.0;
            let right = width / aspect(c) + x;
            let left = x - width / aspect(c);
            rgba(c, colour, r, g, b, 0xff);
            call_f(c, DRAW_POLYGON, &[colour], &[x, base, x, base, right, low, left, low]);
        }
        2 => {
            // a square with a black frame
            let s = if size.is_nan() { size } else { size.max(1.0) };
            let width = s * k;
            let w = width / aspect(c);
            let top = y - s;
            let upper = top + -1.0;
            let left = x - w + -1.0;
            let w = width / aspect(c);
            let bottom = y + s;
            rect(c, area, [left, upper, w + x + 1.0, bottom + 1.0]);
            rgba(c, black, 0, 0, 0, 0xff);
            call(c, DRAW_RECT, &[area, black, 1]);
            let left = x - width / aspect(c);
            let right = width / aspect(c) + x;
            rect(c, area, [left, top, right, bottom]);
            rgba(c, black, r, g, b, 0xff);
            call(c, DRAW_RECT, &[area, black, 1]);
        }
        _ => {}
    }
    scaling(c, 1);
}

unsafe fn draw_sprite(c: *mut Cpu, a: &Cpu, sp: u64) {
    let sprite = a.w(0) & 0xffff;
    let (x, y) = (a.s(0), a.s(1));
    let (alpha, r, g, b) = (a.x[1], a.x[2], a.x[3], a.x[4]);
    let mut wide = f32::from_bits(0x411b_6db7) / aspect(c);
    let map = r64(got(RADAR_MAP));
    let mut tall = f32::from_bits(0x40d9_999a);
    if map != 0 && r8(map + 0x50) != 0 {
        // on the front end map the sprites grow with the zoom
        let zoom = call(c, ZOOM, &[map]).1;
        wide *= fma(zoom, 0.5, 1.0);
        let zoom = call(c, ZOOM, &[r64(got(RADAR_MAP))]).1;
        tall = fma(zoom, 0.5, 1.0) * f32::from_bits(0x40d9_999a);
    }
    scaling(c, 0);
    let image = r64(got(SPRITES) + 8 * sprite as u64);
    let (area, colour) = (sp, sp + 0x10);
    rect(c, area, [x - wide, y - tall, wide + x, tall + y]);
    rgba(c, colour, r, g, b, alpha);
    call(c, SPRITE_DRAW_RECT_ARG, &[image, area, colour]);
    scaling(c, 1);
    if !full_map() {
        return;
    }
    let list = got(LEGEND);
    if (0..75).any(|k| ri16(list + 8 * k) as i32 == sprite as i32) {
        return;
    }
    let count = r16(got(LEGEND_COUNT));
    w16(list + 8 * count as u64, sprite as u16);
    w16(got(LEGEND_COUNT), count.wrapping_add(1));
}

unsafe fn draw_rotating(c: *mut Cpu, a: &Cpu, sp: u64) {
    let (x, y, angle) = (a.s(0), a.s(1), a.s(2));
    let (image, alpha, r, g, b) = (a.x[0], a.x[1], a.x[2], a.x[3], a.x[4]);
    let width = fcvtzu(f32::from_bits(0x411b_6db7) / aspect(c)) as f32;
    let first = angle + f32::from_bits(0xbf49_0fdb);
    let (sine, cosine, colour) = (sp, sp + 4, sp + 8);
    let mut corner = [(0.0f32, 0.0f32); 4];
    let turns = [0, 0x3fc9_0fdb, 0x4049_0fdb, 0x4096_cbe4];
    for (i, turn) in turns.iter().enumerate() {
        call_f(c, SINCOSF, &[sine, cosine], &[first + f32::from_bits(*turn)]);
        let (s, k) = (rf32(sine), rf32(cosine));
        corner[i] = (fma(fma(k, 0.0, s), width, x), fma(fma(-s, 0.0, k), 6.0, y));
    }
    scaling(c, 0);
    rgba(c, colour, r, g, b, alpha);
    let [p1, p2, p3, p4] = corner;
    call_f(c, SPRITE_DRAW_CORNERS, &[image, colour], &[p4.0, p4.1, p3.0, p3.1, p1.0, p1.1, p2.0, p2.1]);
    scaling(c, 1);
}

unsafe fn draw_you_are_here(c: *mut Cpu, a: &Cpu, sp: u64) {
    let (x, y, heading) = (a.s(0), a.s(1), a.s(2));
    let (w, h) = screen_size(c);
    let now = r32(got(TIME_PAUSE_MODE));
    let since = now.wrapping_sub(r32(G + 0x857908));
    let mut on = r8(G + 0x811f98);
    // blinks: 500 ms on, 200 ms off
    let toggle = if on != 0 { since > 500 } else { since >= 201 };
    if toggle {
        on = (on == 0) as u8;
        w32(G + 0x857908, now);
        w8(G + 0x811f98, on);
    }
    let mut turn = call_f(c, LIMIT_ANGLE, &[], &[heading + f32::from_bits(0xbf96_cbe4)]).1;
    if turn < 0.0 {
        turn += f32::from_bits(0x40c9_0fdb);
    }
    let eighth = turn / f32::from_bits(0x3f49_0fdb);
    let picture = fcvtzu(if eighth >= 7.0 { 7.0 } else { 7.0 - eighth }).min(0xff);
    if r8(G + 0x811f98) != 0 {
        let width = fcvtzu(f32::from_bits(0x4189_2492) / (w as f32 / h as f32));
        scaling(c, 0);
        let half = width as f32;
        let (area, colour) = (sp, sp + 0x10);
        rect(c, area, [x - half, y + -12.0, half + x, y + 12.0]);
        let image = r64(got(SPRITES) + 0x1b0 + 8 * (picture & 0xff) as u64);
        rgba(c, colour, 0xff, 0xff, 0xff, 0xff);
        call(c, SPRITE_DRAW_RECT_ARG, &[image, area, colour]);
        scaling(c, 1);
    }
    let count = r16(got(LEGEND_COUNT));
    w16(got(LEGEND) + 8 * count as u64, ((picture & 0xff) + 0x36) as u16);
    w16(got(LEGEND_COUNT), count.wrapping_add(1));
}

unsafe fn draw_3d_markers(c: *mut Cpu, sp: u64) {
    let vector = sp + 0x20; // below it: the four stack arguments of PlaceMarker
    for i in 0..75u64 {
        let b = blip(i);
        if r8(b + 0x2b) == 0 || r8(b + 0x3a) != 0 {
            continue;
        }
        let kind = r32(b + 4);
        let visible = |b: u64| unsafe { r16(b + 0x36) | 2 == 3 };
        let id = |b: u64| unsafe { i as u32 | (r16(b + 0x28) as u32) << 16 };
        let model_size = |c: *mut Cpu, e: u64| unsafe {
            let model = ri16(e + 0x7c) as i64 as u64;
            let info = r64(r64(got(MODEL_INFOS)).wrapping_add(model.wrapping_mul(8)));
            let col = call(c, COL_MODEL, &[info]).0;
            rf32(col + 0x28)
        };
        let white_or_blue = |b: u64| unsafe {
            if r32(b) == 0 { (0xffff_ffffu64, 0x48u64, 0x4du64) } else { (0x48, 0x4d, 0xffff_ffff) }
        };
        let (colours, marker) = match kind {
            1 => {
                let e = pooled(VEHICLE_POOL, r32(b + 8));
                if e == 0 || !visible(b) {
                    continue;
                }
                let radius = model_size(c, e);
                wf32(vector, rf32(e + 0x40));
                wf32(vector + 4, rf32(e + 0x44));
                wf32(vector + 8, fma(radius, f32::from_bits(0x3f99_999a), 2.5) + rf32(e + 0x48));
                wf32(vector + 12, rf32(e + 0x4c));
                (white_or_blue(b), 2.5)
            }
            2 => {
                let mut e = pooled(PED_POOL, r32(b + 8));
                let mut driving = false;
                if e != 0 && r8(e + 0x618) != 0 {
                    e = r64(e + 0x610);
                    driving = e != 0;
                }
                if !visible(b) {
                    continue;
                }
                let colours = white_or_blue(b);
                let (px, py, w) = (r32(e + 0x40), r32(e + 0x44), rf32(e + 0x4c));
                let z = if driving {
                    let radius = model_size(c, e);
                    fma(radius, f32::from_bits(0x3f99_999a), 1.5) + rf32(e + 0x48)
                } else {
                    rf32(e + 0x48) + 3.0
                };
                w32(vector, px);
                w32(vector + 4, py);
                wf32(vector + 8, z);
                wf32(vector + 12, w);
                (colours, 1.5)
            }
            3 => {
                let e = pooled(OBJECT_POOL, r32(b + 8));
                if !visible(b) {
                    continue;
                }
                let radius = model_size(c, e);
                let colours = match r32(b) {
                    0 => (0xff, 0x48, 0x4d),
                    2 => (0x48, 0x4d, 0xff),
                    _ => (0x80, 0xff, 0x80),
                };
                wf32(vector, rf32(e + 0x40));
                wf32(vector + 4, rf32(e + 0x44));
                wf32(vector + 8, radius + 1.0 + 1.0 + rf32(e + 0x48));
                wf32(vector + 12, rf32(e + 0x4c));
                (colours, 1.0)
            }
            5 => {
                if call(c, ON_MISSION, &[]).0 & 0xff != 0 || !visible(b) {
                    continue;
                }
                w16(sp, 0);
                let args = [id(b) as u64, 5, b + 0x18, 0xff, 0xff, 0x80, 0xe4, 0x800];
                call_f(c, PLACE_MARKER_SET, &args, &[2.0, 0.2]);
                continue;
            }
            _ => continue,
        };
        w16(sp, 5);
        w64(sp + 8, 0);
        w8(sp + 0x10, 0);
        w8(sp + 0x18, 0);
        let alpha = r8(got(ALPHA)) as u64;
        let args = [id(b) as u64, 1, vector, colours.0, colours.1, colours.2, alpha, 0x400];
        call_f(c, PLACE_MARKER, &args, &[marker, 0.2, 0.0]);
    }
}

/// Clip the four corners to the square -0.99..0.99 one edge at a time, between `out` and `spare`.
unsafe fn clip(out: u64, corners: u64, spare: u64) -> u32 {
    let mut outside = false;
    for i in 0..4 {
        let (x, y) = (rf32(corners + 8 * i), rf32(corners + 8 * i + 4));
        wf32(out + 8 * i, x);
        wf32(out + 8 * i + 4, y);
        outside |= x < -1.0 || x > 1.0 || y < -1.0 || y > 1.0;
    }
    if !outside {
        return 4;
    }
    let limit = f32::from_bits(0x3f7d_70a4);
    let (mut from, mut to, mut count) = (out, spare, 4u64);
    for edge in 0..4 {
        let inward = |p: u64| unsafe {
            match edge {
                0 => rf32(p + 4) + limit,
                1 => limit - rf32(p + 4),
                2 => rf32(p) + limit,
                _ => limit - rf32(p),
            }
        };
        let mut at = to;
        for k in 0..count {
            let current = from + 8 * k;
            let next = if k + 1 == count { from } else { current + 8 };
            let (d, e) = (inward(current), inward(next));
            let (inside, next_inside) = (!(d < 0.0), !(e < 0.0));
            if inside && next_inside {
                w32(at, r32(current));
                w32(at + 4, r32(current + 4));
                at += 8;
                continue;
            }
            if !inside && !next_inside {
                continue;
            }
            if inside {
                w32(at, r32(current));
                w32(at + 4, r32(current + 4));
                at += 8;
            }
            let t = d / (d - e);
            let (x, y) = (rf32(current), rf32(current + 4));
            wf32(at, fma(rf32(next) - x, t, x));
            wf32(at + 4, fma(rf32(next + 4) - y, t, y));
            at += 8;
        }
        count = (at - to) >> 3;
        if (count as i32) < 3 {
            return 0;
        }
        core::mem::swap(&mut from, &mut to);
    }
    count as u32
}

unsafe fn draw_section(c: *mut Cpu, column: i32, row: i32, sp: u64) {
    let (x0, y0) = (column.clamp(0, 7), row.clamp(0, 7));
    let (guard, colour, corners, out, screen, uv) = (sp, sp + 8, sp + 0x20, sp + 0x40, sp + 0xc0, sp + 0x140);
    let mut texture = 0;
    if !in_stadium() {
        let tile = (x0 + y0 * 8) as u64;
        let slot = ri32(got(TILE_IDS) + 4 * tile);
        let mut def = 0;
        if slot != 0 {
            let pool = r64(got(TEXLIST_POOL));
            if ri8(r64(pool + 8).wrapping_add(slot as i64 as u64)) >= 0 {
                def = r64(pool).wrapping_add((slot as i64 as u64) << 5);
            }
        }
        let list = r64(def);
        w64(got(CURRENT_TEXLIST_NAME), r64(G + TILE_NAMES + 8 * tile));
        if list == 0 {
            return;
        }
        call(c, ADDRESSING, &[guard, 0, 0, 1]);
        texture = call(c, FIRST_TEXTURE, &[list]).0;
        call(c, ADDRESSING_END, &[guard]);
        if texture == 0 {
            return;
        }
    }
    let inverse = 1.0 / rf32(got(RANGE));
    let (ox, oy) = (rf32(G + ORIGIN), rf32(G + ORIGIN + 4));
    let edge = |n: i32| n.wrapping_mul(500) as f32;
    let bottom = (edge(3i32.wrapping_sub(row)) - oy) * inverse;
    let top = (edge(4i32.wrapping_sub(row)) - oy) * inverse;
    let left = (column.wrapping_mul(500).wrapping_sub(2000) as f32 - ox) * inverse;
    let right = (column.wrapping_mul(500).wrapping_sub(1500) as f32 - ox) * inverse;
    for (i, (x, y)) in [(left, bottom), (right, bottom), (right, top), (left, top)].into_iter().enumerate() {
        let (px, py) = turned(x, y);
        wf32(corners + 8 * i as u64, px);
        wf32(corners + 8 * i as u64 + 4, py);
    }
    let n = call(c, CLIP_POLY, &[out, corners]).0 as u32;
    if (n as i32) < 3 {
        return;
    }
    let u0 = fma(x0 as f32, 500.0, -2000.0);
    let v0 = fma((8 - y0) as f32, 500.0, -2000.0);
    for k in 0..n as u64 {
        let sin = rf32(G + SIN);
        let (px, py) = (rf32(out + 8 * k), rf32(out + 8 * k + 4));
        let cos = rf32(G + COS);
        // turn back into the world, then into the tile
        let x = fma(cos, px, py * -sin);
        let y = fma(sin, px, cos * py);
        let range = rf32(got(RANGE));
        let x = x * range + rf32(G + ORIGIN) - u0;
        let y = y * range + rf32(G + ORIGIN + 4) - v0;
        wf32(uv + 8 * k, x * f32::from_bits(0x3b03_126f));
        wf32(uv + 8 * k + 4, y * f32::from_bits(0xbb03_126f));
        to_screen(c, screen + 8 * k, out + 8 * k, 0x35c788);
    }
    let shade = if in_stadium() {
        call(c, RENDER_STATE, &[1, 0]);
        0xcc
    } else {
        call(c, RENDER_STATE, &[1, r64(texture.wrapping_add(0x68))]);
        0xff
    };
    rgba(c, colour, shade, shade, shade, r8(got(ALPHA)) as u64);
    call(c, SET_VERTICES, &[n as u64, screen, uv, colour]);
    call(c, SPRITE_SHADER, &[]);
    call(c, DRAW_PRIMITIVE, &[6, got(VERTICES), n as u64]);
}

/// The player arrow on the front end map.
unsafe fn draw_player_on_map(c: *mut Cpu, out: u64, point: u64) {
    let (mut x, mut y);
    if in_stadium() {
        let inverse = 1.0 / rf32(got(RANGE));
        let dy = f32::from_bits(0x44a6_9b33) - rf32(G + ORIGIN + 4);
        let dx = f32::from_bits(0xc4a2_d0f6) - rf32(G + ORIGIN);
        (x, y) = turned(dx * inverse, dy * inverse);
    } else {
        let player = call(c, PLAYER_CENTRE, &[]).0;
        (x, y) = on_radar(rf32(player), rf32(player + 4));
        if !full_map() {
            (x, y) = onto_edge(x, y);
        }
    }
    wf32(point, x);
    wf32(point + 4, y);
    to_screen(c, out, point, 0x35aa5c);
    if call(c, PLAYER_PED, &[]).0 == 0 || r8(got(SHOW_PLAYER)) == 0 {
        return;
    }
    let mut vehicle = 0;
    if call(c, PLAYER_VEHICLE, &[]).0 != 0 {
        let info = got(PLAYERS) + 0x1a0 * r8(got(PLAYER_IN_FOCUS)) as u64;
        vehicle = r64(info + 8);
    }
    let (sx, sy, heading);
    if vehicle != 0 {
        let (fx, fy) = (rf32(vehicle + 0x20), rf32(vehicle + 0x24));
        (sx, sy) = (rf32(out), rf32(out + 4));
        heading = if fx == 0.0 && fy == 0.0 { 0.0 } else { call_f(c, ATAN2F, &[], &[-fx, fy]).1 };
    } else {
        (sx, sy) = (rf32(out), rf32(out + 4));
        heading = call(c, PLAYER_HEADING, &[]).1;
    }
    call_f(c, DRAW_YOU_ARE_HERE, &[], &[sx, sy, heading]);
}

/// Which of the four passes a blip is drawn in.
unsafe fn blip_pass(c: *mut Cpu, pass: u32, i: u64) {
    let b = blip(i);
    if r8(b + 0x2b) == 0 || r8(b + 0x3a) != 0 {
        return;
    }
    let kind = r32(b + 4);
    let sprite = r16(b + 0x38) as u32;
    let entity = kind <= 6 && (1 << kind) & 0x4e != 0;
    let place = kind == 4 || kind == 5;
    let among = |mask: u32| sprite < 32 && mask >> sprite & 1 != 0;
    let draw = match pass {
        // sprite 0x19 of entities and 0x1e of places lie at the bottom
        0 if entity && sprite == 0x19 => DRAW_ENTITY_BLIP,
        0 if place && sprite == 0x1e => DRAW_COORD_BLIP,
        1 if among(0x080d_0000) && entity => DRAW_ENTITY_BLIP,
        1 if among(0x080d_0000) && place => DRAW_COORD_BLIP,
        2 if place && !among(0x4a0d_0000) => DRAW_COORD_BLIP,
        3 if entity && !among(0x0a0d_0000) => DRAW_ENTITY_BLIP,
        _ => return,
    };
    if in_stadium() && full_map() {
        return;
    }
    call(c, draw, &[i]);
}

unsafe fn draw_blips(c: *mut Cpu, sp: u64) {
    if camera_scripted() || r8(got(WANTS_HUD)) == 0 || r8(got(PREFS_DRAW_HUD)) == 0 {
        return;
    }
    for (state, value) in [(6, 0), (4, 0), (10, 1), (8, 5), (9, 6), (11, 0)] {
        call(c, RENDER_STATE, &[state, value]);
    }
    let (colour, centre, point) = (sp, sp + 8, sp + 0x10);
    w64(colour, 0);
    w64(centre, 0);
    to_screen(c, centre, colour, 0x35a53c);
    let heading = call(c, PLAYER_HEADING, &[]).1;
    if !full_map() {
        rgba(c, colour, 0xff, 0xff, 0xff, r8(got(ALPHA)) as u64);
        let camera = got(CAMERA);
        let cam = camera + 0x298 * r8(camera + 0x8f) as u64;
        let pi = f32::from_bits(0x4049_0fdb);
        let angle = if r16(cam + 0x1bc) == 1 { heading + pi } else { heading - (rf32(G + ANGLE) + pi) };
        let args = [
            got(CENTRE_SPRITE),
            r8(got(ALPHA)) as u64,
            r8(colour) as u64,
            r8(colour + 1) as u64,
            r8(colour + 2) as u64,
        ];
        call_f(c, DRAW_ROTATING, &args, &[rf32(centre), rf32(centre + 4), angle]);
        // the north mark: a point straight north of the centre
        let range = rf32(got(RANGE));
        let oy = rf32(G + ORIGIN + 4);
        let ox = rf32(G + ORIGIN);
        let dy = range * f32::from_bits(0x3fb5_04f3) + oy - oy;
        let dx = ox + 0.0 - ox;
        let inverse = 1.0 / range;
        let (mut x, mut y) = turned(inverse * dx, inverse * dy);
        if !full_map() {
            (x, y) = onto_edge(x, y);
        }
        wf32(point, x);
        wf32(point + 4, y);
        to_screen(c, centre, point, 0x35a69c);
        let alpha = r8(got(ALPHA)) as u64;
        call_f(c, DRAW_SPRITE, &[3, alpha, 0xff, 0xff, 0xff], &[rf32(centre), rf32(centre + 4)]);
    }
    for pass in 0..4 {
        for i in 0..75 {
            blip_pass(c, pass, i);
        }
    }
    if full_map() {
        draw_player_on_map(c, centre, point);
    }
    // the way point
    let map = r64(got(RADAR_MAP));
    if map == 0 || r8(map + 0x78) == 0 {
        return;
    }
    let (mut x, mut y) = on_radar(rf32(map + 0x80), rf32(map + 0x84));
    if !full_map() {
        (x, y) = onto_edge(x, y);
    }
    wf32(point, x);
    wf32(point + 4, y);
    to_screen(c, centre, point, 0x35ab94);
    call_f(c, DRAW_SPRITE, &[0x3e, 0xff, 0xff, 0xff, 0xff], &[rf32(centre), rf32(centre + 4)]);
}

/// The text key of a legend line; None draws no text. The two blip colours have their own keys.
fn legend_key(sprite: i32) -> Option<u64> {
    Some(match sprite {
        2 | 54..=61 => 0x1d1645,
        4 => 0x202d85,
        5 | 11 => 0x215c00,
        6 => 0x21f372,
        7 => 0x1fc19b,
        8 => 0x1e646b,
        9 => 0x2091b1,
        10 => 0x1f5c06,
        12 => 0x21be42,
        13 => 0x2091b7,
        14 => 0x20c220,
        15 => 0x1e089d,
        16 => 0x21f378,
        17 => 0x1d9d99,
        18 => 0x1e08a3,
        19 => 0x202d8b,
        20 => 0x1dcae0,
        21 => 0x22568f,
        22 => 0x1e3562,
        23 => 0x1fc1a1,
        24 => 0x1ce296,
        25 => 0x218f25,
        26 => 0x1ff911,
        27 => 0x20c226,
        28 => 0x1e9a49,
        29 => 0x21f37e,
        30 => 0x21be48,
        31 => 0x1e6471,
        32 => 0x1e08a9,
        33 => 0x218f2b,
        34 => 0x1fc1a7,
        35 => 0x212e06,
        36 => 0x21f384,
        37 => 0x218f31,
        38 => 0x22bb5c,
        39 => 0x21be4e,
        40 => 0x1d9d9f,
        41 => 0x1fc1ad,
        42 => 0x1e9a4f,
        43 | 44 => 0x20c22c,
        49 | 62 => 0x2289b5,
        _ => return None,
    })
}

unsafe fn text(c: *mut Cpu, key: u64) -> u64 {
    let the_text = call(c, THE_TEXT, &[]).0;
    call(c, TEXT_GET, &[the_text, G + key]).0
}

/// Print the name of a legend line.
unsafe fn legend_name(c: *mut Cpu, sprite: i32, colour: u32, x: i32, y: i32) {
    let string = match sprite {
        -2 => {
            let fallback = text(c, 0x22bb56);
            let (a, b) = (0x1e356e, 0x1d164b);
            let key = if colour as i32 > 0x5fa0_6afe {
                match colour {
                    0x7f00_00ff => Some(a),
                    0x5fa0_6aff => Some(b),
                    _ => None,
                }
            } else {
                match colour {
                    0xff48_4dff => Some(a),
                    0x007f_00ff => Some(b),
                    _ => None,
                }
            };
            match key {
                Some(k) => text(c, k),
                None => fallback,
            }
        }
        -1 => {
            let fallback = text(c, 0x1e3568);
            if colour == 0x7fff || colour == 0x484d_ffff { text(c, 0x22bb56) } else { fallback }
        }
        _ => match legend_key(sprite) {
            Some(key) => text(c, key),
            None => return,
        },
    };
    if string == 0 {
        return;
    }
    let tx = f32::from_bits(0x41ab_6db7) / aspect(c) + x as f32;
    call_f(c, PRINT_STRING, &[string, 0], &[tx, y.wrapping_add(1) as f32]);
}

/// The flashing picture of a coloured legend line: a height mark or a square.
unsafe fn legend_shape(c: *mut Cpu, x: i32, y: i32, sp: u64) {
    let (black, colour, square, small_black) = (sp + 0x10, sp + 0x20, sp + 0x10, sp + 8);
    let frame = r8(G + 0x8578f8);
    w8(sp + 0x23, 0xff);
    let x = x as f32;
    let at = |n: i32| y.wrapping_add(n) as f32;
    let wide = |c: *mut Cpu, v: f32| unsafe { call_f(c, WIDE_SCREEN, &[], &[v]).1 };
    match frame {
        0 => {
            let (a, b, d, e) = (wide(c, 14.0), wide(c, 2.0), wide(c, 8.0), wide(c, 8.0));
            rgba(c, black, 0, 0, 0, r8(got(ALPHA)) as u64);
            let points = [a + x, at(12), b + x, at(12), d + x, at(1), e + x, at(1)];
            call_f(c, DRAW_POLYGON, &[black], &points);
            let first = wide(c, 12.0) + x;
            let second = wide(c, 4.0) + x;
            let third = wide(c, 8.0);
            let fourth = wide(c, 8.0);
            let points = [first, at(11), second, at(11), third + x, at(3), fourth + x, at(3)];
            call_f(c, DRAW_POLYGON, &[colour], &points);
        }
        1 => {
            let (a, b, d, e) = (wide(c, 8.0), wide(c, 8.0), wide(c, 14.0), wide(c, 2.0));
            rgba(c, black, 0, 0, 0, r8(got(ALPHA)) as u64);
            let points = [a + x, at(13), b + x, at(13), d + x, at(2), e + x, at(2)];
            call_f(c, DRAW_POLYGON, &[black], &points);
            let first = wide(c, 8.0) + x;
            let second = wide(c, 8.0) + x;
            let third = wide(c, 12.0);
            let fourth = wide(c, 4.0);
            let points = [first, at(11), second, at(11), third + x, at(3), fourth + x, at(3)];
            call_f(c, DRAW_POLYGON, &[colour], &points);
        }
        2 => {
            let a = wide(c, 5.0);
            let b = wide(c, 11.0);
            rect(c, square, [a + x + -1.0, at(3), b + x + 1.0, at(11)]);
            rgba(c, small_black, 0, 0, 0, r8(got(ALPHA)) as u64);
            call(c, DRAW_RECT, &[square, small_black, 1]);
            let a = wide(c, 5.0);
            let b = wide(c, 11.0);
            rect(c, square, [a + x, at(4), b + x, at(10)]);
            call(c, DRAW_RECT, &[square, colour, 1]);
        }
        _ => {}
    }
}

unsafe fn draw_legend(c: *mut Cpu, x: i32, y: i32, line: u64, sp: u64) -> u32 {
    let (white, colour) = (sp + 0x10, sp + 0x20);
    let sprite = ri16(line) as i32;
    if sprite >= 0 {
        let mut image = r64(got(SPRITES) + 8 * sprite as u64);
        if image != 0 {
            let alpha = r8(got(ALPHA)) as u64;
            if sprite == 0x31 {
                rgba(c, white, 0xff, 0, 0, alpha);
            } else {
                rgba(c, white, 0xff, 0xff, 0xff, alpha);
            }
            for i in 0..4 {
                w8(colour + i, r8(white + i));
            }
            scaling(c, 0);
            image = r64(got(SPRITES).wrapping_add((ri16(line) as i64 as u64).wrapping_mul(8)));
            let (left, width) = (x as f32, f32::from_bits(0x4189_2492) / aspect(c));
            rect(c, white, [left, y as f32, width + left, y.wrapping_add(12) as f32]);
            call(c, SPRITE_DRAW_RECT_ARG, &[image, white, colour]);
            scaling(c, 1);
        }
        legend_name(c, ri16(line) as i32, 0, x, y);
        return 1;
    }
    let (r, g, b) = (r8(line + 4), r8(line + 5), r8(line + 6));
    let value = (r as u32) << 24 | (g as u32) << 16 | (b as u32) << 8 | 0xff;
    w8(colour, r);
    w8(colour + 1, g);
    w8(colour + 2, b);
    // lines already listed: LegendTextDrawn has a byte for each of the four texts
    let drawn = got(LEGEND_DRAWN);
    if sprite == -1 && r8(drawn + 1) != 0 {
        if value == 0x7fff || value == 0x484d_ffff {
            return 0;
        }
    } else {
        if sprite == -2 {
            if r8(drawn) != 0 && (value == 0xff48_4dff || value == 0x7f00_00ff) {
                return 0;
            }
            if r8(drawn + 1) != 0 {
                return 0;
            }
            if r8(drawn + 2) != 0 && (value == 0x007f_00ff || value == 0x5fa0_6aff) {
                return 0;
            }
        }
    }
    let now = r32(got(TIME_PAUSE_MODE));
    if now.wrapping_sub(r32(G + 0x8578f4)) >= 601 {
        let frame = r8(G + 0x8578f8);
        w32(G + 0x8578f4, now);
        w8(G + 0x8578f8, if frame == 2 { 0 } else { frame.wrapping_add(1) });
    }
    scaling(c, 0);
    legend_shape(c, x, y, sp);
    scaling(c, 1);
    legend_name(c, ri16(line) as i32, value, x, y);
    1
}

unsafe fn framed(c: *mut Cpu, n: u64, body: impl FnOnce(u64)) {
    let (sp, old) = push(c, n);
    body(sp);
    (*c).x[31] = old;
}

// Shutdown
effect!(G_3575a4, |c, a| {
    let mut slot = FIRST_SPRITE;
    while slot <= LAST_SPRITE {
        call(c, SPRITE_DELETE, &[got(slot)]);
        slot += 8;
    }
    call(c, REMOVE_SECTIONS, &[]);
});
// LoadTextures
effect!(G_357924, |c, a| {
    call(c, PUSH_TEXLIST, &[]);
    let slot = call(c, FIND_TEXLIST, &[G + TEXLIST_NAME]).0;
    call(c, SET_TEXLIST, &[slot]);
    for (i, (name, no_dictionary)) in TEXTURES.iter().enumerate() {
        let load = if *no_dictionary { SET_TEXTURE_NO_DICTIONARY } else { SET_TEXTURE };
        call(c, load, &[got(FIRST_SPRITE + 8 * i as u64), G + name]);
    }
    call(c, POP_TEXLIST, &[]);
    let holder = got(RADAR_MAP);
    if r64(holder) == 0 {
        let map = call(c, NEW, &[0xa0]).0;
        call(c, RADAR_MAP_NEW, &[map]);
        w64(holder, map);
    }
});
// DrawMap: the radar's part of a frame
effect!(G_357ec8, |c, a| {
    w8(got(ALPHA), r8(got(HUD_ALPHA)));
    if camera_scripted() || r8(got(WANTS_HUD)) == 0 || r8(got(PREFS_DRAW_HUD)) == 0 {
        return;
    }
    cache_angle(c);
    // the range grows with the speed of the player's vehicle
    let mut range = 96.0;
    if call(c, PLAYER_VEHICLE, &[]).0 != 0 {
        let v = call(c, PLAYER_SPEED, &[]).0;
        let (x, y, z) = (rf32(v), rf32(v + 4), rf32(v + 8));
        let speed = sqrt(fma(z, z, fma(x, x, y * y)));
        if !(speed < f32::from_bits(0x3e99_999a)) {
            range = if speed < f32::from_bits(0x3f66_6666) {
                (speed + f32::from_bits(0xbe99_999a)) * 184.0 / f32::from_bits(0x3f19_9999) + 96.0
            } else {
                280.0
            };
        }
    }
    wf32(got(RANGE), range);
    let player = call(c, PLAYER_CENTRE, &[]).0;
    let (x, y) = (r32(player), r32(player + 4));
    let mode = r32(got(PREFS_RADAR_MODE));
    w32(G + ORIGIN, x);
    w32(G + ORIGIN + 4, y);
    if mode != 1 {
        call(c, DRAW_RADAR_MAP, &[]);
    }
});
// InitFrontEndMap
effect!(G_3583d8, |c, a| {
    cache_angle(c);
    if full_map() {
        w8(got(ALPHA), r8(got(HUD_ALPHA)));
    }
    w32(G + ORIGIN, 0);
    w32(G + ORIGIN + 4, 0);
    wf32(got(RANGE), 1000.0);
    let list = got(LEGEND);
    for k in 0..75 {
        w16(list + 8 * k, 0);
        w32(list + 8 * k + 4, (r8(got(ALPHA)) as u32) << 24);
    }
    w16(got(LEGEND_COUNT), 1);
    w32(got(ARROW_COLOUR_1), (r8(got(ALPHA)) as u32) << 24);
    w32(got(ARROW_COLOUR_2), (r8(got(ALPHA)) as u32) << 24);
});
// DrawCoordBlip(int), DrawEntityBlip(int)
effect!(G_358514, |c, a| { framed(c, 0x20, |sp| unsafe { draw_coord_blip(c, a.w(0) as i32, sp) }) });
effect!(G_3595e4, |c, a| { framed(c, 0x20, |sp| unsafe { draw_entity_blip(c, a.w(0) as i32, sp) }) });
// ShowRadarTraceWithHeight(x, y, size, r, g, b, a, kind)
effect!(G_358dc8, |c, a| { framed(c, 0x30, |sp| unsafe { trace_with_height(c, &a, sp) }) });
// DrawRadarSprite(sprite, x, y, a, r, g, b)
effect!(G_359264, |c, a| { framed(c, 0x20, |sp| unsafe { draw_sprite(c, &a, sp) }) });
// DrawRotatingRadarSprite(sprite, x, y, angle, a, r, g, b)
effect!(G_35abb8, |c, a| { framed(c, 0x10, |sp| unsafe { draw_rotating(c, &a, sp) }) });
// DrawYouAreHereSprite(x, y, heading)
effect!(G_35ada8, |c, a| { framed(c, 0x20, |sp| unsafe { draw_you_are_here(c, &a, sp) }) });
// ShowRadarTrace(x, y, size, r, g, b, a): a square with a black frame
effect!(G_35bcf0, |c, a| {
    if r8(got(WANTS_HUD)) == 0 || camera_scripted() {
        return;
    }
    let (x, y, half) = (a.s(0), a.s(1), a.w(0) as f32);
    let (left, bottom, right, top) = (x - half, y - half, half + x, half + y);
    framed(c, 0x20, |sp| unsafe {
        let (area, colour) = (sp, sp + 0x10);
        rect(c, area, [left + -1.0, bottom + -1.0, right + 1.0, top + 1.0]);
        rgba(c, colour, 0, 0, 0, a.x[4]);
        call(c, DRAW_RECT, &[area, colour, 1]);
        rect(c, area, [left, bottom, right, top]);
        rgba(c, colour, a.x[1], a.x[2], a.x[3], a.x[4]);
        call(c, DRAW_RECT, &[area, colour, 1]);
    });
});
// Draw3dMarkers
effect!(G_35af8c, |c, a| { framed(c, 0x40, |sp| unsafe { draw_3d_markers(c, sp) }) });
// DrawBlips
effect!(G_35a440, |c, a| { framed(c, 0x20, |sp| unsafe { draw_blips(c, sp) }) });
// DrawLegend(int x, int y, sLegend)
effect!(G_359b94, |c, a| {
    let mut drawn = 0;
    framed(c, 0x30, |sp| unsafe { drawn = draw_legend(c, a.w(0) as i32, a.w(1) as i32, a.x[2], sp) });
    (*c).set_w(0, drawn);
});
// ClipRadarPoly(out, corners)
effect!(G_35c1a0, |c, a| {
    let mut n = 0;
    framed(c, 0x80, |spare| unsafe { n = clip(a.x[0], a.x[1], spare) });
    (*c).set_w(0, n);
});
// DrawRadarSection(column, row)
effect!(G_35c530, |c, a| {
    framed(c, 0x190, |sp| unsafe { draw_section(c, a.w(0) as i32, a.w(1) as i32, sp) });
});
