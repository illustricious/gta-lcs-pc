//! Small CAnimManager / CAnimBlendAssociation functions, rewritten from libGame.so 2.4.379 (behaviour unchanged).
//!
//! CAnimManager (GOT 0x7f8fc0 points at the instance pointer): +8 block array (0x28 bytes each, u16 reference count at
//! +0x16), +0x18 animation array (0x20 bytes each, i32 at +0x10). CAnimBlendAssociation: +0x28 node array (0x30 each),
//! +0x48 callback kind (1 finish, 2 delete), +0x50 callback and its argument. An element group (RslElementGroup)
//! holds its playing associations as a list from +0x30, linked through +0, with the state flags at +0x44.

use crate::cpu::Cpu;
use crate::mem::*;
use crate::verify::{self, Ret};

const GOT_ANIM_MANAGER: u64 = 0x7f8fc0;

unsafe fn block(index: u32) -> u64 {
    let blocks = r64(r64(got(GOT_ANIM_MANAGER)) + 8);
    blocks.wrapping_add((index as i32 as i64 * 0x28) as u64)
}

// CAnimBlendAssociation::GetNode(int)
extern "C" {
    fn G_2e6ec8_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_2e6ec8(c: *mut Cpu) {
    verify::port(c, G_2e6ec8_orig, Ret::X0, |c| unsafe {
        c.x[0] = r64(c.x[0] + 0x28).wrapping_add((c.w(1) as i32 as i64 * 0x30) as u64);
    });
}

// CAnimBlendAssociation::SetDeleteCallback / SetFinishCallback(callback, argument)
change_at!(G_2e6fa4, G_2e6fa4_orig, |c: &Cpu| [(c.x[0] + 0x48, 4), (c.x[0] + 0x50, 16), (0, 0), (0, 0)], |c| {
    let a = c.x[0];
    w64(a + 0x50, c.x[1]);
    w64(a + 0x58, c.x[2]);
    w32(a + 0x48, 2);
});
change_at!(G_2e6fb4, G_2e6fb4_orig, |c: &Cpu| [(c.x[0] + 0x48, 4), (c.x[0] + 0x50, 16), (0, 0), (0, 0)], |c| {
    let a = c.x[0];
    w64(a + 0x50, c.x[1]);
    w64(a + 0x58, c.x[2]);
    w32(a + 0x48, 1);
});

// CAnimManager::AddAnimBlockRef(int), RemoveAnimBlockRefWithoutDelete(int)
change_at!(G_2ebd0c, G_2ebd0c_orig, |c: &Cpu| [(unsafe { block(c.w(0)) } + 0x16, 2), (0, 0), (0, 0), (0, 0)], |c| {
    let at = block(c.w(0)) + 0x16;
    w16(at, r16(at).wrapping_add(1));
});
change_at!(G_2ebd78, G_2ebd78_orig, |c: &Cpu| [(unsafe { block(c.w(0)) } + 0x16, 2), (0, 0), (0, 0), (0, 0)], |c| {
    let at = block(c.w(0)) + 0x16;
    w16(at, r16(at).wrapping_sub(1));
});

// CAnimManager::GetNumRefsToAnimBlock(int)
extern "C" {
    fn G_2ebda4_orig(c: *mut Cpu);
    fn G_2ebdc8_orig(c: *mut Cpu);
    fn G_2ebde8_orig(c: *mut Cpu);
}
#[no_mangle]
pub unsafe extern "C" fn G_2ebda4(c: *mut Cpu) {
    verify::port(c, G_2ebda4_orig, Ret::W0, |c| unsafe {
        c.set_w(0, ri16(block(c.w(0)) + 0x16) as i32 as u32);
    });
}

// CAnimManager::GetNumAnimations(int)
#[no_mangle]
pub unsafe extern "C" fn G_2ebdc8(c: *mut Cpu) {
    verify::port(c, G_2ebdc8_orig, Ret::W0, |c| unsafe {
        let anims = r64(r64(got(GOT_ANIM_MANAGER)) + 0x18);
        let at = anims.wrapping_add(((c.w(0) as i32 as i64) << 5) as u64);
        c.set_w(0, r32(at + 0x10));
    });
}

// CAnimManager::IsAnimPlaying(RslElementGroup *, AnimationId): is any association of the group in a non-zero state
#[no_mangle]
pub unsafe extern "C" fn G_2ebde8(c: *mut Cpu) {
    verify::port(c, G_2ebde8_orig, Ret::W0, |c| unsafe {
        let mut node = r64(c.x[0] + 0x30);
        let mut playing = 0;
        while node != 0 {
            if r16(node + 0x44) != 0 {
                playing = 1;
                break;
            }
            node = r64(node);
        }
        c.set_w(0, playing);
    });
}
