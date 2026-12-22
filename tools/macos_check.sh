#!/usr/bin/env bash
# Preflight for an Intel Mac: run this first (bash tools/macos_check.sh). Changes nothing, prints OK / WARN / FAIL per item.
# See docs/MACOS.md. Written for bash 3.2 (the one macOS ships).
cd "$(dirname "$0")/.."
fails=0
ok() { printf '  OK    %s\n' "$*"; }
warn() { printf '  WARN  %s\n' "$*"; }
bad() { printf '  FAIL  %s\n' "$*"; fails=$((fails + 1)); }

echo "System"
[ "$(uname -s)" = Darwin ] && ok "macOS $(sw_vers -productVersion 2>/dev/null)" || bad "not macOS"
[ "$(uname -m)" = x86_64 ] && ok "x86_64" || bad "uname -m is $(uname -m): this build is Intel only (a Rosetta shell reports x86_64 but the Rust and C targets must match; not supported yet)"
if sysctl -n machdep.cpu.leaf7_features machdep.cpu.features 2>/dev/null | grep -qi avx2; then ok "AVX2 (the build uses -march=haswell)"; else bad "no AVX2: Haswell (2013) or newer is required"; fi
sysctl -n machdep.cpu.brand_string 2>/dev/null | sed 's/^/        /'
free_gb=$(df -g . 2>/dev/null | awk 'NR==2{print $4}')
[ "${free_gb:-0}" -ge 10 ] && ok "${free_gb} GB free" || warn "only ${free_gb:-?} GB free here (data 2 GB + build 1 GB, more while unpacking APKs)"

echo "Toolchain"
xcode-select -p >/dev/null 2>&1 && ok "Xcode command line tools: $(xcode-select -p)" || bad "xcode-select --install"
command -v clang >/dev/null && ok "$(clang --version | head -n1)" || bad "clang missing"
command -v brew >/dev/null && ok "Homebrew $(brew --prefix)" || warn "no Homebrew (needed for sdl3/pkg-config unless installed otherwise)"
if command -v pkg-config >/dev/null; then
    if pkg-config --exists sdl3; then ok "SDL3 $(pkg-config --modversion sdl3)"; else bad "pkg-config does not find sdl3 (brew install sdl3; export PKG_CONFIG_PATH=\$(brew --prefix)/lib/pkgconfig)"; fi
else bad "pkg-config missing (brew install pkg-config)"; fi
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
if command -v cargo >/dev/null; then
    ok "$(cargo --version)"
    if command -v rustup >/dev/null; then
        rustup target list --installed 2>/dev/null | grep -q '^x86_64-apple-darwin$' && ok "Rust target x86_64-apple-darwin" || bad "rustup target add x86_64-apple-darwin"
    else warn "no rustup: make sure rustc targets x86_64-apple-darwin"; fi
else bad "cargo missing (https://rustup.rs)"; fi
command -v python3 >/dev/null && ok "$(python3 --version)" || bad "python3 missing"
if python3 -c 'import capstone, elftools' 2>/dev/null; then ok "capstone + pyelftools importable"
elif PYTHONPATH="$HOME/.local/share/lcs/.pydeps" python3 -c 'import capstone, elftools' 2>/dev/null; then ok "capstone + pyelftools in ~/.local/share/lcs/.pydeps"
else warn "capstone/pyelftools not found: install.sh fetches pinned wheels into <prefix>/.pydeps (or: python3 -m pip install -r requirements.txt)"; fi

echo "OpenGL ES (ANGLE)"
found=""
for d in "$HOME/.local/share/lcs" . build /usr/local/lib "$(command -v brew >/dev/null && brew --prefix)/lib"; do
    [ -f "$d/libEGL.dylib" ] && [ -f "$d/libGLESv2.dylib" ] && found="$d" && break
done
if [ -n "$found" ]; then ok "libEGL.dylib + libGLESv2.dylib in $found"; else
    warn "no ANGLE libraries (libEGL.dylib, libGLESv2.dylib) found: the game cannot open a window without them."
    chrome="/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Libraries"
    [ -f "$chrome/libEGL.dylib" ] && warn "Chrome has a copy: $chrome" || true
fi

echo "Game data"
if [ -f build/data/lib/libGame.so ]; then ok "build/data/lib/libGame.so"
elif ls "$HOME"/.local/share/lcs/data/lib/libGame.so >/dev/null 2>&1; then ok "installed data in ~/.local/share/lcs/data"
else warn "no game data yet: bash packaging/linux/install.sh --apks FOLDER (see docs/MACOS.md)"; fi

echo
[ $fails -eq 0 ] && echo "Ready." || echo "$fails item(s) to fix."
exit $((fails > 0))
