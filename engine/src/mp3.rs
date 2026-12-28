//! The part of libmpg123 the game uses (MP3Stream and cSampleManager), on the pure Rust decoder nanomp3.
//! It replaces libVendor_mpg123.so: game/mp3.c binds the game's `mpg123_*` imports to these functions.
//!
//! Only the feed interface exists: bytes are pushed with `feed`, 16-bit PCM is pulled with `read`. Frames are cut
//! out here and handed to the decoder one at a time, so nothing depends on look-ahead and a frame that has not
//! arrived completely stays in the buffer.

use core::ffi::c_void;
use core::ptr::{null_mut, write_bytes};
use nanomp3::{DecodeError, Decoder, VbrTag, MAX_SAMPLES_PER_FRAME};

const OK: i32 = 0;
const ERR: i32 = -1;
const NEED_MORE: i32 = -10;
const NEW_FORMAT: i32 = -11;
const ENC_SIGNED_16: i32 = 0xd0;

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, size: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}

pub struct Mp3 {
    dec: Decoder,
    /// Bytes fed and not yet decoded: `buf[pos..len]`.
    buf: *mut u8,
    cap: usize,
    len: usize,
    pos: usize,
    /// Bytes of an ID3v2 tag still to be dropped.
    skip: usize,
    /// The last frame was followed by another one, so the next header can be trusted.
    synced: bool,
    /// Format of the stream, 0 until the first frame was seen.
    rate: u32,
    channels: i32,
    bitrate: u32,
    /// The next read reports the format instead of audio.
    announce: bool,
    /// Gapless playback, from the encoder's `Info` frame: values of `pcm` still to drop at the start, and values
    /// still to hand out before the padding at the end. Jumping around in the file does not change the count, as
    /// in libmpg123.
    trim: usize,
    left: u64,
    pcm: [i16; MAX_SAMPLES_PER_FRAME],
    pcm_pos: usize,
    pcm_len: usize,
}

struct Header {
    /// Length of the whole frame in bytes.
    length: usize,
    rate: u32,
    channels: i32,
    bitrate: u32,
    layer: u8,
}

/// An MPEG audio frame header. Free-format streams are not supported.
fn header(b: &[u8]) -> Option<Header> {
    if b.len() < 4 || b[0] != 0xff || b[1] & 0xe0 != 0xe0 {
        return None;
    }
    let version = (b[1] >> 3) & 3; // 0: MPEG 2.5, 2: MPEG 2, 3: MPEG 1
    let layer = 4 - ((b[1] >> 1) & 3);
    let index = (b[2] >> 4) as usize;
    let rate_index = ((b[2] >> 2) & 3) as usize;
    if version == 1 || layer == 4 || index == 0 || index == 15 || rate_index == 3 {
        return None;
    }
    const V1: [[u16; 15]; 3] = [
        [0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448],
        [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384],
        [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320],
    ];
    const V2: [[u16; 15]; 3] = [
        [0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256],
        [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
        [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
    ];
    let bitrate = if version == 3 { V1 } else { V2 }[layer as usize - 1][index] as u32;
    let rate = [44100u32, 48000, 32000][rate_index] >> [2, 0, 1, 0][version as usize];
    let padding = ((b[2] >> 1) & 1) as u32;
    let length = match layer {
        1 => (12_000 * bitrate / rate + padding) * 4,
        3 if version != 3 => 72_000 * bitrate / rate + padding,
        _ => 144_000 * bitrate / rate + padding,
    };
    Some(Header { length: length as usize, rate, channels: if b[3] >> 6 == 3 { 1 } else { 2 }, bitrate, layer })
}

impl Mp3 {
    fn reset(&mut self) {
        self.dec = Decoder::new();
        (self.len, self.pos, self.skip) = (0, 0, 0);
        (self.synced, self.announce) = (false, false);
        (self.rate, self.channels, self.bitrate) = (0, 0, 0);
        (self.pcm_pos, self.pcm_len) = (0, 0);
        (self.trim, self.left) = (0, u64::MAX);
    }

    /// The first frame of a file may hold no audio but the length and the encoder's delay and padding.
    fn take_info_frame(&mut self, h: &Header) {
        let Some(tag) = VbrTag::parse(&self.data()[..h.length]) else { return };
        self.pos += h.length;
        if let (Some(frames), Some((delay, padding))) = (tag.frames, tag.encoder_delay_padding) {
            // 529: the delay of the decoder itself
            let samples = if h.rate < 32000 { 576 } else { 1152 };
            let total = (frames as u64 * samples).saturating_sub(delay as u64 + padding as u64);
            self.trim = (delay as usize + 529) * h.channels as usize;
            self.left = total * h.channels as u64;
        }
    }

    fn data(&self) -> &[u8] {
        if self.buf.is_null() {
            return &[];
        }
        unsafe { core::slice::from_raw_parts(self.buf.add(self.pos), self.len - self.pos) }
    }

    unsafe fn push(&mut self, bytes: &[u8]) -> bool {
        if self.pos > 0 {
            core::ptr::copy(self.buf.add(self.pos), self.buf, self.len - self.pos);
            self.len -= self.pos;
            self.pos = 0;
        }
        let need = self.len + bytes.len();
        if need > self.cap {
            let cap = need.next_power_of_two().max(0x8000);
            let buf = realloc(self.buf.cast(), cap).cast::<u8>();
            if buf.is_null() {
                return false;
            }
            (self.buf, self.cap) = (buf, cap);
        }
        core::ptr::copy_nonoverlapping(bytes.as_ptr(), self.buf.add(self.len), bytes.len());
        self.len = need;
        true
    }

    /// Move to the next complete frame. `None`: more input is needed.
    fn next_frame(&mut self) -> Option<Header> {
        loop {
            let n = self.skip.min(self.len - self.pos);
            self.pos += n;
            self.skip -= n;
            let data = self.data();
            if self.skip > 0 || data.len() < 10 {
                return None;
            }
            if &data[..3] == b"ID3" {
                let size = data[6..10].iter().fold(0usize, |n, &b| n << 7 | (b & 0x7f) as usize);
                self.skip = 10 + size + if data[5] & 0x10 != 0 { 10 } else { 0 };
                continue;
            }
            let Some(h) = header(data) else {
                self.pos += 1;
                self.synced = false;
                continue;
            };
            if data.len() < h.length {
                return None;
            }
            if !self.synced {
                // a header alone can be a chance match inside audio data: the next one has to agree
                if data.len() < h.length + 4 {
                    return None;
                }
                match header(&data[h.length..]) {
                    Some(next) if next.rate == h.rate && next.layer == h.layer => self.synced = true,
                    _ => {
                        self.pos += 1;
                        continue;
                    }
                }
            }
            return Some(h);
        }
    }

    /// Learn the format from the next frame without decoding it.
    fn probe(&mut self) -> bool {
        if self.rate == 0 {
            let Some(mut h) = self.next_frame() else { return false };
            if h.layer == 3 && VbrTag::parse(&self.data()[..h.length]).is_some() {
                self.take_info_frame(&h);
                let Some(audio) = self.next_frame() else { return false };
                h = audio;
            }
            (self.rate, self.channels, self.bitrate) = (h.rate, h.channels, h.bitrate);
            self.announce = true;
        }
        true
    }

    /// Decode frames until one produces audio. `false`: more input is needed.
    fn decode(&mut self) -> bool {
        while let Some(h) = self.next_frame() {
            let frame = unsafe { core::slice::from_raw_parts(self.buf.add(self.pos), h.length) };
            let (_, result) = self.dec.decode(frame, &mut self.pcm);
            self.pos += h.length;
            self.bitrate = h.bitrate;
            // a frame that needs earlier data (after a jump) comes out as silence, so that time still passes
            let n = match result {
                Ok(info) => Some(info.samples_produced * info.channels.num() as usize),
                Err(DecodeError::ReservoirUnavailable(info)) => {
                    let n = info.samples_produced.max(if h.rate < 32000 { 576 } else { 1152 }) * h.channels as usize;
                    self.pcm[..n].fill(0);
                    Some(n)
                }
                Err(_) => None,
            };
            if let Some(n) = n {
                let start = self.trim.min(n);
                self.trim -= start;
                let kept = ((n - start) as u64).min(self.left) as usize;
                self.left -= kept as u64;
                (self.pcm_pos, self.pcm_len) = (start, start + kept);
                if kept > 0 {
                    return true;
                }
            }
        }
        false
    }

    unsafe fn read(&mut self, out: *mut u8, size: usize, done: &mut usize) -> i32 {
        *done = 0;
        if !self.probe() {
            return NEED_MORE;
        }
        if self.announce {
            self.announce = false;
            return NEW_FORMAT;
        }
        while *done + 2 <= size {
            if self.pcm_pos == self.pcm_len && !self.decode() {
                return NEED_MORE;
            }
            let n = (self.pcm_len - self.pcm_pos).min((size - *done) / 2);
            core::ptr::copy_nonoverlapping(self.pcm.as_ptr().add(self.pcm_pos).cast::<u8>(), out.add(*done), n * 2);
            self.pcm_pos += n;
            *done += n * 2;
        }
        OK
    }
}

#[no_mangle]
pub unsafe extern "C" fn lcs_mp3_new() -> *mut Mp3 {
    let m = malloc(core::mem::size_of::<Mp3>()).cast::<Mp3>();
    if m.is_null() {
        return null_mut();
    }
    write_bytes(m.cast::<u8>(), 0, core::mem::size_of::<Mp3>());
    core::ptr::addr_of_mut!((*m).dec).write(Decoder::new());
    (*m).left = u64::MAX;
    m
}

#[no_mangle]
pub unsafe extern "C" fn lcs_mp3_delete(m: *mut Mp3) {
    if let Some(s) = m.as_ref() {
        free(s.buf.cast());
        free(m.cast());
    }
}

/// mpg123_open_feed and mpg123_feedseek to the start: forget the input and the format.
#[no_mangle]
pub unsafe extern "C" fn lcs_mp3_reset(m: *mut Mp3) -> i32 {
    let Some(m) = m.as_mut() else { return ERR };
    m.reset();
    OK
}

#[no_mangle]
pub unsafe extern "C" fn lcs_mp3_feed(m: *mut Mp3, bytes: *const u8, size: usize) -> i32 {
    let Some(m) = m.as_mut() else { return ERR };
    if size == 0 {
        return OK;
    }
    if bytes.is_null() || !m.push(core::slice::from_raw_parts(bytes, size)) {
        return ERR;
    }
    OK
}

#[no_mangle]
pub unsafe extern "C" fn lcs_mp3_getformat(m: *mut Mp3, rate: *mut i64, channels: *mut i32, encoding: *mut i32) -> i32 {
    let Some(m) = m.as_mut() else { return ERR };
    if !m.probe() {
        return NEED_MORE;
    }
    m.announce = false;
    if !rate.is_null() {
        rate.write_unaligned(m.rate as i64);
    }
    if !channels.is_null() {
        channels.write_unaligned(m.channels);
    }
    if !encoding.is_null() {
        encoding.write_unaligned(ENC_SIGNED_16);
    }
    OK
}

/// Bitrate of the current frame in kbit/s, 0 before the first one.
#[no_mangle]
pub unsafe extern "C" fn lcs_mp3_bitrate(m: *mut Mp3) -> i32 {
    match m.as_mut() {
        Some(m) => if m.probe() { m.bitrate as i32 } else { 0 },
        None => 0,
    }
}

#[no_mangle]
pub unsafe extern "C" fn lcs_mp3_read(m: *mut Mp3, out: *mut u8, size: usize, done: *mut usize) -> i32 {
    let mut n = 0;
    let result = match m.as_mut() {
        Some(m) if !out.is_null() => m.read(out, size, &mut n),
        _ => ERR,
    };
    if !done.is_null() {
        done.write_unaligned(n);
    }
    result
}
