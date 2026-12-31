//! Small functions of the font, HUD, blur, pager, messages, scripts, visibility and a few systems' reset routines
//! (libGame.so 2.4.379). None of them calls anything.

use crate::cpu::Cpu;
use crate::guest::{fma, fmax, fmin};
use crate::mem::*;

macro_rules! single {
    ($name:ident, |$c:ident| $body:block) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name($c: *mut Cpu) {
            $body
        }
    };
}

// globals, as GOT slots
const TIME_MS: u64 = 0x7f9208;
const TIME_STEP: u64 = 0x7f91e8;
const TIME_SCALE: u64 = 0x7f9b50;
const FONT: u64 = 0x7fbbd8;
const BRIDGE: u64 = 0x7f9608;
const BRIDGE_STATE: u64 = 0x7f9258;
const MODEL_COUNT: u64 = 0x7f8fa0;
const MODELS: u64 = 0x7f8fb0;
const IDENTITY: u64 = 0x235bc0;

unsafe fn global(slot: u64) -> u64 {
    r64(G + slot)
}
unsafe fn zero64(base: u64, offsets: &[u64]) {
    for &o in offsets {
        w64(base + o, 0);
    }
}
unsafe fn result(c: *mut Cpu, value: bool) {
    (*c).x[0] = value as u64;
}

single!(G_370d38, |c| { result(c, rf32(global(TIME_SCALE)) < 1.0) }); // CTimer::GetIsSlowMotionActive
single!(G_4ea428, |c| { result(c, r32(global(0x7fcc58)) & 0x7f == 0x7f) }); // CCranes: all military cars collected
single!(G_47d398, |c| { result(c, r32(global(0x7fbd48)) != 0) }); // CHud::IsHelpMessageBeingDisplayed

// CFont::SetJustifyOn, SetCentreOn, SetRightJustifyOn
single!(G_478638, |_c| {
    w16(global(FONT) + 0x18, 1);
    w8(global(FONT) + 0x1a, 0);
});
single!(G_478650, |_c| {
    w16(global(FONT) + 0x18, 0x100);
    w8(global(FONT) + 0x1a, 0);
});
single!(G_478690, |_c| {
    w8(global(FONT) + 0x1a, 1);
    w16(global(FONT) + 0x18, 0);
});
// CFont::SetWrapx, SetRightJustifyWrap
single!(G_4755a8, |c| { wf32(global(FONT) + 0x2c, fmin(fmax((*c).s(0), 0.0), 640.0)) });
single!(G_475690, |c| { wf32(global(FONT) + 0x34, fmin(fmax((*c).s(0), 0.0), 640.0)) });

/// Copies a CRGBA into the font at `to`, one byte at a time.
unsafe fn colour(from: u64, to: u64) {
    for i in 0..4 {
        w8(to + i, r8(from + i));
    }
}
/// With the font's fade below 255, the stored alpha is scaled by it.
unsafe fn faded(font: u64, at: u64, alpha: u8) {
    let fade = rf32(font + 0x24);
    if fade < 255.0 {
        let value = (fade * alpha as f32 / 255.0) as u32;
        w8(at, value.min(255) as u8);
    }
}
// CFont::SetColor
single!(G_47551c, |c| {
    let (from, font) = ((*c).x[0], global(FONT));
    let alpha = r8(from + 3);
    colour(from, font);
    faded(font, font + 3, alpha);
});
// CFont::SetBackgroundColor
single!(G_4755ec, |c| { colour((*c).x[0], global(FONT) + 0x28) });
// CFont::SetOutlineColor
single!(G_4756d4, |c| {
    let (from, font) = ((*c).x[0], global(FONT));
    colour(from, font + 0x58);
    faded(font, font + 0x5b, r8(font + 0x5b));
});
// CFont::SetDropColor: faded by the text colour's alpha, not by its own
single!(G_4786cc, |c| {
    let (from, font) = ((*c).x[0], global(FONT));
    colour(from, font + 0x44);
    faded(font, font + 0x47, r8(font + 3));
});
// CFont::SetFontStyle(short)
single!(G_47563c, |c| {
    let mut style = (*c).x[0] as u16;
    let mut second = 0;
    if style == 2 {
        second = 1;
    } else if style == 3 && r8(global(0x7fa6d0)) == 0 {
        second = 1;
        style = 1;
    }
    w16(global(FONT) + 0x38, style);
    w8(global(FONT) + 0x3a, second);
});

// CHud::ResetWastedText
single!(G_485578, |_c| {
    let (timer, text) = (global(0x7fbdc0), global(0x7f91f0));
    w32(timer + 8, 0);
    w16(text + 0x400, 0);
    w32(timer, 0);
    w16(text, 0);
});
// CMBlur::Reset
single!(G_4859cc, |c| {
    let this = (*c).x[0];
    w32(this + 0x34, 0);
    w32(this + 8, u32::MAX);
    w64(this, u64::MAX);
    let (a, b) = (r64(G + 0x234960), r64(G + 0x234968));
    w64(this + 0x24, a);
    w64(this + 0x2c, b);
});
// CMBlur::SetDrunkBlur(float), ClearDrunkBlur
single!(G_486e84, |c| { wf32((*c).x[0] + 0x18, (*c).s(0).min(1.0).max(0.0)) });
single!(G_486e9c, |c| {
    w32((*c).x[0] + 0x18, 0);
    wf32(global(TIME_SCALE), 1.0);
});
// CCredits::PrintCreditSpace(float, unsigned &), AreCreditsDone
single!(G_46f6cc, |c| {
    let at = (*c).x[0];
    let y = fma((*c).s(0), 25.0, r32(at) as f32);
    w32(at, y as u32);
});
single!(G_46f7f0, |c| { result(c, r8(global(0x7f9df0)) == 0) });
// CBridge::ShouldLightsBeFlashing, ThisIsABridgeObjectMovingUp
single!(G_3b0290, |c| { result(c, r32(global(BRIDGE_STATE)) != 3) });
single!(G_3b02a8, |c| {
    let (bridge, id) = (r64(global(BRIDGE)), (*c).x[0] as u32);
    let moving = r16(bridge + 0x10a) as u32 == id || r16(bridge + 0x106) as u32 == id;
    result(c, moving && r32(global(BRIDGE_STATE)) & !1 == 4);
});
// CCarAI::FindPoliceBoatMissionForWantedLevel
single!(G_3b1d38, |c| {
    let player = r8(global(0x7f9118)) as u64;
    let ped = r64(global(0x7f9120) + player * 0x1a0);
    let level = r32(ped + 0x948);
    (*c).x[0] = if level.wrapping_sub(2) < 5 { 0x15 } else { 4 };
});

// CPager::ClearMessages, Init, RestartCurrentMessage
const PAGER_SLOTS: [u64; 8] = [8, 0x38, 0x68, 0x98, 0xc8, 0xf8, 0x128, 0x158];
single!(G_4c2274, |c| { zero64((*c).x[0], &PAGER_SLOTS) });
single!(G_4c1658, |c| {
    zero64((*c).x[0], &PAGER_SLOTS);
    w16((*c).x[0], 8);
});
single!(G_4c19e8, |c| {
    let this = (*c).x[0];
    if r64(this + 8) != 0 {
        let time = r32(global(TIME_MS));
        let (speed, duration) = (r16(this), r16(this + 0x10));
        w16(this + 0x12, (-10i32).wrapping_sub(speed as i32) as u16);
        w32(this + 0x18, time.wrapping_add(duration as u32));
    }
});
// CMessages::ClearSmallMessagesOnly
single!(G_4bfad8, |_c| {
    let base = global(0x7fb3d8);
    for i in 0..8 {
        zero64(base + i * 0x40, &[0, 0x30]);
    }
});
// CMessages::ClearHelpMessages
single!(G_4bffc0, |_c| {
    let base = global(0x7fca78);
    for i in 0..32 {
        let entry = base + i * 0x40;
        let text = r64(entry);
        if text != 0 {
            w16(text, 0);
        }
        w64(entry + 0x30, 0);
    }
});
// CTheCarGenerators::Init
single!(G_4e7dd4, |_c| {
    w32(global(0x7fcc40), 0);
    w32(global(0x7fcc30), 0);
    w8(global(0x7fcc38), 0);
    w8(global(0x7fae98), 0);
});
// CAntennas::Init
single!(G_469338, |_c| {
    let base = global(0x7fb8d0);
    for i in 0..8 {
        w16(base + i * 0xd8, 0);
    }
});
// CSetPieces::Init
single!(G_40a4d4, |_c| {
    w32(global(0x7fb508), 0);
    w8(global(0x7fb510), 0);
});
// CStuckCarCheck::RemoveCarFromCheck(int)
single!(G_3dda80, |c| {
    let (this, id) = ((*c).x[0], (*c).x[1] as u32);
    for i in 0..16 {
        let e = this + i * 0x24;
        if r32(e) == id {
            w32(e, u32::MAX);
            let (a, b) = (r64(G + 0x234f50), r64(G + 0x234f58));
            w64(e + 4, a);
            w64(e + 12, b);
            w32(e + 0x14, u32::MAX);
            w64(e + 0x18, 0);
            w8(e + 0x20, 0);
        }
    }
});
// CUpsideDownCarCheck::AddCarToCheck(int): the first free of six slots, else one past them
single!(G_3dd658, |c| {
    let (this, id) = ((*c).x[0], (*c).x[1] as u32);
    let mut slot = 0;
    while slot < 6 && r32(this + slot * 8) as i32 >= 0 {
        slot += 1;
    }
    w32(this + slot * 8, id);
    w32(this + slot * 8 + 4, 0);
});
// CTheScripts::GetSaveVarIndex(int)
single!(G_3de09c, |c| {
    let wanted = (*c).x[0] as u32;
    let count = r32(global(0x7fb2b8)) as i32;
    let mut found = u32::MAX as u64;
    if count >= 1 {
        let list = r64(global(0x7fb2c0));
        if let Some(i) = (0..count as u64).find(|&i| r16(list + i * 2) as u32 == wanted) {
            found = i;
        }
    }
    (*c).x[0] = found;
});
// CRunningScript::AddScriptToList, RemoveScriptFromList
single!(G_3ded70, |c| {
    let (this, list) = ((*c).x[0], (*c).x[1]);
    let head = r64(list);
    w64(this, head);
    w64(this + 8, 0);
    let head = r64(list);
    if head != 0 {
        w64(head + 8, this);
    }
    w64(list, this);
});
single!(G_3ded8c, |c| {
    let (this, list) = ((*c).x[0], (*c).x[1]);
    let (next, previous) = (r64(this), r64(this + 8));
    w64(if previous == 0 { list } else { previous }, next);
    let next = r64(this);
    if next != 0 {
        w64(next + 8, r64(this + 8));
    }
});
// CTheScripts::GetActualScriptSphereIndex(int)
single!(G_3f2b98, |c| {
    let handle = (*c).x[0] as u32;
    if handle != u32::MAX {
        let index = handle & 0xffff;
        let used = r16(global(0x7fb378) + index as u64 * 0x1c + 2) as u32;
        (*c).x[0] = if used == handle >> 16 { index } else { u32::MAX } as u64;
    }
});
// CTheScripts::IsVehicleStopped
single!(G_3f50a8, |c| {
    let limit = rf32(global(TIME_STEP)) * f32::from_bits(0x3c23d70a);
    result(c, rf32((*c).x[0] + 0x160) <= limit);
});
// float CCarPathLink::OneWayLaneOffset
single!(G_3d21c0, |c| {
    let this = (*c).x[0];
    let lanes = r8(this + 8);
    let (left, right) = (lanes & 7, (lanes >> 3) & 7);
    let value = if left != 0 && right != 0 {
        r8(this + 0xa) as f32 / 80.0 + 0.5
    } else {
        let n = if left == 0 { right } else { left };
        fma(-(n as f32), 0.5, 0.5)
    };
    (*c).set_s(0, value);
});
// CAutoPilot::RemoveOnePathNode
single!(G_3af638, |c| {
    let this = (*c).x[0];
    let count = r16(this + 0x98).wrapping_sub(1);
    w16(this + 0x98, count);
    if count as i16 >= 1 {
        let mut i = 0i64;
        loop {
            w64(this + 0x58 + i as u64 * 8, r64(this + 0x60 + i as u64 * 8));
            i += 1;
            if i >= r16(this + 0x98) as i16 as i64 {
                break;
            }
        }
    }
});
// CSpecialParticleStuff::StartBoatFoamAnimation
single!(G_49e368, |_c| { w32(global(0x7fc4a8), r32(global(TIME_MS))) });
// CWaterCannon::Update_NewInput(CVector *, CVector *)
single!(G_4b47a8, |c| {
    let (this, position, velocity) = ((*c).x[0], (*c).x[1], (*c).x[2]);
    let slot = || r16(this + 8) as i16 as i64 as u64;
    for (from, base) in [(position, 0x10), (velocity, 0x110)] {
        let to = this.wrapping_add(slot().wrapping_mul(16)) + base;
        for o in [0, 4, 8, 12] {
            w32(to + o, r32(from + o));
        }
    }
    w8(this.wrapping_add(slot()) + 0x210, 1);
});
// CVisibilityComponents::SetElementModelInfo(RslElement *, CBaseModelInfo *)
single!(G_4bd478, |c| {
    let (element, info) = ((*c).x[0], (*c).x[1]);
    let mut index = 0xffff;
    if info != 0 {
        let (count, models) = (r32(global(MODEL_COUNT)) as i32 as i64, r64(global(MODELS)));
        for i in 0..0x1324i64 {
            let model = if i < count { r64(models + i as u64 * 8) } else { 0 };
            if model == info {
                index = i as u16;
                break;
            }
        }
    }
    w16(element + 0x50, index);
});
// CVisibilityComponents::GetElementModelInfo
single!(G_4bd4e0, |c| {
    let index = r16((*c).x[0] + 0x50) as i16 as i64;
    let mut info = 0;
    if index >= 0 && index < r32(global(MODEL_COUNT)) as i32 as i64 {
        info = r64(r64(global(MODELS)) + index as u64 * 8);
    }
    (*c).x[0] = info;
});
// CEventList::Initialise
single!(G_3333a8, |_c| {
    let base = global(0x7f9320);
    let (a, b) = (r64(G + IDENTITY), r64(G + IDENTITY + 8));
    for i in 0..64 {
        let e = base + i * 0x30;
        w64(e, 0);
        w32(e + 8, 0);
        w64(e + 0x18, a);
        w64(e + 0x20, b);
        w64(e + 0x28, 0);
    }
    w32(global(0x7f9968), 0);
});
