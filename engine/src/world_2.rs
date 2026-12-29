//! CFileMgr and small CCutsceneMgr functions (libGame.so 2.4.379).

use crate::cpu::Cpu;
use crate::guest::{call, call_f};
use crate::mem::*;

const ROOT_DIR: u64 = 0x7f99b8; // GOT: char[128]
const CURRENT_DIR: u64 = 0x7f99c0; // GOT: char[128]
const DATA_DIR: u64 = 0x22277d; // the directory set at start-up
const BACKSLASH: u64 = 0x1e9929;
const SLASH: u64 = 0x1d419d;
const WRITE_MODE: u64 = 0x21ef42;

const CUTSCENE_RUNNING: u64 = 0x84aeb2; // bool
const CUTSCENE_DELETED_ALL: u64 = 0x8489cc; // bool
const UPDATE_WANTED: u64 = 0x7f9008; // GOT
const UNCOMPRESSED_COUNT: u64 = 0x7f9050; // GOT
const UNCOMPRESSED_NAMES: u64 = 0x7f9058; // GOT: char[][32]
const PLAYER_INDEX: u64 = 0x7f9118; // GOT
const PLAYER_INFOS: u64 = 0x7f9120; // GOT
const CUTSCENE_TIMER: u64 = 0x7f9180; // GOT: seconds
const CUTSCENE_ANIMS: u64 = 0x7f9188; // GOT: CAnimBlendAssocGroup
const CAMERA: u64 = 0x7f9190; // GOT: TheCamera
const STARTED: u64 = 0x7f91c0; // GOT

const SET_DIRECTORY: u64 = 0x7cd6f0;
const STRCAT: u64 = 0x7cd700;
const STRLEN: u64 = 0x7c8be0;
const STRCPY_CHECKED: u64 = 0x7c9fc0;
const STRCPY: u64 = 0x7c9d60;
const RSLF_OPEN: u64 = 0x7cd710;
const RSLF_READ: u64 = 0x7cd720;
const RSLF_CLOSE: u64 = 0x7cd730;
const RSLF_WRITE: u64 = 0x7cd740;
const RSLF_SEEK: u64 = 0x7cd750;
const RSLF_GETS: u64 = 0x7cd770;
const GET_PAD: u64 = 0x7c9f00;
const STREAMING_MEMORY_BEGIN: u64 = 0x7ca050;
const STREAMING_MEMORY_END: u64 = 0x7ca060;
const COPY_ANIMATION: u64 = 0x7c96d0;
const GET_ANIMATION: u64 = 0x7c96b0;
const SET_CURRENT_TIME: u64 = 0x7c97d0;
const ANIM_TREE: u64 = 0x7ca100;
const BONE_INDEX: u64 = 0x7ca110;
const FIND_FRAME: u64 = 0x7c9760;
const WIDESCREEN_ON: u64 = 0x7ca2c0;
const HELP_MESSAGE: u64 = 0x7ca2d0;
const SPLINE_POSITION: u64 = 0x7ca3e0;
const FINISH_TIME: u64 = 0x7ca370;
const CAMERA_FINISH: u64 = 0x7ca3c0;
const FIND_PLAYER_PED: u64 = 0x7c9de0;
const MAKE_PLAYER_SAFE: u64 = 0x7c9f70;
const UPDATE_OVERLAY: u64 = 0x7c9ee0;
const DELETE_OVERLAY: u64 = 0x7c9da0;
const LOAD_EVERYTHING: u64 = 0x7c9db0;

/// void CFileMgr::Initialise
#[no_mangle]
pub unsafe extern "C" fn G_3391cc(c: *mut Cpu) {
    call(c, SET_DIRECTORY, &[G + DATA_DIR]);
    w8(got(ROOT_DIR), 0);
}

/// Appends `path` to the current directory, with `separator` if it does not end in `last`.
unsafe fn append_dir(c: *mut Cpu, path: u64, last: u8, separator: u64) {
    if r8(path) == 0 {
        return;
    }
    call(c, STRCAT, &[got(CURRENT_DIR), path, 0x80]);
    let length = call(c, STRLEN, &[path]).0;
    if r8(path.wrapping_add(length).wrapping_sub(1)) != last {
        call(c, STRCAT, &[got(CURRENT_DIR), G + separator, 0x80]);
    }
}

/// void CFileMgr::ChangeDir(const char *)
#[no_mangle]
pub unsafe extern "C" fn G_3391f4(c: *mut Cpu) {
    let mut path = (*c).x[0];
    if r8(path) == b'\\' {
        call(c, STRCPY_CHECKED, &[got(CURRENT_DIR), got(ROOT_DIR), 0x80]);
        path += 1;
    }
    append_dir(c, path, b'\\', BACKSLASH);
    call(c, SET_DIRECTORY, &[got(CURRENT_DIR)]);
}

/// void CFileMgr::SetDir(const char *)
#[no_mangle]
pub unsafe extern "C" fn G_339288(c: *mut Cpu) {
    let path = (*c).x[0];
    call(c, STRCPY_CHECKED, &[got(CURRENT_DIR), got(ROOT_DIR), 0x80]);
    append_dir(c, path, b'/', SLASH);
    call(c, SET_DIRECTORY, &[got(CURRENT_DIR)]);
}

/// int CFileMgr::LoadFile(const char *, unsigned char *, int, const char *): the length, -1 on failure.
#[no_mangle]
pub unsafe extern "C" fn G_339310(c: *mut Cpu) {
    let (name, buffer, mode) = ((*c).x[0], (*c).x[1], (*c).x[3]);
    let file = call(c, RSLF_OPEN, &[name, mode, 0]).0;
    let mut total = -1i32;
    if file != 0 {
        let mut length = 0i32;
        loop {
            let got = call(c, RSLF_READ, &[buffer.wrapping_add(length as i64 as u64), 1, 0x4000, file]).0 as i32;
            if got < 0 {
                break; // the file is left open
            }
            length = length.wrapping_add(got);
            if got != 0x4000 {
                w8(buffer.wrapping_add(length as i64 as u64), 0);
                call(c, RSLF_CLOSE, &[file]);
                total = length;
                break;
            }
        }
    }
    (*c).x[0] = total as u32 as u64;
}

/// uintptr CFileMgr::OpenFile(const char *, const char *)
#[no_mangle]
pub unsafe extern "C" fn G_339388(c: *mut Cpu) {
    (*c).x[0] = call(c, RSLF_OPEN, &[(*c).x[0], (*c).x[1], 0]).0;
}

/// uintptr CFileMgr::OpenFileForWriting(const char *)
#[no_mangle]
pub unsafe extern "C" fn G_339390(c: *mut Cpu) {
    (*c).x[0] = call(c, RSLF_OPEN, &[(*c).x[0], G + WRITE_MODE, 0]).0;
}

/// int CFileMgr::Read(uintptr, char *, int)
#[no_mangle]
pub unsafe extern "C" fn G_3393b0(c: *mut Cpu) {
    let (file, buffer, size) = ((*c).x[0], (*c).x[1], (*c).x[2]);
    (*c).x[0] = call(c, RSLF_READ, &[buffer, 1, size, file]).0;
}

/// int CFileMgr::Write(uintptr, char *, int)
#[no_mangle]
pub unsafe extern "C" fn G_3393d0(c: *mut Cpu) {
    let (file, buffer, size) = ((*c).x[0], (*c).x[1], (*c).x[2]);
    (*c).x[0] = call(c, RSLF_WRITE, &[buffer, 1, size, file]).0;
}

/// bool CFileMgr::Seek(uintptr, int, int): true when the seek answered something other than 0.
#[no_mangle]
pub unsafe extern "C" fn G_3393f0(c: *mut Cpu) {
    let (file, offset, whence) = ((*c).x[0], (*c).x[1] as u32 as i32 as i64 as u64, (*c).x[2]);
    (*c).x[0] = (call(c, RSLF_SEEK, &[file, offset, whence]).0 as u32 != 0) as u64;
}

/// bool CFileMgr::ReadLine(uintptr, char *, int)
#[no_mangle]
pub unsafe extern "C" fn G_339414(c: *mut Cpu) {
    let (file, buffer, size) = ((*c).x[0], (*c).x[1], (*c).x[2]);
    (*c).x[0] = (call(c, RSLF_GETS, &[buffer, size, file]).0 != 0) as u64;
}

/// void CFileMgr::CloseFile(uintptr)
#[no_mangle]
pub unsafe extern "C" fn G_339440(c: *mut Cpu) {
    (*c).x[0] = call(c, RSLF_CLOSE, &[(*c).x[0]]).0;
}

/// void CFileMgr::InitCdSystem, void CFileMgr::InitCd
#[no_mangle]
pub unsafe extern "C" fn G_339464(_c: *mut Cpu) {}
#[no_mangle]
pub unsafe extern "C" fn G_339468(_c: *mut Cpu) {
    // nothing to set up; the two bodies are kept apart so LCS_RS_OFF can tell them from each other
    core::hint::black_box(0x339468u32);
}

/// bool CCutsceneMgr::IsCutsceneSkipButtonBeingPressed
#[no_mangle]
pub unsafe extern "C" fn G_2ec5cc(c: *mut Cpu) {
    let pad = call(c, GET_PAD, &[0]).0;
    (*c).x[0] = (r8(pad + 0xdd) == 0 && r16(pad + 0x2a) != 0 && r16(pad + 0x5e) == 0) as u64;
}

/// void CCutsceneMgr::SetCutsceneAnim(const char *, CObject *)
#[no_mangle]
pub unsafe extern "C" fn G_2ee454(c: *mut Cpu) {
    let (name, object) = ((*c).x[0], (*c).x[1]);
    let group = r64(object + 0x70);
    call(c, STREAMING_MEMORY_BEGIN, &[]);
    let anim = call(c, COPY_ANIMATION, &[got(CUTSCENE_ANIMS), name]).0;
    call(c, STREAMING_MEMORY_END, &[]);
    call_f(c, SET_CURRENT_TIME, &[anim], &[0.0]);
    w16(anim + 0x10, (r16(anim + 0x10) & !1) | 0x40);
    // to the front of the clump's animation list
    let head = r64(group + 0x30);
    let mut first = r64(head);
    if first != 0 {
        w64(first + 8, anim);
        first = r64(head);
    }
    w64(anim, first);
    w64(anim + 8, head);
    w64(head, anim);
}

/// void CCutsceneMgr::AttachObjectToBone(CObject *, CObject *, int)
#[no_mangle]
pub unsafe extern "C" fn G_2ee4c8(c: *mut Cpu) {
    let (object, parent, bone) = ((*c).x[0], (*c).x[1], (*c).x[2]);
    let tree = call(c, ANIM_TREE, &[r64(parent + 0x70)]).0;
    let index = call(c, BONE_INDEX, &[tree, bone]).0;
    w64(object + 0x248, parent);
    w32(object + 0x240, index as u32);
}

/// void CCutsceneMgr::SetCutsceneAnimToLoop(const char *)
#[no_mangle]
pub unsafe extern "C" fn G_2eeac8(c: *mut Cpu) {
    let anim = call(c, GET_ANIMATION, &[got(CUTSCENE_ANIMS), (*c).x[0]]).0;
    w16(anim + 0x10, r16(anim + 0x10) | 2);
}

/// void CCutsceneMgr::AttachObjectToFrame(CObject *, CEntity *, const char *)
#[no_mangle]
pub unsafe extern "C" fn G_2eeaf8(c: *mut Cpu) {
    let (object, entity, name) = ((*c).x[0], (*c).x[1], (*c).x[2]);
    let frame = call(c, FIND_FRAME, &[r64(entity + 0x70), name]).0;
    let node = r64(frame + 0x10);
    w64(object + 0x248, 0);
    w64(object + 0x240, node);
}

/// void CCutsceneMgr::AttachObjectToParent(CObject *, CEntity *)
#[no_mangle]
pub unsafe extern "C" fn G_2eeb2c(c: *mut Cpu) {
    let (object, entity) = ((*c).x[0], (*c).x[1]);
    let node = r64(r64(entity + 0x70) + 8);
    w64(object + 0x248, 0);
    w64(object + 0x240, node);
}

/// void CCutsceneMgr::StartCutscene
#[no_mangle]
pub unsafe extern "C" fn G_2eeb40(c: *mut Cpu) {
    let started = got(STARTED);
    let running = r8(G + CUTSCENE_RUNNING);
    w32(started, 1);
    if running == 1 {
        call(c, WIDESCREEN_ON, &[got(CAMERA)]);
        call(c, HELP_MESSAGE, &[0, 1, 0]);
    }
}

/// unsigned CCutsceneMgr::GetCutsceneTimeInMilleseconds
#[no_mangle]
pub unsafe extern "C" fn G_2ef1d8(c: *mut Cpu) {
    (*c).x[0] = (rf32(got(CUTSCENE_TIMER)) * 1000.0) as u32 as u64;
}

/// bool CCutsceneMgr::HasCutsceneFinished
#[no_mangle]
pub unsafe extern "C" fn G_2ef294(c: *mut Cpu) {
    let mut finished = true;
    if r8(G + CUTSCENE_RUNNING) == 1 {
        finished = call(c, SPLINE_POSITION, &[got(CAMERA)]).1 == 1.0;
    }
    (*c).x[0] = finished as u64;
}

/// void CCutsceneMgr::FinishCutscene
#[no_mangle]
pub unsafe extern "C" fn G_2ef1f8(c: *mut Cpu) {
    if r8(G + CUTSCENE_RUNNING) == 1 {
        let camera = got(CAMERA);
        let end = call(c, FINISH_TIME, &[camera]).0 as u32;
        wf32(got(CUTSCENE_TIMER), end as f32 / 1000.0);
        call(c, CAMERA_FINISH, &[camera]);
    }
    let ped = call(c, FIND_PLAYER_PED, &[]).0;
    let info = got(PLAYER_INFOS) + r8(got(PLAYER_INDEX)) as u64 * 0x1a0;
    w64(ped + 0x58, r64(ped + 0x58) | 0x80000);
    (*c).x[0] = call(c, MAKE_PLAYER_SAFE, &[info, 0]).0;
}

/// void CCutsceneMgr::LoadAnimationUncompressed(const char *)
#[no_mangle]
pub unsafe extern "C" fn G_2ec19c(c: *mut Cpu) {
    let name = (*c).x[0];
    let count = got(UNCOMPRESSED_COUNT);
    let n = ri32(count);
    let names = got(UNCOMPRESSED_NAMES);
    call(c, STRCPY, &[names.wrapping_add((n as i64 * 32) as u64), name]);
    let next = n.wrapping_add(1);
    w32(count, next as u32);
    w8(names.wrapping_add((next as i64 * 32) as u64), 0);
}

/// void CCutsceneMgr::Update
#[no_mangle]
pub unsafe extern "C" fn G_2ec5b4(c: *mut Cpu) {
    if r32(got(UPDATE_WANTED)) != 0 {
        (*c).x[0] = call(c, UPDATE_OVERLAY, &[(*c).x[0]]).0;
    }
}

/// void CCutsceneMgr::DeleteCutsceneData
#[no_mangle]
pub unsafe extern "C" fn G_2ec1f0(c: *mut Cpu) {
    call(c, DELETE_OVERLAY, &[]);
    if r8(G + CUTSCENE_DELETED_ALL) == 1 {
        call(c, LOAD_EVERYTHING, &[]);
    }
}
