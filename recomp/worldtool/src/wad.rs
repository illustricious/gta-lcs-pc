//! Read-only access to data_main.wad (same layout as tools/wad.py and rt/mods.c).
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};

pub struct Wad {
    f: File,
    entries: HashMap<u32, (u64, u64)>,
}

/// CRC-32 without the final XOR of the lower-case path.
pub fn key(path: &str) -> u32 {
    let mut h = u32::MAX;
    for b in path.bytes() {
        h ^= b.to_ascii_lowercase() as u32;
        for _ in 0..8 {
            h = (h >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(h & 1));
        }
    }
    h
}

impl Wad {
    pub fn open(path: &str) -> io::Result<Wad> {
        let mut w = Wad { f: File::open(path)?, entries: HashMap::new() };
        if w.read(0, 4)? != b"DAWL" {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "not a WAD"));
        }
        let dirs = crate::u32le(&w.read(2048, 4)?, 0) as u64;
        let pos = 2052 + 8 * dirs;
        let count = crate::u32le(&w.read(pos, 4)?, 0) as usize;
        let table = w.read(pos + 4, count * 48)?;
        for e in table.chunks_exact(48) {
            w.entries.insert(crate::u32le(e, 0), (crate::u64le(e, 16), crate::u64le(e, 24)));
        }
        Ok(w)
    }

    fn read(&mut self, offset: u64, size: usize) -> io::Result<Vec<u8>> {
        let mut d = vec![0; size];
        self.f.seek(SeekFrom::Start(offset))?;
        self.f.read_exact(&mut d)?;
        for (i, b) in d.iter_mut().enumerate() {
            *b ^= if (offset + i as u64) & 1 != 0 { 0x66 } else { 0xaf };
        }
        Ok(d)
    }

    pub fn has(&self, hash: u32) -> bool {
        self.entries.contains_key(&hash)
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    /// (hash, offset, size) of every file.
    pub fn list(&self) -> Vec<(u32, u64, u64)> {
        self.entries.iter().map(|(&h, &(o, s))| (h, o, s)).collect()
    }

    pub fn read_entry(&mut self, offset: u64, size: u64) -> io::Result<Vec<u8>> {
        self.read(offset, size as usize)
    }

    pub fn get(&mut self, path: &str) -> io::Result<Vec<u8>> {
        let &(offset, size) = self
            .entries
            .get(&key(path))
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, path.to_string()))?;
        self.read(offset, size as usize)
    }
}
