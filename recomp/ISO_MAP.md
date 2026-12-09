# PS2 ISO map (LCS USA, VCS) - first pass

Tool: `recomp/tools/isolist.py image.iso [out_dir [name-substring ...]]` lists or extracts ISO9660 files (no dependencies).
Extractions live in `build/iso/` (gitignored; the ISOs are the user's own, nothing from them is committed).

## Layout

| | LCS PS2 (SLUS_214.23) | VCS PS2 (SLUS_215.90) |
| --- | --- | --- |
| World | `MODELS/{COMMER,SUBURB,INDUST,UNDERG}.IMG` + `.LVZ` (one IMG per island part) | `MAINLA.IMG`, `BEACH.IMG`, `MALL.IMG` + `.LVZ` |
| Shared models | `MODELS/GTA3PS2.IMG` (46 MB) | `GTA3PS2.IMG` (54 MB) |
| Animations | `ANIM/CUTS.IMG` + `CUTS.DIR` | `PS2/MOCAPPS2.IMG` + `.DIR` |
| Game data bundle | `CHK/PS2/GAME.DTZ` (zlib, 2.1 MB -> 6.0 MB) | `PS2/GAME.DTZ` (zlib, 2.2 MB -> 6.6 MB) |
| Script / text | `DATA/MAIN.SCM`, `TEXT/ENGLISH.GXT` | `MAIN.SCM`, `ENGLISH.GXT` (+ FR/DE/IT/ES) |
| Audio | `AUDIO/MUSIC/*.VB`, `AUDIO/SET0/SFX2_PS.RAW`, `AUDIO/CUTSCENE` | same scheme |
| Splash / loading | `SPLASH/*.CHK` | `SPLASH/*.XTX` |

There are no loose `.dat`/`.ide`/`.ipl`/`.txd` files: ped, handling, weapons, timecyc, etc. are inside GAME.DTZ.

## GAME.DTZ

After zlib the file starts with `GATG`, version 1, the total size, then a table of u32 offsets (a flat memory image of the
engine's static data, not separate files). LCS and VCS share the header scheme but not the layout.

## Timecyc (LCS)

Found in the LCS GAME.DTZ image: byte arrays `[24 hours][8 weathers]` (192 bytes each, hour-major), one array per colour channel:

| offset in the decompressed image | field |
| --- | --- |
| 0xb40, 0xc00, 0xcc0 | ambient R, G, B |
| 0xd80, 0xe40, 0xf00 | the "XXXXXXXX" colour (95 95 95 at midnight) R, G, B |
| 0xfc0, 0x1080, 0x1140 | emission R, G, B |
| 0x1200, 0x12c0, 0x1380 | ambient object R, G, B |
| 0x1440, 0x1500, 0x15c0 | directional R, G, B (confirmed) |
| 0x1680, 0x1740, 0x1800 | sky top R, G, B (confirmed) |
| 0x18c0, 0x1980, 0x1a40 | sky bottom R, G, B (confirmed) |
| 0x1b00 ... | sun core / corona / sizes, shadow, fog, cloud colours (not yet mapped) |

(Offsets before 0x1440 follow the Android column order only, not yet verified.)

The three confirmed arrays (dir, sky top, sky bottom) match the Android `data/timecyc.dat` byte for byte on every explicit
value (289 values, 0 differences). The Android file marks inherited values with -1 and the PS2 image has them resolved.
So the Android colours already are the PS2 colours; a PS2 import would change nothing unless the look comes from how the
mobile renderer applies them (shaders, tone), not from the table.

Not located yet: VCS timecyc (different layout; the search by LCS pattern found nothing).

## Shaders

The PS2 has none: lighting and skinning run as VU1 microcode (in `SLUS_*` and the DTZ), a different model from the
GLSL ES shaders in the Android WAD. They cannot be ported directly; only the intended look can be copied.

## Next

- Map the rest of the timecyc table (fog, clouds, sun) and diff against Android after resolving -1.
- Map the other GAME.DTZ sections (handling, ped stats, weapons) the same way.
- VCS: find timecyc; for swimming, compare player-state code and animations (`MOCAPPS2.IMG` / GTA3PS2.IMG ifp).

## Streaming archives (`GTA3PS2.IMG`, the `*.IMG` world files) - second pass

`GTA3PS2.IMG` is a plain sequence of relocatable chunks, each 0x800-aligned, with the same 32-byte header scheme as the
Android `gta3.img` chunks: `tag (4 bytes), 0, size, ...`. The tag is the reversed ASCII name:

| tag | meaning | LCS | VCS |
| --- | --- | --- | --- |
| `xet\0` | TEX: texture dictionary, PS2 GS format (8-bit paletted, e.g. `toni_head128_X_8bit`) | 582 | 823 |
| `ldm\0` | MDL: model set (PS2 VIF mesh data) | 689 | 757 |
| `mina` | ANIM: animation set | 54 | 87 |

Walking the chunks (size rounded up to 0x800) covers the whole file. The world files (`COMMER/INDUST/SUBURB/UNDERG`)
are `DLRW` (WRLD): `.LVZ` is zlib, inflates to a `DLRW` chunk (7.5 MB for commer). Same container as the Android world,
with 32-bit pointers. Android `gta3.img` (120 MB) is larger than the PS2 one (47 MB).

### Animations

- Animation names are not stored as text in the `mina` chunks (a few cutscene sets carry names, e.g. `Mar_a1_look_left`).
  The Android names hashed with CRC32, one-at-a-time, ELF hash or djb2 (as is, lower, upper) do not appear in the LCS
  `mina` data, so the name key is not one of those, or the data is not keyed by name.
- VCS `mina` at 0x2d69000 (854 KB, 230 records) is a cutscene band set (`PC_Bass_play` ...), not the gameplay `ped.ifp`.
- LCS ped animations are not an `ANPK` file on the disc either (only `ANIM/CUTS.IMG` holds `ANPK`: 24 cutscene packs).
  Android `anim/ped.ifp` is `ANPK`, 226 animations, with no swim animation (the only water-related ones: `Drown`, `EV_dive`).
- VCS executable has the animation group names `fight`, `swim`, `driveby` and the particle `swimwake`; LCS has none of them.
  So VCS swim animations exist on the disc, but not yet found among the 87 `mina` chunks (names are not text).

### Next for swimming

1. Decode the `mina` format (record = hash/name + frame data) from the readable cutscene sets, then identify the ped
   sets by their bone count and duration.
2. Compare the bone layout of VCS and LCS ped skeletons (`ldm` of the player model).
3. The code side (state machine, buoyancy) stays the larger part of the work.

## `mina` format (decoded for VCS) - third pass

Parser: `tools/minaparse.py GTA3PS2.IMG [summary|dump N]`. All 87 VCS `mina` chunks parse (474 animations, names in plain text).

- Header: 32 bytes (`mina`, 0, size, ...). At +0x20: u32 pointers to anim records, 40 bytes apart. The chunk is a relocatable
  image, so the pointers are offsets from the chunk start; a relocation table follows the data.
- Anim record (40 bytes): `u32 nodes_ptr, char name[24], u32 node_count, f32 duration, u32 data_bytes`.
- Node (12 bytes): `u16 type, u16 key_count, u32 data_offset, u16 bone_id, u16 bone_hash`.
- Type 9 (8527 of 9033 nodes) keys: 10 bytes each = 4 half-floats (quaternion x y z w) + 1 half-float (time), padded to 4 bytes.
  Types 11 (376), 0 (128) and 8 (2) are not decoded yet (likely translation or other tracks).
- Node counts of 20-25 per anim are the full ped skeleton; 2-3 are single-bone (head, hand) layers.

### What the 474 VCS animations are

Vehicle and weapon sets (BMX, BIKE*, Quad, Jetski, VAN, COACH, Heli, weapons), conversation gestures (`Aggresive_all`,
`Begging_all`), cutscene idles per character, golf, skate. Water-related names: `Jetski_on/getoff/back`, `Boat_fix`, `Amb_LS_float`,
`Jer_a1_dive`, `OJ_swim_wave`. **No locomotion or swim animations** (no walk/run set apart from `run_civi`, `sprint_civi`, `Lan_c1_zom_walk`;
no `Swim_*`). A raw search of the whole VCS disc for `Swim_Tread`, `swim_tread`, `walk_civi`, `WalkCycle` finds nothing, so the
base ped set (walk, run, swim) is not stored under readable names in the files found so far.

The disc does have swimming speech/sound entries (`C0SWIMD`, `C0SWIMF`, `C0SWIMO` ... in the audio tables near ISO offset 0x8b1d2ec6).

LCS `mina` chunks use a different record layout (the VCS parser reads none of them): the first words at +0x20 are
data, not record pointers. Not decoded.

### Open questions for swimming

- Where VCS keeps its base ped animations: not under names in `GTA3PS2.IMG`. Candidates: inside the `ldm` model chunks, inside
  the `GAME.DTZ` image (hashed), or in the streaming `*.IMG` world files.
- LCS `mina` layout (needed to compare bone ids with VCS).
