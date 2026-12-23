#!/bin/bash
# The work behind "Install GTA LCS.app" (Install.applescript shows the dialogs). Written for bash 3.2.
#   installer.sh check                     what is already on this Mac and what will be downloaded
#   installer.sh start <install.sh args>   run the installation in the background
#   installer.sh status                    three lines: percent, what is happening, running | ok | failed
#   installer.sh stop                      stop a running installation
set -u
# an app started from Finder has a bare PATH: look where Homebrew, rustup and adb usually are, so nothing is fetched twice
export PATH="$PATH:/usr/local/bin:/opt/homebrew/bin:$HOME/.cargo/bin:$HOME/Library/Android/sdk/platform-tools"
HERE=$(cd "$(dirname "$0")" && pwd)
INSTALL=$HERE/source/packaging/linux/install.sh
[ -f "$INSTALL" ] || INSTALL=$HERE/../linux/install.sh # run from a checkout
PREFIX=${LCS_PREFIX:-$HOME/.local/share/lcs}
LOG=$PREFIX/installer-app.log PID=$PREFIX/installer-app.pid STATUS=$PREFIX/installer-app.status

check() {
    local have="" need=""
    if command -v cargo >/dev/null; then have="$have Rust"; else need="$need Rust (about 200 MB),"; fi
    if { command -v pkg-config >/dev/null && pkg-config --exists sdl3; } || [ -f "$PREFIX/sdl3mac/SDL3.framework/SDL3" ] ||
        [ -f /Library/Frameworks/SDL3.framework/SDL3 ] || [ -f "$HOME/Library/Frameworks/SDL3.framework/SDL3" ]; then
        have="$have SDL3"; else need="$need SDL3 (28 MB),"; fi
    if PYTHONPATH=$PREFIX/.pydeps python3 -c 'import capstone, elftools' 2>/dev/null; then have="$have Python-packages"
    else need="$need two Python packages,"; fi
    echo "Already on this Mac:${have:- nothing yet}"
    need=${need%,}
    echo "To download:${need:- nothing}"
}

start() {
    mkdir -p "$PREFIX"
    rm -f "$STATUS"
    : >"$LOG"
    # its own process group, so that stop can end the compilers too
    nohup perl -e 'setpgrp(0, 0); exec @ARGV' bash -c 'bash "$0" "${@:2}" --prefix "$LCS_P" --yes; echo $? >"$1"' \
        "$INSTALL" "$STATUS" "$@" >"$LOG" 2>&1 </dev/null &
    echo $! >"$PID"
}

status() {
    local percent=2 text="Starting" state=running stage done_of
    stage=$(grep '^==> ' "$LOG" | tail -n 1)
    case $stage in
        *"build tools"*) percent=3 text="Checking the build tools" ;;
        *"Fetching SDL3"*) percent=5 text="Downloading SDL3" ;;
        *"Python packages"*) percent=8 text="Downloading the Python packages" ;;
        *"Importing"*) percent=10 text="Copying the game data" ;;
        *"Copying the sources"*) percent=20 text="Copying the sources" ;;
        *"Recompiling"*)
            percent=22 text="Translating the game"
            done_of=$(grep -o '^  compiled [0-9]*/[0-9]*' "$LOG" | tail -n 1 | grep -o '[0-9]*/[0-9]*')
            if [ -n "$done_of" ]; then
                percent=$((30 + 65 * ${done_of%/*} / ${done_of#*/}))
                text="Compiling the game ($done_of)"
            fi ;;
        *"Done."*) percent=100 text="Installed" ;;
    esac
    if [ -f "$STATUS" ]; then
        if [ "$(cat "$STATUS")" = 0 ]; then state=ok percent=100; else state=failed; fi
    elif ! kill -0 "$(cat "$PID" 2>/dev/null || echo 999999)" 2>/dev/null; then
        sleep 1; [ -f "$STATUS" ] || state=failed
    fi
    printf '%s\n%s\n%s\n' "$percent" "$text" "$state"
}

stop() {
    local p
    p=$(cat "$PID" 2>/dev/null) || return 0
    [ -f "$STATUS" ] || kill -- "-$p" 2>/dev/null || true
}

export LCS_P=$PREFIX
cmd=${1:-}
[ $# -gt 0 ] && shift
case $cmd in
    check) check ;;
    start) start "$@" ;;
    status) status ;;
    stop) stop ;;
    *) echo "usage: installer.sh check | start ARGS | status | stop" >&2; exit 2 ;;
esac
