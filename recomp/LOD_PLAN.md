# Plan: move the building LOD boundary (re-bake the world sectors), in Rust

Written 9 December 2026.

## Status (9 December 2026): phases 0-3 done, phase 4 partly; waiting for a real play test

- `recomp/worldtool` (`dump`, `roundtrip`, `rebake <wad> <mod folder> <level> <radius> [x y]`). Build:
  `cargo build --release --offline --target-dir ../../build/worldtool` in `recomp/worldtool`.
- Format: see `src/level.rs` and `src/rebake.rs`. 7 instance lists; 0-1 are LOD, 2-6 detail. An instance is
  identical in every cell that holds it except its position (relative to the cell centre). +0x10..+0x2f is its PVS
  zone mask. The sector header also points to a building-swap list (+0x78), so all original relocations are kept.
- Baked with radius 310 for indust, commer and suburb into `build/mods/lod` (2.9 GB; underg left alone). Largest
  sector 5.1 MB.
- Needs a build with the `CONST_SET` patches in `lift.py` (sector buffers 2 MB -> 8 MB, alpha queue 1024 -> 8192;
  neither is bounds-checked) and the streaming of large mod files in `rt/mods.c`. An older exe with these mods
  would overflow.
- Checked: a scripted tour of 12 teleports over the three islands (`LCS_TOUR`, rt/tweaks.c) runs without a trap;
  worst frame 13.9 ms (vsync 8.3 ms). World meshes drawn at two spots: 2.2x and 1.6x the original.
- Not checked: a real ride (pop-in distance, swap hitches), holes or overlaps from the LOD removal heuristic,
  interiors, mission building swaps, long sessions, other times of day. Shipped in v0.3.0 as an installer option (off by default, `worldtool install`); no lcs.ini setting yet.

## Goal

Riding fast, buildings visibly change from the low model to the detailed one close to the player (boundary about
300 units). Target: detailed buildings out to at least twice that, without crashes, missing geometry or hitches.

## Known facts

- The city is drawn by `cWorldStream::Render` (0x39ef48) from the streamed sector of the camera's cell. Cells are
  about 100 x 87 units apart. No distance is compared at run time; which instances are detailed or LOD is baked.
  Details: SETTINGS.md, sections of 19 Nov, 26 Nov and 9 Dec.
- World data in `data_main.wad`: `models/{indust,commer,suburb,underg}.lvz` and `.img` (names recovered by
  `tools/wad.py`). Placement text files `data/maps/*.ipl` / `*.ide` name the models (`LOD_*` entries are visible).
- `indust.lvz` is one zlib stream: 3,993,563 -> 3,992,952 bytes (stored blocks, so hardly compressed). It starts with
  `DLRW` ("WRLD" reversed), a relocatable chunk header, then what looks like a table of {offset, size} records.
  The `.img` (144 MB) appears to hold the data those records point to. Not confirmed.
- The engine's world builder is still in libGame: `cWorldGeom::Build(int)` 0x38f700, `BuildCell` 0x38dbb8,
  `SetLodDistance` 0x3891fc, `IsVisible` 0x38b9b8, `AddInstance` 0x388690, `Save` 0x3894a0, `Write` 0x38c2a8 /
  0x38a838 / 0x38a598. `Build` has one caller, a script command (`CRunningScript::ProcessCommands1500To1599`,
  call at 0x404ee4). Read these first: they are the writer of the format. Whether the builder can run on the shipped
  data (it may need source assets that are not shipped) is unknown.
- Load side: `cWorldStream::LoadLevel` 0x39ca94, `Stream` 0x39c544, `Update` 0x39df78, `SwapToStreamedSector`
  0x39d28c, `StreamingCallback` 0x3a1238, `GetCellSize` 0x39c248.

## Phases

Each phase ends in something checkable. Stop and report at the two gates.

### 0. Read the format
- Rust crate `recomp/worldtool` (std, host tool, separate from the no_std `engine`): open the WAD (port `wad.py`),
  inflate the `.lvz`, parse the chunk header, sector directory and per-cell instance lists.
- Sources: disassembly of `LoadLevel`, `Stream`, `SwapToStreamedSector`, `Render`, and the `Write` functions.
- Done when: `worldtool dump` lists every cell of all levels with instance counts, and its numbers for cell 31,20 match
  `LCS_SECTOR_DUMP=1 --verbose` from the running game.

### 1. Round trip
- Parse and rewrite unchanged: byte-identical `.lvz` / `.img` content.
- The mod loader (`rt/mods.c`) must serve the rewritten files from `mods/`. Check how the `.img` is read: it is
  large and read by offset, possibly not as a whole entry.
- Done when: the game runs from the rewritten files and screenshots match the original.

### 2. One-cell experiment (GATE: is it feasible?)
- For one cell, replace the LOD instances of a neighbouring area with the detailed instances taken from that area's
  own cell.
- Answer: do the detailed models and textures load with the sector (resource lists per cell), what the memory and
  instance limits are, how LOD instances map to their detailed counterparts (names, positions, or a link field).
- Done when: a screenshot from a fixed spot shows a detailed building where the LOD was, stable over repeated
  streaming in and out. If the limits cannot be raised, stop here.

### 3. Re-bake all cells
- `worldtool rebake --radius N`: for each cell, merge detail from cells within N units and drop the replaced LODs.
  Remove duplicates (adjacent cells share chunks).
- Output only into `mods/`; the WAD is never modified. The installer or a first-run step runs the tool on the
  player's own data; no game data is shipped.
- Done when: all levels build and a scripted drive through each island runs without a trap.

### 4. Run-time limits and performance (GATE: is it worth keeping?)
- Raise pools or buffers that overflow (find them by symptom, port the owning functions to Rust).
- Measure frame time, streaming time per swap and memory, riding fast, original versus re-baked.
- Check collision, interiors (`CheckForInteriors`), building swaps (`StoreBuildingSwap`, missions that destroy or
  change buildings) and the radar.
- Make it a setting (`lcs.ini`, default off until played).

### 5. Port the stream to Rust (optional, after it works)
- `Stream`, `Update`, `SwapToStreamedSector`, then `Render` (6904 bytes), each hooked through `lift.py` `HOST_HOOKS`
  and verified like the existing ports. This also unblocks `world_fade`, whose second `Render(1)` has an unknown side
  effect.

## Risks

- The detailed geometry may be pre-built per cell (merged meshes, per-cell texture sets), so instances cannot simply
  be moved between cells. Phase 2 answers this.
- Fixed limits: instance lists, streaming buffer size, texture memory.
- More detail means more draw calls on the single render thread.
- Collision and mission building swaps may reference instance indices.

## Effort (rough, not measured)

Phases 0-1: a few sessions. Phase 2: the unknown. Phases 3-4: larger than 0-2 together.
