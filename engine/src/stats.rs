//! Small CStats functions (libGame.so 2.4.379): records, counters, favourite radio station, criminal rating. Checked
//! against the recompiled originals with LCS_RS_VERIFY=1 (random inputs in game/porttest.c). All statistics are reached
//! through pointer slots in libGame's GOT.

use crate::cpu::Cpu;
use crate::guest::{fma, fmin};
use crate::mem::*;
use crate::verify::{self, Ret};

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
macro_rules! scalar {
    ($name:ident, $orig:ident, |$c:ident| $body:expr) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            verify::port(c, $orig, Ret::S0, |$c| unsafe {
                let value: f32 = $body;
                $c.set_s(0, value);
            });
        }
    };
}
macro_rules! change {
    ($name:ident, $orig:ident, $ret:expr, |$a:ident| [$($region:expr),*], |$c:ident| $body:block) => {
        extern "C" {
            fn $orig(c: *mut Cpu);
        }
        #[no_mangle]
        pub unsafe extern "C" fn $name(c: *mut Cpu) {
            let $a: Cpu = *c;
            let regions = [$($region),*];
            verify::port_regions(c, $orig, $ret, &regions, |$c| unsafe { $body });
        }
    };
}

/// The i32 a record function keeps at `slot`; `index` is the w0 of the indexed ones (else 0).
unsafe fn record(slot: u64, index: u32) -> u64 {
    got(slot).wrapping_add((index as i32 as i64 * 4) as u64)
}
/// Smallest value so far, 0 meaning none yet.
fn best_time(old: i32, new: i32) -> i32 {
    if old == 0 || new <= old { new } else { old }
}
fn longest(old: i32, new: i32) -> i32 {
    if old == 0 || new >= old { new } else { old }
}
fn highest(old: i32, new: i32) -> i32 {
    old.max(new)
}
fn lowest(old: i32, new: i32) -> i32 {
    old.min(new)
}
/// (category, value) records: w0 picks the entry, w1 is the new value.
macro_rules! indexed {
    ($name:ident, $orig:ident, $slot:expr, $keep:ident) => {
        change!($name, $orig, Ret::None, |a| [(record($slot, a.w(0)), 4)], |c| {
            let at = record($slot, c.w(0));
            w32(at, $keep(r32(at) as i32, c.w(1) as i32) as u32);
        });
    };
}
/// Single records: w0 is the new value.
macro_rules! single {
    ($name:ident, $orig:ident, $slot:expr, $keep:ident) => {
        change!($name, $orig, Ret::None, |_a| [(got($slot), 4)], |c| {
            let at = got($slot);
            w32(at, $keep(r32(at) as i32, c.w(0) as i32) as u32);
        });
    };
}
macro_rules! count {
    ($name:ident, $orig:ident, $slot:expr) => {
        change!($name, $orig, Ret::None, |_a| [(got($slot), 4)], |c| {
            let _ = c;
            let at = got($slot);
            w32(at, r32(at).wrapping_add(1));
        });
    };
}
/// Totals kept as floats.
macro_rules! total {
    ($name:ident, $orig:ident, $slot:expr) => {
        change!($name, $orig, Ret::None, |_a| [(got($slot), 4)], |c| {
            let at = got($slot);
            w32f(at, rf32(at) + c.w(0) as i32 as f32);
        });
    };
}

indexed!(G_364410, G_364410_orig, 0x7fa518, best_time); // RegisterFastestTime
indexed!(G_364438, G_364438_orig, 0x7fa520, highest); // RegisterHighestScore
indexed!(G_364458, G_364458_orig, 0x7fa528, lowest); // RegisterBestPosition
indexed!(G_364478, G_364478_orig, 0x7fa538, best_time); // RegisterBestBanditLapTime
indexed!(G_3644a0, G_3644a0_orig, 0x7fa540, lowest); // RegisterBestBanditPosition
indexed!(G_3644c0, G_3644c0_orig, 0x7fa548, lowest); // RegisterStreetRaceBestPosition
indexed!(G_3644e0, G_3644e0_orig, 0x7fa550, best_time); // RegisterStreetRaceFastestLap
indexed!(G_364508, G_364508_orig, 0x7fa558, best_time); // RegisterStreetRaceFastestTime
indexed!(G_364530, G_364530_orig, 0x7fa560, best_time); // RegisterDirtBikeFastestLap
indexed!(G_364558, G_364558_orig, 0x7fa568, best_time); // RegisterDirtBikeFastestTime
single!(G_364750, G_364750_orig, 0x7fa428, highest); // RegisterLevelVigilanteMission
single!(G_36476c, G_36476c_orig, 0x7fa438, highest); // RegisterLevelAmbulanceMission
single!(G_364788, G_364788_orig, 0x7fa440, highest); // RegisterLevelFireMission
single!(G_365464, G_365464_orig, 0x7fa5d8, highest); // LongestTimeInBloodRing
single!(G_365540, G_365540_orig, 0x7fa638, best_time); // RegisterFastestSmugglingTime
single!(G_36557c, G_36557c_orig, 0x7fa680, longest); // RegisterMostTimeLeftTrainRace
single!(G_3655a0, G_3655a0_orig, 0x7fa688, best_time); // RegisterBestTimeGoGoFaggio
single!(G_3655c4, G_3655c4_orig, 0x7fa690, highest); // RegisterHighestTrainCashEarned
single!(G_3655e0, G_3655e0_orig, 0x7fa6a0, best_time); // RegisterFastestHeliRaceTime
single!(G_365604, G_365604_orig, 0x7fa6a8, lowest); // RegisterBestHeliRacePosition
count!(G_364708, G_364708_orig, 0x7fa420); // AnotherLifeSavedWithAmbulance
count!(G_364720, G_364720_orig, 0x7fa430); // AnotherCriminalCaught
count!(G_364738, G_364738_orig, 0x7fa448); // AnotherFireExtinguished
count!(G_365294, G_365294_orig, 0x7fa458); // AnotherKillFrenzyPassed
count!(G_365564, G_365564_orig, 0x7fa658); // RegisterHighestGaurdianAngelJusticeDished
total!(G_3652cc, G_3652cc_orig, 0x7fa490); // MoneySpentOnWeapons
total!(G_3652ec, G_3652ec_orig, 0x7fa510); // MoneySpentOnAutoPainting
total!(G_36530c, G_36530c_orig, 0x7fa498); // NumOfVisitsFromLoanSharks
total!(G_36532c, G_36532c_orig, 0x7fa4a0); // NumOfMovieStunts
total!(G_36534c, G_36534c_orig, 0x7fa4a8); // NumOfPizzasDelivered
total!(G_365368, G_365368_orig, 0x7fa4c8); // NumOfGarbagePickups
total!(G_365384, G_365384_orig, 0x7fa4d0); // NumOfIceCreamSold
total!(G_3653c0, G_3653c0_orig, 0x7fa4e0); // ShootingRangeRank
// TopShootingRange
change!(G_3653a0, G_3653a0_orig, Ret::None, |_a| [(got(0x7fa4d8), 4)], |c| {
    let (at, new) = (got(0x7fa4d8), c.w(0) as i32 as f32);
    if rf32(at) < new {
        w32f(at, new);
    }
});

/// The station whose listening time `better`s all earlier ones.
unsafe fn station(better: fn(f32, f32) -> bool) -> u32 {
    let times = got(0x7fa5b0);
    let (mut best, mut found) = (rf32(times), 0);
    for i in 1..11u32 {
        let t = rf32(times + i as u64 * 4);
        if better(t, best) {
            best = t;
            found = i;
        }
    }
    found
}
query!(G_364590, G_364590_orig, |c| station(|a, b| a > b)); // FindMostFavoriteRadioStation
query!(G_36464c, G_36464c_orig, |c| station(|a, b| a < b)); // FindLeastFavoriteRadioStation

// FindCriminalRatingNumber
query!(G_364ed0, G_364ed0_orig, |c| {
    let int = |slot: u64| r32(got(slot)) as i32;
    let player = got(0x7f9120) + r8(got(0x7f9118)) as u64 * 0x1a0;
    let money = r32(player + 0xe0) as i32;
    let penalty = int(0x7f9ed0).wrapping_add(int(0x7f9ed8)).wrapping_mul(-3);
    let missions = int(0x7fa440).wrapping_add(int(0x7fa438)).wrapping_mul(10);
    let mut rating = int(0x7fa370)
        .wrapping_mul(30)
        .wrapping_add(int(0x7fa578))
        .wrapping_add(int(0x7fa420))
        .wrapping_add(penalty)
        .wrapping_add(int(0x7fa430))
        .wrapping_add(int(0x7fa448))
        .wrapping_add(missions)
        .wrapping_add(money / 5000);
    let cheated = int(0x7f9b08);
    rating = if r8(got(0x7f9b10)) == 0 && cheated < 1 { rating.max(0) } else { rating.wrapping_sub(cheated).max(-10000) };
    let fired = int(0x7fa360);
    if fired > 100 {
        rating = fma(int(0x7fa380) as f32 / fired as f32, 500.0, rating as f32) as i32;
    }
    let total = rf32(got(0x7fa6b8));
    if total != 0.0 {
        rating = fma(rf32(got(0x7fa388)) / total, 1000.0, rating as f32) as i32;
    }
    rating as u32
});

// AddPropertyAsOwned(int)
change!(G_3653dc, G_3653dc_orig, Ret::None, |a| [(got(0x7fa5c8).wrapping_add(a.w(0) as i32 as u64), 1), (got(0x7fa5b8), 4)], |c| {
    let at = got(0x7fa5c8).wrapping_add(c.w(0) as i32 as u64);
    if r8(at) == 0 {
        w8(at, 1);
        let owned = got(0x7fa5b8);
        w32(owned, r32(owned).wrapping_add(1));
    }
});
// AddUnlockedCostume(u8)
change!(G_365414, G_365414_orig, Ret::None, |_a| [(got(0x7fa5c0), 2)], |c| {
    let id = c.w(0) & 0xff;
    if id <= 15 {
        let at = got(0x7fa5c0);
        w16(at, r16(at) | 1 << id);
    }
});
// AddNumBloodRingKills
change!(G_36544c, G_36544c_orig, Ret::None, |_a| [(got(0x7fa5d0), 4)], |c| {
    let at = got(0x7fa5d0);
    w32(at, r32(at).wrapping_add(c.w(0)));
});
// CheckPointReachedSuccessfully
change!(G_365480, G_365480_orig, Ret::None, |_a| [(got(0x7fa570), 4), (got(0x7fa578), 4)], |c| {
    let _ = c;
    let (pending, total) = (got(0x7fa570), got(0x7fa578));
    let v = r32(pending);
    w32(pending, 0);
    w32(total, r32(total).wrapping_add(v));
});
// RegisterSonyCDBeingRead(u32)
change!(G_3654b8, G_3654b8_orig, Ret::None, |a| [(got(0x7fa5a8) + a.w(0) as u64, 1)], |c| {
    let at = got(0x7fa5a8) + c.w(0) as u64;
    if r8(at) == 0 {
        w8(at, 1);
    }
});
// GetPercentageProgress
scalar!(G_3654fc, G_3654fc_orig, |c| {
    let total = rf32(got(0x7fa6b8));
    let done = if total == 0.0 { 0.0 } else { rf32(got(0x7fa388)) * 100.0 / total };
    // fmin hands a NaN operand through with its sign
    if done.is_nan() { done } else { fmin(done, 100.0) }
});
// SetTotalNumberKillFrenzies(int), SetTotalNumberMissions(int)
change!(G_3652ac, G_3652ac_orig, Ret::None, |_a| [(got(0x7fa470), 4)], |c| { w32(got(0x7fa470), c.w(0)) });
change!(G_3652bc, G_3652bc_orig, Ret::None, |_a| [(got(0x7fa478), 4)], |c| { w32(got(0x7fa478), c.w(0)) });
// GetFavoriteRadioStationList(int)
scalar!(G_364580, G_364580_orig, |c| {
    rf32(got(0x7fa5b0).wrapping_add((c.w(0) as i32 as i64 * 4) as u64))
});
// MoneySpentOnProperty, MoneySpentOnFashion, NumOfStoresKnockedOff, NumOfAssassinations: empty
change!(G_3652e8, G_3652e8_orig, Ret::None, |_a| [], |c| { let _ = c; });
change!(G_365308, G_365308_orig, Ret::None, |_a| [], |c| { let _ = c; });
change!(G_365328, G_365328_orig, Ret::None, |_a| [], |c| { let _ = c; });
change!(G_365348, G_365348_orig, Ret::None, |_a| [], |c| { let _ = c; });
// CheckPointReachedUnsuccessfully
change!(G_3654a8, G_3654a8_orig, Ret::None, |_a| [(got(0x7fa570), 4)], |c| {
    let _ = c;
    w32(got(0x7fa570), 0);
});
// HasSonyCDBeenRead(u32), NumberSonyCDsRead: the latter reads the first flag, not a count
change!(G_3654dc, G_3654dc_orig, Ret::W0, |_a| [], |c| { c.set_w(0, r8(got(0x7fa5a8) + c.w(0) as u64) as u32) });
change!(G_3654ec, G_3654ec_orig, Ret::W0, |_a| [], |c| { c.set_w(0, r8(got(0x7fa5a8)) as u32) });
