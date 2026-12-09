//! Host tool for the streamed city data (see ../LOD_PLAN.md).
//!
//!   worldtool install <data_main.wad> <mods folder> <libGame.so> [lod]   (what the installer runs)
//!   worldtool slim <data_main.wad> <new wad> <unpacked folder>   (WAD without the files that are loose)
//!   worldtool unpack <data_main.wad> <out folder> <libGame.so> [all]   (loose files, see unpack.rs)
//!   worldtool dump <data_main.wad> [level x y]
//!   worldtool roundtrip <data_main.wad> <mod folder> <level> [x y]
//!   worldtool rebake <data_main.wad> <mod folder> <level> <radius> [x y]
//!
//! `rebake` merges into each cell the detail of the cells within `radius` units (see rebake.rs).
//! `roundtrip` rewrites a level unchanged. With a cell, that sector chunk is moved to the end of the .img and its old
//! bytes are zeroed, so a game that still draws the cell proves it read the rewritten files.
mod level;
mod rebake;
mod slim;
mod unpack;
mod wad;

pub fn u16le(d: &[u8], o: usize) -> u16 {
    u16::from_le_bytes(d[o..o + 2].try_into().unwrap())
}
pub fn u32le(d: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(d[o..o + 4].try_into().unwrap())
}
pub fn u64le(d: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(d[o..o + 8].try_into().unwrap())
}

fn load(wad: &mut wad::Wad, name: &str) -> Result<level::Level, String> {
    let lvz = wad.get(&format!("models/{name}.lvz")).map_err(|e| e.to_string())?;
    let img = wad.get(&format!("models/{name}.img")).map_err(|e| e.to_string())?;
    level::Level::parse(&lvz, img)
}

fn dump(wad_path: &str, only: &[String]) -> Result<(), String> {
    let mut wad = wad::Wad::open(wad_path).map_err(|e| e.to_string())?;
    for name in level::LEVELS {
        if only.first().is_some_and(|n| n != name) {
            continue;
        }
        let l = load(&mut wad, name)?;
        println!("{name}: {} cells, header {} bytes, img {} bytes", l.cells.len(), l.data.len(), l.img.len());
        let mut max = 0;
        for c in &l.cells {
            let s = l.sector(c)?;
            max = max.max(c.size);
            if only.len() == 3 && (only[1] != c.x.to_string() || only[2] != c.y.to_string()) {
                continue;
            }
            let counts: Vec<usize> = (0..level::LISTS).map(|i| s.count(i)).collect();
            println!("  cell {},{}: {} bytes, {} resources, lists {:?}", c.x, c.y, c.size, s.resources.len(), counts);
        }
        println!("{name}: largest sector {max} bytes");
    }
    Ok(())
}

/// Write `models/<name>.lvz` and `.img` under `out`. The .lvz uses stored blocks like the shipped one: the game
/// inflates it in place, from the end of the destination buffer.
pub fn save(out: &str, name: &str, l: &level::Level) -> Result<(), String> {
    let dir = std::path::Path::new(out).join("models");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let lvz = miniz_oxide::deflate::compress_to_vec_zlib(&l.data, 0);
    std::fs::write(dir.join(format!("{name}.lvz")), &lvz).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(format!("{name}.img")), &l.img).map_err(|e| e.to_string())?;
    println!("{name}: wrote .lvz {} bytes, .img {} bytes", lvz.len(), l.img.len());
    Ok(())
}

fn roundtrip(wad_path: &str, out: &str, name: &str, cell: &[String]) -> Result<(), String> {
    let mut wad = wad::Wad::open(wad_path).map_err(|e| e.to_string())?;
    let mut l = load(&mut wad, name)?;
    if cell.len() == 2 {
        let c = *l
            .cells
            .iter()
            .find(|c| cell[0] == c.x.to_string() && cell[1] == c.y.to_string())
            .ok_or("no such cell")?;
        let old = c.img_offset..c.img_offset + c.size - level::HEADER;
        let chunk = l.img[old.clone()].to_vec();
        l.img[old].fill(0);
        l.append(c.header, &chunk);
        println!("moved cell {},{}", c.x, c.y);
    }
    save(out, name, &l)
}

fn bake(wad_path: &str, out: &str, name: &str, radius: &str, cell: &[String]) -> Result<(), String> {
    let mut wad = wad::Wad::open(wad_path).map_err(|e| e.to_string())?;
    let source = load(&mut wad, name)?;
    let mut result = level::Level { data: source.data.clone(), img: source.img.clone(), cells: source.cells.clone() };
    let radius: f32 = radius.parse().map_err(|_| "bad radius")?;
    let (mut n, mut max, mut added, mut dropped) = (0, 0, 0, 0);
    for c in &source.cells {
        if cell.len() == 2 && (cell[0] != c.x.to_string() || cell[1] != c.y.to_string()) {
            continue;
        }
        let r = rebake::cell(&source, &mut result, c, radius)?;
        if cell.len() == 2 {
            println!("cell {},{}: {} bytes, {} resources, +{} instances, -{} LOD", c.x, c.y, r.size, r.resources, r.added, r.dropped);
        }
        (n, max, added, dropped) = (n + 1, max.max(r.size), added + r.added, dropped + r.dropped);
    }
    println!("{name}: {n} cells, largest {max} bytes, +{added} instances, -{dropped} LOD");
    save(out, name, &result)
}

/// What the installer runs: unpack the WAD into `<mods>/game` (loose files, see unpack.rs) and, with `lod`, bake the
/// three islands into it (they replace the unpacked originals). Written to a folder the game ignores (leading `_`) and
/// renamed at the end, so an interrupted run leaves no half-made mod.
fn install(wad_path: &str, mods: &str, library: &str, lod: bool) -> Result<(), String> {
    if std::fs::metadata(wad_path).map_err(|e| e.to_string())?.len() < 1_200_000_000 {
        return Err("this WAD has already been slimmed down; reinstall the game data first".into());
    }
    let mods = std::path::Path::new(mods);
    let (tmp, done) = (mods.join("_game.tmp"), mods.join("game"));
    for dir in [&tmp, &done, &mods.join("lod")] {
        if dir.exists() {
            std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
        }
    }
    let out = tmp.to_str().ok_or("unsupported folder name")?;
    println!("Unpacking the game files ...");
    unpack::unpack(wad_path, out, library, false)?;
    if lod {
        for (i, name) in level::LEVELS.iter().take(3).enumerate() {
            println!("Building the detailed world, island {} of 3 ...", i + 1);
            bake(wad_path, out, name, "310", &[])?;
        }
    }
    std::fs::rename(&tmp, &done).map_err(|e| e.to_string())?;
    // the WAD no longer needs the files that are loose now
    let slimmed = format!("{wad_path}.slim");
    slim::slim(wad_path, &slimmed, done.to_str().ok_or("unsupported folder name")?)?;
    std::fs::rename(&slimmed, wad_path).map_err(|e| e.to_string())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("dump") if args.len() >= 2 => dump(&args[1], &args[2..]),
        Some("roundtrip") if args.len() >= 4 => roundtrip(&args[1], &args[2], &args[3], &args[4..]),
        Some("unpack") if args.len() >= 4 => unpack::unpack(&args[1], &args[2], &args[3], args.get(4).is_some_and(|a| a == "all")),
        Some("install") if args.len() >= 4 => install(&args[1], &args[2], &args[3], args.get(4).is_some_and(|a| a == "lod")),
        Some("slim") if args.len() == 4 => slim::slim(&args[1], &args[2], &args[3]),
        Some("rebake") if args.len() >= 5 => bake(&args[1], &args[2], &args[3], &args[4], &args[5..]),
        _ => Err("usage: worldtool dump|roundtrip|rebake <data_main.wad> ... (see main.rs)".into()),
    };
    if let Err(e) = result {
        eprintln!("worldtool: {e}");
        std::process::exit(1);
    }
}
