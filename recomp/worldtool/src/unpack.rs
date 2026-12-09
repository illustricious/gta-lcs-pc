//! Unpack data_main.wad into loose files.
//!
//! The WAD stores no names, only a CRC of each path, so a file gets its real path only when a string in libGame.so (or
//! in a text file found that way) hashes to it. The rest go to `unnamed/<kind>/h_<hash>.<ext>`, with the kind guessed
//! from the first bytes. The game's mod loader (rt/mods.c) accepts both: a real path, or `h_<8 hex digits>` as the file
//! name, whatever folder it sits in. `INDEX.csv` lists every file.
//!
//! The thousands of small streamed model and texture pieces (kind `stream`, about 57 KB each) stay in the WAD unless
//! `all` is given; the game reads those from the WAD as before, and everything else from the loose files.
use crate::wad::{key, Wad};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::Path;

const TEXT_EXT: [&str; 7] = [".dat", ".ide", ".cfg", ".txt", ".csv", ".zon", ".ipl"];

/// (folder, extension) for a file, from its first bytes.
fn kind(d: &[u8]) -> (&'static str, &'static str) {
    let starts = |m: &[u8]| d.starts_with(m);
    if starts(b"ID3") || starts(&[0xff, 0xfb]) {
        ("audio", "mp3")
    } else if starts(b"OggS") {
        ("audio", "ogg")
    } else if starts(b"RIFF") {
        ("audio", "wav")
    } else if starts(b"\x89PNG") {
        ("images", "png")
    } else if starts(&[0xff, 0xd8, 0xff]) {
        ("images", "jpg")
    } else if starts(b"ANPK") {
        ("anim", "anpk")
    } else if starts(b"TABL") {
        ("tables", "tabl")
    } else if starts(b"COLL") {
        ("collision", "coll")
    } else if starts(&[0x78, 0x01]) || starts(&[0x78, 0x9c]) || starts(&[0x78, 0xda]) {
        ("world", "lvz")
    } else if starts(&[0x34, 0, 0, 0]) {
        ("stream", "chunk")
    } else if !d.is_empty() && d.iter().take(16).all(|&c| (32..127).contains(&c) || matches!(c, 9 | 10 | 13)) {
        ("text", "txt")
    } else {
        ("other", "bin")
    }
}

/// Every path-like string in `data`: runs of name characters containing `.xxx`, plus the part after each slash.
fn candidates(data: &[u8], out: &mut HashSet<String>) {
    let ok = |c: u8| c.is_ascii_alphanumeric() || b"_-./\\".contains(&c);
    let mut i = 0;
    while i < data.len() {
        if !ok(data[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < data.len() && ok(data[i]) {
            i += 1;
        }
        let run = &data[start..i];
        if run.len() > 160 {
            continue;
        }
        let has_ext = run.iter().enumerate().any(|(j, &c)| {
            c == b'.' && (2..=4).contains(&(run.len() - j - 1)) && run[j + 1..].iter().all(|c| c.is_ascii_alphanumeric())
        });
        if !has_ext {
            continue;
        }
        let s = String::from_utf8_lossy(run).replace('\\', "/").to_lowercase();
        let s = s.trim_start_matches(['.', '/']);
        let mut from = 0;
        loop {
            if s.len() - from <= 80 {
                out.insert(s[from..].to_string());
            }
            match s[from..].find('/') {
                Some(p) => from += p + 1,
                None => break,
            }
        }
    }
}

/// hash -> path, for every file name that can be recovered.
fn names(wad: &mut Wad, library: &str) -> Result<HashMap<u32, String>, String> {
    let mut found: HashMap<u32, String> = HashMap::new();
    let mut todo = vec![fs::read(library).map_err(|e| format!("{library}: {e}"))?];
    while let Some(buf) = todo.pop() {
        let mut set = HashSet::new();
        candidates(&buf, &mut set);
        for raw in set {
            for name in [raw.clone(), format!("data/{raw}"), format!("models/{raw}")] {
                let h = key(&name);
                if wad.has(h) && !found.contains_key(&h) {
                    if TEXT_EXT.iter().any(|e| name.ends_with(e)) {
                        todo.push(wad.get(&name).map_err(|e| e.to_string())?);
                    }
                    found.insert(h, name);
                }
            }
        }
    }
    Ok(found)
}

pub fn unpack(wad_path: &str, out: &str, library: &str, all: bool) -> Result<(), String> {
    let mut wad = Wad::open(wad_path).map_err(|e| e.to_string())?;
    let names = names(&mut wad, library)?;
    println!("{} of {} names recovered", names.len(), wad.count());
    let out = Path::new(out);
    let mut index = String::from("hash,size,kind,path\n");
    let mut files = wad.list();
    files.sort_by_key(|f| f.1); // in WAD order: one pass over the file
    let (mut named, mut bytes, mut kept) = (0, 0u64, 0);
    for (h, off, size) in files {
        let data = wad.read_entry(off, size).map_err(|e| e.to_string())?;
        let (folder, ext) = kind(&data);
        if folder == "stream" && !all && !names.contains_key(&h) {
            index.push_str(&format!("{h:08x},{size},{folder},(stays in the WAD)\n"));
            kept += 1;
            continue;
        }
        let rel = match names.get(&h) {
            Some(n) => {
                named += 1;
                n.clone()
            }
            None => format!("unnamed/{folder}/h_{h:08x}.{ext}"),
        };
        let path = out.join(&rel);
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(&path, &data).map_err(|e| format!("{}: {e}", path.display()))?;
        index.push_str(&format!("{h:08x},{size},{folder},{rel}\n"));
        bytes += size;
    }
    fs::File::create(out.join("INDEX.csv")).and_then(|mut f| f.write_all(index.as_bytes())).map_err(|e| e.to_string())?;
    let loose = index.lines().count() - 1 - kept;
    println!("{loose} loose files ({named} with their real name), {kept} stream pieces left in the WAD, {:.0} MB written", bytes as f64 / 1e6);
    Ok(())
}
