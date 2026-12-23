#!/usr/bin/env bash
# GTA: Liberty City Stories PC - Linux and macOS installer (x86_64; Ubuntu 24.04 / Linux Mint 22 tested, Intel Mac not yet:
# the macOS paths marked "macOS" below were written without a Mac to run them on, see docs/MACOS.md).
#
# Contains no game code and no game data. On your PC it
#   1. checks (and with your OK installs, via apt) the build tools and SDL3,
#   2. copies the data of YOUR OWN Android copy of the game: from a phone over ADB, or from APK files,
#   3. recompiles libGame.so into a native `lcs` (about 5-25 min depending on the CPU),
#   4. adds a menu entry (and ~/.local/bin/lcs).
#
#   bash packaging/linux/install.sh                       # asks where the game comes from
#   bash packaging/linux/install.sh --apks ~/apks         # folder with base.apk + split_config.*.apk
#   bash packaging/linux/install.sh --apk game.apk        # one merged APK
#   bash packaging/linux/install.sh --apkm game.apkm      # an APKMirror bundle (a zip of split APKs)
#   bash packaging/linux/install.sh --adb                 # pull from a phone (USB debugging)
#   bash packaging/linux/install.sh --uninstall           # saves in ~/Documents/Rockstar Games are kept
# Options: --prefix DIR (default ~/.local/share/lcs)  --obb FILE (old main.*.obb: radio)  --jobs N
#          --yes (no questions, installs allowed)  --skip-deps  --no-build  --no-menu
#          --angle DIR (macOS, optional: libEGL.dylib + libGLESv2.dylib for LCS_METAL=0; the game renders with Metal)
set -euo pipefail

REPO_URL=${LCS_REPO_URL:-https://github.com/illustricious/gta-lcs-pc}
SDL_TAG=release-3.4.18
PY_WHEELS=(capstone==5.0.6 pyelftools==0.32)
# sha256 of the wheels above (manylinux x86_64 / pure Python), checked after the download
SHA_capstone=0358855773100bb91ae6681fabce7299df83156945ba943f6211061a592c54a6
OS=$(uname -s)
[ "$OS" != Darwin ] || SHA_capstone=539191906a34ad1c573ec12b787b2caf154ea41175db6ded9def00aea8151099 # macosx_10_9_x86_64
SHA_pyelftools=013df952a006db5e138b1edf6d8a68ecc50630adbd0d83a2d41e7f846163d738
SDL_MAC_DMG=https://github.com/libsdl-org/SDL/releases/download/${SDL_TAG}/SDL3-${SDL_TAG#release-}.dmg
SHA_sdl_mac=c1adf3da91108dbc3e4205da5dacebc203085d283fa89e86eb2c889abd03a853
APT_PKGS=(build-essential clang cmake git curl pkg-config python3 unzip
    libgles-dev libegl-dev libx11-dev libxext-dev libxrandr-dev libxcursor-dev libxi-dev libxfixes-dev
    libxss-dev libxtst-dev libxkbcommon-dev libwayland-dev wayland-protocols libdecor-0-dev
    libasound2-dev libpulse-dev libpipewire-0.3-dev libudev-dev libdbus-1-dev libdrm-dev libgbm-dev)

PREFIX=${XDG_DATA_HOME:-$HOME/.local/share}/lcs
SRC_KIND="" SRC_ARG="" OBB="" ANGLE="" YES=0 DEPS=1 BUILD=1 MENU=1 UNINSTALL=0
JOBS=$(nproc 2>/dev/null || sysctl -n hw.logicalcpu 2>/dev/null || echo 4)
say() { printf '\n==> %s\n' "$*"; }
die() { printf '\nERROR: %s\n' "$*" >&2; exit 1; }
ask() { # ask "question" -> 0 for yes
    [ "$YES" = 1 ] && return 0
    [ -t 0 ] || return 1
    read -r -p "$1 [y/N] " a; [[ $a == [yY]* ]]
}

while [ $# -gt 0 ]; do
    case $1 in
        --apks) SRC_KIND=apks; SRC_ARG=${2:?}; shift 2 ;;
        --apk) SRC_KIND=apk; SRC_ARG=${2:?}; shift 2 ;;
        --apkm) SRC_KIND=apkm; SRC_ARG=${2:?}; shift 2 ;;
        --adb) SRC_KIND=adb; shift ;;
        --obb) OBB=${2:?}; shift 2 ;;
        --angle) ANGLE=${2:?}; shift 2 ;;
        --prefix) PREFIX=${2:?}; shift 2 ;;
        --jobs) JOBS=${2:?}; shift 2 ;;
        --yes|-y) YES=1; shift ;;
        --skip-deps) DEPS=0; shift ;;
        --no-build) BUILD=0; shift ;;
        --no-menu) MENU=0; shift ;;
        --uninstall) UNINSTALL=1; shift ;;
        -h|--help) sed -n 2,18p "$0"; exit 0 ;;
        *) die "unknown option: $1 (see --help)" ;;
    esac
done
PREFIX=$(python3 -c 'import os,sys; print(os.path.abspath(os.path.expanduser(sys.argv[1])))' "$PREFIX")  # realpath -m is missing on older macOS
DESKTOP=${XDG_DATA_HOME:-$HOME/.local/share}/applications/lcs.desktop
APP=$HOME/Applications/GTA\ Liberty\ City\ Stories.app
LINK=$HOME/.local/bin/lcs

if [ $UNINSTALL = 1 ]; then
    say "Uninstall: $PREFIX"
    case $PREFIX in /|"$HOME"|"$HOME/") die "refusing to remove $PREFIX" ;; esac
    ask "Remove $PREFIX, the menu entry and ~/.local/bin/lcs? (saves in ~/Documents/Rockstar Games are kept)" || exit 1
    rm -rf "$PREFIX"; rm -f "$DESKTOP"; rm -rf "$HOME/Applications/GTA Liberty City Stories.app"; [ -L "$LINK" ] && rm -f "$LINK"
    echo "Removed."; exit 0
fi

[ "$(uname -m)" = x86_64 ] || die "x86_64 only (the build uses -march=haswell; on an Apple Silicon Mac there is no support yet)"
if [ "$OS" = Darwin ]; then # macOS
    sysctl -n machdep.cpu.leaf7_features machdep.cpu.features 2>/dev/null | grep -qi avx2 || die "this CPU has no AVX2 (Haswell or newer is required)"
else
    grep -qm1 avx2 /proc/cpuinfo || die "this CPU has no AVX2/FMA (Haswell or newer is required)"
fi

# ---- sources: this checkout, or a fresh clone -------------------------------------------------------------
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd "$HERE/../.." 2>/dev/null && pwd || true)
CLEAN=""
APKM_TMP=""
trap '[ -n "$CLEAN" ] && rm -rf "$CLEAN"; [ -n "$APKM_TMP" ] && rm -rf "$APKM_TMP"; true' EXIT
if [ ! -f "$ROOT/build.py" ]; then
    command -v git >/dev/null || die "git is needed to fetch the sources"
    ROOT=$(mktemp -d); CLEAN=$ROOT
    say "Fetching the sources from $REPO_URL"
    git clone --depth 1 "$REPO_URL" "$ROOT"
fi

# ---- what to install from --------------------------------------------------------------------------------
if [ -z "$SRC_KIND" ]; then
    if [ -t 0 ]; then
        echo "Where is your copy of GTA: Liberty City Stories (Android)?"
        echo "  1) a phone with the game installed, over USB (ADB)"
        echo "  2) APK files on this PC (base.apk + split_config.arm64_v8a.apk + the asset pack)"
        echo "  3) one merged APK"
        echo "  4) an .apkm bundle"
        read -r -p "Choose 1-4: " n
        case $n in
            1) SRC_KIND=adb ;;
            2) SRC_KIND=apks; read -r -e -p "Folder with the .apk files: " SRC_ARG ;;
            3) SRC_KIND=apk; read -r -e -p "Path of the .apk: " SRC_ARG ;;
            4) SRC_KIND=apkm; read -r -e -p "Path of the .apkm: " SRC_ARG ;;
            *) die "no source chosen" ;;
        esac
        SRC_ARG=${SRC_ARG/#\~/$HOME}
        if [ -z "$OBB" ] && [ $SRC_KIND != adb ]; then
            read -r -e -p "Old main.*.obb for the radio stations (Enter to skip): " OBB; OBB=${OBB/#\~/$HOME}
        fi
    else
        SRC_KIND=adb
    fi
fi
case $SRC_KIND in
    apks) [ -d "$SRC_ARG" ] || die "not a folder: $SRC_ARG" ;;
    apk|apkm) [ -f "$SRC_ARG" ] || die "not a file: $SRC_ARG" ;;
esac
[ -z "$OBB" ] || [ -f "$OBB" ] || die "not a file: $OBB"

# ---- 1. build tools --------------------------------------------------------------------------------------
if [ $DEPS = 1 ]; then
    say "Checking the build tools"
    if [ "$OS" = Darwin ]; then # macOS: only the Xcode command line tools; SDL3 and Rust are fetched below, no sudo
        xcode-select -p >/dev/null 2>&1 || die "install the Xcode command line tools first: xcode-select --install"
    elif command -v apt-get >/dev/null; then
        missing=()
        for p in "${APT_PKGS[@]}"; do dpkg -s "$p" >/dev/null 2>&1 || missing+=("$p"); done
        if [ ${#missing[@]} -gt 0 ]; then
            echo "Missing packages: ${missing[*]}"
            ask "Install them with sudo apt-get?" || die "install them, or rerun with --yes (or --skip-deps if you have them)"
            sudo apt-get update
            sudo apt-get install -y "${missing[@]}"
        fi
    else
        for c in clang cmake git pkg-config python3; do command -v $c >/dev/null || die "$c is missing (no apt here: install clang, cmake, git, pkg-config, python3 and the SDL3 build dependencies)"; done
    fi
fi
for c in clang python3; do command -v $c >/dev/null || die "$c is missing"; done
mkdir -p "$PREFIX"
LOG=$PREFIX/install.log; : >"$LOG"
export PKG_CONFIG_PATH=${PKG_CONFIG_PATH:-}

# macOS without a Homebrew SDL3: the official framework, plus a stand-in for the one pkg-config call build.py makes
if [ "$OS" = Darwin ] && ! { command -v pkg-config >/dev/null && pkg-config --exists sdl3; }; then
    SDLDIR=$PREFIX/sdl3mac
    if [ ! -f "$SDLDIR/SDL3.framework/SDL3" ]; then # an SDL3 framework the player already has
        for d in "$HOME/Library/Frameworks" /Library/Frameworks; do
            [ ! -f "$d/SDL3.framework/SDL3" ] || SDLDIR=$d
        done
    fi
    if [ ! -f "$SDLDIR/SDL3.framework/SDL3" ]; then
        say "Fetching SDL3 ($SDL_MAC_DMG)"
        ask "Download SDL3 (28 MB) from github.com/libsdl-org?" || die "SDL3 is needed (or: brew install sdl3 pkg-config)"
        tmp=$(mktemp -d)
        curl --proto '=https' --tlsv1.2 -fsSL -o "$tmp/sdl.dmg" "$SDL_MAC_DMG"
        [ "$(shasum -a 256 "$tmp/sdl.dmg" | cut -d' ' -f1)" = "$SHA_sdl_mac" ] || die "SDL3: checksum mismatch"
        hdiutil attach -quiet -nobrowse -readonly -mountpoint "$tmp/mnt" "$tmp/sdl.dmg"
        mkdir -p "$SDLDIR"
        cp -R "$tmp"/mnt/SDL3.xcframework/macos-*/SDL3.framework "$SDLDIR/"
        hdiutil detach -quiet "$tmp/mnt"
        rm -rf "$tmp"
    fi
    mkdir -p "$PREFIX/sdl3mac/include" "$PREFIX/bin"
    ln -sfn "$SDLDIR/SDL3.framework/Headers" "$PREFIX/sdl3mac/include/SDL3"
    cat >"$PREFIX/bin/pkg-config" <<SHIM
#!/bin/sh
case "\$1" in
    --exists) exit 0 ;;
    --modversion) echo "${SDL_TAG#release-}" ;;
    --libs) echo "-F$SDLDIR -framework SDL3 -Wl,-rpath,$SDLDIR" ;;
esac
SHIM
    chmod +x "$PREFIX/bin/pkg-config"
    export PATH="$PREFIX/bin:$PATH" CPATH="$PREFIX/sdl3mac/include:${CPATH:-}"
    case $SDLDIR in *" "*) die "the install folder must not contain spaces: $PREFIX" ;; esac
fi

if ! pkg-config --exists sdl3 && [ ! -f "$PREFIX/sdl3/lib/pkgconfig/sdl3.pc" ] && [ ! -f "$PREFIX/sdl3/lib64/pkgconfig/sdl3.pc" ]; then
    say "SDL3 is not installed: building $SDL_TAG into $PREFIX/sdl3 (no sudo)"
    tmp=$(mktemp -d)
    git clone --depth 1 --branch "$SDL_TAG" https://github.com/libsdl-org/SDL.git "$tmp/sdl" >>"$LOG" 2>&1
    cmake -S "$tmp/sdl" -B "$tmp/b" -DCMAKE_BUILD_TYPE=Release -DSDL_TESTS=OFF -DSDL_EXAMPLES=OFF -DCMAKE_INSTALL_PREFIX="$PREFIX/sdl3" >>"$LOG" 2>&1
    cmake --build "$tmp/b" -j"$JOBS" >>"$LOG" 2>&1
    cmake --install "$tmp/b" >>"$LOG" 2>&1
    rm -rf "$tmp"
fi
for d in "$PREFIX/sdl3/lib/pkgconfig" "$PREFIX/sdl3/lib64/pkgconfig"; do
    [ -d "$d" ] && export PKG_CONFIG_PATH="$d:$PKG_CONFIG_PATH" && export CPATH="$PREFIX/sdl3/include:${CPATH:-}"
done
pkg-config --exists sdl3 || die "SDL3 not found by pkg-config"
echo "SDL3 $(pkg-config --modversion sdl3)"

# cargo builds the Rust engine. engine/prebuilt is older than the hooks in game/patches.toml and no longer links.
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
if ! command -v cargo >/dev/null; then
    echo "Rust (cargo) is needed for the engine (and on macOS for the Metal renderer)."
    ask "Install Rust with rustup (to ~/.cargo, no sudo)?" || die "install Rust: https://rustup.rs"
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
    . "$HOME/.cargo/env"
fi

# capstone + pyelftools (pinned wheels, hash-checked) for the recompiler
PYDEPS=$PREFIX/.pydeps
if ! PYTHONPATH=$PYDEPS python3 -c 'import capstone, elftools' 2>/dev/null; then
    say "Fetching the recompiler's Python packages (${PY_WHEELS[*]})"
    PYDEPS=$PYDEPS SHA_capstone=$SHA_capstone SHA_pyelftools=$SHA_pyelftools python3 - "${PY_WHEELS[@]}" <<'PY'
import hashlib, io, json, os, sys, urllib.request, zipfile
dest = os.environ['PYDEPS']
os.makedirs(dest, exist_ok=True)
for spec in sys.argv[1:]:
    name, version = spec.split('==')
    info = json.load(urllib.request.urlopen('https://pypi.org/pypi/%s/%s/json' % (name, version)))
    want = os.environ['SHA_' + name]
    for f in info['urls']:
        if f['digests']['sha256'] == want:
            data = urllib.request.urlopen(f['url']).read()
            if hashlib.sha256(data).hexdigest() != want:
                sys.exit('%s: checksum mismatch' % f['filename'])
            zipfile.ZipFile(io.BytesIO(data)).extractall(dest)
            print('  ' + f['filename'])
            break
    else:
        sys.exit('%s %s: pinned wheel not found on PyPI' % (name, version))
PY
fi
PYTHONPATH=$PYDEPS python3 -c 'import capstone, elftools' || die "capstone/pyelftools unusable"

# ---- 2. game data ----------------------------------------------------------------------------------------
say "Importing the game data"
args=(--dest "$PREFIX/data")
if [ $SRC_KIND = apkm ]; then # keep only the splits the importer reads
    APKM_TMP=$(mktemp -d)
    unzip -q "$SRC_ARG" 'base.apk' 'split_config.arm64_v8a.apk' 'split_data_main.apk' -d "$APKM_TMP" \
        || die "not an .apkm with base.apk, split_config.arm64_v8a.apk and split_data_main.apk: $SRC_ARG"
    SRC_KIND=apks SRC_ARG=$APKM_TMP
fi
case $SRC_KIND in apks) args+=(--apks "$SRC_ARG") ;; apk) args+=(--apk "$SRC_ARG") ;; esac
[ -z "$OBB" ] || args+=(--obb "$OBB")
python3 "$ROOT/packaging/linux/lcs_data.py" "${args[@]}"
[ -f "$PREFIX/data/lib/libGame.so" ] || die "libGame.so missing after the import"

[ $BUILD = 1 ] || { echo "--no-build: stopping after the data import ($PREFIX/data)."; exit 0; }

# ---- 3. recompile ----------------------------------------------------------------------------------------
say "Copying the sources to $PREFIX/src"
rm -rf "$PREFIX/src"; mkdir -p "$PREFIX/src"
(cd "$ROOT" && tar -c --exclude=engine/target --exclude=metal/target --exclude=.git build.py engine game metal runtime translator tools) | tar -x -C "$PREFIX/src"

say "Recompiling libGame.so with $JOBS jobs (lift, compile, link). This takes a while; log: $LOG"
set +e
(cd "$PREFIX/src" && PYTHONPATH=$PYDEPS python3 -u build.py --jobs "$JOBS" --libs "$PREFIX/data/lib" --out "$PREFIX/.build" --exe "$PREFIX/lcs" 2>&1) \
    | tee -a "$LOG" | grep --line-buffered -E '^(lib[A-Za-z_0-9]+\.so:|imports:|  compiled|built|FAILED|error|command failed)'
status=${PIPESTATUS[0]}
set -e
if [ "$status" != 0 ] || [ ! -x "$PREFIX/lcs" ]; then
    echo; tail -n 25 "$LOG"; die "the build failed (full log: $LOG)"
fi
rm -rf "$PREFIX/.build"   # generated C and objects (hundreds of MB); rerun the installer to rebuild

# ---- macOS: optional ANGLE (for LCS_METAL=0) ------------------------------------------------------------
if [ "$OS" = Darwin ]; then
    if [ -n "$ANGLE" ]; then
        [ -f "$ANGLE/libEGL.dylib" ] && [ -f "$ANGLE/libGLESv2.dylib" ] || die "--angle: libEGL.dylib and libGLESv2.dylib not found in $ANGLE"
        cp "$ANGLE/libEGL.dylib" "$ANGLE/libGLESv2.dylib" "$PREFIX/"
    fi
fi

# ---- 4. menu entry ---------------------------------------------------------------------------------------
if [ $MENU = 1 ]; then
    icon=$(ls -S "$PREFIX"/data/res/mipmap-*/ic_launcher.png 2>/dev/null | head -n1 || true)
    [ -z "$icon" ] || cp "$icon" "$PREFIX/lcs.png"
    mkdir -p "$(dirname "$LINK")"
fi
if [ $MENU = 1 ] && [ "$OS" = Darwin ]; then # macOS: a small .app whose launcher runs the real binary
    rm -rf "$APP"; mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
    cat >"$APP/Contents/MacOS/lcs-launch" <<LAUNCH
#!/bin/bash
cd "$PREFIX" && exec "$PREFIX/lcs" "\$@"
LAUNCH
    chmod +x "$APP/Contents/MacOS/lcs-launch"
    if [ -f "$PREFIX/lcs.png" ]; then # icns only takes standard sizes; the launcher icon is 192x192
        sips -z 256 256 "$PREFIX/lcs.png" --out "$PREFIX/icon256.png" >/dev/null 2>&1 &&
            sips -s format icns "$PREFIX/icon256.png" --out "$APP/Contents/Resources/lcs.icns" >/dev/null 2>&1 || true
        rm -f "$PREFIX/icon256.png"
    fi
    cat >"$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>GTA Liberty City Stories</string>
<key>CFBundleIdentifier</key><string>local.lcs.recomp</string>
<key>CFBundleExecutable</key><string>lcs-launch</string>
<key>CFBundleIconFile</key><string>lcs</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.4.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
    ln -sfn "$PREFIX/lcs" "$LINK"
elif [ $MENU = 1 ]; then
    cat >"$DESKTOP" <<DESK
[Desktop Entry]
Type=Application
Name=GTA: Liberty City Stories PC
Comment=Recompiled Android version
Exec="$PREFIX/lcs"
Path=$PREFIX
Icon=$( [ -f "$PREFIX/lcs.png" ] && echo "$PREFIX/lcs.png" || echo applications-games )
Terminal=false
Categories=Game;
DESK
    ln -sfn "$PREFIX/lcs" "$LINK"
    command -v update-desktop-database >/dev/null && update-desktop-database "$(dirname "$DESKTOP")" 2>/dev/null || true
fi

if [ "$OS" = Darwin ]; then say "Done. Open \"GTA Liberty City Stories\" in ~/Applications, or run: $PREFIX/lcs"
else say "Done. Start it from the application menu, or run: $PREFIX/lcs"; fi
echo "Saves, lcs.ini and lcs.log: ~/Documents/Rockstar Games/GTA Liberty City Stories"
