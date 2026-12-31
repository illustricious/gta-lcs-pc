//! CHud radar layout getters and CRadar coordinate helpers.
//!
//! The radar is placed by four CHud getters that read the radar widget of the HUD layout object:
//!   layout = *(*GOT 0x7f9210); widget = *(layout + 0xe0)
//!   widget + 0x8/0xc/0x10/0x14 = x, y, w, h (layout units); layout + 0x4bc/0x4c0/0x4c4 = scale x, y, size
//! CRadar::TransformRadarPointToScreenSpace and the radar drawing ask these getters, so the radar,
//! its blips and its mask follow whatever they return.
//!
//! New behaviour (off while verifying): `lcs_radar_layout` moves the radar widget to the bottom-left
//! corner and resizes it.

use crate::cpu::Cpu;
use crate::guest::{call, call_f, fcvtzu, fma, screen_size, sqrt};
use crate::mem::{r32, r64, r8, rf32, rf64, w32, w32f, w8, G};
use crate::verify::{self, Ret};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

const GOT_HUD_LAYOUT: u64 = G + 0x7f9210;
const GOT_TV_DEVICE: u64 = G + 0x7fe458;
const RADAR_WIDGET: u64 = 0xe0;
const SCALE_X: u64 = 0x4bc;
const SCALE_Y: u64 = 0x4c0;
const SCALE_SIZE: u64 = 0x4c4;
const WIDE: f32 = f32::from_bits(0x3fb6_db6e); // 1.4285715 = 1 / 0.7

static RADAR_BOTTOM: AtomicBool = AtomicBool::new(false);
static RADAR_MARGIN: AtomicU32 = AtomicU32::new(0); // HUD lines (screen height = 448)
static RADAR_SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0

/// Host settings: bottom-left radar, its distance from the bottom edge, and its size factor.
#[no_mangle]
pub extern "C" fn lcs_set_radar(bottom: i32, margin: f32, scale: f32) {
    RADAR_BOTTOM.store(bottom != 0, Ordering::Relaxed);
    RADAR_MARGIN.store(margin.to_bits(), Ordering::Relaxed);
    let s = if scale.is_finite() && scale > 0.25 && scale < 4.0 { scale } else { 1.0 };
    RADAR_SCALE.store(s.to_bits(), Ordering::Relaxed);
}

#[inline]
unsafe fn layout() -> u64 {
    let g = r64(GOT_HUD_LAYOUT);
    if g == 0 { 0 } else { r64(g) }
}
#[inline]
unsafe fn widget(l: u64) -> u64 {
    r64(l + RADAR_WIDGET)
}
#[inline]
unsafe fn tv_device() -> bool {
    r32(r64(GOT_TV_DEVICE)) == 1
}

const HELP_WIDGET: u64 = 0xf0; // layout widget of the help text box, same fields as the radar's
const HELP_LEFT: f32 = 8.0; // its distance from the left edge, in the 640 wide HUD space
const SIDE_GAP: f32 = 12.0; // extra distance of the radar from the left edge, same space

/// Radar placement, once per frame from the host. The radar widget itself is moved and resized, so
/// everything that reads it follows: the getters below, the blips and map, and the ring sprite the
/// layout draws straight from the widget. When the engine rebuilds its layout the original values
/// come back; they are recorded again and the placement is reapplied. Skipped while verifying.
#[no_mangle]
pub unsafe extern "C" fn lcs_radar_layout() {
    static mut WRITTEN: [f32; 3] = [f32::NAN; 3]; // y, w, h as last written
    static mut ORIGINAL: [f32; 3] = [0.0; 3];
    static mut APPLIED: [u32; 4] = [u32::MAX; 4]; // settings the written values were made for
    if verify::enabled() {
        return;
    }
    let l = layout();
    if l == 0 || widget(l) == 0 {
        return;
    }
    // the help text box sits at the left edge of the screen (the original leaves room for the touch controls)
    let (help, sx) = (r64(l + HELP_WIDGET), rf32(l + SCALE_X));
    if help != 0 && sx > 0.0 {
        w32f(help + 8, HELP_LEFT / sx);
    }
    let w = widget(l);
    let (sy, ss) = (rf32(l + SCALE_Y), rf32(l + SCALE_SIZE));
    if !(sy > 0.0) || !(ss > 0.0) {
        return;
    }
    let now = [rf32(w + 0xc), rf32(w + 0x10), rf32(w + 0x14)];
    let settings = [RADAR_BOTTOM.load(Ordering::Relaxed) as u32, RADAR_MARGIN.load(Ordering::Relaxed), RADAR_SCALE.load(Ordering::Relaxed), MODERN.load(Ordering::Relaxed) as u32];
    let ours = now[0].to_bits() == WRITTEN[0].to_bits() && now[1].to_bits() == WRITTEN[1].to_bits() && now[2].to_bits() == WRITTEN[2].to_bits();
    if ours && settings == APPLIED {
        return;
    }
    if !ours {
        ORIGINAL = now; // the engine (re)built its layout
    }
    let scale = f32::from_bits(settings[2]);
    let new_style = settings[3] != 0;
    let height = ORIGINAL[2] * scale;
    // the modern radar is a wide rectangle
    let width = if new_style { height * ASPECT } else { ORIGINAL[1] * scale };
    // HUD space is 448 lines tall: position = y * scaleY, size = h * scaleSize
    let y = if settings[0] != 0 || new_style {
        (448.0 - ORIGINAL[0] * sy - height * ss - f32::from_bits(settings[1])) / sy
    } else {
        ORIGINAL[0]
    };
    // the modern style keeps room for its bars at the left edge
    static mut X: [f32; 2] = [f32::NAN, 0.0]; // as last written, original
    let x_now = rf32(w + 8);
    if x_now.to_bits() != X[0].to_bits() {
        X[1] = x_now;
    }
    let sx = rf32(l + SCALE_X);
    X[0] = X[1] + if new_style { LEFT_GAP } else if sx > 0.0 { SIDE_GAP / sx } else { 0.0 };
    w32f(w + 8, X[0]);
    w32f(w + 0xc, y);
    w32f(w + 0x10, width);
    w32f(w + 0x14, height);
    WRITTEN = [y, width, height];
    APPLIED = settings;
}

/// float CHud::GetRadarPosX()
#[no_mangle]
pub unsafe extern "C" fn G_48411c(c: *mut Cpu) {
    verify::port(c, G_48411c_orig, Ret::S0, |c| {
        let l = layout();
        let x = rf32(widget(l) + 8) * rf32(l + SCALE_X);
        // TV devices: 19.2 more, added in double precision
        let x = if tv_device() { (x as f64 + f64::from_bits(0x4033_3333_3333_3333)) as f32 } else { x };
        c.set_s(0, x);
    })
}

/// float CHud::GetRadarPosY()
#[no_mangle]
pub unsafe extern "C" fn G_48416c(c: *mut Cpu) {
    verify::port(c, G_48416c_orig, Ret::S0, |c| {
        let l = layout();
        let w = widget(l);
        let y = if tv_device() {
            ((rf32(w + 8) * rf32(l + SCALE_X)) as f64 + rf64(G + 0x2330f8)) as f32
        } else {
            rf32(w + 0xc) * rf32(l + SCALE_Y)
        };
        c.set_s(0, y);
    })
}

/// float CHud::GetRadarSizeX(): widened by 1/0.7 and corrected for the screen aspect ratio.
#[no_mangle]
pub unsafe extern "C" fn G_4841c8(c: *mut Cpu) {
    verify::port(c, G_4841c8_orig, Ret::S0, |c| {
        let l = layout();
        let s = rf32(widget(l) + 0x10) * rf32(l + SCALE_SIZE) * WIDE;
        let (sw, sh) = screen_size(c);
        c.set_s(0, s / (sw as f32 / sh as f32));
    })
}

/// float CHud::GetRadarSizeY()
#[no_mangle]
pub unsafe extern "C" fn G_484224(c: *mut Cpu) {
    verify::port(c, G_484224_orig, Ret::S0, |c| {
        let l = layout();
        c.set_s(0, rf32(widget(l) + 0x14) * rf32(l + SCALE_SIZE));
    })
}

/// float CRadar::AdjustForWideScreen(float)
#[no_mangle]
pub unsafe extern "C" fn G_35a400(c: *mut Cpu) {
    verify::port(c, G_35a400_orig, Ret::S0, |c| {
        let v = c.s(0) * WIDE;
        let (sw, sh) = screen_size(c);
        c.set_s(0, v / (sw as f32 / sh as f32));
    })
}

/// void CRadar::TransformRealWorldPointToRadarSpace(CVector2D &out, CVector2D const &in)
/// Rotates and scales a world point around the radar origin (cached sin/cos, radar range).
#[no_mangle]
pub unsafe extern "C" fn G_358b34(c: *mut Cpu) {
    verify::port_mem(c, G_358b34_orig, Ret::None, 0, 8, |c| {
        let inv = 1.0 / rf32(r64(G + 0x7f9f50));
        let (px, py) = (rf32(c.x[1]), rf32(c.x[1] + 4));
        let dy = (py - rf32(G + 0x8577ac)) * inv;
        let dx = (px - rf32(G + 0x8577a8)) * inv;
        let (cs, sn) = (rf32(G + 0x857900), rf32(G + 0x857904));
        let out_x = fma(sn, dx, cs * dy);
        let out_y = fma(-cs, dx, sn * dy);
        w32f(c.x[0], out_x);
        w32f(c.x[0] + 4, out_y);
    })
}

#[inline]
unsafe fn frontend_map_flag() -> u8 {
    r8(r64(G + 0x7f92c0) + 0x11)
}

/// float CRadar::LimitRadarPoint(CVector2D &p): clamps the point to the radar circle (not on the
/// frontend map) and returns its original length.
#[no_mangle]
pub unsafe extern "C" fn G_358b98(c: *mut Cpu) {
    verify::port_mem(c, G_358b98_orig, Ret::S0, 0, 8, |c| {
        let p = c.x[0];
        let (x, y) = (rf32(p), rf32(p + 4));
        let len = sqrt(fma(x, x, y * y));
        if frontend_map_flag() == 0 && len > 1.0 {
            let k = 1.0 / len;
            w32f(p, x * k);
            w32f(p + 4, y * k);
        }
        c.set_s(0, len);
    })
}

/// int CRadar::CalculateBlipAlpha(float distance): fades blips between 1 and 10 radar units.
#[no_mangle]
pub unsafe extern "C" fn G_358bd8(c: *mut Cpu) {
    verify::port(c, G_358bd8_orig, Ret::W0, |c| {
        let d = c.s(0);
        let alpha = if !(d > 1.0) || frontend_map_flag() != 0 {
            0xff
        } else if d > 10.0 {
            0x80
        } else {
            let t = (d - 1.0) / 9.0;
            let a = fcvtzu(t * 128.0).min(0xff); // fcvtzu #7: fixed point with 7 fraction bits
            let b = fcvtzu((1.0 - t) * 255.0).min(0xff);
            let sum = (a + b) & 0xff;
            let bright = r8(r64(G + 0x7f9f58)) as f32 / 255.0;
            fcvtzu(bright * sum as f32).min(0xff)
        };
        c.set_w(0, alpha);
    })
}

extern "C" {
    fn G_48411c_orig(c: *mut Cpu);
    fn G_48416c_orig(c: *mut Cpu);
    fn G_4841c8_orig(c: *mut Cpu);
    fn G_484224_orig(c: *mut Cpu);
    fn G_35a400_orig(c: *mut Cpu);
    fn G_358b34_orig(c: *mut Cpu);
    fn G_358b98_orig(c: *mut Cpu);
    fn G_358bd8_orig(c: *mut Cpu);
}

// ---- showing and hiding HUD parts ------------------------------------------------------------------

static HIDDEN: AtomicU32 = AtomicU32::new(0); // bit 0 whole HUD, 1 clock, 2 money, 3 health, 4 armour

/// Host setting (lcs.ini `hud*`, SETTINGS > HUD).
#[no_mangle]
pub extern "C" fn lcs_set_hud(hidden: i32) {
    HIDDEN.store(hidden as u32, Ordering::Relaxed);
}

/// The recompiled draw function, skipped when its part is hidden (never while verifying).
macro_rules! hud_part {
    ($name:ident, $orig:ident, $bit:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            // health (3) and armour (4) are the bars beside the radar in the modern style
            let replaced = $bit >= 3 && modern();
            if verify::enabled() || (HIDDEN.load(Ordering::Relaxed) & (1 << $bit) == 0 && !replaced) {
                $orig(c);
            }
        }
    };
}
extern "C" {
    fn G_483a98_orig(c: *mut Cpu);
    fn G_4a3c40_orig(c: *mut Cpu);
    fn G_4a4408_orig(c: *mut Cpu);
    fn G_47db64_orig(c: *mut Cpu);
    fn G_483db0_orig(c: *mut Cpu);
    fn G_482950_orig(c: *mut Cpu);
    fn G_482b48_orig(c: *mut Cpu);
    fn G_483364_orig(c: *mut Cpu);
}
/// void CHud::Draw(): the modern style decides first whether the weapon and the money are on screen.
#[no_mangle]
pub unsafe extern "C" fn G_47db64(c: *mut Cpu) {
    if verify::enabled() || HIDDEN.load(Ordering::Relaxed) & 1 == 0 {
        if modern() {
            contextual();
        }
        G_47db64_orig(c);
    }
}

/// void CHud::DrawCash(): when modern only for a while after the money or the weapon changed.
#[no_mangle]
pub unsafe extern "C" fn G_482950(c: *mut Cpu) {
    let shown = HIDDEN.load(Ordering::Relaxed) & 4 == 0 && (!modern() || CASH_SHOWN.load(Ordering::Relaxed));
    if verify::enabled() || shown {
        G_482950_orig(c);
    }
}

// Like the newest games of the series: the weapon (picture and ammunition) comes up when it is switched or fired, the
// money when it changes or the weapon is switched; both go away again a few seconds later.
const SHOW_MS: u32 = 4000;
const FADE_MS: u32 = 600;
const GOT_TIME: u64 = G + 0x7fa1d0; // CTimer::m_snTimeInMillisecondsPauseMode
const GOT_WEAPON_STATE: u64 = G + 0x7fbe98; // CHud::m_WeaponState: 0 hidden, 1 shown, 3 fading out
const GOT_LAST_WEAPON: u64 = G + 0x7fbea0; // CHud::m_LastWeapon
const GOT_WEAPON_TIMER: u64 = G + 0x7fbea8;
const GOT_WEAPON_FADE: u64 = G + 0x7fbeb0; // alpha of the fading weapon, 0..1000

static CASH_SHOWN: AtomicBool = AtomicBool::new(true);

unsafe fn contextual() {
    static mut SEEN: [u32; 3] = [u32::MAX; 3]; // weapon, its ammunition, money
    static mut WEAPON_AT: u32 = 0;
    static mut CASH_AT: u32 = 0;
    let info = r64(GOT_PLAYERS) + r8(r64(GOT_PLAYER_INDEX)) as u64 * 0x1a0;
    let ped = r64(info);
    if ped == 0 {
        return;
    }
    let slot = ped + 0x6a8 + 0x1c * r8(ped + 0x7cc) as i8 as i64 as u64;
    let (weapon, ammo, money) = (r32(slot), r32(slot + 8), r32(info + 0xe4));
    let now = r32(r64(GOT_TIME));
    if weapon != SEEN[0] {
        (WEAPON_AT, CASH_AT) = (now, now);
    }
    if ammo != SEEN[1] {
        WEAPON_AT = now;
    }
    if money != SEEN[2] {
        CASH_AT = now;
    }
    SEEN = [weapon, ammo, money];
    CASH_SHOWN.store(now.wrapping_sub(CASH_AT) < SHOW_MS, Ordering::Relaxed);
    let age = now.wrapping_sub(WEAPON_AT);
    let (state, fade): (u32, u32) = if age < SHOW_MS {
        (1, 1000)
    } else if age < SHOW_MS + FADE_MS {
        (3, (SHOW_MS + FADE_MS - age) * 1000 / FADE_MS)
    } else {
        (0, 0)
    };
    // CHud::Draw's own fade, held where it should be
    w32(r64(GOT_LAST_WEAPON), weapon);
    w32(r64(GOT_WEAPON_STATE), state);
    w32(r64(GOT_WEAPON_TIMER), 0);
    w32(r64(GOT_WEAPON_FADE), fade);
}
hud_part!(G_482b48, G_482b48_orig, 3); // CHud::DrawHealthBar
hud_part!(G_483364, G_483364_orig, 4); // CHud::DrawArmourBar

// ---- modern HUD style ------------------------------------------------------------------------------
//
// SETTINGS > HUD > STYLE = MODERN (lcs.ini hud_style=modern): the radar is a wide rounded rectangle in the
// bottom-left corner with the map tilted towards the horizon; health (red) and armour are bars in the top-left corner,
// the clock sits above the radar's top-right corner; the weapon (without its frame) and the money are on the right and
// only there for a while after they change.

const LEFT_GAP: f32 = 8.0; // layout units added to the radar x
const ASPECT: f32 = 1.75; // width / height of the radar
const RING_CALL: u64 = G + 0x481330; // return address of the radar ring sprite in CHud::Draw
const WEAPON_CALLS: [u64; 2] = [G + 0x47edcc, G + 0x47ee10]; // of the two weapon picture draws
const CLOCK_CALL: u64 = G + 0x483ff8; // of DrawTimeAndCashNumbers in CHud::DrawTime
const CASH_CALL: u64 = G + 0x482a74; // and in CHud::DrawCash
const GOT_PLAYER_INDEX: u64 = G + 0x7f9118;
const GOT_PLAYERS: u64 = G + 0x7f9120;
const GOT_MENU: u64 = G + 0x7f92c0;
const GOT_RADAR_RANGE: u64 = G + 0x7f9f50;
const GOT_VERTICES: u64 = G + 0x7fa1e8; // CSprite2d::maVertices
const GOT_WIDESCREEN: u64 = G + 0x7f9698;
const GET_RADAR_POS_X: u64 = 0x48411c;
const GET_RADAR_POS_Y: u64 = 0x48416c;
const GET_RADAR_SIZE_X: u64 = 0x4841c8;
const GET_RADAR_SIZE_Y: u64 = 0x484224;
const SUMMARY_SCALE_X: u64 = 0x54d4b0;
const SUMMARY_SCALE_Y: u64 = 0x54d4c8;
const SPRITE_DRAW_UV: u64 = 0x4a3fa4; // CSprite2d::Draw(rect, colour, 4 texture corners)
const DRAW_2D_POLYGON: u64 = 0x4a4c18; // CSprite2d::Draw2DPolygon(4 points, colour)
const SET_MASK_VERTICES: u64 = 0x4a5004; // CSprite2d::SetMaskVertices(count, points)
const SPRITE_SHADER: u64 = 0x4a27e0; // CSprite2d::SetSprite2DShader
const DRAW_PRIMITIVE: u64 = 0x516a40; // Draw2DPrimitive(type, vertices, count)
const RENDER_STATE: u64 = 0x515b50; // RslRenderStateSet(state, value)
// part of the weapon picture inside its baked frame (left, right, top, bottom as texture coordinates)
const ICON: [f32; 4] = [0.05, 0.935, 0.095, 0.665];

// the tilted map: a radar point (x, y) in -1..1 is shown at (ZOOM x / w, ZOOM ASPECT FLAT y / w + DOWN)
const TILT: f32 = 0.65; // w = 1 + TILT y: further away is smaller
const ZOOM: f32 = 2.6; // so the far edge of the map still reaches the top of the radar
const FLAT: f32 = 0.55; // foreshortening
const DOWN: f32 = -0.52; // the player stands below the middle
const RANGE: f32 = 2.6; // the radar range grows by this, so the zoom does not hide the surroundings
// CRadar::DrawCoordBlip, DrawEntityBlip and DrawBlips, which hold blips to a circle before placing them
const BLIP_CALLERS: [(u64, u64); 3] = [(0x358514, 0x358a68), (0x3595e4, 0x359b94), (0x35a440, 0x35abb8)];

static MODERN: AtomicBool = AtomicBool::new(false);

/// Host setting (lcs.ini `hud_style`).
#[no_mangle]
pub extern "C" fn lcs_set_hud_style(modern: i32) {
    MODERN.store(modern != 0, Ordering::Relaxed);
}

#[inline]
fn modern() -> bool {
    MODERN.load(Ordering::Relaxed) && !verify::enabled()
}

/// The big map of the menu uses the same radar functions; it keeps its own look.
unsafe fn on_menu_map() -> bool {
    let menu = r64(GOT_MENU);
    r8(menu + 0x11) != 0 || r8(menu + 0x14) != 0
}

/// The radar rectangle in HUD coordinates (y down) and the screen aspect ratio.
pub(crate) struct Radar {
    pub(crate) cx: f32,
    pub(crate) cy: f32,
    pub(crate) hx: f32,
    pub(crate) hy: f32,
    aspect: f32,
}

impl Radar {
    /// The whole screen in place of the radar, for drawing on the menu's map.
    pub(crate) unsafe fn full_screen(c: *mut Cpu) -> Radar {
        let (sw, sh) = screen_size(c);
        let (hx, hy) = (sw as f32 * 0.5, sh as f32 * 0.5);
        Radar { cx: hx, cy: hy, hx, hy, aspect: sw as f32 / sh as f32 }
    }
    pub(crate) unsafe fn get(c: *mut Cpu) -> Radar {
        let x = call(c, GET_RADAR_POS_X, &[]).1;
        let y = call(c, GET_RADAR_POS_Y, &[]).1;
        let hx = call(c, GET_RADAR_SIZE_X, &[]).1 * 0.5;
        let hy = call(c, GET_RADAR_SIZE_Y, &[]).1 * 0.5;
        let (sw, sh) = screen_size(c);
        Radar { cx: x + hx, cy: y + hy, hx, hy, aspect: sw as f32 / sh as f32 }
    }
    /// A horizontal length that looks as long as `v` does vertically.
    pub(crate) fn across(&self, v: f32) -> f32 {
        v * WIDE / self.aspect
    }
    /// Width / height on screen.
    fn shape(&self) -> f32 {
        self.hx / self.across(self.hy)
    }
    pub(crate) fn tilt(&self, x: f32, y: f32) -> (f32, f32) {
        let y = y.max(-1.2); // behind the camera
        let w = 1.0 + TILT * y;
        (ZOOM * x / w, ZOOM * self.shape() * FLAT * y / w + DOWN)
    }
}

/// A blip held to the edge of the circle, or outside the rectangle, goes onto the rectangle's edge.
pub(crate) fn to_edge(qx: f32, qy: f32, held: bool) -> (f32, f32) {
    let (dx, dy) = (qx, qy - DOWN);
    let mut t = if held { 100.0f32 } else { 1.0 };
    if dx != 0.0 {
        t = t.min(0.955 / dx.abs());
    }
    if dy != 0.0 {
        t = t.min(if dy > 0.0 { 0.92 - DOWN } else { 0.92 + DOWN } / dy.abs());
    }
    (dx * t, DOWN + dy * t)
}

/// void CRadar::TransformRadarPointToScreenSpace(CVector2D &out, CVector2D const &in, bool): map tiles and blips
/// pass through here, which is where the modern radar tilts them.
#[no_mangle]
pub unsafe extern "C" fn G_358c84(c: *mut Cpu) {
    if !modern() || on_menu_map() {
        G_358c84_orig(c);
        return;
    }
    let (out, at) = ((*c).x[0], (*c).x[1]);
    let (x, y) = (rf32(at), rf32(at + 4));
    let radar = Radar::get(c);
    let (mut qx, mut qy) = radar.tilt(x, y);
    let from = (*c).x[30] - G;
    if BLIP_CALLERS.iter().any(|&(start, end)| from >= start && from < end) {
        let len2 = x * x + y * y;
        if len2 > 0.0001 {
            (qx, qy) = to_edge(qx, qy, len2 > 0.998);
        }
    }
    w32f(out, radar.cx + qx * radar.hx);
    w32f(out + 4, radar.cy - qy * radar.hy);
}

const SECTION_CALL: u64 = G + 0x35c8a4; // return address of SetVertices in CRadar::DrawRadarSection
const CELLS: u32 = 4; // each side of a triangle of a map section is cut into this many

/// A map section is one textured polygon, and tilting only its corners bends the picture inside it. Draw it as small
/// pieces, each corner tilted on its own, and leave the caller a polygon of no area.
pub(crate) unsafe fn tilted_section(c: &mut Cpu) -> bool {
    let n = c.w(0) as i32;
    if !modern() || c.x[30] != SECTION_CALL || !(3..=8).contains(&n) || on_menu_map() {
        return false;
    }
    let (uvs, colour) = (c.x[2], r32(c.x[3]));
    // the clipped polygon in radar coordinates, on the caller's stack
    let points = c.x[31] + 0x40;
    let corner = |i: u64| [rf32(points + 8 * i), rf32(points + 8 * i + 4), rf32(uvs + 8 * i), rf32(uvs + 8 * i + 4)];
    let mut corners = [[0.0f32; 4]; 8];
    for i in 0..n as usize {
        corners[i] = corner(i as u64);
    }
    let r = Radar::get(c);
    let z = crate::sprite::textured_depth();
    call(c, SPRITE_SHADER, &[]);
    for i in 1..n as usize - 1 {
        let (a, b, d) = (corners[0], corners[i], corners[i + 1]);
        let at = |u: u32, v: u32| {
            let (u, v) = (u as f32 / CELLS as f32, v as f32 / CELLS as f32);
            let mix: [f32; 4] = core::array::from_fn(|k| a[k] + (b[k] - a[k]) * u + (d[k] - a[k]) * v);
            let (qx, qy) = r.tilt(mix[0], mix[1]);
            ([r.cx + qx * r.hx, r.cy - qy * r.hy], [mix[2], mix[3]])
        };
        for u in 0..CELLS {
            for v in 0..CELLS - u {
                // a square cell, or the half of one along the far edge of the triangle
                let whole = u + v + 1 < CELLS;
                let cell = [at(u, v), at(u + 1, v), if whole { at(u + 1, v + 1) } else { at(u, v + 1) }, at(u, v + 1)];
                let count = if whole { 4 } else { 3 };
                for (k, (p, t)) in cell.into_iter().take(count).enumerate() {
                    crate::sprite::textured(k as u64, p, t, colour, z);
                }
                call(c, DRAW_PRIMITIVE, &[6, r64(GOT_VERTICES), count as u64]);
            }
        }
    }
    for i in 0..n as u64 {
        crate::sprite::textured(i, [r.cx, r.cy], [0.0, 0.0], colour, z);
    }
    true
}

/// void CRadar::DrawRadarMap(): the modern radar shows a little more of the world.
#[no_mangle]
pub unsafe extern "C" fn G_35810c(c: *mut Cpu) {
    if modern() && !on_menu_map() {
        let range = r64(GOT_RADAR_RANGE); // set again by CRadar::DrawMap every frame
        w32f(range, rf32(range) * RANGE);
    }
    G_35810c_orig(c);
}

/// Cosine and sine at the quarter circle from (1, 0) to (0, 1), in `n` steps.
fn quarter(i: u32, n: u32) -> (f32, f32) {
    let (s, co) = half_turn(0.5 * i as f32 / n as f32);
    (co, s)
}

const CORNER: f32 = 0.2; // corner radius, in half radar heights

/// void CRadar::DrawRadarMask(): hides what the map draws outside the rounded rectangle.
#[no_mangle]
pub unsafe extern "C" fn G_35c90c(c: *mut Cpu) {
    if !modern() || on_menu_map() {
        G_35c90c_orig(c);
        return;
    }
    for (state, value) in [(1u64, 0u64), (8, 5), (9, 6), (0xb, 0), (7, 2), (5, 1), (4, 1), (6, 1), (10, 1)] {
        call(c, RENDER_STATE, &[state, value]);
    }
    // without it the mask only works when a sprite (the weapon picture) was drawn just before
    call(c, SPRITE_SHADER, &[]);
    let r = Radar::get(c);
    let fan = |c: *mut Cpu, points: &[f32; 16]| {
        call(c, SET_MASK_VERTICES, &[8, points.as_ptr() as u64]);
        call(c, DRAW_PRIMITIVE, &[6, r64(GOT_VERTICES), 8]);
    };
    let (ry, rx) = (r.hy * CORNER, r.across(r.hy * CORNER));
    // the four corners: the corner itself, then the arc from one edge to the other
    for (sx, sy) in [(1.0f32, 1.0f32), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        let mut p = [0.0f32; 16];
        p[0] = r.cx + sx * r.hx;
        p[1] = r.cy + sy * r.hy;
        for i in 0..7 {
            let (co, s) = quarter(i, 6);
            p[2 + 2 * i as usize] = r.cx + sx * (r.hx - rx + rx * co);
            p[3 + 2 * i as usize] = r.cy + sy * (r.hy - ry + ry * s);
        }
        fan(c, &p);
    }
    // the tilted map reaches past the sides and below: cover that too (in half sizes of the radar)
    for [x0, y0, x1, y1] in [[-9.0f32, -1.4, -1.0, 10.0], [1.0, -1.4, 9.0, 10.0], [-1.0, 1.0, 1.0, 10.0], [-1.0, -1.4, 1.0, -1.0]] {
        let at = |x: f32, y: f32| (r.cx + x * r.hx, r.cy + y * r.hy);
        let corners = [at(x0, y0), at(x1, y0), at(x1, y1), at(x0, y1)];
        let mut p = [0.0f32; 16];
        for i in 0..8 {
            let (x, y) = corners[i.min(3)];
            p[2 * i] = x;
            p[2 * i + 1] = y;
        }
        fan(c, &p);
    }
}

/// Health and armour of the player in focus as 0..1.
unsafe fn player_shares() -> Option<(f32, f32)> {
    let index = r8(r64(GOT_PLAYER_INDEX)) as u64;
    let info = r64(GOT_PLAYERS) + index * 0x1a0;
    let ped = r64(info);
    if ped == 0 {
        return None;
    }
    let share = |value: f32, max: u8| if max == 0 { 0.0 } else { (value / max as f32).clamp(0.0, 1.0) };
    Some((share(rf32(ped + 0x5a0), r8(info + 0x18f)), share(rf32(ped + 0x5a4), r8(info + 0x190))))
}

/// sin and cos of `turn` half turns (0..=1), close enough for drawing (no_std has no libm here).
fn half_turn(turn: f32) -> (f32, f32) {
    // Bhaskara's approximation of sin(pi x) on 0..=1, error below 0.002
    let sine = |x: f32| {
        let p = x * (1.0 - x);
        16.0 * p / (5.0 - 4.0 * p)
    };
    let cos = if turn <= 0.5 { sine(0.5 - turn) } else { -sine(turn - 0.5) };
    (sine(turn), cos)
}

pub(crate) unsafe fn polygon(c: *mut Cpu, p: [[f32; 2]; 4], colour: [u8; 4]) {
    let [p1, p2, p3, p4] = p; // two pairs, as a strip
    call_f(c, DRAW_2D_POLYGON, &[colour.as_ptr() as u64], &[p1[0], p1[1], p2[0], p2[1], p3[0], p3[1], p4[0], p4[1]]);
}

/// A filled rounded rectangle (left, top, right, bottom; y down).
pub(crate) unsafe fn round_fill(c: *mut Cpu, [x0, y0, x1, y1]: [f32; 4], rx: f32, ry: f32, colour: [u8; 4]) {
    let (rx, ry) = (rx.min((x1 - x0) * 0.5), ry.min((y1 - y0) * 0.5));
    if !(x1 > x0 && y1 > y0) {
        return;
    }
    polygon(c, [[x1, y0 + ry], [x1, y1 - ry], [x0, y0 + ry], [x0, y1 - ry]], colour);
    for i in 0..5 {
        let ((ca, sa), (cb, sb)) = (quarter(i, 5), quarter(i + 1, 5));
        for (edge, up) in [(y0, 1.0f32), (y1, -1.0)] {
            let (ya, yb) = (edge + up * (ry - ry * sa), edge + up * (ry - ry * sb));
            let (ia, ib) = (rx - rx * ca, rx - rx * cb);
            polygon(c, [[x1 - ia, ya], [x1 - ib, yb], [x0 + ia, ya], [x0 + ib, yb]], colour);
        }
    }
}

/// The outline of a rounded rectangle, `tx` by `ty` thick, around the given one.
unsafe fn round_frame(c: *mut Cpu, r: &Radar, ry: f32, ty: f32, colour: [u8; 4]) {
    let (rx, tx) = (r.across(ry), r.across(ty));
    const N: u32 = 6;
    let mut last: Option<([f32; 2], [f32; 2])> = None;
    let mut first = ([0.0; 2], [0.0; 2]);
    for (k, (sx, sy)) in [(1.0f32, 1.0f32), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().enumerate() {
        for i in 0..=N {
            // go round: odd corners run the arc backwards
            let (co, s) = quarter(if k % 2 == 0 { i } else { N - i }, N);
            let (ox, oy) = (r.cx + sx * (r.hx - rx), r.cy + sy * (r.hy - ry));
            let here = ([ox + sx * rx * co, oy + sy * ry * s], [ox + sx * (rx + tx) * co, oy + sy * (ry + ty) * s]);
            match last {
                Some(before) => polygon(c, [here.0, here.1, before.0, before.1], colour),
                None => first = here,
            }
            last = Some(here);
        }
    }
    if let Some(before) = last {
        polygon(c, [first.0, first.1, before.0, before.1], colour);
    }
}

static CLOCK_NOW: AtomicBool = AtomicBool::new(false);

/// The frame of the radar, the health and armour bars and the clock, drawn where the ring sprite was: after the
/// map, below the blips.
unsafe fn draw_frame(c: *mut Cpu) {
    let r = Radar::get(c);
    crate::waypoint::draw(c, &r);
    round_frame(c, &r, r.hy * CORNER, r.hy * 0.045, [12, 12, 14, 235]);
    let hidden = HIDDEN.load(Ordering::Relaxed);
    let (health, armour) = player_shares().unwrap_or((0.0, 0.0));
    let (left, right) = (r.across(16.0), r.across(16.0) + 2.0 * r.hx);
    let mut top = 16.0;
    for (bit, share, height, full, empty) in [
        (8, health, r.hy * 0.24, [214u8, 36, 36, 255], [72u8, 18, 18, 215]),
        (16, armour, r.hy * 0.09, [84, 166, 232, 255], [30, 52, 74, 215]),
    ] {
        let bottom = top + height;
        if hidden & bit == 0 && (bit == 8 || share > 0.0) {
            let (ry, edge) = (height * 0.5, r.hy * 0.025);
            let ex = r.across(edge);
            round_fill(c, [left - ex, top - edge, right + ex, bottom + edge], r.across(ry + edge), ry + edge, [12, 12, 14, 220]);
            round_fill(c, [left, top, right, bottom], r.across(ry), ry, empty);
            if share > 0.0 {
                let end = left + share * (right - left);
                round_fill(c, [left, top, end, bottom], r.across(ry), ry, full);
            }
        }
        top = bottom + r.hy * 0.08;
    }
    if hidden & 2 == 0 {
        CLOCK_NOW.store(true, Ordering::Relaxed);
        call(c, 0x483db0, &[]); // CHud::DrawTime
        CLOCK_NOW.store(false, Ordering::Relaxed);
    }
    crate::waypoint::draw_goal(c, &r);
}

/// void CHud::DrawTime(): when modern it is drawn by the radar frame, on top of the map.
#[no_mangle]
pub unsafe extern "C" fn G_483db0(c: *mut Cpu) {
    let shown = HIDDEN.load(Ordering::Relaxed) & 2 == 0;
    if verify::enabled() || (shown && (!modern() || CLOCK_NOW.load(Ordering::Relaxed))) {
        G_483db0_orig(c);
    }
}

/// The sprite draw with four colours (0x4a4408): when modern, the frame and bars take the place of the radar ring
/// sprite of CHud::Draw.
#[no_mangle]
pub unsafe extern "C" fn G_4a4408(c: *mut Cpu) {
    if modern() && (*c).x[30] == RING_CALL {
        draw_frame(c);
        return;
    }
    G_4a4408_orig(c);
}

/// void CSprite2d::Draw(CRect const &, CRGBA const &): when modern, the weapon picture is cut to the inside of the
/// frame that is part of its texture.
#[no_mangle]
pub unsafe extern "C" fn G_4a3c40(c: *mut Cpu) {
    if !(modern() && WEAPON_CALLS.contains(&(*c).x[30])) {
        G_4a3c40_orig(c);
        return;
    }
    let (sprite, rect, colour) = ((*c).x[0], (*c).x[1], (*c).x[2]);
    let (left, bottom, right, top) = (rf32(rect), rf32(rect + 4), rf32(rect + 8), rf32(rect + 0xc));
    let [u0, u1, v0, v1] = ICON;
    let (w, h) = (right - left, bottom - top);
    // CRect in memory: left, bottom, right, top
    let cut = [left + u0 * w, top + v1 * h, left + u1 * w, top + v0 * h];
    call_f(c, SPRITE_DRAW_UV, &[sprite, cut.as_ptr() as u64, colour], &[u0, v0, u1, v0, u0, v1, u1, v1]);
}

/// "$00000120" -> "$120", in place.
unsafe fn trim_zeros(text: u64) {
    let mut from = 0;
    while from < 16 && !r8(text + from).is_ascii_digit() {
        from += 1;
    }
    let mut zeros = 0;
    while r8(text + from + zeros) == b'0' && r8(text + from + zeros + 1).is_ascii_digit() {
        zeros += 1;
    }
    if zeros == 0 {
        return;
    }
    let mut i = from;
    loop {
        let ch = r8(text + i + zeros);
        w8(text + i, ch);
        if ch == 0 {
            break;
        }
        i += 1;
    }
}

/// void CHud::DrawTimeAndCashNumbers(char *, float x, float y, short, bool right_aligned): when modern, the clock
/// goes just above the radar's top-right corner; the money keeps its place on the right and loses its leading zeros.
#[no_mangle]
pub unsafe extern "C" fn G_483a98(c: *mut Cpu) {
    let from = (*c).x[30];
    if modern() && from == CASH_CALL {
        trim_zeros((*c).x[0]);
    }
    if modern() && from == CLOCK_CALL {
        let r = Radar::get(c);
        let pad = r.hy * 0.1;
        let touch = r64(r64(G + 0x7f9210));
        let line = call(c, SUMMARY_SCALE_Y, &[touch]).1 * 13.0;
        // the width of the text, as the function spaces its digits
        let unit = if r8(r64(GOT_WIDESCREEN)) == 0 { 11.0 } else { 9.0 };
        let digit = call(c, SUMMARY_SCALE_X, &[touch]).1 * WIDE / r.aspect * unit + 1.0;
        let mut n = 0u64;
        while n < 16 && r8((*c).x[0] + n) != 0 {
            n += 1;
        }
        let long = n as f32 * digit;
        // above the radar, so it does not cover the north marker on the top edge
        let (right, top) = (r.cx + r.hx - r.across(pad), r.cy - r.hy - line - pad * 2.0);
        let (px, py) = (r.across(pad * 0.6), pad * 0.4);
        round_fill(c, [right - long - px, top - py, right + px, top + line + py], r.across(pad), pad, [12, 12, 14, 215]);
        (*c).set_s(0, right);
        (*c).set_s(1, top);
    }
    G_483a98_orig(c);
}

extern "C" {
    fn G_358c84_orig(c: *mut Cpu);
    fn G_35810c_orig(c: *mut Cpu);
    fn G_35c90c_orig(c: *mut Cpu);
}
