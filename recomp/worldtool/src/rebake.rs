//! Merge the detailed instances of nearby cells into a cell, and drop the LOD instances they replace.
//!
//! A building is the same instance record in every cell that holds it, except for its position, which is relative to
//! the cell centre. Lists 0 and 1 are the LOD lists, 2..6 hold the detail. Sector resources (textures and a few
//! meshes) are self-contained blocks; everything else the instances use stays loaded with the level.
use crate::level::{Cell, Level, Sector, HEADER, INSTANCE, LISTS};
use crate::{u16le, u32le, u64le};
use std::collections::{BTreeMap, HashSet};

const LOD_LISTS: usize = 2;
/// A LOD missing from a donor cell was replaced by detail there only if it is this close to the donor's centre.
const REPLACED_WITHIN: f32 = 350.0;
/// Instance ids below this are moving objects tied to their own sector; they are not copied.
const FIRST_STATIC_ID: u16 = 32;

pub fn centre(c: &Cell) -> (f32, f32) {
    (-2000.0 + 100.0 * (c.x as f32 + 0.5 - 0.5 * (c.y & 1) as f32), -2000.0 + 86.6 * (c.y as f32 + 0.5))
}

fn f32le(d: &[u8], o: usize) -> f32 {
    f32::from_bits(u32le(d, o))
}

fn instances(s: &Sector, list: usize) -> impl Iterator<Item = &[u8]> {
    s.chunk[s.lists[list]..s.lists[list + 1]].chunks_exact(INSTANCE)
}

/// (id, resource, world position to a quarter unit)
fn key(i: &[u8], c: (f32, f32)) -> (u16, u16, i32, i32, i32) {
    let q = |v: f32| (v * 4.0).round() as i32;
    (u16le(i, 0), u16le(i, 2), q(f32le(i, 0x68) + c.0), q(f32le(i, 0x6c) + c.1), q(f32le(i, 0x70)))
}

/// The bytes of each sector resource: from its offset to the next thing in the chunk.
fn blocks(s: &Sector, data_end: usize) -> impl Iterator<Item = (u32, &[u8])> {
    let table = u64le(&s.chunk, 0x20) as usize;
    let mut bounds: Vec<usize> = s.resources.iter().map(|r| r.0).collect();
    bounds.extend([table, s.lists[0], data_end]);
    bounds.sort_unstable();
    s.resources.iter().map(move |&(at, id)| {
        let end = bounds.iter().copied().find(|&b| b > at).unwrap_or(data_end);
        (id, &s.chunk[at..end])
    })
}

pub struct Report {
    pub size: usize,
    pub added: usize,
    pub dropped: usize,
    pub resources: usize,
}

/// New chunk data (without header) for `target`, and the reloc table's offset and length.
fn merge(l: &Level, target: &Cell, donors: &[Cell]) -> Result<(Vec<u8>, usize, usize, Report), String> {
    let base = l.sector(target)?;
    let tc = centre(target);
    let end_of = |c: &Cell| u32le(&l.data, c.header + 0x10) as usize;

    let mut resources: BTreeMap<u32, (usize, Vec<u8>)> = BTreeMap::new(); // id -> (offset in base or 0, new bytes)
    for &(at, id) in &base.resources {
        resources.insert(id, (at, Vec::new()));
    }
    let mut lists: Vec<Vec<u8>> = (0..LISTS).map(|i| base.chunk[base.lists[i]..base.lists[i + 1]].to_vec()).collect();
    let mut seen: HashSet<_> =
        (LOD_LISTS..LISTS).flat_map(|i| instances(&base, i).map(move |x| (i, key(x, tc)))).collect();
    let mut replaced = HashSet::new();
    let mut added = 0;

    for d in donors {
        let s = l.sector(d)?;
        let dc = centre(d);
        for (id, bytes) in blocks(&s, end_of(d)) {
            resources.entry(id).or_insert_with(|| (0, bytes.to_vec()));
        }
        for i in LOD_LISTS..LISTS {
            for x in instances(&s, i) {
                if u16le(x, 0) & 0x7fff < FIRST_STATIC_ID || !seen.insert((i, key(x, dc))) {
                    continue;
                }
                let mut x = x.to_vec();
                for (at, shift) in [(0x68, dc.0 - tc.0), (0x6c, dc.1 - tc.1)] {
                    let v = f32le(&x, at) + shift;
                    x[at..at + 4].copy_from_slice(&v.to_le_bytes());
                }
                lists[i].extend_from_slice(&x);
                added += 1;
            }
        }
        let present: HashSet<_> = (0..LOD_LISTS).flat_map(|i| instances(&s, i).map(|x| u16le(x, 0))).collect();
        for i in 0..LOD_LISTS {
            for x in instances(&base, i) {
                let (px, py) = (f32le(x, 0x68) + tc.0 - dc.0, f32le(x, 0x6c) + tc.1 - dc.1);
                if !present.contains(&u16le(x, 0)) && px.hypot(py) < REPLACED_WITHIN {
                    replaced.insert(u16le(x, 0));
                }
            }
        }
    }

    let mut dropped = 0;
    for list in lists.iter_mut().take(LOD_LISTS) {
        let before = list.len();
        *list = list.chunks_exact(INSTANCE).filter(|x| !replaced.contains(&u16le(x, 0))).flatten().copied().collect();
        dropped += (before - list.len()) / INSTANCE;
    }

    // The original data stays where it is; new blocks, the resource table and the lists follow it.
    let mut out = base.chunk[..end_of(target)].to_vec();
    let align = |v: &mut Vec<u8>| v.resize(v.len().next_multiple_of(16), 0);
    for (at, bytes) in resources.values_mut() {
        if *at == 0 {
            align(&mut out);
            *at = out.len();
            out.extend_from_slice(bytes);
        }
    }
    align(&mut out);
    let table = out.len();
    let extra = u32le(&base.chunk, u64le(&base.chunk, 0x20) as usize + 12);
    for (&id, &(at, _)) in &resources {
        out.extend_from_slice(&(at as u64).to_le_bytes());
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&extra.to_le_bytes());
    }
    out[0x20..0x28].copy_from_slice(&(table as u64).to_le_bytes());
    let count = u16::try_from(resources.len()).map_err(|_| "too many resources")?;
    out[0x28..0x2a].copy_from_slice(&count.to_le_bytes());
    align(&mut out);
    for i in 0..=LISTS {
        let at = out.len() as u64;
        out[0x30 + 8 * i..0x38 + 8 * i].copy_from_slice(&at.to_le_bytes());
        if i < LISTS {
            out.extend_from_slice(&lists[i]);
        }
    }
    align(&mut out);
    let reloc = out.len();
    // Every original pointer is kept (header, lists, building swaps); only the old resource table's are dropped.
    let old_table = u64le(&base.chunk, 0x20) as usize;
    let old_entries = old_table..old_table + 16 * base.resources.len();
    let mut patches: Vec<u32> = (0..u32le(&l.data, target.header + 0x14) as usize)
        .map(|i| u32le(&base.chunk, end_of(target) + 4 * i))
        .filter(|&p| !old_entries.contains(&(p as usize)))
        .collect();
    patches.extend((0..resources.len()).map(|i| (table + 16 * i) as u32));
    for p in &patches {
        out.extend_from_slice(&p.to_le_bytes());
    }
    let report = Report { size: out.len(), added, dropped, resources: resources.len() };
    Ok((out.split_off(HEADER), reloc, patches.len(), report))
}

/// Rebake `target` with every cell whose centre is within `radius`. Reads only original data: `source` must be the
/// unmodified level.
pub fn cell(source: &Level, out: &mut Level, target: &Cell, radius: f32) -> Result<Report, String> {
    let tc = centre(target);
    let donors: Vec<Cell> = source
        .cells
        .iter()
        .filter(|d| {
            let dc = centre(d);
            d.header != target.header && (dc.0 - tc.0).hypot(dc.1 - tc.1) <= radius
        })
        .copied()
        .collect();
    let (payload, reloc, patches, report) = merge(source, target, &donors)?;
    out.append(target.header, &payload);
    for (at, v) in [(0xc, reloc), (0x10, reloc), (0x14, patches)] {
        out.data[target.header + at..target.header + at + 4].copy_from_slice(&(v as u32).to_le_bytes());
    }
    Ok(report)
}
