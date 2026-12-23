# Linux installer

`install.sh` is the Linux counterpart of `GTA-LCS-<version>-Windows-x64.exe`. It holds no game code and no game data: it takes the game from **your own
Android copy** and recompiles it on your PC. x86_64 with AVX2/FMA (Haswell or newer); tested on Ubuntu 24.04 (Mesa Intel, SDL 3.4.18).

```
bash packaging/linux/install.sh                    # asks where the game comes from
bash packaging/linux/install.sh --apks ~/apks      # folder with base.apk + split_config.*.apk
bash packaging/linux/install.sh --apk game.apk     # one merged APK
bash packaging/linux/install.sh --apkm game.apkm   # APKMirror bundle
bash packaging/linux/install.sh --adb              # a phone over USB (USB debugging on)
bash packaging/linux/install.sh --uninstall        # saves are kept
```

Without a checkout: `git clone https://github.com/illustricious/gta-lcs-pc && bash gta-lcs-pc/packaging/linux/install.sh`.
Options: `--prefix DIR` (default `~/.local/share/lcs`), `--obb FILE` (old `main.*.obb`, brings the radio stations back), `--jobs N`,
`--yes` (no questions, apt installs allowed), `--skip-deps`, `--no-build` (stop after the data import), `--no-menu`.

## Click installer (.deb)

For Ubuntu, Mint and Debian: double-click `GTA-LCS-<version>-Linux-x86_64.deb`, install it, then open **Install GTA LCS** from the
application menu. A wizard (`gui.sh`) asks where the game comes from (`.apkm`, split APKs, a phone over ADB, or a merged APK),
shows a progress bar and starts the game. The package depends on the build tools, so the package installer fetches them.
Removing the package does not remove the game: use **Uninstall** in the wizard first. Other distributions use `install.sh`.

Build the package with `bash packaging/linux/make_deb.sh` (output in `build/installer/`).

## What it does

1. **Build tools.** With apt it lists the missing packages (compiler, SDL3 build dependencies, ...) and installs them with `sudo apt-get`
   after asking. SDL3 is not packaged for Ubuntu 24.04: if `pkg-config sdl3` fails it builds `release-3.4.18` into `<prefix>/sdl3`
   (no sudo). Without cargo it offers rustup (into `~/.cargo`): the engine is built from source. capstone 5.0.6 and pyelftools 0.32 come as wheels from PyPI, checked
   against pinned SHA-256 values, into `<prefix>/.pydeps`.
2. **Data.** `lcs_data.py` (Python standard library only) takes the APKs from the folder, the merged APK or the phone, and unpacks
   `assets/`, the three arm64 libraries and the launcher icons into `<prefix>/data`. Member names are checked (no `..`, no symlinks).
   For a phone it downloads Google's platform-tools unless `adb` is installed. With an old OBB it builds `data_music.wad`
   (`tools/extract_radio_wad.py`).
3. **Build.** `build.py` lifts, compiles and links `<prefix>/lcs`, then deletes the generated C (hundreds of MB). Expect about 5 minutes on 16
   threads and up to 25 minutes on a 4-core laptop. The log is `<prefix>/install.log`.
4. **Menu entry.** `~/.local/share/applications/lcs.desktop` (icon from the APK) and a link `~/.local/bin/lcs`.

## Layout

| Location | Contents |
| --- | --- |
| `<prefix>/lcs` | The game, built on this PC |
| `<prefix>/data/{lib,assets,res}` | From your APKs (arm64 libraries, game data, icons) |
| `<prefix>/src` | Sources used for the build |
| `~/Documents/Rockstar Games/GTA Liberty City Stories` | Saves, `lcs.ini`, `lcs.log` (kept on uninstall) |

To rebuild after an update, run the installer again with the same source.
