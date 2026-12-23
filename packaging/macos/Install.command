#!/bin/bash
# Double-click installer for macOS (Intel). Asks for your own copy of the game, then runs packaging/linux/install.sh,
# which recompiles it on this Mac. Contains no game code and no game data. Written for bash 3.2.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
SRC=$HERE/source
[ -f "$SRC/packaging/linux/install.sh" ] || SRC=$(cd "$HERE/../.." && pwd) # run from a checkout

finish() { echo; read -r -p "Press Enter to close this window. " _; exit "$1"; }
ask() { osascript -e "button returned of (display dialog \"$1\" buttons {\"Cancel\", \"$2\"} default button 2 cancel button 1 with title \"GTA LCS Installer\")" >/dev/null 2>&1; }

if ! xcode-select -p >/dev/null 2>&1; then
    xcode-select --install
    echo "Install the Command Line Tools in the window that just opened, then run this installer again."
    finish 1
fi

ask "This builds GTA: Liberty City Stories on this Mac from YOUR OWN Android copy of the game.

It needs about 6 GB of free space and 10-30 minutes, and downloads what is missing: SDL3, two Python packages, and Rust with a few crates." "Continue" || exit 0

PHONE="My Android phone over USB (ADB)"
BUNDLE="An .apkm bundle"
MERGED="One merged .apk"
SPLIT="A folder with split APKs"
choose_file() { osascript -e "POSIX path of (choose file with prompt \"$1\")" 2>/dev/null; }
choose_folder() { osascript -e "POSIX path of (choose folder with prompt \"$1\")" 2>/dev/null; }
FROM=$(osascript -e "choose from list {\"$PHONE\", \"$BUNDLE\", \"$MERGED\", \"$SPLIT\"} with title \"GTA LCS Installer\" with prompt \"Where should the game come from?\" default items {\"$BUNDLE\"}" 2>/dev/null) || exit 0

case $FROM in
    "$PHONE")
        ask "On the phone, turn on USB debugging (Developer options), connect it with a cable, and tap Allow when the phone asks." "Continue" || exit 0
        ARGS=(--adb) ;;
    "$BUNDLE")
        FILE=$(choose_file "Choose your .apkm file") || exit 0
        case $FILE in *.apkm) ARGS=(--apkm "$FILE") ;; *) echo "Not an .apkm file: $FILE"; finish 1 ;; esac ;;
    "$MERGED")
        FILE=$(choose_file "Choose the merged .apk (arm64 libraries and game data in one file)") || exit 0
        case $FILE in *.apk) ARGS=(--apk "$FILE") ;; *) echo "Not an .apk file: $FILE"; finish 1 ;; esac ;;
    "$SPLIT")
        DIR=$(choose_folder "Choose the folder with base.apk, split_config.arm64_v8a.apk and split_data_main.apk") || exit 0
        [ -f "${DIR%/}/base.apk" ] || { echo "No base.apk in: $DIR"; finish 1; }
        ARGS=(--apks "${DIR%/}") ;;
    *) exit 0 ;; # Cancel
esac

# the current release has no radio music; the old expansion file adds it (the phone is searched for it by itself)
if [ "$FROM" != "$PHONE" ] && osascript -e 'button returned of (display dialog "Do you also have the old main.*.obb file? It adds the radio stations." buttons {"Skip", "Choose .obb"} default button 1 with title "GTA LCS Installer")' 2>/dev/null | grep -q Choose; then
    OBB=$(choose_file "Choose main.*.com.rockstargames.gtalcs.obb") && ARGS+=(--obb "$OBB")
fi

if bash "$SRC/packaging/linux/install.sh" "${ARGS[@]}" --yes; then
    echo
    echo "Installed. Open \"GTA Liberty City Stories\" from the Applications folder in your home folder."
    ask "Installed. Start the game now?" "Play" && open "$HOME/Applications/GTA Liberty City Stories.app"
    finish 0
fi
echo "The installation failed. The log is in ~/.local/share/lcs/install.log"
finish 1
