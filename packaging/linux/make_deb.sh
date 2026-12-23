#!/usr/bin/env bash
# Build the double-click installer for Ubuntu / Mint / Debian:
#   bash packaging/linux/make_deb.sh      -> build/installer/GTA-LCS-<version>-Linux-x86_64.deb
# The package holds the sources and the zenity wizard (gui.sh), no game code and no game data.
set -euo pipefail
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
VERSION=$(sed -n 's/^#define AppVersion "\(.*\)"/\1/p' "$ROOT/packaging/windows/lcs.iss")
# the build packages: the same list install.sh checks
APT_PKGS=$(sed -n '/^APT_PKGS=(/,/)$/p' "$HERE/install.sh" | sed 's/^APT_PKGS=(//; s/)$//')
DEPENDS=$(echo $APT_PKGS zenity adb | sed 's/ /, /g')

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
APPDIR=$STAGE/usr/share/lcs-installer/source
mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$APPDIR"

# only files git knows or would add: ignored files (APKs, OBBs, build output, the game's icon) can never get in
(cd "$ROOT" && git ls-files -z --cached --others --exclude-standard -- \
    build.py engine game metal runtime translator tools packaging/linux ':!engine/prebuilt' |
    tar -c --null -T -) | tar -x -C "$APPDIR"
install -m755 "$HERE/gui.sh" "$STAGE/usr/bin/lcs-installer"

cat >"$STAGE/usr/share/applications/lcs-installer.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=Install GTA LCS
Comment=Build GTA: Liberty City Stories from your own Android copy
Exec=lcs-installer
Icon=system-software-install
Terminal=false
Categories=Game;
DESK
cat >"$STAGE/DEBIAN/control" <<CONTROL
Package: lcs-installer
Version: $VERSION
Architecture: amd64
Maintainer: illustricious <noreply@github.com>
Section: games
Priority: optional
Depends: $DEPENDS
Description: Installer for the GTA: Liberty City Stories PC port
 Opens from the application menu as "Install GTA LCS". It takes the game from your
 own Android copy (phone over ADB, .apkm, split APKs or a merged APK) and
 recompiles it on this PC. Contains no game code or data.
CONTROL

mkdir -p "$ROOT/build/installer"
OUT=$ROOT/build/installer/GTA-LCS-${VERSION}-Linux-x86_64.deb
chmod -R u=rwX,go=rX "$STAGE"
dpkg-deb --root-owner-group --build "$STAGE" "$OUT" >/dev/null
echo "built $OUT"
