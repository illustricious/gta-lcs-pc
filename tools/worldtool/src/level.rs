//! A level of the streamed city: `models/<name>.lvz` (zlib: level header and the table of sector headers) and
//! `models/<name>.img` (the sector chunks). Offsets inside a chunk count from the start of its 32-byte header;
//! for a sector that header lives in the .lvz and the .img holds only what follows it.
use crate::{u16le, u32le, u64le};

pub const LEVELS: [&str; 4] = ["indust", "commer", "suburb", "underg"];
pub const ROWS: usize = 46;
pub const HEADER: usize = 32;
pub const INSTANCE: usize = 0x78;
pub const LISTS: usize = 7;
const MAGIC: u32 = 0x5752_4c44; // "WRLD"

#[derive(Clone, Copy)]
pub struct Cell {
    pub x: u32,
    pub y: u32,
    /// Offset of the sector's chunk header in the inflated .lvz.
    pub header: usize,
    pub size: usize,
    pub img_offset: usize,
}

pub struct Level {
    pub data: Vec<u8>,
    pub img: Vec<u8>,
    pub cells: Vec<Cell>,
}

pub struct Sector {
    /// The whole chunk, with 32 zero bytes in place of the header so that offsets index it directly.
    pub chunk: Vec<u8>,
    /// (offset of the resource data in the chunk, resource id)
    pub resources: Vec<(usize, u32)>,
    /// Offsets of the instance list boundaries.
    pub lists: [usize; LISTS + 1],
}

impl Sector {
    pub fn count(&self, list: usize) -> usize {
        (self.lists[list + 1] - self.lists[list]) / INSTANCE
    }
}

impl Level {
    pub fn parse(lvz: &[u8], img: Vec<u8>) -> Result<Level, String> {
        let data = miniz_oxide::inflate::decompress_to_vec_zlib(lvz).map_err(|e| format!("inflate: {e:?}"))?;
        if data.len() < 0x500 || u32le(&data, 0) != MAGIC {
            return Err("not a WRLD chunk".into());
        }
        let row = |y: usize| (u64le(&data, 0x28 + 16 * y) as usize, u32le(&data, 0x30 + 16 * y));
        let mut cells = Vec::new();
        for y in 0..ROWS {
            let (start, first_x) = row(y);
            let end = row(y + 1).0;
            if end < start || end > data.len() || (end - start) % HEADER != 0 {
                return Err(format!("bad sector row {y}"));
            }
            for (i, header) in (start..end).step_by(HEADER).enumerate() {
                if u32le(&data, header) != MAGIC {
                    continue;
                }
                let size = u32le(&data, header + 8) as usize;
                let img_offset = u32le(&data, header + 0x18) as usize;
                if size < HEADER || img_offset + size - HEADER > img.len() {
                    return Err(format!("sector {},{y} outside the .img", first_x as usize + i));
                }
                cells.push(Cell { x: first_x + i as u32, y: y as u32, header, size, img_offset });
            }
        }
        Ok(Level { data, img, cells })
    }

    /// Put a sector chunk (without header) at the end of the .img and point the header at `header` to it.
    /// Every cell sharing the old data keeps its own header, so only this one changes.
    pub fn append(&mut self, header: usize, payload: &[u8]) {
        let offset = self.img.len().next_multiple_of(2048);
        assert!(offset + payload.len() < u32::MAX as usize, "the .img outgrew 4 GiB; use a smaller radius");
        self.img.resize(offset, 0);
        self.img.extend_from_slice(payload);
        self.img.resize(self.img.len().next_multiple_of(2048), 0);
        let size = (payload.len() + HEADER) as u32;
        self.data[header + 8..header + 12].copy_from_slice(&size.to_le_bytes());
        self.data[header + 0x18..header + 0x1c].copy_from_slice(&(offset as u32).to_le_bytes());
    }

    pub fn sector(&self, c: &Cell) -> Result<Sector, String> {
        let mut chunk = vec![0; HEADER];
        chunk.extend_from_slice(&self.img[c.img_offset..c.img_offset + c.size - HEADER]);
        let bad = || format!("bad sector {},{}", c.x, c.y);
        if chunk.len() < 0x70 {
            return Err(bad());
        }
        let table = u64le(&chunk, 0x20) as usize;
        let count = u16le(&chunk, 0x28) as usize;
        let mut lists = [0; LISTS + 1];
        for (i, l) in lists.iter_mut().enumerate() {
            *l = u64le(&chunk, 0x30 + 8 * i) as usize;
        }
        let ordered = lists.windows(2).all(|w| w[0] <= w[1] && (w[1] - w[0]) % INSTANCE == 0);
        if !ordered || lists[LISTS] > chunk.len() || table + 16 * count > chunk.len() {
            return Err(bad());
        }
        let resources =
            (0..count).map(|i| (u64le(&chunk, table + 16 * i) as usize, u32le(&chunk, table + 16 * i + 8))).collect();
        Ok(Sector { chunk, resources, lists })
    }
}
