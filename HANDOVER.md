# Handover: GTA LCS Android → Windows x64 (static recompilation)

Updated 25 December 2026. Current numbers are in [PROGRESS.md](PROGRESS.md) and release notes in [docs/releases](docs/releases/v0.4.0.md). Start with "State at the end of the 25 December 2026 session" below.

- **Target:** `com.rockstargames.gtalcs` 2.4.379 (versionCode 4256228), ARM64.
- **Platform:** Windows 10/11 x64.
- **Usage:** see [README.md](README.md). This document is for people continuing the work.

## Status

The game boots to gameplay and plays: title, legal screens, menu, new game, load, cutscenes, and driving with the HUD. All logic and rendering is the original recompiled code.

| Part | State |
| --- | --- |
| ARM64 → C translator | 1,566,853 instructions in three libraries, none left untranslated. The differential test against Unicorn passes for every instruction shape except atomics, where the oracle itself fails. |
| Boot, save/load, gameplay | Verified with scripted input and framebuffer captures. Long sessions and missions have only had light testing. |
| Audio | The original OpenAL Soft drives a host OpenSL ES service on SDL3. Radio comes from a `data_music.wad` built from the old OBB; all 21 streams decode with the game's mpg123. |
| Graphics | GLES2 calls go to the driver's OpenGL ES context through SDL3. The scene is rendered into a host framebuffer at the desktop resolution and scaled into the window (`rt/present.c`). |
| Input | SDL3 gamepad, keyboard and mouse camera. Bindings are editable in the menu. |
| Menu | Host-drawn main/pause menu in `rt/frontend.c`. It uses the original fonts, sprites, sounds and actions, and shows the live map in the pause pane. |
| Display | Windowed, borderless and exclusive modes; Alt+Enter / F11; resizable window. |
| Rust engine ports | `engine` (no_std staticlib) replaces hooked functions. 1,301 of 12,760 named functions are ported (10.2%; game logic 1,250 of 4,588, 27.2%), checked by shadow verification or port tests. Count with `tools/rust_progress.py <libGame.so>`. See [engine/README.md](engine/README.md). |
| Linux, macOS | Linux x86_64 works (installer: [packaging/linux](packaging/linux/README.md)). An Intel Mac build is prepared but untested: see [docs/MACOS.md](docs/MACOS.md). |
| Distribution | `GTA-LCS-0.4.0-Windows-x64.exe` builds the game on the player's PC from their own APKs (see [packaging/windows/README.md](packaging/windows/README.md)). |

## Repository map

| Path | Contents |
| --- | --- |
| `translator/` | The ARM64 to C translator (`lift.py`, `a64.py`, `gen_gl.py`). Generic: no game knowledge except the hook list passed to it. `entries_<P>.txt` (indirect entry addresses found at run time) goes here. |
| `runtime/` | Generic Android-on-host runtime: ELF mapping, libc, JNI/EGL/OpenSL, presenting. Own code, no Rockstar code. Sees nothing of `game/`; what it needs from the game is declared in `runtime/host_api.h`. OS calls go in `runtime/platform/` (`os.h`): `win/` is used, `posix/` cross-compiles with Zig (`.tools/zig-*`, test `runtime/platform/test_os.c`) but has not run on a real system, and only memory has moved there so far. |
| `game/` | LCS-specific host code that depends on the 2.4.379 binary layout: frontend, trainer, tweaks, timing, fades, shadows, `engine_bridge.c`, `porttest.c`, `main.c`. |
| `engine/` | The Rust rewrite (`lcs_engine`, no_std staticlib) and its prebuilt library. |
| `tools/` | Analysis and asset tools, `worldtool` (Rust). |
| `packaging/windows/` | `lcs_data.c` (data import over ADB / from APKs) and `lcs.iss` (Inno Setup). |
| `docs/` | Pipeline, plans, settings. |
| `build.py` | Build driver: lift, bind imports, compile `runtime/` + `game/` + generated C, link. |
| `build/` | Not in git: `lcs.exe`, `SDL3.dll`, `lcs.map`, generated C in `build/recomp/`, `build/installer/`. |
| `local/` | Not in git: your APKs (`local/apks`), their extraction (`local/extracted`), and dev saves (`local/userdata`). |
| `.tools/` | Not in git: Python packages (`py`), SDL3 (`sdl3`). |

## How it works

1. `lift.py` splits `.text` into functions using the symbols and the `.eh_frame` FDEs. `a64.py` then translates every instruction into C that operates on a `struct CPU`.
2. Guest pointers are host pointers. The modules are mapped at fixed bases: G `0x200000000`, O `0x210000000`, M `0x218000000`.
3. Direct calls become C calls. Indirect calls go through `rt_call` and an address → function table.
4. Imports are bound at build time to one of three things:
   - another module (libGame takes libc++ from libopenal);
   - a host shim `IMP(name)`;
   - a trap.
5. `rt/main.c` calls the original JNI entry points in `GameActivity` order, then calls `viewOnDrawFrame` every frame.
6. Host hooks (`hooks` in `game/patches.toml`) rename an original function to `<entry>_orig` and let a host wrapper take its public name. They are used for the timer (`G_370b30`), the frontend (`G_527bf4`) and a few engine fixes.

## Diagnostics

- `--verbose` logs JNI calls and file access. `--watchdog S` prints the guest state when the game hangs.
- Traps and host exceptions print the guest registers, the last guest function and the guest frame chain.
- After changing `a64.py`, run `python tools/difftest.py <lib.so> build/difftest` to check the translator.
- Unattended runs: `--size 1280 720 --frames N --press F BUTTON --shots N build/shots/x%04u.bmp`, then `python tools/bmp2png.py`. With a save present, `--press 700 0 --press 1900 0` dismisses the title and presses CONTINUE.
- Host code that calls guest code (sounds, native buttons) must save and restore the `CPU`. A clobbered x0 crashed native menu pages.

## Rust migration state

Only the game functions in `engine` are Rust. Everything else is still C:

- **Translator:** `lift.py` and `a64.py` are Python and emit C for the whole ARM64 → x64 layer.
- **Runtime:** `game/*.c` (CPU state, libc/Android/JNI shims, audio, frontend, present, timing).
- **Not ported yet:** the 4 velocity (root motion) bone callbacks `0x2e97e4`, `0x2e9a88`, `0x2e9dc8`, `0x2ea0ac`. They still run as recompiled C. Porting them needs a random test with a fake clump; the flag 8 path of the bone callbacks is only exercised in play.
- Rust ports call back into recompiled code through `guest::call` / `call_f`, so hooks still apply.

## Decisions

- **Rockstar gate.** By default the gate is answered as for an owner. The installer only builds from data copied from the user's own copy. `--trial` closes the gate. Nothing is verified online.
- **Social Club.** `GameLoad` completes as an offline session.
- **Controller always present.** The keyboard and mouse are reported as controller 0 (`setNoJoysticks(1)`), so the game uses its gamepad scheme.
- **Draw distance is conservative.** Building LOD swaps and sector streaming stay at the original values, because raising them caused pop-in. Only vehicle and ped distances, the small-object cull fade and the far clip are scaled (see [docs/SETTINGS.md](docs/SETTINGS.md)). The world mesh cull fade (gDeviceDetailSettings) now scales with draw distance, so small building meshes no longer drop out; the sector-level LOD set per cell is still baked into the world data.
- **No game code in releases.** The installer ships sources and recompiles the player's own `libGame.so`.

## Next work

**Building LOD boundary:** released in v0.3.0 as an experimental installer option; see the status in [docs/LOD_PLAN.md](docs/LOD_PLAN.md). Open: small trees and other detail still vanishing close by without the option (not checked with it).

Left open (the user chose to do these later):

- Installer rebuild and version bump. The installed copy in Program Files is an older 0.2.1 build without the new icon
  or the ped fade.
- Cars and peds appearing close ahead when riding fast: in a simulated ride 5 of each were first seen under 40 units
  away (0 when standing). Not fixed; the simulation is not a real ride. A logger for a real ride was suggested.
- `world_fade` stays off (see SETTINGS.md, 9 Dec).
- `assets/flutter_assets` and `assets/dexopt` are unused (one run without them was fine); the installer could skip them.
- Splitting the WAD into loose files: only 124 of 10,112 names are known; `mods/` already replaces entries.
- Other roadmap items: [docs/PLAN.md](docs/PLAN.md). ANGLE (D3D11 and Vulkan) runs with `--angle`, with no
  measured benefit.

## Working on this machine

- Repository: `gta-lcs-pc`, branch `main`, remote `origin` on GitHub. Fetch before pushing.
  Git has no `user.email` configured; commits pass `-c user.name=... -c user.email=...` taken from the earlier log.
- Dev build, in PowerShell from `gta-lcs-pc` (drop `--no-lift` after changing `game/patches.toml`; check for `built ` in the
  output, a failed build leaves the old exe):

```powershell
$env:PYTHONPATH="$PWD\.tools\py"; $env:RUSTUP_TOOLCHAIN="stable"; python build.py --no-lift --llvm .tools\llvm-mingw-20261020-ucrt-x86_64\bin --libs build\data\lib --icon-res build\data\res
```

- After changing `engine`, rebuild the committed `prebuilt/x86_64-pc-windows-gnu/liblcs_engine.a`:

```powershell
$env:CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$env:USERPROFILE=~" + [char]0x1f + "--remap-path-prefix=$PWD=."; cargo build --release --target x86_64-pc-windows-gnu --manifest-path engine\Cargo.toml --target-dir build\recomp\engine-prebuilt
```

- **The user plays in test windows and has real saves.** Test with `--hidden` and set `LCS_USER_DIR` to a scratch
  folder holding a copy of the saves.
- Scripted test: `build\lcs.exe --hidden --size 1280 720 --no-audio --frames N --press 700 0 --mpress 300 0
  --teleport 1144 -600 16 0 --shots N <pattern>`, then `python -I tools\bmp2png.py file.bmp`.
- Verification: `LCS_RS_VERIFY=1` (not thread-safe: do not call ported functions from other threads),
  `LCS_PORT_TEST=1` for random-input tests.
- `build\angle-vulkan\` holds DLLs copied from another application, for a local test only. Never ship them.
- The user writes casual Indonesian.

## State at the end of the 25 December 2026 session

Plan and batch method: [docs/REWRITE.md](docs/REWRITE.md). Per-port notes: [engine/README.md](engine/README.md). Ported
lately: CStreaming (four batches), the first 24 `Rsl` functions (`rsl.rs`), and two CWorld batches: area actions and
ground height (`worldarea.rs`, 22) and entity searches (`worldfind.rs`, 17). All pushed to `origin/main`.

**Next:** 29 CWorld functions are left (line of sight and vertical line, explosions, `Process`, sirens,
`ClearForRestart`, `ShutDown`), then CEntity, CPhysical, CObject and CPopulation.

**Checking a batch**
- Port tests: `LCS_PORT_TEST=1` with `LCS_RS_VERIFY=1`, `--hidden --frames 60`. CWorld tests are in
  `game/porttest_area.c`. A port that other tests replace with a recorder calls `porttest_faked` first.
- Mutation check: break the port on purpose and require a mismatch.
- Three scripted runs (two with verification, one without) with `--teleport 1144 -600 16 0 --frames 7000`.
- `LCS_RS_OFF=<addresses|@file|all>` runs originals instead of ports; `tools/ports_of.py <commit>` lists a batch.
- Rebuild the prebuilt engine library before committing (command above).

**Open: one-off verification mismatches in math ports.** `CMatrix * CVector` (twice) and `CQuaternion::Slerp` (once) each
differed once in a verified run, around the teleport; most runs have none. The cause is not known. One guess is another
thread changing the inputs between the two runs; the verifier's scratch buffers are not thread-safe.

**Not tested:** none of the recent batches has been played by a person or built on Linux or macOS. The v0.4.0 installers
are older than these batches.

## State at the end of the 10 December 2026 session

**Rust engine** (`engine`, details and per-port notes in [engine/README.md](engine/README.md)): 289 of 12,760 named
functions, game logic 262 of 4,588 (5.7%). Ported this session, all behaviour-unchanged: the four velocity-extraction bone callbacks
(`velocity.rs`), `cWorldGeom::SetLodDistance` / `IsVisible` (`worldgeom.rs`; build-time only), 17 small handling / vehicle / anim
manager functions (`vehx.rs`, `animmgr.rs`), pool handles, sector-list scans and `RemoveRefsToEntity` (`worldq.rs`), the entity list
chain `CWorld::Add/Remove`, `CEntity::Add/Remove`, `CPhysical::Add/Remove` helpers and the moving list (`worldadd.rs`), and
`CPhysical::ProcessControl`, `CheckCollision` and `AddCollisionRecord` (`physics2.rs`).

**Bug found and fixed (important to remember).** `CWorld::Remove` used a hand-reduced mask (`0x1fff00000800` instead of
`0x100000000800`), so some entities stayed in the moving list and were processed twice per frame after their pool slot was reused:
NPC animations ran 2x, carjacked drivers left the car early, cars and helicopters lunged. It was independent of the frame rate.
See the "Fix: pedestrians processed twice" section in the engine README. Commits before `b5ad504` have this bug; the installer must
be rebuilt from `b5ad504` or later.

**Ways to verify a port** (use them in this order):
1. Shadow verification (`LCS_RS_VERIFY=1`): the port also runs the original and the results and written regions are compared.
   Only for functions whose effects can be undone (no pool allocation, no scan codes, no virtual calls twice).
2. Differential test in `rt/porttest.c` (`LCS_PORT_TEST=1`): original on one copy of a random world, port on another copy, whole
   arena compared. Used for the list ports (pool nodes) and `CheckCollision`. A virtual call can be replaced by `rt_thunk(host_fn)`.
3. A mutation check: break a condition on purpose and require the test to fail. Twice a test passed with a wrong port because the
   random generator never drew the bits the code looks at (flags 32-43): **draw every bit**, and **compute immediates with a
   script** (`python -c "print(hex(a & b))"`), never by hand.
4. A scripted street session at 30, 60 and 120 fps (`--set fps_cap N`) with `--verbose`; look at "engine: verified N calls, 0
   mismatches", no `HOST EXCEPTION`, and `movlist: ... 0 entities listed again`.

**Diagnostics added** (`--verbose`, rt/tweaks.c): `movlist:` (nodes in the moving list and entities listed more than once) and
`crowd:` (real speed of nearby cars and pedestrians, units per real second). To find who calls something twice, count calls and
summed time step per element group in `RslAnimBlendElementGroupUpdateAnimations`, or bypass a port at run time and compare.

**Known issues and notes**
- The frame rate menu (Settings, Graphics, Frame Rate) offers 30, 60 and 120. It existed from the first commit.
- The host sometimes fails at start-up with "cannot map libopenal.so at its link base 0x210000000" (seen about four times, never twice
  in a row; starting again works). Not investigated; it could matter for other people's PCs.
- Not yet checked by a human: the installer built from `b5ad504` end to end on a clean PC, and carjacking / helicopters after the
  moving-list fix. Long sessions and missions have only had scripted testing.
- `rt/porttest.c`, `lift.py` and the other working files may show LF/CRLF warnings from git; harmless.

**Next steps** (in this order; each is a few hundred instructions and shadow-verifiable): the `CPhysical::Apply*` group is done (`physics3.rs`, `physics4.rs`: spring collision, spring dampening, multiplayer turn force, `ApplyFriction(float, CColPoint)`); `ApplyGravity` too (`physics5.rs`). `ProcessCollision` too (`physics6.rs`), and `ApplyCollisionAlt` (`physics7.rs`). Next: the collision responses the sector list calls (`ApplyFriction(CPhysical*)`, 736; `ApplyCollision`, 1,759), then
the sector-list collision functions (`ProcessCollisionSectorList`, 1,947). `CWorld::FindGroundZ*` and `ProcessVerticalLine*` call into
the collision system and need a differential test with a real small world. For draw distance see [docs/LOD_PLAN.md](docs/LOD_PLAN.md):
the city is drawn from baked sectors, not through `cWorldGeom`.

