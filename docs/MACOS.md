# macOS (Intel) — handover

Prepared on Linux, 22 December 2026. **Nothing here has been compiled or run on a Mac.** The Linux build was re-checked after every
change (build, 25 s run, `LCS_RS_VERIFY=1`: 0 mismatches), so the shared code still works; the macOS branches are written from reading the
code and Apple's documented behaviour and are the first thing to confirm.

Target: Intel Mac with AVX2 (Haswell, 2013, or newer), macOS 12 or newer, x86_64 only. Apple Silicon is a different job (the recompiled C and
the Rust engine are x86_64 with `-march=haswell`; running them under Rosetta might work but nothing here supports or tests it).

## Status (22 December 2026)

Builds and runs on an Intel Mac (macOS 15.8, Intel UHD 620 class). The default renderer is `metal/` (Rust, `liblcs_metal.dylib`,
built by `build.py`): the GLES2 subset the game uses, on Metal, with its own GLSL ES to MSL translation. `LCS_METAL=0` uses ANGLE
instead (R1 below), which is the reference to compare against. Checked with scripted hidden-window runs up to the opening
cutscenes: title and menu frames are pixel-identical to ANGLE, gameplay frames differ by timing and texture filtering only.
Not yet checked by a person: free roaming and driving, sound, resize and fullscreen, save and load. Seen with both renderers,
so not a renderer bug: characters float in the office cutscene (not compared with Windows or Linux). To install, use
[packaging/macos](../packaging/macos/README.md). The rest of this file is the plan written before the first Mac build.

`LCS_SHADERS=<folder> cargo test --release --manifest-path metal/Cargo.toml` translates and compiles captured shader pairs.

## Do this first on the Mac

```bash
git clone https://github.com/illustricious/gta-lcs-pc && cd gta-lcs-pc
bash tools/macos_check.sh            # preflight: prints OK / WARN / FAIL, changes nothing
xcode-select --install               # if the check says so
brew install sdl3 pkg-config cmake   # if missing
rustup target add x86_64-apple-darwin
```

Bring from the Linux PC: nothing is required if the APKs are on the Mac. Otherwise copy the APK folder (base.apk, split_config.arm64_v8a.apk,
the asset pack) or `build/data` (2 GB; contains Rockstar's files, never commit it).

Then, in this order (stop at the first failure and read the matching row of "Risks" below):

1. **Data and sources:** `bash packaging/linux/install.sh --apks ~/folder --no-build` (the installer handles macOS: Homebrew, wheels, paths).
   Data ends up in `~/.local/share/lcs/data`.
2. **ANGLE** (see Risks, R1): put `libEGL.dylib` and `libGLESv2.dylib` into `~/.local/share/lcs/`.
3. **Build:** `bash packaging/linux/install.sh --apks ~/folder --angle <dir with the two dylibs>` (full lift + compile, about the same time as
   on Linux: 5 to 25 minutes). Add `--jobs N` if memory is short.
   For development after that, from a checkout: `PYTHONPATH=~/.local/share/lcs/.pydeps python3 build.py --no-lift --libs ~/.local/share/lcs/data/lib`
   (needs `build/recomp/{G,M,O}` from a previous lift; `--exe` and `--out` choose the paths). The binary is `build/lcs`; copy the data layout
   with `ln -s ~/.local/share/lcs/data build/data`.
4. **First run:** `~/.local/share/lcs/lcs --verbose 2>&1 | tee run.log`. The expected log is the one from Linux: "modules loaded and initialised",
   the GL line, "present: engine renders at ...", then `diag:` lines every second.
5. **Verification:** `LCS_RS_VERIFY=1 ./lcs` must print `engine: verified N calls, 0 mismatches`; `LCS_RS_VERIFY=1 LCS_PORT_TEST=1 ./lcs`
   runs the random port tests (about 20 s).
6. **Acceptance:** title screen, new game, 2 minutes of driving and walking, sound and radio, window resize and fullscreen, quit and relaunch with
   the save loading, `install.sh --uninstall`.

## What was changed for macOS, and what is still Linux-only

| File | Change |
| --- | --- |
| `runtime/platform/posix/compat/windows.h` | macOS branch: `WaitOnAddress`/`WakeByAddress*` on `__ulock_wait/__ulock_wake` (private libsystem calls, the ones libc++'s atomic wait uses; declared by hand), `GetCurrentThreadId` via `pthread_threadid_np`, `GetModuleFileNameA` via `_NSGetExecutablePath`, `malloc_size`, BSD `qsort_r` argument order. The Linux code is unchanged. |
| `runtime/platform/posix/crash.c` | The `setrlimit` stack trick is Linux-only. macOS fixes the main-thread stack at link time instead. |
| `build.py` | Rust target `x86_64-apple-darwin`; links with `-Wl,-stack_size,0x10000000` (256 MiB main thread, as on Windows and Linux). |
| `runtime/rt_android.c` | On macOS ANGLE is always requested (`SDL_HINT_OPENGL_ES_DRIVER`), `libEGL.dylib` / `libGLESv2.dylib` next to the program are passed to SDL (`SDL_VIDEO_EGL_DRIVER`, `SDL_VIDEO_GL_DRIVER`), and the failure message names ANGLE. |
| `packaging/linux/install.sh`, `lcs_data.py` | Homebrew instead of apt, Intel wheel of capstone (pinned SHA-256, filename `macosx_10_9_x86_64`), `.app` bundle in `~/Applications` instead of a `.desktop` file, `--angle DIR`, bash 3.2 compatible. |
| `tools/macos_check.sh` | New preflight. |
| `runtime/platform/posix/os_mem.c` | Not changed: it already treats the fixed address as a hint on macOS and releases a mapping that landed elsewhere. |

## Risks, in the order they are likely to bite

**R1. OpenGL ES (the big one).** macOS has no OpenGL ES. The game asks SDL3 for an ES 2.0 context (`rt_android.c`), which on macOS only works
through ANGLE (ES on top of Metal) loaded by SDL's EGL code. Needed: `libEGL.dylib` and `libGLESv2.dylib`, x86_64.
- Symptom: `OpenGL ES 2.0 context creation failed: ...` or SDL saying it cannot load EGL.
- Sources, easiest first: copy them from an installed Google Chrome (`/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome
  Framework.framework/Libraries/`) or from an Electron app's framework; or build ANGLE (depot_tools, `gn gen` with `angle_enable_metal=true`).
  If they come from a download, clear the quarantine flag: `xattr -dr com.apple.quarantine <file>`.
- Check that Homebrew's SDL3 has EGL support for Cocoa: with `SDL_VIDEO_EGL_DRIVER` set, `SDL_GL_CreateContext` must succeed. If it does not,
  build SDL3 from source (`packaging/linux/install.sh` does this into `<prefix>/sdl3` when `pkg-config sdl3` fails) and look at its CMake
  summary for "EGL". The env-var names are from memory of SDL's source: if they are wrong, `DYLD_FALLBACK_LIBRARY_PATH=<folder>` in the launcher
  achieves the same.
- Fallback if ANGLE is a dead end: desktop OpenGL 4.1 core on macOS means translating the GLES2 calls and shaders (`translator/gen_gl.py`,
  `runtime/present.c`); that is a project of its own, not started.

**R2. Compile errors in the macOS branch.** First failure will be in `windows.h` or `rt_libc.c`. Likely spots: the `__ulock_*` declarations
(`WIN_UL_*` values 1 and 0x100 are from XNU's `ulock.h`), `qsort_r` needing `<stdlib.h>` with the BSD prototype, `_GNU_SOURCE` redefinition
warnings (harmless), `MAP_NORESERVE`. `wchar_t` is 32-bit on both Linux and macOS, so the wide-char shims should carry over. `CLOCK_MONOTONIC`
needs macOS 10.12+.

**R3. Fixed guest addresses.** `build.py` maps libGame at `0x200000000`, OpenAL at `0x210000000`, mpg123 at `0x218000000`. macOS only
accepts them as hints: `os_map_at` fails if something else is there. Symptom: "cannot map" at start-up. Check with `vmmap -summary <pid>`; the main
image sits at `0x100000000` (below), dyld's cache far above. If a collision shows up, change the bases in `MODULES` (`build.py`) and re-lift
(`--base` is passed to `lift.py`). Check `translator/entries_*.txt` first: if those indirect-entry addresses are absolute they need the new bases too.

**R4. Stack.** `-Wl,-stack_size,0x10000000` should give the main thread 256 MiB. Confirm with a deep call: a crash on a guest recursion shows
"HOST SIGNAL 11" (macOS reports a stack overflow as SIGSEGV or SIGBUS; both are caught, on an alternate stack, main thread only). `otool -l lcs |
grep -A3 LC_MAIN` shows `stacksize`.

**R5. SDL on Cocoa.** Window and event handling must stay on the main thread (the game already runs there). Retina: the engine renders at
1920x1080 and scales into the window (`present.c`), so only the viewport size matters; check that `SDL_GetWindowSizeInPixels` is used (it is in
the screenshot code). Alt+Enter and F11 are Windows-style; fullscreen via the green button is SDL's. Audio: OpenAL Soft talks to the host OpenSL
service on SDL3 audio, no CoreAudio code is involved.

**R6. Permissions.** The first access to `~/Documents` (saves, `lcs.ini`, `lcs.log` in `~/Documents/Rockstar Games/...`) can raise a macOS
privacy prompt. If that is unwanted, change `SHGetFolderPathA` in `runtime/platform/posix/compat/shlobj.h` to
`~/Library/Application Support`.

**R7. Rust.** `rust_eh_personality` is defined in `crash.c` as a plain C function; on Mach-O the symbol is `_rust_eh_personality`, which is what the
staticlib references. If `ld` still complains, look at `nm -u build/recomp/engine/x86_64-apple-darwin/release/liblcs_engine.a`.
Linker warnings about the minimum macOS version of the Rust objects are harmless.

**R8. Things that cannot differ but are worth one look.** APFS is case-insensitive by default (Windows is too, Linux was not: no issue). The Python
recompiler is OS-independent; its output on the Mac must equal the Linux output: `diff -r` of `build/recomp/G` against a Linux run is the
fastest sanity check of the toolchain (hash the C files if the trees are not on one machine).

## Debugging cheat sheet

```bash
./lcs --verbose 2>&1 | tee run.log            # JNI calls, file access, GL info
./lcs --watchdog 10                            # guest state if it hangs
LCS_RS_VERIFY=1 ./lcs                          # shadow-verify the Rust ports
otool -L lcs                                   # which dylibs it loads (SDL3, system only)
DYLD_PRINT_LIBRARIES=1 ./lcs 2>&1 | grep -i egl
lldb -- ./lcs --verbose                        # (lldb) run, then `bt`; the guest frame chain is also printed by the crash handler
vmmap -summary $(pgrep lcs)                    # address-space layout (R3)
```

## Rules for this repository

Commits go to `main` of `illustricious/gta-lcs-pc`. Never commit `build/`, `local/`, APKs, OBBs or anything extracted from them. Keep the Linux and
Windows builds working: the macOS code is behind `__APPLE__` / `sys.platform == 'darwin'`. After any change to the shared runtime, rebuild on
Linux and run `LCS_RS_VERIFY=1` before pushing. When the Mac build works, update the "Platforms" line of `README.md`, this file's header, and
`HANDOVER.md`.
