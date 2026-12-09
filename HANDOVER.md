# Handover: GTA LCS Android → Windows x64 (static recompilation)

Updated 9 December 2026.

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
| Rust engine ports | `recomp/engine` (no_std staticlib) replaces hooked functions. 283 of 12,760 named functions are ported (about 2.2%; game logic 238 of 4,588), shadow-verified. Count with `recomp/tools/rust_progress.py <libGame.so>`. See [recomp/engine/README.md](recomp/engine/README.md). |
| Distribution | `LCS-PC-Setup.exe` builds the game on the player's PC from their own APKs (see [recomp/installer/README.md](recomp/installer/README.md)). |

## Repository map

| Path | Contents |
| --- | --- |
| `recomp/` | All port sources. See [recomp/README.md](recomp/README.md). |
| `recomp/installer/` | `lcs_data.c` (data import over ADB / from APKs) and `lcs.iss` (Inno Setup). |
| `recomp/entries_<P>.txt` | Indirect entry addresses found at run time, created when needed. |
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
6. Host hooks (`HOST_HOOKS` in `lift.py`) rename an original function to `<entry>_orig` and let a host wrapper take its public name. They are used for the timer (`G_370b30`), the frontend (`G_527bf4`) and a few engine fixes.

## Diagnostics

- `--verbose` logs JNI calls and file access. `--watchdog S` prints the guest state when the game hangs.
- Traps and host exceptions print the guest registers, the last guest function and the guest frame chain.
- After changing `a64.py`, run `python recomp/tools/difftest.py <lib.so> build/difftest` to check the translator.
- Unattended runs: `--size 1280 720 --frames N --press F BUTTON --shots N build/shots/x%04u.bmp`, then `python recomp/tools/bmp2png.py`. With a save present, `--press 700 0 --press 1900 0` dismisses the title and presses CONTINUE.
- Host code that calls guest code (sounds, native buttons) must save and restore the `CPU`. A clobbered x0 crashed native menu pages.

## Rust migration state

Only the game functions in `recomp/engine` are Rust. Everything else is still C:

- **Translator:** `lift.py` and `a64.py` are Python and emit C for the whole ARM64 → x64 layer.
- **Runtime:** `recomp/rt/*.c` (CPU state, libc/Android/JNI shims, audio, frontend, present, timing).
- **Not ported yet:** the 4 velocity (root motion) bone callbacks `0x2e97e4`, `0x2e9a88`, `0x2e9dc8`, `0x2ea0ac`. They still run as recompiled C. Porting them needs a random test with a fake clump; the flag 8 path of the bone callbacks is only exercised in play.
- Rust ports call back into recompiled code through `guest::call` / `call_f`, so hooks still apply.

## Decisions

- **Rockstar gate.** By default the gate is answered as for an owner. The installer only builds from data copied from the user's own copy. `--trial` closes the gate. Nothing is verified online.
- **Social Club.** `GameLoad` completes as an offline session.
- **Controller always present.** The keyboard and mouse are reported as controller 0 (`setNoJoysticks(1)`), so the game uses its gamepad scheme.
- **Draw distance is conservative.** Building LOD swaps and sector streaming stay at the original values, because raising them caused pop-in. Only vehicle and ped distances, the small-object cull fade and the far clip are scaled (see [recomp/SETTINGS.md](recomp/SETTINGS.md)). The world mesh cull fade (gDeviceDetailSettings) now scales with draw distance, so small building meshes no longer drop out; the sector-level LOD set per cell is still baked into the world data.
- **No game code in releases.** The installer ships sources and recompiles the player's own `libGame.so`.

## Next work

**Building LOD boundary:** released in v0.3.0 as an experimental installer option; see the status in [recomp/LOD_PLAN.md](recomp/LOD_PLAN.md). Open: small trees and other detail still vanishing close by without the option (not checked with it).

Left open (the user chose to do these later):

- Installer rebuild and version bump. The installed copy in Program Files is an older 0.2.1 build without the new icon
  or the ped fade.
- Cars and peds appearing close ahead when riding fast: in a simulated ride 5 of each were first seen under 40 units
  away (0 when standing). Not fixed; the simulation is not a real ride. A logger for a real ride was suggested.
- `world_fade` stays off (see SETTINGS.md, 9 Dec).
- `assets/flutter_assets` and `assets/dexopt` are unused (one run without them was fine); the installer could skip them.
- Splitting the WAD into loose files: only 124 of 10,112 names are known; `mods/` already replaces entries.
- Other roadmap items: [recomp/PLAN.md](recomp/PLAN.md). ANGLE (D3D11 and Vulkan) runs with `--angle`, with no
  measured benefit.

## Working on this machine

- Repository: `gta-lcs-pc`, branch `main`, remote `origin` on GitHub. Recent commits are local, not pushed.
  Git has no `user.email` configured; commits pass `-c user.name=... -c user.email=...` taken from the earlier log.
- Dev build, in PowerShell from `gta-lcs-pc` (drop `--no-lift` after changing `HOST_HOOKS`; check for `built ` in the
  output, a failed build leaves the old exe):

```powershell
$env:PYTHONPATH="$PWD\.tools\py"; $env:RUSTUP_TOOLCHAIN="stable"; python recomp\build.py --no-lift --llvm .tools\llvm-mingw-20261020-ucrt-x86_64\bin --libs build\data\lib --icon-res build\data\res
```

- After changing `recomp/engine`, rebuild the committed `prebuilt/x86_64-pc-windows-gnu/liblcs_engine.a`:

```powershell
$env:CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$env:USERPROFILE=~" + [char]0x1f + "--remap-path-prefix=$PWD=."; cargo build --release --target x86_64-pc-windows-gnu --manifest-path recomp\engine\Cargo.toml --target-dir build\recomp\engine-prebuilt
```

- **The user plays in test windows and has real saves.** Test with `--hidden` and set `LCS_USER_DIR` to a scratch
  folder holding a copy of the saves.
- Scripted test: `build\lcs.exe --hidden --size 1280 720 --no-audio --frames N --press 700 0 --mpress 300 0
  --teleport 1144 -600 16 0 --shots N <pattern>`, then `python -I recomp\tools\bmp2png.py file.bmp`.
- Verification: `LCS_RS_VERIFY=1` (not thread-safe: do not call ported functions from other threads),
  `LCS_PORT_TEST=1` for random-input tests.
- `build\angle-vulkan\` holds DLLs copied from another application, for a local test only. Never ship them.
- The user writes casual Indonesian.
