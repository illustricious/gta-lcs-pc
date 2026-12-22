//! Texture data conversion to RGBA8. Metal on Intel Macs has no ETC1 and the 16-bit formats differ, so everything the
//! game uploads is expanded on the CPU. Row order is kept (GL row t=0 is Metal row v=0).

pub const RGBA: u32 = 0x1908;
pub const RGB: u32 = 0x1907;
pub const ALPHA: u32 = 0x1906;
pub const LUMINANCE: u32 = 0x1909;
pub const LUMINANCE_ALPHA: u32 = 0x190A;
pub const UNSIGNED_BYTE: u32 = 0x1401;
pub const US_4444: u32 = 0x8033;
pub const US_5551: u32 = 0x8034;
pub const US_565: u32 = 0x8363;
pub const ETC1_RGB8: u32 = 0x8D64;

/// Uncompressed GL pixels -> tightly packed RGBA8. `align` is GL_UNPACK_ALIGNMENT.
///
/// # Safety
/// `src` must hold `h` rows of `w` pixels in the given format.
pub unsafe fn to_rgba8(src: *const u8, w: usize, h: usize, format: u32, kind: u32, align: usize) -> Option<Vec<u8>> {
    let bpp = match (format, kind) {
        (RGBA, UNSIGNED_BYTE) => 4,
        (RGB, UNSIGNED_BYTE) => 3,
        (ALPHA | LUMINANCE, UNSIGNED_BYTE) => 1,
        (LUMINANCE_ALPHA, UNSIGNED_BYTE) => 2,
        (RGBA, US_4444 | US_5551) | (RGB, US_565) => 2,
        _ => return None,
    };
    let stride = (w * bpp).div_ceil(align.max(1)) * align.max(1);
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        let row = std::slice::from_raw_parts(src.add(y * stride), w * bpp);
        for x in 0..w {
            let p = &row[x * bpp..x * bpp + bpp];
            let short = || u16::from_le_bytes([p[0], p[1]]);
            let wide = |v: u16, bits: u32| -> u8 { ((v as u32 * 255 + ((1 << bits) - 1) / 2) / ((1 << bits) - 1)) as u8 };
            let px: [u8; 4] = match (format, kind) {
                (RGBA, UNSIGNED_BYTE) => [p[0], p[1], p[2], p[3]],
                (RGB, UNSIGNED_BYTE) => [p[0], p[1], p[2], 255],
                (ALPHA, _) => [0, 0, 0, p[0]],
                (LUMINANCE, _) => [p[0], p[0], p[0], 255],
                (LUMINANCE_ALPHA, _) => [p[0], p[0], p[0], p[1]],
                (_, US_4444) => { let v = short(); [wide(v >> 12, 4), wide(v >> 8 & 15, 4), wide(v >> 4 & 15, 4), wide(v & 15, 4)] }
                (_, US_5551) => { let v = short(); [wide(v >> 11, 5), wide(v >> 6 & 31, 5), wide(v >> 1 & 31, 5), wide(v & 1, 1)] }
                _ => { let v = short(); [wide(v >> 11, 5), wide(v >> 5 & 63, 6), wide(v & 31, 5), 255] }
            };
            out[(y * w + x) * 4..][..4].copy_from_slice(&px);
        }
    }
    Some(out)
}

const MODIFIERS: [[i32; 4]; 8] = [
    [2, 8, -2, -8], [5, 17, -5, -17], [9, 29, -9, -29], [13, 42, -13, -42],
    [18, 60, -18, -60], [24, 80, -24, -80], [33, 106, -33, -106], [47, 183, -47, -183],
];

/// OES_compressed_ETC1_RGB8_texture -> RGBA8.
pub fn etc1_to_rgba8(data: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![255u8; w * h * 4];
    let blocks_x = w.div_ceil(4);
    for (n, b) in data.chunks_exact(8).take(blocks_x * h.div_ceil(4)).enumerate() {
        let (bx, by) = (n % blocks_x * 4, n / blocks_x * 4);
        let diff = b[3] & 2 != 0;
        let flip = b[3] & 1 != 0;
        let mut base = [[0i32; 3]; 2];
        for c in 0..3 {
            if diff {
                let first = (b[c] >> 3) as i32;
                let delta = (((b[c] & 7) as i32) << 29) >> 29;
                let second = (first + delta) & 31;
                base[0][c] = first << 3 | first >> 2;
                base[1][c] = second << 3 | second >> 2;
            } else {
                base[0][c] = (b[c] >> 4) as i32 * 17;
                base[1][c] = (b[c] & 15) as i32 * 17;
            }
        }
        let table = [(b[3] >> 5) as usize, (b[3] >> 2 & 7) as usize];
        let bits = u32::from_be_bytes([b[4], b[5], b[6], b[7]]);
        for x in 0..4 {
            for y in 0..4 {
                if bx + x >= w || by + y >= h { continue; }
                let i = x * 4 + y; // pixels are stored column by column
                let index = ((bits >> (16 + i) & 1) << 1 | (bits >> i & 1)) as usize;
                let half = if flip { (y >= 2) as usize } else { (x >= 2) as usize };
                let m = MODIFIERS[table[half]][index];
                let at = ((by + y) * w + bx + x) * 4;
                for c in 0..3 { out[at + c] = (base[half][c] + m).clamp(0, 255) as u8; }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etc1_individual_and_differential_blocks() {
        // individual mode, left base 0xF, right base 0x0, table 0, all indices 0 (+2)
        let out = etc1_to_rgba8(&[0xF0, 0xF0, 0xF0, 0x00, 0, 0, 0, 0], 4, 4);
        assert_eq!(&out[0..4], &[255, 255, 255, 255]);
        assert_eq!(&out[2 * 4..3 * 4], &[2, 2, 2, 255]);
        // differential mode: base 16 (= 132), delta -1 (= 123), flipped, table 0, pixel 0 index 3 (-8)
        let out = etc1_to_rgba8(&[0x87, 0x87, 0x87, 0x03, 0, 1, 0, 1], 4, 4);
        assert_eq!(&out[0..3], &[124, 124, 124]);
        assert_eq!(&out[4 * 4..4 * 4 + 3], &[134, 134, 134]);
        assert_eq!(&out[2 * 4 * 4..2 * 4 * 4 + 3], &[125, 125, 125]);
    }

    #[test]
    fn packed_formats_expand_to_full_range() {
        let v = [0xFFFFu16, 0xF00F];
        let out = unsafe { to_rgba8(v.as_ptr().cast(), 2, 1, RGBA, US_4444, 1) }.unwrap();
        assert_eq!(out, [255, 255, 255, 255, 255, 0, 0, 255]);
    }
}
