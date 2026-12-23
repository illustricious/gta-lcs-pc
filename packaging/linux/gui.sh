#!/usr/bin/env bash
# "Install GTA LCS": zenity dialogs and a progress bar over install.sh, so no terminal is needed.
# Installed as /usr/bin/lcs-installer by the .deb (make_deb.sh); also runs from a checkout.
set -u
export PATH="$PATH:$HOME/.cargo/bin"
HERE=$(dirname "$(readlink -f "$0")")
INSTALL=${LCS_INSTALL_SH:-/usr/share/lcs-installer/source/packaging/linux/install.sh}
[ -f "$INSTALL" ] || INSTALL=$HERE/install.sh # run from a checkout
PREFIX=${XDG_DATA_HOME:-$HOME/.local/share}/lcs
LOG=$PREFIX/installer-app.log STATUS=$PREFIX/installer-app.status
TITLE="GTA LCS Installer"
PICK=""
PID=""

command -v zenity >/dev/null || { echo "zenity is needed (sudo apt install zenity), or run install.sh in a terminal" >&2; exit 1; }
cleanup() {
    [ -z "$PID" ] || [ -f "$STATUS" ] || kill -- "-$PID" 2>/dev/null
    [ -z "$PICK" ] || rm -rf "$PICK"
}
trap cleanup EXIT

dlg() { zenity --title="$TITLE" --width=460 "$@"; }
pick_file() { zenity --file-selection --title="$1" --filename="$HOME/Downloads/" --file-filter="$2" --file-filter="All files | *"; }
play() { cd "$PREFIX" && exec "$PREFIX/lcs"; }

if [ -x "$PREFIX/lcs" ]; then
    action=$(dlg --list --height=260 --text="The game is already installed." --column=Action \
        "Play" "Install again (rebuild)" "Uninstall (saves are kept)") || exit 0
    case $action in
        Play) play ;;
        Uninstall*)
            dlg --question --text="Remove the game from $PREFIX?\nSaves in Documents/Rockstar Games are kept." || exit 0
            if out=$(bash "$INSTALL" --uninstall --yes 2>&1); then dlg --info --text="Removed."
            else dlg --error --no-markup --text="$out"; fi
            exit ;;
        "Install again"*) ;;
        *) exit 0 ;;
    esac
fi

dlg --question --ok-label=Continue --cancel-label=Cancel --text="This builds GTA: Liberty City Stories on this PC from YOUR OWN Android copy of the game.

It needs about 6 GB of free space and 10-30 minutes. SDL3, Rust and two Python packages are downloaded if they are missing." || exit 0

source=$(dlg --list --height=300 --text="Where should the game come from?" --column=Source \
    "An .apkm bundle" \
    "Split APKs (base.apk + split_*.apk)" \
    "My Android phone over USB (ADB)" \
    "One merged .apk") || exit 0
args=()
case $source in
    *.apkm*)
        f=$(pick_file "Choose your .apkm file" "APKM bundle | *.apkm") || exit 0
        args=(--apkm "$f") ;;
    "Split APKs"*)
        files=$(zenity --file-selection --multiple --separator=$'\n' --filename="$HOME/Downloads/" --file-filter="APK files | *.apk" \
            --title="Select ALL the split files: base.apk, split_config.arm64_v8a.apk, split_data_main.apk") || exit 0
        PICK=$(mktemp -d) # only the selected files, whatever else is in their folder
        while IFS= read -r f; do ln -s "$f" "$PICK/$(basename "$f")"; done <<<"$files"
        args=(--apks "$PICK") ;;
    *ADB*)
        dlg --question --ok-label=Continue --cancel-label=Cancel --text="On the phone, turn on USB debugging (Developer options), connect it with a cable, and tap Allow when the phone asks." || exit 0
        args=(--adb) ;;
    *merged*)
        f=$(pick_file "Choose the merged .apk (arm64 libraries and game data in one file)" "APK files | *.apk") || exit 0
        args=(--apk "$f") ;;
    *) exit 0 ;;
esac

# the current release has no radio music; the old expansion file adds it (a phone is searched for it by itself)
if [ "${args[0]}" != --adb ] && dlg --question --ok-label="Choose .obb" --cancel-label=Skip \
    --text="Do you also have the old main.*.obb file? It adds the radio stations."; then
    f=$(pick_file "Choose main.*.com.rockstargames.gtalcs.obb" "OBB files | *.obb") && args+=(--obb "$f")
fi

mkdir -p "$PREFIX"
rm -f "$STATUS"
: >"$LOG"
# its own process group, so that Cancel also ends the compilers. --skip-deps: the .deb depends on the build packages.
deps=(--skip-deps)
[ "$INSTALL" != "$HERE/install.sh" ] || deps=() # from a checkout: let install.sh report missing packages
setsid bash -c 'status=$1; shift; bash "$@"; echo $? >"$status"' lcs-install \
    "$STATUS" "$INSTALL" "${args[@]}" --yes "${deps[@]}" >"$LOG" 2>&1 </dev/null &
PID=$!

progress() { # zenity --progress protocol: a number is the percentage, "# text" the label
    local percent=2 text="Starting" done_of line
    while [ ! -f "$STATUS" ] && kill -0 "$PID" 2>/dev/null; do
        case $(grep '^==> ' "$LOG" | tail -n 1) in
            *"build tools"*) percent=3 text="Checking the build tools" ;;
            *"SDL3 is not installed"*) percent=5 text="Building SDL3" ;;
            *"Python packages"*) percent=8 text="Downloading the Python packages" ;;
            *"Importing"*)
                percent=10 text="Copying the game data"
                line=$(grep -E '^(Connect the|Allow USB|Phone connected|Copying )' "$LOG" | tail -n 1)
                case $line in
                    "Connect the"*) text="Waiting for the phone: connect it and turn on USB debugging" ;;
                    "Allow USB"*) text="Tap Allow on the phone's USB debugging prompt" ;;
                    "Copying "*) text=$line ;;
                esac ;;
            *"Copying the sources"*) percent=20 text="Copying the sources" ;;
            *"Recompiling"*)
                percent=22 text="Translating the game"
                done_of=$(grep -o '^  compiled [0-9]*/[0-9]*' "$LOG" | tail -n 1 | grep -o '[0-9]*/[0-9]*')
                if [ -n "$done_of" ]; then
                    percent=$((30 + 65 * ${done_of%/*} / ${done_of#*/}))
                    text="Compiling the game ($done_of)"
                fi ;;
        esac
        printf '%s\n# %s\n' "$percent" "$text" || return
        sleep 1
    done
    echo 100
}

progress | dlg --progress --auto-close --text="Starting" 2>/dev/null
if [ ! -f "$STATUS" ]; then
    sleep 1
    [ -f "$STATUS" ] || { kill -- "-$PID" 2>/dev/null; exit 1; } # cancelled
fi

if [ "$(cat "$STATUS")" = 0 ]; then
    dlg --question --ok-label=Play --cancel-label=Close --text="Installed. It is also in the application menu." && play
else
    dlg --question --ok-label="Show log" --cancel-label=Close --no-markup --text="The installation failed.

$(grep '^ERROR:' "$LOG" | tail -n 3)" && zenity --text-info --title="$LOG" --width=800 --height=600 --filename="$LOG"
    exit 1
fi
