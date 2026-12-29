//! The file thread that serves every read of the game's data (libGame.so 2.4.379).
//!
//! Rewritten rather than translated because the original crashes: cUmdStream::Wait raises the "work to do" flag even
//! when the thread has just finished the last request, and the thread then takes the head of its empty queue for a
//! request. Here an empty queue only sends the thread back to sleep.

use crate::cpu::Cpu;
use crate::guest::{call, call_ptr};
use crate::mem::*;

const EVENT_FLAG: u64 = G + 0x875e20;
const LOCK: u64 = 0x7d1800;
const UNLOCK: u64 = 0x7d1820;
const WAIT_FLAG: u64 = 0x7d0ba0;
const SET_FLAG: u64 = 0x7d0b40;
const CLEAR_FLAG: u64 = 0x7d0b70;
const FILE_READ: u64 = 0x7d17b0;

/// void cUmdStream::UmdThread()
#[no_mangle]
pub unsafe extern "C" fn G_3a3c98(c: *mut Cpu) {
    let this = (*c).x[0];
    let (mutex, head, current) = (this + 0x50, this + 0x1498, this + 0x14a8);
    let flag = || r32(EVENT_FLAG) as u64;
    loop {
        call(c, WAIT_FLAG, &[flag(), 1, 1, 0, 0]);
        loop {
            call(c, LOCK, &[mutex]);
            let mut request = r64(current);
            if request == 0 && r64(head) != head {
                request = r64(head);
                w64(current, request);
            }
            if request == 0 {
                call(c, CLEAR_FLAG, &[flag(), !1u32 as u64]);
                break;
            }
            let size = r32(request + 0x2c) as u64;
            let mut read = 0;
            if size != 0 {
                let file = r64(request + 0x20);
                let offset = r32(request + 0x28) as i32 as i64 as u64;
                let device = r64(r64(file + 0x10));
                call_ptr(c, r64(r64(device) + 0x20), &[device, offset]);
                let buffer = r64(r64(current) + 0x18);
                read = call(c, FILE_READ, &[r64(file + 0x10), buffer, size]).0 as u32;
            }
            let request = r64(current);
            w32(request + 0x30, read);
            w32(request + 0x2c, 0);
            w32(request + 0x3c, read);
            let (next, previous) = (r64(request), r64(request + 8));
            w64(next + 8, previous);
            w64(previous, next);
            w64(request, 0);
            let callback = r64(request + 0x48);
            if callback != 0 {
                call(c, UNLOCK, &[mutex]);
                call_ptr(c, callback, &[request]);
                call(c, LOCK, &[mutex]);
            }
            w64(current, 0);
            if r64(head) == head {
                call(c, CLEAR_FLAG, &[flag(), !1u32 as u64]);
                break;
            }
            call(c, UNLOCK, &[mutex]);
            call(c, SET_FLAG, &[flag(), 2]);
        }
        call(c, UNLOCK, &[mutex]);
        call(c, SET_FLAG, &[flag(), 2]);
    }
}
