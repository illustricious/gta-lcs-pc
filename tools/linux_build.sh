#!/usr/bin/env bash
# Developer build on Linux (made for Linux Mint 22 / Ubuntu 24.04). Players: use packaging/linux/install.sh. Tested on Ubuntu 24.04 (Mesa Intel, SDL 3.4.18).
# Needs, copied from the Windows PC along with the sources: build/recomp/{G,M,O} (generated C) and build/data (your game).
#   bash tools/linux_build.sh deps    # once: packages, Rust, SDL3 (asks for your password)
#   bash tools/linux_build.sh         # build build/lcs
set -euo pipefail
cd "$(dirname "$0")/.."

if [ "${1:-}" = deps ]; then
    sudo apt-get update
    sudo apt-get install -y build-essential clang cmake git curl pkg-config python3 \
        libgles-dev libegl-dev libx11-dev libxext-dev libxrandr-dev libxcursor-dev libxi-dev libxfixes-dev \
        libxss-dev libxtst-dev libxkbcommon-dev libwayland-dev wayland-protocols libdecor-0-dev \
        libasound2-dev libpulse-dev libpipewire-0.3-dev libudev-dev libdbus-1-dev libdrm-dev libgbm-dev
    command -v cargo >/dev/null || curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    if ! pkg-config --exists sdl3; then
        src=$(mktemp -d)
        git clone --depth 1 --branch release-3.4.18 https://github.com/libsdl-org/SDL.git "$src"
        cmake -S "$src" -B "$src/build" -DCMAKE_BUILD_TYPE=Release
        cmake --build "$src/build" -j"$(nproc)"
        sudo cmake --install "$src/build"
        sudo ldconfig
        rm -rf "$src"
    fi
    echo "Done. Open a new terminal, then: bash tools/linux_build.sh"
    exit 0
fi

[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
for d in build/recomp/G build/data/lib; do
    [ -d "$d" ] || { echo "missing $d: copy it from the Windows PC"; exit 1; }
done
python3 build.py --no-lift --libs build/data/lib
echo "Run it with: ./build/lcs --verbose"
