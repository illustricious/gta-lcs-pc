//! Rust reimplementations of engine functions of GTA: Liberty City Stories (Android 2.4.379).
//!
//! The recompiled game calls every function through its public C symbol (`G_<address>`). For a
//! function listed in `hooks` (game/patches.toml) the recompiled body is renamed `G_<address>_orig`,
//! and the symbol exported here takes its place. Each port keeps the original ABI: arguments and
//! results stay in the guest registers of the [`Cpu`] it receives.
//!
//! Verification: with `LCS_RS_VERIFY=1` (see rt/engine_bridge.c) every ported call also runs the
//! original on a copy of the CPU and counts differences; new behaviour (such as the far LOD scale)
//! is switched off while verifying so the ports must match the original bit for bit.
#![no_std]

mod animation;
mod camera;
mod cpu;
mod fade;
mod guest;
mod handling;
mod hud;
mod waypoint; // player waypoint and route on the radar
mod lod;
mod math;
mod mem;
mod audio;
mod garage;
mod pad;
mod radar;
mod stats;
mod padraw;
mod physics;
mod timecycle;
mod transmission;
#[macro_use]
mod vehicle;
mod ped; // after vehicle: uses its query! macro
#[macro_use]
mod player; // CPlayerPed and CWeapon, uses query!
mod path; // CPathFind, uses query! and change_at!
mod pedx; // more CPed functions, uses change_at!
mod quat; // CQuaternion
mod anim2; // CAnimBlendNode pose evaluation, after animation and quat
mod anim3; // per-bone pose callbacks
mod velocity; // velocity extraction bone callbacks, after anim3
mod world; // CWorld
mod worldgeom; // cWorldGeom::SetLodDistance / IsVisible
mod vehx; // more small vehicle and handling functions, uses change_at!
mod surface; // CSurfaceTable lookups
mod carctrl; // CCarCtrl pure helpers
mod physics11; // CPhysical::GetSpeed, GetBoundRect
mod physics10; // CPhysical::ApplyCollision against a fixed surface
mod physics9; // CPhysical::ApplyCollision between two bodies
mod physics8; // CPhysical::ApplyFriction between two bodies
mod physics7; // CPhysical::ApplyCollisionAlt
mod physics6; // CPhysical::ProcessCollision
mod physics5; // CPhysical::ApplyGravity
mod physics4; // CPhysical::ApplyFriction(float, CColPoint)
mod physics3; // CPhysical spring and multiplayer forces
mod physics2; // CPhysical::ProcessControl, CheckCollision, AddCollisionRecord
mod worldadd; // entity lists: CWorld::Add/Remove, moving list, CPhysical::Remove
mod worldq; // pool handles, sector list scans, uses change_at!
mod animmgr; // small CAnimManager / CAnimBlendAssociation functions, uses change_at!
mod small; // CStats/CClock conversions, CRange2D, door and sphere tests
#[macro_use]
mod change; // change!, for the modules below
mod gangfire;
mod pedstate;
mod pedwork;
mod peds_4;
mod peds_3;
mod peds_2;
mod peds_1;
mod playerveh;
mod world_4;
mod world_3;
mod world_2;
mod world_1;
mod vehpad;
mod garplane;
#[macro_use]
mod effect; // effect!, ports that call other functions
mod debug; // CDebug frame metrics
mod phone; // CPhoneInfo
mod sprite; // CSprite2d vertices
mod zones; // CTheZones
mod phoneupdate; // CPhoneInfo::Update
mod spritedraw; // CSprite2d drawing and textures
mod zonetree; // CTheZones set-up, lookups and saving
mod collision; // CCollision
mod water; // CWaterLevel
mod pathfind; // CPathFind
mod pickups; // CPickups
mod ferry; // CFerry
mod colstore; // CColStore
mod texlist; // CTexListStore
mod modelinfo; // CModelInfo
mod modelinfos; // the model info classes
mod accident; // CAccidentManager
mod damage; // CDamageManager
mod pacman; // CPacManPickups
mod restart; // CRestart
mod trafficlights; // CTrafficLights
mod vehicles_1;
mod vehicles_2;
mod vehicles_3;
mod vehicles_4; // small vehicle functions
mod cullzones; // CCullZones
mod darkel; // CDarkel
mod weapon_effects; // CWeaponEffects
mod projectile; // CProjectileInfo
mod gamelogic; // CGameLogic
mod playerinfo; // CPlayerInfo
mod statetracker; // CStateTracker
mod streaming; // CStreaming

extern "C" {
    /// game/porttest_fx.c: non-zero while the streaming port test replaces this port with a recorder.
    pub(crate) fn porttest_stream_faked(address: u32, c: *mut cpu::Cpu) -> i32;
}
mod radar_state; // CRadar: blips, map tiles, camera angle
mod radar_draw; // CRadar: drawing
mod rsl; // RslMatrix, RslNode
mod worldarea; // CWorld: areas and ground height
mod worldfind; // CWorld: searches
mod wanted; // CWanted
mod weather; // CWeather
pub mod verify;
mod wheel;
mod mp3; // the mpg123 functions the game uses
mod png; // texture PNGs, in place of libpng
mod zip; // Inflate and Deflate, in place of zlib
mod umd; // the file thread, without the original's empty-queue crash
mod misc_1;
mod misc_2;
mod misc_3;
mod misc_4;
mod misc_5;
mod misc_6;
mod misc_7;
mod misc_8;
mod misc_9;
mod core_1;
mod core_2;
mod core_3;

extern crate alloc;

/// The C heap, for the crates that need `alloc`. Its blocks are aligned to 16 bytes on x86_64.
struct CHeap;

unsafe impl core::alloc::GlobalAlloc for CHeap {
    unsafe fn alloc(&self, layout: core::alloc::Layout) -> *mut u8 {
        extern "C" {
            fn malloc(size: usize) -> *mut u8;
        }
        if layout.align() > 16 {
            return core::ptr::null_mut();
        }
        malloc(layout.size())
    }
    unsafe fn dealloc(&self, p: *mut u8, _: core::alloc::Layout) {
        extern "C" {
            fn free(p: *mut u8);
        }
        free(p)
    }
}

#[cfg(not(test))]
#[global_allocator]
static HEAP: CHeap = CHeap;

pub use cpu::Cpu;

/// The prebuilt `alloc` refers to it; nothing unwinds with `panic = "abort"`.
#[cfg(not(test))]
#[no_mangle]
pub extern "C" fn rust_eh_personality() {}

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    extern "C" {
        fn rt_engine_panic() -> !;
    }
    unsafe { rt_engine_panic() }
}

/// True when a running port test records this call instead of the port (game/porttest_fx.c).
pub(crate) unsafe fn porttest_hook(address: u32, c: *mut cpu::Cpu) -> bool {
    extern "C" {
        fn porttest_faked(address: u32, c: *mut cpu::Cpu) -> i32;
    }
    porttest_faked(address, c) != 0
}
