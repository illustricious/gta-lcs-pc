//! The game's own uses of zlib, on miniz_oxide. libpng and the telemetry code still call the translated zlib.

use crate::cpu::Cpu;
use crate::guest::call_ptr;
use crate::mem::*;
use alloc::vec;
use miniz_oxide::deflate::core::{compress, create_comp_flags_from_zip_params, CompressorOxide, TDEFLFlush, TDEFLStatus};
use miniz_oxide::inflate::core::{decompress, inflate_flags, DecompressorOxide};
use miniz_oxide::inflate::TINFLStatus;

const Z_STREAM_END: i64 = 1;
const Z_DATA_ERROR: i64 = -3;
const Z_BUF_ERROR: i64 = -5;
/// The input length the original gives zlib: it does not know the real one, the stream says where it ends.
const INPUT: usize = 0x100_0000;
const CHUNK: usize = 0x40000;

// Inflate(void *out, void *in, unsigned out_size): one zlib stream, all at once; returns what inflate() would
#[no_mangle]
pub unsafe extern "C" fn G_526d78(c: *mut Cpu) {
    let size = (*c).w(2) as usize;
    let out = core::slice::from_raw_parts_mut((*c).x[0] as *mut u8, size);
    let input = core::slice::from_raw_parts((*c).x[1] as *const u8, INPUT);
    let mut state = DecompressorOxide::new();
    let flags = inflate_flags::TINFL_FLAG_PARSE_ZLIB_HEADER
        | inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF
        | inflate_flags::TINFL_FLAG_COMPUTE_ADLER32;
    let result = match decompress(&mut state, input, out, 0, flags).0 {
        TINFLStatus::Done => Z_STREAM_END,
        TINFLStatus::HasMoreOutput => Z_BUF_ERROR,
        _ => Z_DATA_ERROR,
    };
    (*c).x[0] = result as u32 as u64;
}

// Deflate(IFile *in, IFile *out): a zlib stream without compression (level 0); returns its length
#[no_mangle]
pub unsafe extern "C" fn G_3868b4(c: *mut Cpu) {
    let (from, to) = ((*c).x[0], (*c).x[1]);
    let mut input = vec![0u8; CHUNK];
    let mut output = vec![0u8; CHUNK];
    let mut state = CompressorOxide::new(create_comp_flags_from_zip_params(0, 15, 0));
    let (mut at, mut len, mut total) = (0, 0, 0u64);
    let mut flush = TDEFLFlush::None;
    loop {
        if at == len && flush == TDEFLFlush::None {
            // IFile::Read(buffer, bytes)
            len = call_ptr(c, r64(r64(from) + 0x10), &[from, input.as_mut_ptr() as u64, CHUNK as u64]).0 as u32 as usize;
            len = len.min(CHUNK);
            at = 0;
            if len == 0 {
                flush = TDEFLFlush::Finish;
            }
        }
        let (status, used, made) = compress(&mut state, &input[at..len], &mut output, flush);
        at += used;
        if made > 0 {
            // IFile::Write(buffer, bytes)
            call_ptr(c, r64(r64(to) + 0x18), &[to, output.as_ptr() as u64, made as u64]);
            total += made as u64;
        }
        if status != TDEFLStatus::Okay {
            break;
        }
    }
    (*c).x[0] = total;
}
