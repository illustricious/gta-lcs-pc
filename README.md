# GTA: Liberty City Stories PC (static recompilation + Rust rewrite)

A native x86_64 port of **GTA: Liberty City Stories for Android (2.4.379)** for **Windows, Linux and macOS** (Intel). It starts as a static recompilation and is being rewritten in Rust, one function at a time:

- The game's own ARM64 libraries (`libGame.so` and `libopenal.so`) are translated to C and compiled for x64; `libVendor_mpg123.so` is replaced by a Rust MP3 decoder. There is no emulator or interpreter.
- Functions are then replaced by Rust in `engine/`. Whatever is not rewritten yet still runs as the original code.
- The operating-system services (files, threads, JNI, window, graphics, audio and input) are provided by a host runtime.

**This repository contains no game code and no game data.** You need your own copy of the Android game. The installer copies the data from your copy and recompiles its code on your computer.

## Download

All installers are on the [v0.4.0 release](https://github.com/illustricious/gta-lcs-pc/releases/tag/v0.4.0).

| Platform | Installer | State of v0.4.0 |
| --- | --- | --- |
| Windows 10/11 x64 | [GTA-LCS-0.4.0-Windows-x64.exe](https://github.com/illustricious/gta-lcs-pc/releases/download/v0.4.0/GTA-LCS-0.4.0-Windows-x64.exe), see [Install on Windows](#install-windows) | Built and tested with scripted play |
| macOS 12+ (Intel, AVX2) | [GTA-LCS-0.4.0-macOS-Intel.dmg](https://github.com/illustricious/gta-lcs-pc/releases/download/v0.4.0/GTA-LCS-0.4.0-macOS-Intel.dmg), see [Install on macOS](#install-macos) | Own Metal renderer written in Rust ([metal/](metal/)); where current development happens |
| Linux x86_64 | [GTA-LCS-0.4.0-Linux-x86_64.deb](https://github.com/illustricious/gta-lcs-pc/releases/download/v0.4.0/GTA-LCS-0.4.0-Linux-x86_64.deb) (Ubuntu, Mint, Debian) or [lcs-linux-install.sh](https://github.com/illustricious/gta-lcs-pc/releases/download/v0.4.0/lcs-linux-install.sh), see [Install on Linux](#install-linux) | Script tested on Ubuntu 24.04 with an earlier version; v0.4.0 has not been built on Linux yet |

Apple Silicon Macs are not supported.

## Releases

| Release | What it is |
| --- | --- |
| **v0.4.0** (experimental, latest) | Windows, macOS and Linux installers, Metal renderer on macOS, modern HUD style with waypoint, performance overlay, 1,044 game functions in Rust. |
| **v0.1.0** (stable, Windows) | The pure static recompilation: every game function is the original code translated to C. It runs smoothly; take it if you want the plain original code. |
| **v0.3.0** (experimental, Windows) | v0.2.x plus detailed buildings farther away (optional), loose-file mods, a single merged APK install and more Rust ports. |
| **v0.2.x** (experimental, Windows) | The first engine functions in Rust, the two-pane menu, per-action key bindings, a field-of-view setting and draw distance for building meshes. |

## Rewrite to Rust

The long-term goal is an engine of our own that needs none of the translated original.

**As of 1 January 2027** (after v0.4.1), counting the named functions of `libGame.so`:

| | Functions | Share | Instructions |
| --- | --- | --- | --- |
| Rewritten in Rust | 1,952 | 15.3% | 100,901 |
| Left out (unreachable, replaced by a Rust library, or switched off) | 4,531 | 35.5% | 212,669 |
| Still translated from the original | 6,277 | 49.2% | 681,801 |
| Total | 12,760 | 100% | 995,371 |

Game logic alone: 1,892 of 4,588 functions (41.2%) are in Rust. What is still translated, by instructions: game logic classes about 427,000, `dvDebug` 51,000, `hal` 33,000, the C++ runtime 22,000, RenderWare 8,000, zlib and libpng 5,000, Social Club 2,000, and 145,000 in other functions.

`libopenal.so` (audio, and the C++ runtime that `libGame.so` uses) is still translated in full; the table does not count it. The newest ports are covered by random tests against the original and scripted runs, not by shadow verification or play by a person.

Since v0.4.0: MP3, PNG and zlib decoding use Rust libraries (`libVendor_mpg123.so` is no longer translated), the Social Club network calls are switched off, the help box sits at the left edge and the radar a little further in.

Already in Rust, among others: physics and collision, streaming, world searches and area actions, the first RenderWare-like matrix and node functions, water, path finding, pickups and ferries, model and collision stores, weather, wanted level, vehicle damage, cull zones, radar, stats, garages, the audio manager, pad input and parts of peds (objectives among them), vehicle occupants, the population, explosions, fires and the camera. The list is in [PROGRESS.md](PROGRESS.md), details and limits in [engine/README.md](engine/README.md).

**How a function gets replaced.** Its address goes into `game/patches.toml`, the translated original is renamed `_orig`, and the Rust version takes its name. It is checked against the original by running both (`LCS_RS_VERIFY=1`) and by random-input tests that are themselves checked with deliberate mistakes.

**The plan** ([docs/REWRITE.md](docs/REWRITE.md)):

1. Finish the game logic in batches of classes: small gameplay systems, world and streaming, vehicles, peds, scripts, then camera, audio, effects and menus.
2. Give finished subsystems their own Rust types instead of the original memory layout.
3. Rewrite what surrounds the game: RenderWare, renderer, audio, platform layer.
4. Drop the translator, so the installer only imports game data.

Even with everything rewritten, you still need your own copy of the game: models, textures, audio and mission scripts come from it.

## Source layout

| Folder | Contents |
| --- | --- |
| `translator/` | ARM64 to C translator, no game knowledge |
| `runtime/` | Android-on-host runtime; `platform/` holds the OS calls |
| `game/` | Host code tied to the 2.4.379 binary, `patches.toml` and the port tests |
| `engine/` | The Rust rewrite |
| `metal/` | The Metal renderer for macOS |
| `tools/`, `packaging/`, `docs/` | Analysis and asset tools, installer, documents |

## Install (Windows)

1. Download `GTA-LCS-0.4.0-Windows-x64.exe` from [Releases](../../releases). It is not signed: if SmartScreen blocks it, choose **More info > Run anyway**.
2. Pick an install folder, then where the game data comes from:
   - **Your Android phone**, over USB with USB debugging on (ADB). If ADB is missing, Google's platform-tools are downloaded.
   - **APK files** already on your PC: `base.apk`, `split_config.arm64_v8a.apk`, `split_data_main.apk`.
   - **One merged APK** that holds the whole game.
3. Setup downloads a free toolchain and recompiles the game into `lcs.exe`. This takes about 3 minutes. The toolchain is llvm-mingw, embeddable Python, capstone and pyelftools; every file is checked by SHA-256 and removed when setup finishes.

Requirements:
- Windows 10/11 x64.
- About 8 GB of free space during setup with the detailed-buildings option (on by default), about 5 GB without it.
- The 64-bit Android release, version 2.4.379. Other versions are rejected by SHA-256.

**Saves and settings** are in `Documents\Rockstar Games\GTA Liberty City Stories`: the saves (`GTA3LCSsf*.b`), `gta_lcs.set`, `lcs.ini` and `lcs.log`. Uninstalling keeps this folder.

**Radio stations.** The current Android release has no radio music. To add it, do one of these:
- Put a `data_music.wad` into `<install>\data\assets\`.
- Give setup the old `main.*.com.rockstargames.gtalcs.obb`, and it builds the WAD from the OBB.

## Install (macOS)

1. Download the `.dmg`, open it and open **Install GTA LCS**.
2. The installer is not signed: if macOS blocks it, allow it in System Settings > Privacy & Security ("Open Anyway").
3. Choose your copy of the game: a phone over USB, an `.apkm` bundle, one merged APK or a folder with split APKs.
4. It needs the Xcode command line tools, about 6 GB of free space and 10-30 minutes.

Details: [packaging/macos](packaging/macos/README.md).

## Install (Linux)

On Ubuntu, Mint or Debian, open `GTA-LCS-0.4.0-Linux-x86_64.deb`, install it, then run **Install GTA LCS** from the application menu.
On other distributions use the script:

```bash
bash lcs-linux-install.sh
```

The script asks where your copy of the game comes from, fetches the sources and recompiles the game into `~/.local/share/lcs`. It lists missing packages and asks before installing them. Options and details: [packaging/linux](packaging/linux/README.md).

## Controls

Gamepads (XInput, DualShock, DualSense through SDL3) are mapped like the Android controller. The Android on-screen touch controls are hidden (v0.2.1 and later; `touch_controls=1` in lcs.ini shows them). Keys can be rebound in **Settings → Controls**.

| Keyboard / mouse | Game button |
| --- | --- |
| W A S D | Left stick |
| Mouse movement (in game) | Right stick (camera) |
| Left click / Left Ctrl | B |
| Right click / E | R1 |
| Left Shift / Enter | A |
| Space | X |
| F | Y |
| Q | L1 |
| Z / X | L2 / R2 |
| Arrows, mouse wheel | D-pad |
| C / V / middle click | L3 / R3 |
| P | Start |
| Esc | Back / pause |
| Alt+Enter, F11 | Window ↔ fullscreen |

## Settings

Everything is in the in-game **Settings → Graphics** menu and in `lcs.ini`:

| Key | Default | Meaning |
| --- | --- | --- |
| `display_mode` | `borderless` | `windowed` (resizable), `borderless` or `exclusive` |
| `width`, `height` | 1280, 720 | Window size in windowed mode, saved when you resize |
| `fps_cap`, `vsync` | 60, 0 | Frame cap: 30, 60 or 120 |
| `draw_distance` | 2.0 | 1.0 = original, up to 3.0. Covers how far vehicles, peds, small objects and the far clip are drawn. Building detail is not covered, see below. |
| `traffic_range` | 1.0 | How far from the player cars and peds are created and removed. Above 1.0 the same number of them spreads over a larger area. |
| `left_hand_traffic` | 0 | Experimental: drive on the left |
| `res_scale` | 0 | Internal render scale, 0 = engine default |
| `radar`, `radar_margin` | `bottom-left`, 28 | `top-left` = mobile position |
| `hud_style` | `legacy` | `modern` = rounded rectangular radar with a tilted map, red health bar (and armour) top-left, weapon and money top-right only for a few seconds after they change |
| `mouse_look`, `mouse_sensitivity` | 1, 1.0 | Mouse camera |
| `pause_on_focus_loss` | 0 | Open the pause menu when the window loses focus |
| `definitive_menu` | 1 | Vertical menu on the left; 0 = the original carousel |

The game was made for 30 fps. At 60 or 120 fps some things that the original counts per frame behave differently. The coasting drag of cars is fixed; health draining too fast in the mission at the gas station (seen at 120 fps) is a known, unsolved problem. Use `fps_cap=30` for the original behaviour.

The engine always renders at the desktop resolution into an off-screen framebuffer. That image is scaled (letterboxed) into the window, so the window can be resized at any time.

### Waypoint

With the modern HUD, click the map in the pause menu to set a destination (click it again to remove it). The radar shows the road route and the distance. The route covers roads on the same island; a waypoint is not saved, and placing one needs the mouse.

### Performance overlay (F9)

**Settings → Graphics → Stats overlay** or **F9** (`show_stats` in `lcs.ini`) shows the renderer (Metal or OpenGL ES), the GPU, frame rate and frame times, the game's memory use, CPU load and the render size. While it is on, the same numbers are written to `lcs.log` every 5 seconds; while it is off, nothing is measured, drawn or logged. It is off by default.

### Trainer (F10)

Tick "Trainer menu" in the installer (or set `trainer=1` in `lcs.ini`). In game, **F10** opens a menu with four pages:

| Page | What it does |
| --- | --- |
| TIME | Set the hour and minute (left/right changes the value), or jump to morning, noon, evening or night |
| TELEPORT | Move the player to the centre of a district (Portland, Staunton Island, Shoreside Vale). Get out of vehicles first. |
| SPAWN VEHICLE | Every car and bike of the game; it appears six units in front of you |
| CHARACTER | Change the player's model to any of the game's pedestrians |

Up/Down choose, Enter selects, Backspace goes back, F10 or Esc closes. A gamepad works too (D-pad, A, B) while the menu is open. The game keeps running behind it, and all keys go to the menu until it is closed.

### Detailed buildings farther away (experimental)

The installer unpacks the game's data file into loose files in `mods/game` (about 940 files: pictures, sound, text and the world data; the thousands of small streamed pieces stay inside `data/assets/data_main.wad`, which is slimmed down to match). `INDEX.csv` there lists every file. The game reads a loose file in place of the same file in the data file, so you can edit or replace them.

The installer option "Detailed buildings farther away" (on by default, about 3 GB) additionally re-bakes the world data on your PC into those files, because the distance at which buildings change from the simple to the detailed model is baked into it. Run the installer again without the option to go back. Do not delete `mods/game`: the slimmed data file depends on it.

It has had only scripted testing: expect possible missing or doubled buildings.

## Ownership and the Rockstar gate

On Android, "Start New Game" asks the Rockstar SDK whether the account owns the game. Windows cannot verify that. The port therefore answers the gate as it would for an owner: the installer only works with data copied from a copy you own. `--trial` restores the closed gate. The Social Club session is always offline.

## Building from source

Development build, run from the repository root:

```powershell
python -m pip install --only-binary :all: --target .tools/py -r requirements.txt
python build.py
```

What you need:
- Python 3.11+.
- Clang: either Visual Studio Build Tools with the clang component, or llvm-mingw (pass `--llvm <dir>\bin`).
- SDL3 3.4.18 (VC package) unpacked in `.tools/sdl3`.

Your extracted APKs go in `local/extracted/`:

```powershell
python tools/extract_apks.py local/apks local/extracted
```

The output is `build/lcs.exe`. The installer is described in [packaging/windows/README.md](packaging/windows/README.md).

## Command-line options

| Option | Meaning |
| --- | --- |
| `--windowed`, `--size W H` | Run in a window |
| `--no-audio` | Silent OpenAL backend |
| `--trial` | Keep the purchase gate closed |
| `--radio-probe` | Decode every radio stream with the game's MP3 decoder, then exit |
| `--verbose`, `--frames N`, `--watchdog S`, `--shots N pattern%04u.bmp`, `--tap F X Y`, `--press F BUTTON`, `--mpress F BUTTON`, `--autowalk`, `--resize F W H`, `--set KEY VALUE`, `--gltrace` | Diagnostics and scripted tests |

## Not supported yet

- The intro video is skipped.
- C++ exceptions cannot unwind to a `catch`, and `setjmp`/`longjmp` are not supported.
- Rendering goes through the driver's OpenGL ES. There is no Vulkan backend, FSR or DLSS yet.

## Documentation

| File | Contents |
| --- | --- |
| [HANDOVER.md](HANDOVER.md) | Technical status and how the port works |
| [docs/PIPELINE.md](docs/PIPELINE.md) | The recompilation pipeline |
| [docs/SETTINGS.md](docs/SETTINGS.md) | Settings, the host menu and engine notes |
| [docs/REWRITE.md](docs/REWRITE.md) | Plan for the Rust rewrite |
| [docs/PLAN.md](docs/PLAN.md) | Feature roadmap (menu, graphics, stability) |
| [docs/MACOS.md](docs/MACOS.md) | Notes on the macOS port |
| [STARTUP.md](STARTUP.md) | The Android startup sequence |

## Mods (prototype)

Create `mods/` next to `lcs.exe`. Each mod can have its own folder that mirrors the paths inside `data_main.wad`:

```
mods/my-sky/data/timecyc.dat
mods/my-cars/data/handling.cfg
```

- Files directly under `mods/` (`mods/data/...`) work too.
- When two mods replace the same file, the later one in alphabetical order wins. Folders starting with `_` or `.` are off.
- `lcs.log` lists what was loaded, overridden or ignored. The WAD is never modified.
- Only replacing existing files is supported, and only `data/timecyc.dat` has been tested in game.

To get the original files (needs Python):

```powershell
python tools/wad.py list <data_main.wad> <libGame.so>
python tools/wad.py extract <data_main.wad> mods/my-mod data/handling.cfg
```
