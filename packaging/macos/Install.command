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

It needs about 6 GB of free space and 10-30 minutes, and downloads what is missing: SDL3, two Python packages, and Rust with a few crates." "Choose game file" || exit 0

FILE=$(osascript -e 'POSIX path of (choose file with prompt "Choose your game file (.apkm, or one merged .apk)")' 2>/dev/null) || exit 0
case $FILE in
    *.apkm) KIND=--apkm ;;
    *.apk) KIND=--apk ;;
    *) echo "Not an .apkm or .apk file: $FILE"; finish 1 ;;
esac

if bash "$SRC/packaging/linux/install.sh" "$KIND" "$FILE" --yes; then
    echo
    echo "Installed. Open \"GTA Liberty City Stories\" from the Applications folder in your home folder."
    ask "Installed. Start the game now?" "Play" && open "$HOME/Applications/GTA Liberty City Stories.app"
    finish 0
fi
echo "The installation failed. The log is in ~/.local/share/lcs/install.log"
finish 1
