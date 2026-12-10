//! Rewrite data_main.wad without the files that now exist as loose files.
//!
//! Every entry stays in the table (the game's mod loader looks them up there), but the ones listed in `INDEX.csv` with
//! a loose path get size 0 and no data. The result only works together with the loose files, so the installer does
//! this last, for its own copy of the WAD.
use crate::wad::Wad;
use std::collections::HashSet;
use std::fs;
use std::io::Write;

const ALIGN: u64 = 16;

fn crypt(d: &mut [u8], offset: u64) {
    for (i, b) in d.iter_mut().enumerate() {
        *b ^= if (offset + i as u64) & 1 != 0 { 0x66 } else { 0xaf };
    }
}

pub fn slim(wad_in: &str, wad_out: &str, loose: &str) -> Result<(), String> {
    // hashes of the files that are loose and really on disk
    let index = fs::read_to_string(format!("{loose}/INDEX.csv")).map_err(|e| format!("INDEX.csv: {e}"))?;
    let mut gone = HashSet::new();
    for line in index.lines().skip(1) {
        let f: Vec<&str> = line.splitn(4, ',').collect();
        if f.len() == 4 && !f[3].starts_with('(') && std::path::Path::new(&format!("{loose}/{}", f[3])).is_file() {
            gone.insert(u32::from_str_radix(f[0], 16).map_err(|_| "bad INDEX.csv")?);
        }
    }

    let mut wad = Wad::open(wad_in).map_err(|e| e.to_string())?;
    let dirs = crate::u32le(&wad.read_entry(2048, 4).map_err(|e| e.to_string())?, 0) as u64;
    let table = 2052 + 8 * dirs + 4;
    let count = wad.count();
    let mut fat = wad.read_entry(table, (count * 48) as u64).map_err(|e| e.to_string())?;
    let first = (0..count).map(|i| crate::u64le(&fat, i * 48 + 16)).min().ok_or("empty WAD")?;
    if first < table + (count * 48) as u64 {
        return Err("unexpected WAD layout".into());
    }
    let mut head = wad.read_entry(0, first).map_err(|e| e.to_string())?;

    let tmp = format!("{wad_out}.tmp");
    let mut out = fs::File::create(&tmp).map_err(|e| e.to_string())?;
    out.write_all(&vec![0; first as usize]).map_err(|e| e.to_string())?; // the table is written last
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by_key(|&i| crate::u64le(&fat, i * 48 + 16));
    let mut pos = first;
    let (mut kept, mut dropped) = (0u64, 0u64);
    for i in order {
        let e = &mut fat[i * 48..i * 48 + 48];
        let (hash, off, size) = (crate::u32le(e, 0), crate::u64le(e, 16), crate::u64le(e, 24));
        let new_off = pos;
        if gone.contains(&hash) {
            e[24..32].copy_from_slice(&0u64.to_le_bytes());
            e[32..40].copy_from_slice(&0u64.to_le_bytes());
            e[16..24].copy_from_slice(&first.to_le_bytes());
            dropped += size;
            continue;
        }
        let mut data = wad.read_entry(off, size).map_err(|e| e.to_string())?;
        crypt(&mut data, new_off);
        out.write_all(&data).map_err(|e| e.to_string())?;
        pos = (new_off + size).next_multiple_of(ALIGN);
        out.write_all(&vec![0; (pos - new_off - size) as usize]).map_err(|e| e.to_string())?;
        e[16..24].copy_from_slice(&new_off.to_le_bytes());
        kept += size;
    }
    head[table as usize..table as usize + count * 48].copy_from_slice(&fat);
    crypt(&mut head, 0);
    use std::io::{Seek, SeekFrom};
    out.seek(SeekFrom::Start(0)).and_then(|_| out.write_all(&head)).map_err(|e| e.to_string())?;
    drop(out);
    fs::rename(&tmp, wad_out).map_err(|e| e.to_string())?;
    println!("slim WAD: {:.0} MB kept, {:.0} MB now only loose", kept as f64 / 1e6, dropped as f64 / 1e6);
    Ok(())
}
