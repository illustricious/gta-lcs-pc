#!/bin/bash
# Builds build/installer/GTA-LCS-macOS-Installer.dmg: the sources and a double-click installer. No game files: only
# what git tracks or would track (.gitignore keeps build/, local/ and the icon made from the APK out).
set -euo pipefail
cd "$(dirname "$0")/../.."
version=0.4.0
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/source" build/installer
git ls-files -co --exclude-standard -- build.py engine game metal runtime translator tools packaging README.md docs \
    | grep -v -e '^engine/prebuilt/' -e '\.apkm\{0,1\}$' -e '\.obb$' -e '\.so$' \
    | tar -c -T - | tar -x -C "$stage/source"
app="$stage/Install GTA LCS.app"
osacompile -o "$app" packaging/macos/Install.applescript
mv "$stage/source" "$app/Contents/Resources/source"
cp packaging/macos/installer.sh "$app/Contents/Resources/installer.sh"
codesign --force --deep --sign - "$app" # ad-hoc: without it the added files make macOS call the app damaged
cat >"$stage/READ ME.txt" <<'TXT'
GTA: Liberty City Stories PC, macOS installer (Intel Macs with AVX2, macOS 12 or newer)

Open "Install GTA LCS" and choose where your own copy of the game comes from: an Android phone
over USB, an .apkm bundle, one merged .apk, or a folder with split APKs.

The installer is not signed. If macOS refuses to open it: go to
System Settings > Privacy & Security and click "Open Anyway".

No game data is included. To uninstall, delete ~/.local/share/lcs and "GTA Liberty City Stories" in ~/Applications.
TXT
out=build/installer/GTA-LCS-$version-macOS-Intel.dmg
rm -f "$out"
hdiutil create -quiet -volname "GTA LCS $version Installer" -srcfolder "$stage" -format UDZO "$out"
echo "built $out"
