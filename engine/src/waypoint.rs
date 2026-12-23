//! A waypoint set by the player on the pause map, with the road route to it drawn on the modern radar.
//! New behaviour: nothing here has a counterpart in the game.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, sqrt};
use crate::hud::{polygon, round_fill, to_edge, Radar};
use crate::mem::{r64, r8, rf32, ri16, w32f, G};
use crate::pathfind::{coord, path_search, paths, push};

const PLAYER_CENTRE: u64 = 0x3546fc; // FindPlayerCentreOfWorld_NoSniperShift
const WORLD_TO_RADAR: u64 = 0x358b34; // CRadar::TransformRealWorldPointToRadarSpace
const RADAR_TO_SCREEN: u64 = 0x358c84; // CRadar::TransformRadarPointToScreenSpace
const NODES: usize = 160; // enough to leave the radar
const REFRESH: u32 = 30; // frames between route searches
const ARRIVED: f32 = 15.0; // metres
const PINK: [u8; 4] = [240, 82, 168, 255];
const EDGE: [u8; 4] = [20, 12, 18, 235];

extern "C" {
    fn lcs_waypoint_label(c: *mut Cpu, x: f32, y: f32, metres: f32);
    fn lcs_waypoint_placed(x: f32, y: f32);
}

struct State {
    set: bool,
    at: [f32; 2],
    route: [[f32; 2]; NODES],
    len: usize,
    road: f32, // metres along the road, 0 when unknown
    age: u32,
}

static mut STATE: State = State { set: false, at: [0.0; 2], route: [[0.0; 2]; NODES], len: 0, road: 0.0, age: 0 };

// a click on the pause map, waiting for the map to be drawn (x, y in the 640x448 space)
static mut CLICK: Option<(f32, f32)> = None;

/// Host: a click on the pause map.
#[no_mangle]
pub unsafe extern "C" fn lcs_waypoint_click(x: f32, y: f32) {
    CLICK = Some((x, y));
}

/// Where a world position lands on the menu's map, as it has just been drawn.
unsafe fn on_screen(c: *mut Cpu, buffer: u64, at: [f32; 2]) -> (f32, f32) {
    let p = to_radar(c, buffer, at);
    w32f(buffer, p[0]);
    w32f(buffer + 4, p[1]);
    call_f(c, RADAR_TO_SCREEN, &[buffer + 8, buffer, 0], &[]);
    (rf32(buffer + 8), rf32(buffer + 12))
}

/// Turns a click into a waypoint (a click on the waypoint removes it): the map transform is affine, so three
/// world points give it, and it is solved for the clicked position.
unsafe fn place(c: *mut Cpu, buffer: u64, (x, y): (f32, f32)) {
    let s = &mut *core::ptr::addr_of_mut!(STATE);
    if s.set {
        let (mx, my) = on_screen(c, buffer, s.at);
        if (mx - x) * (mx - x) + (my - y) * (my - y) < 15.0 * 15.0 {
            s.set = false;
            return;
        }
    }
    const SPAN: f32 = 500.0;
    let (ox, oy) = on_screen(c, buffer, [0.0, 0.0]);
    let (ax, ay) = on_screen(c, buffer, [SPAN, 0.0]);
    let (bx, by) = on_screen(c, buffer, [0.0, SPAN]);
    let (ax, ay, bx, by) = ((ax - ox) / SPAN, (ay - oy) / SPAN, (bx - ox) / SPAN, (by - oy) / SPAN);
    let det = ax * by - bx * ay;
    if det == 0.0 {
        return;
    }
    s.at = [((x - ox) * by - bx * (y - oy)) / det, (ax * (y - oy) - (x - ox) * ay) / det];
    s.set = true;
    s.len = 0;
    s.road = 0.0;
    s.age = REFRESH; // search on the next frame
    lcs_waypoint_placed(s.at[0], s.at[1]);
}

/// World position to radar space, with the cached rotation and range of the map being drawn.
unsafe fn to_radar(c: *mut Cpu, buffer: u64, at: [f32; 2]) -> [f32; 2] {
    w32f(buffer, at[0]);
    w32f(buffer + 4, at[1]);
    call(c, WORLD_TO_RADAR, &[buffer + 8, buffer]);
    [rf32(buffer + 8), rf32(buffer + 12)]
}

unsafe fn search(c: *mut Cpu, player: [f32; 3]) {
    let s = &mut *core::ptr::addr_of_mut!(STATE);
    let (scratch, old) = push(c, 64 + 8 * NODES as u64);
    let (from, to, count, distance, list) = (scratch, scratch + 16, scratch + 32, scratch + 36, scratch + 64);
    for (i, v) in player.into_iter().enumerate() {
        w32f(from + 4 * i as u64, v);
    }
    w32f(to, s.at[0]);
    w32f(to + 4, s.at[1]);
    w32f(to + 8, player[2]);
    path_search(paths(), 0, from, -1, to, list, count, NODES as i16, distance, 2000.0, -1);
    let n = (ri16(count).max(0) as usize).min(NODES);
    for i in 0..n {
        let node = r64(list + 8 * i as u64);
        s.route[i] = [coord(node, 4), coord(node, 6)];
    }
    s.len = n;
    let road = rf32(distance);
    s.road = if n > 0 && road < 100000.0 { road } else { 0.0 };
    (*c).x[31] = old;
}

/// Cuts a segment to the box |x| <= bx, lo <= y <= hi.
fn clip(a: [f32; 2], b: [f32; 2], bx: f32, lo: f32, hi: f32) -> Option<([f32; 2], [f32; 2])> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let (mut from, mut to) = (0.0f32, 1.0f32);
    for (p, q) in [(-dx, a[0] + bx), (dx, bx - a[0]), (-dy, a[1] - lo), (dy, hi - a[1])] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else if p < 0.0 {
            from = from.max(q / p);
        } else {
            to = to.min(q / p);
        }
    }
    (from < to).then(|| ([a[0] + from * dx, a[1] + from * dy], [a[0] + to * dx, a[1] + to * dy]))
}

/// A thick segment with rounded ends, in screen coordinates.
unsafe fn stroke(c: *mut Cpu, r: &Radar, a: [f32; 2], b: [f32; 2], half: f32, colour: [u8; 4]) {
    let unit = r.across(1.0); // screen x per y of equal length
    let (dx, dy) = ((b[0] - a[0]) / unit, b[1] - a[1]);
    let len = sqrt(dx * dx + dy * dy);
    if len < 0.01 {
        return;
    }
    let (nx, ny) = (-dy / len * half * unit, dx / len * half);
    polygon(c, [[b[0] + nx, b[1] + ny], [b[0] - nx, b[1] - ny], [a[0] + nx, a[1] + ny], [a[0] - nx, a[1] - ny]], colour);
    for p in [a, b] {
        round_fill(c, [p[0] - half * unit, p[1] - half, p[0] + half * unit, p[1] + half], half * unit, half, colour);
    }
}

/// The destination marker and the distance, over the frame and the clock.
pub(crate) unsafe fn draw_goal(c: *mut Cpu, r: &Radar) {
    let s = &*core::ptr::addr_of!(STATE);
    if !s.set {
        return;
    }
    let (buffer, old) = push(c, 32);
    let goal = to_radar(c, buffer, s.at);
    let (qx, qy) = r.tilt(goal[0], goal[1]);
    let (qx, qy) = to_edge(qx, qy, false);
    let (x, y) = (r.cx + qx * r.hx, r.cy - qy * r.hy);
    dot(c, r, x, y, r.hy * 0.11);
    (*c).x[31] = old;
    let centre = call(c, PLAYER_CENTRE, &[]).0;
    let (dx, dy) = (s.at[0] - rf32(centre), s.at[1] - rf32(centre + 4));
    let metres = if s.road > 0.0 { s.road } else { sqrt(dx * dx + dy * dy) };
    lcs_waypoint_label(c, r.cx - r.hx + r.across(r.hy * 0.12), r.cy - r.hy + r.hy * 0.1, metres);
}

/// The route on the radar; called after the map, before the frame and the blips.
pub(crate) unsafe fn draw(c: *mut Cpu, r: &Radar) {
    let s = &mut *core::ptr::addr_of_mut!(STATE);
    if !s.set {
        return;
    }
    let centre = call(c, PLAYER_CENTRE, &[]).0;
    let player = [rf32(centre), rf32(centre + 4), rf32(centre + 8)];
    let (dx, dy) = (s.at[0] - player[0], s.at[1] - player[1]);
    let straight = sqrt(dx * dx + dy * dy);
    if straight < ARRIVED {
        s.set = false;
        return;
    }
    s.age += 1;
    if s.age > REFRESH {
        s.age = 0;
        search(c, player);
    }
    let (buffer, old) = push(c, 32);
    // from the player along the nodes ahead (the first node may lie behind), to the destination if all of them fit
    let whole = s.len < NODES;
    let points = s.len + whole as usize;
    let screen = |p: [f32; 2]| {
        let (qx, qy) = r.tilt(p[0], p[1]);
        [qx, qy]
    };
    let mut last = [0.0f32; 2];
    for i in 1..points {
        let world = if i < s.len { s.route[i] } else { s.at };
        let here = to_radar(c, buffer, world);
        if let Some((a, b)) = clip(last, here, 1.0, -1.0, 1.0) {
            if let Some((a, b)) = clip(screen(a), screen(b), 0.97, -0.95, 0.95) {
                let at = |q: [f32; 2]| [r.cx + q[0] * r.hx, r.cy - q[1] * r.hy];
                stroke(c, r, at(a), at(b), r.hy * 0.045, PINK);
            }
        }
        last = here;
        if i > 1 && here[0] * here[0] + here[1] * here[1] > 9.0 {
            break; // far outside the radar
        }
    }
    (*c).x[31] = old;
}

unsafe fn dot(c: *mut Cpu, r: &Radar, x: f32, y: f32, size: f32) {
    for (size, colour) in [(size, EDGE), (size * 0.72, PINK)] {
        let w = r.across(size);
        round_fill(c, [x - w, y - size, x + w, y + size], w, size, colour);
    }
}

/// Host: the waypoint on the pause menu's map, drawn after it.
#[no_mangle]
pub unsafe extern "C" fn lcs_waypoint_on_map(c: *mut Cpu) {
    let click = core::ptr::replace(core::ptr::addr_of_mut!(CLICK), None);
    let menu = r64(G + 0x7f92c0);
    if r8(menu + 0x11) | r8(menu + 0x14) == 0 {
        return;
    }
    let (buffer, old) = push(c, 32);
    if let Some(click) = click {
        place(c, buffer, click);
    }
    let s = &*core::ptr::addr_of!(STATE);
    let at = s.set.then(|| on_screen(c, buffer, s.at));
    (*c).x[31] = old;
    let Some((x, y)) = at else { return };
    let r = Radar::full_screen(c);
    dot(c, &r, x, y, r.hy * 0.03);
}
