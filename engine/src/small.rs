//! Small pure functions: CStats time conversions, CClock minute distances, CRange2D::IsInRange, the door
//! IsFullyOpen variants and CCollision::TestSphereSphere. Each is checked against the recompiled original with
//! LCS_RS_VERIFY=1 (random inputs in game/porttest.c).

use crate::cpu::Cpu;
use crate::guest::fma;
use crate::mem::*;
use crate::verify::{self, Ret};

/// A function that only reads memory and returns a value in w0.
macro_rules! query {
    ($name:ident, $orig:ident, |$c:ident| $body:expr) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            verify::port(c, $orig, Ret::W0, |$c| unsafe {
                let value: u32 = $body;
                $c.set_w(0, value);
            });
        }
    };
}

// CStats::ConvertToMins(int): whole minutes in a number of seconds, rounded up past the first minute (0 below 60).
fn to_mins(secs: i32) -> u32 {
    if secs < 60 {
        return 0;
    }
    let low = secs.min(119); // the original keeps the first 119 seconds out of the subtraction
    ((secs.wrapping_sub(low) as u32).wrapping_add(59) / 60).wrapping_add(1)
}

// CStats::ConvertToSecs(int): seconds left over after the minutes, as the original computes it.
fn to_secs(secs: i32) -> u32 {
    let low = secs.min(59);
    let t = (secs.wrapping_sub(low) as u32).wrapping_add(59);
    let v = (t % 60).wrapping_sub(t).wrapping_add(secs as u32) as i32;
    (if v < 0 { v.wrapping_neg() } else { v }) as u32
}

query!(G_368d28, G_368d28_orig, |c| to_mins(c.w(0) as i32));
query!(G_368d64, G_368d64_orig, |c| to_secs(c.w(0) as i32));

// CClock: GOT 0x770 points at the hour byte, GOT 0x788 at the minute byte.
const GOT_CLOCK_HOURS: u64 = 0x7f9770;
const GOT_CLOCK_MINUTES: u64 = 0x7f9788;
const MINUTES_PER_DAY: u32 = 0x5a0;

unsafe fn clock_now() -> u32 {
    let h = r8(r64(G + GOT_CLOCK_HOURS)) as u32;
    let m = r8(r64(G + GOT_CLOCK_MINUTES)) as u32;
    h.wrapping_mul(60).wrapping_add(m)
}

fn minute_of_day(hours: u32, minutes: u32) -> u32 {
    (hours & 0xff).wrapping_mul(60).wrapping_add(minutes & 0xff)
}

// GetGameClockMinutesUntil(hours, minutes) and GetGameClockMinutesFrom(hours, minutes)
query!(G_32e9ac, G_32e9ac_orig, |c| {
    let (now, at) = (clock_now(), minute_of_day(c.w(0), c.w(1)));
    (if at < now { at.wrapping_add(MINUTES_PER_DAY) } else { at }).wrapping_sub(now)
});
query!(G_32e9ec, G_32e9ec_orig, |c| {
    let (now, at) = (clock_now(), minute_of_day(c.w(0), c.w(1)));
    (if at > now { now.wrapping_add(MINUTES_PER_DAY) } else { now }).wrapping_sub(at)
});

// CRange2D::IsInRange(CVector2D): the range is min x, min y, max x, max y; the point is in s0, s1.
query!(G_35d8c4, G_35d8c4_orig, |c| {
    let r = c.x[0];
    let (x, y) = (c.s(0), c.s(1));
    (x > rf32(r) && x < rf32(r + 8) && y > rf32(r + 4) && y < rf32(r + 0xc)) as u32
});

// CDoor / CTrainDoor / CFerryDoor::IsFullyOpen: the larger of two fields, less 0.5, is within the last one.
unsafe fn door_fully_open(d: u64) -> u32 {
    let (a, b) = (rf32(d), rf32(d + 4));
    let m = if b.abs() > a.abs() { b } else { a };
    ((m.abs() as f64 + -0.5) <= rf32(d + 0xc).abs() as f64) as u32
}
query!(G_4eb270, G_4eb270_orig, |c| door_fully_open(c.x[0]));
query!(G_4eb310, G_4eb310_orig, |c| door_fully_open(c.x[0]));
query!(G_4eb40c, G_4eb40c_orig, |c| door_fully_open(c.x[0]));

// CCollision::TestSphereSphere(const CColSphere &a, const CColSphere &b): centre (x, y, z) then radius.
query!(G_3aaf88, G_3aaf88_orig, |c| {
    let (a, b) = (c.x[0], c.x[1]);
    let dy = rf32(a + 4) - rf32(b + 4);
    let dx = rf32(a) - rf32(b);
    let dz = rf32(a + 8) - rf32(b + 8);
    let r = rf32(a + 0xc) + rf32(b + 0xc);
    (fma(dz, dz, fma(dx, dx, dy * dy)) < r * r) as u32
});
