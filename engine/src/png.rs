//! prepareForUploadPNG: the only user of libpng in the game, on the Rust decoder zune-png instead. The output is what
//! libpng's simplified API gave for PNG_FORMAT_RGBA: 8 bits per channel, top row first.

use crate::cpu::Cpu;
use crate::guest::call;
use crate::mem::*;
use zune_core::bytestream::ZCursor;
use zune_core::options::DecoderOptions;
use zune_png::PngDecoder;

const NEW_ARRAY: u64 = 0x7c9150; // operator new[] (PLT)
const DELETE_ARRAY: u64 = 0x7c90b0; // operator delete[] (PLT)

/// The task: +4 size of the file (then of the result), +8 file, +0x14 size of the pixels, +0x18 pixel buffer,
/// +0x20 its capacity, +0x28 the texture's upload description.
unsafe fn reserve(c: *mut Cpu, task: u64, bytes: u32) -> u64 {
    if bytes > r32(task + 0x20) {
        let old = r64(task + 0x18);
        w32(task + 0x20, bytes);
        w64(task + 0x18, call(c, NEW_ARRAY, &[bytes as u64]).0);
        if old != 0 {
            call(c, DELETE_ARRAY, &[old]);
        }
    }
    r64(task + 0x18)
}

#[no_mangle]
pub unsafe extern "C" fn G_598310(c: *mut Cpu) {
    let task = (*c).x[0];
    let (fallback, keep_header) = ((*c).w(1) & 1 != 0, (*c).w(2) != 0);
    let size = r32(task + 4);
    let info = r64(task + 0x28);
    if size == 0 {
        if fallback {
            // a single magenta pixel
            w64(info + 0xa, r64(G + 0x232a08));
            w32(task + 0x14, 4);
            let pixel = reserve(c, task, 4);
            w32(pixel, 0xffff00ff);
            w64(info + 0x30, pixel);
            w32(task + 4, r32(task + 0x14));
        }
        return;
    }
    let file = core::slice::from_raw_parts(r64(task + 8) as *const u8, size as usize);
    let options = DecoderOptions::default().png_set_strip_to_8bit(true).png_set_add_alpha_channel(true);
    let mut png = PngDecoder::new_with_options(ZCursor::new(file), options);
    let header = png.decode_headers();
    let (Ok(()), Some((width, height))) = (header, png.dimensions()) else {
        w32(task + 4, 0);
        return;
    };
    let bytes = (width * height * 4) as u32;
    w32(task + 0x14, bytes);
    let pixels = reserve(c, task, bytes);
    let out = core::slice::from_raw_parts_mut(pixels as *mut u8, bytes as usize);
    let decoded = png.output_buffer_size().unwrap_or(0);
    if decoded == out.len() {
        let _ = png.decode_into(out);
    } else if decoded == out.len() / 2 && png.decode_into(&mut out[..decoded]).is_ok() {
        // grey and alpha: spread to four channels, from the end so that nothing is overwritten early
        for i in (0..width * height).rev() {
            let (grey, alpha) = (out[2 * i], out[2 * i + 1]);
            out[4 * i..4 * i + 4].copy_from_slice(&[grey, grey, grey, alpha]);
        }
    }
    if !keep_header {
        w16(info + 0xa, width as u16);
        w16(info + 0xc, height as u16);
        w32(info + 0xe, 0x1908_0001); // one level, GL_RGBA
    }
    w64(info + 0x30, pixels);
}
