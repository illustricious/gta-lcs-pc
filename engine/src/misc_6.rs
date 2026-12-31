//! Small functions: collision bounds, script clean-up, moving things, particles, menu and visibility lists
//! (libGame.so 2.4.379). None of them calls anything.

use crate::cpu::Cpu;
use crate::guest::fma;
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
const SWAPPED: u64 = 0x7fb3b0;

unsafe fn global(slot: u64) -> u64 {
    r64(G + slot)
}
/// Empties a list of visible things back into its free list.
unsafe fn release_all(list: u64) {
    loop {
        let node = r64(list + 0x18);
        if node == list + 0x20 {
            break;
        }
        let (before, after) = (r64(node + 0x10), r64(node + 0x18));
        w64(after + 0x10, before);
        let (before, after) = (r64(node + 0x10), r64(node + 0x18));
        w64(before + 0x18, after);
        w64(node + 0x18, r64(list + 0x58));
        w64(r64(list + 0x58) + 0x10, node);
        w64(node + 0x10, list + 0x40);
        w64(list + 0x58, node);
    }
}

// CFileLoader::LoadBoundingBox(unsigned char *, CColModel &)
single!(G_339190, |c| {
    let (from, to) = ((*c).x[0], (*c).x[1]);
    w32(to + 0xc, r32(from));
    w32(to + 8, r32(from + 0xc));
    w64(to, r64(from + 4));
    w64(to + 0x10, r64(from + 0x10));
    w32(to + 0x18, r32(from + 0x18));
    w64(to + 0x20, r64(from + 0x1c));
    w32(to + 0x28, r32(from + 0x24));
});
// CTheScripts::AddToInvisibilitySwapArray(CEntity *, bool visible)
single!(G_3f09d4, |c| {
    let (entity, visible) = ((*c).x[0], (*c).x[1] & 1 != 0);
    let table = global(SWAPPED);
    let find = |wanted: u64| (0..52u64).map(|i| table + i * 8).find(|&at| r64(at) == wanted);
    match find(entity) {
        Some(at) => {
            if visible {
                w64(at, 0);
            }
        }
        None => {
            if !visible {
                if let Some(at) = find(0) {
                    w64(at, entity);
                }
            }
        }
    }
});
// CTheScripts::CleanUpThisObject(CObject *)
single!(G_3f995c, |c| {
    let object = (*c).x[0];
    if object != 0 && r8(object + 0x1f4) == 2 {
        let flags = r16(object + 0x1f5);
        w8(object + 0x1f4, 3);
        w16(object + 0x20c, 0xffff);
        let time = r32(global(TIME_MS));
        let count = global(0x7fb468);
        let n = r16(count);
        w16(object + 0x1f5, flags & 0xff7f);
        w32(object + 0x208, time.wrapping_add(20_000_000));
        w16(count, n.wrapping_add(1));
    }
});
// CRunningScript::ThisIsAValidRandomPed(unsigned, int civilians, int gangs, int others)
single!(G_3f9cec, |c| {
    let kind = (*c).x[1] as u32;
    let wanted = if kind > 20 {
        0
    } else if (1u32 << kind) & 0xff80 != 0 {
        (*c).x[3] as u32
    } else if (1u32 << kind) & 0x30 != 0 {
        (*c).x[2] as u32
    } else if (1u32 << kind) & 0x140000 != 0 {
        (*c).x[4] as u32
    } else {
        0
    };
    (*c).x[0] = (wanted != 0) as u64;
});
// CPedAttractorManager::GetIceCreamVanForEffect(C2dEffect *)
single!(G_449400, |c| {
    let (this, effect) = ((*c).x[0], (*c).x[1]);
    let (begin, end) = (r64(this + 0x90), r64(this + 0x98));
    let count = (end.wrapping_sub(begin) as i64 / 0x108) as i32;
    let found = (0..count.max(0) as u64)
        .map(|i| begin + i * 0x108)
        .find(|&r| [8, 0x48, 0x88, 0xc8].iter().any(|&o| r + o == effect));
    (*c).x[0] = found.map_or(0, |r| r64(r));
});
// CDraw::CalculateAspectRatio
single!(G_46f828, |_c| {
    let ratio = if r8(global(0x7f9698)) == 0 { r32(global(0x7f99e0)) } else { 0x3fe38e39 };
    w32(global(0x7f9398), ratio);
});
// CMovingThings::RegisterOne(CEntity *, unsigned short)
single!(G_4702b8, |c| {
    let (entity, kind) = ((*c).x[0], (*c).x[1] as u16);
    let count = global(0x7fbae0);
    let n = r16(count);
    if n > 0x2f {
        return;
    }
    let thing = global(0x7fbae8) + n as u64 * 0x30;
    w64(thing + 0x28, entity);
    w16(thing + 0x10, kind);
    w16(thing + 0x12, 0);
    w32(thing + 0x14, r32(entity + 0x40));
    w32(thing + 0x18, r32(entity + 0x44));
    let head = global(0x7fbad0);
    w16(count, n + 1);
    let z = r32(entity + 0x48);
    let first = r64(head);
    w64(head, thing);
    w32(thing + 0x1c, z);
    let w = r32(entity + 0x4c);
    w64(thing, first);
    w64(thing + 8, head);
    w32(thing + 0x20, w);
    w64(first + 8, thing);
});
// CParticle::SetPixelData: the textures of the 82 particle kinds
single!(G_48b678, |_c| {
    let systems = global(0x7fa8b0);
    for i in 0..0x52u64 {
        let pixels = r64(G + 0x7eef80 + i * 8);
        w64(r64(systems) + 0x90 + i * 0xa0, pixels);
    }
});
// CParticle::CalWindDir(CVector *in, CVector *out)
single!(G_48e728, |c| {
    let (from, to) = ((*c).x[0], (*c).x[1]);
    let (cos, sin, strength) = (global(0x7f96b0), global(0x7f96b8), global(0x7f9238));
    let x = rf32(from);
    let turned = fma(x, rf32(sin + 0x200), rf32(from + 4) * rf32(cos + 0x200));
    wf32(to, turned);
    let (x, y) = (rf32(from), rf32(from + 4));
    let b = rf32(sin + 0x200);
    let first = turned * rf32(strength);
    let part = b * -y;
    let a = rf32(cos + 0x200);
    wf32(to, first);
    let second = fma(x, a, part);
    wf32(to + 4, second * rf32(strength));
});
// CSprite::InitSpriteBuffer
single!(G_49efe8, |_c| {
    let (limit, used) = (global(0x7fc518), global(0x7fc520));
    w32(limit, 0x477ffa00);
    w32(used, 0);
});
// CWaterCannon::CWaterCannon
single!(G_4b40cc, |c| {
    let this = (*c).x[0];
    let value = (r64(G + 0x235bc0), r64(G + 0x235bc8));
    for i in 1..=32 {
        w64(this + i * 16, value.0);
        w64(this + i * 16 + 8, value.1);
    }
});
// CVisibilityComponents::InitAlphaElementList, InitAlphaEntityList
single!(G_4bdd50, |_c| {
    release_all(global(0x7fc9e0));
});
single!(G_4bdd9c, |_c| {
    release_all(global(0x7fa2c0));
});
// CBulletInfo::Initialise
single!(G_50490c, |_c| {
    for i in 0..100u64 {
        let p = G + 0x9cabb8 + i * 0x40;
        w8(p + 4, 0);
        w32(p - 0x10, 0x11);
        w32(p, 0);
        w64(p - 8, 0);
    }
});
// CMenuManager::FadeIn(int)
single!(G_52cfb4, |c| {
    let (this, asked) = ((*c).x[0], (*c).x[1] as u32);
    let screen = r32(this + 0x110);
    let fixed = screen <= 0x2d && (1u64 << screen) & 0x2800_0000_4000 != 0;
    let alpha = if fixed { asked } else { (r32(this + 0x120) as i32).min(asked as i32) as u32 };
    (*c).x[0] = alpha as u64;
});
// CMenuManager::SetMenuScrollPos
single!(G_534350, |c| {
    let this = (*c).x[0];
    let table = global(0x7fd2f8);
    let screen = r32(this + 0x110) as i32 as i64;
    if r32(table.wrapping_add((screen * 0x8cc + 8) as u64)) != 4 {
        let at = r32(this + 0xc) as i32 as f32;
        wf32(global(0x7fd588).wrapping_add((screen * 4) as u64), at);
    }
});
