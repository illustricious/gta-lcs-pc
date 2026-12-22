#!/usr/bin/env python3
"""lcs_data: copy the game data of the user's own GTA: Liberty City Stories (Android) into the layout `lcs` expects:
<dest>/lib/{libGame,libopenal,libVendor_mpg123}.so, <dest>/assets/..., <dest>/res/mipmap-*/ic_launcher.png

    lcs_data.py --dest DIR                       pull from a phone over ADB (USB debugging)
    lcs_data.py --dest DIR --apks FOLDER [--obb FILE]   APK files (base + split_config.*) already on this PC
    lcs_data.py --dest DIR --apk FILE            one merged APK that holds both libraries and data

Linux counterpart of packaging/windows/lcs_data.c (standard library only). The radio stations are not in the
current Android release: when the old main.*.obb is present, its MP3 entries that data_main.wad lacks go into
data_music.wad (tools/extract_radio_wad.py).
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import time
import urllib.request
import zipfile
from pathlib import Path

PKG = 'com.rockstargames.gtalcs'
PLATFORM_TOOLS = 'https://dl.google.com/android/repository/platform-tools-latest-%s.zip' % ('darwin' if sys.platform == 'darwin' else 'linux')
LIBS = ('libGame.so', 'libopenal.so', 'libVendor_mpg123.so')
HERE = Path(__file__).resolve().parent


def fail(message):
    print('\nERROR: %s' % message, file=sys.stderr)
    sys.exit(1)


# ---- ADB ----------------------------------------------------------------------------------------------------

def find_adb(stage, explicit):
    for candidate in ([explicit] if explicit else []) + [shutil.which('adb'), str(stage / 'platform-tools' / 'adb')]:
        if candidate and os.access(candidate, os.X_OK):
            return candidate
    print('ADB (Android platform-tools) was not found. Downloading it from Google:\n  %s' % PLATFORM_TOOLS)
    print('(or install it yourself: sudo apt install adb / brew install android-platform-tools)')
    zip_path = stage / 'platform-tools.zip'
    try:
        urllib.request.urlretrieve(PLATFORM_TOOLS, zip_path)
    except OSError as error:
        fail('download failed (%s). Install adb (sudo apt install adb) or use --apks FOLDER.' % error)
    unpack_zip(zip_path, stage, lambda name: name.startswith('platform-tools/'))
    adb = stage / 'platform-tools' / 'adb'
    adb.chmod(0o755)
    return str(adb)


def adb(tool, *args, check=True):
    result = subprocess.run([tool, *args], capture_output=True, text=True)
    if check and result.returncode:
        fail('adb %s failed: %s' % (' '.join(args[:2]), (result.stderr or result.stdout).strip()))
    return result.stdout


def wait_for_phone(tool):
    adb(tool, 'start-server', check=False)
    said = None
    for _ in range(600):
        out = subprocess.run([tool, 'get-state'], capture_output=True, text=True)
        text = out.stdout + out.stderr
        state = 'device' if out.stdout.strip() == 'device' else 'unauthorized' if 'unauthorized' in text else 'none'
        if state == 'device':
            print('Phone connected.')
            return
        if state != said:
            said = state
            if state == 'unauthorized':
                print('Allow USB debugging: tap "Allow" on the phone\'s prompt.')
            else:
                print('Connect the Android phone by USB and turn on USB debugging\n'
                      '(Settings > About phone > tap Build number 7 times, then Developer options > USB debugging).\n'
                      'Waiting for the phone...')
        time.sleep(1)
    fail('no phone found within 10 minutes')


def pull_from_phone(stage, explicit_adb):
    tool = find_adb(stage, explicit_adb)
    wait_for_phone(tool)
    version = adb(tool, 'shell', 'dumpsys', 'package', PKG, check=False)
    match = re.search(r'versionName=(\S+)', version)
    if match:
        print('Installed game: %s' % match.group(1))
    paths = re.findall(r'package:(\S+)', adb(tool, 'shell', 'pm', 'path', PKG, check=False))
    if not paths:
        fail('GTA: Liberty City Stories (%s) is not installed on this phone' % PKG)
    apk_dir = stage / 'apk'
    apk_dir.mkdir(parents=True, exist_ok=True)
    for remote in paths:
        name = remote.rsplit('/', 1)[-1]
        print('Copying %s ...' % name)
        if subprocess.run([tool, 'pull', remote, str(apk_dir / name)]).returncode:
            fail('could not copy %s from the phone' % name)
    obb = None
    listing = adb(tool, 'shell', 'ls', '/sdcard/Android/obb/%s/' % PKG, check=False)
    for line in listing.split():  # the radio needs the legacy expansion file, if the phone still has it
        if line.startswith('main.') and line.endswith('.obb'):
            print('Copying %s (radio) ...' % line)
            target = stage / line
            if subprocess.run([tool, 'pull', '/sdcard/Android/obb/%s/%s' % (PKG, line), str(target)]).returncode == 0:
                obb = target
            break
    return apk_dir, obb


# ---- APK unpacking ------------------------------------------------------------------------------------------


def unpack_zip(archive, root, wanted):
    """Extract the members `wanted(name)` accepts. Names are checked: no absolute paths, no '..', no symlinks."""
    count = 0
    with zipfile.ZipFile(archive) as z:
        for info in z.infolist():
            if info.is_dir() or not wanted(info.filename):
                continue
            parts = info.filename.split('/')
            if any(p in ('', '.', '..') or '\\' in p or '\0' in p for p in parts):
                fail('unsafe member name in %s: %r' % (archive, info.filename))
            if (info.external_attr >> 16) & 0o170000 == 0o120000:
                fail('symlink in %s: %r' % (archive, info.filename))
            target = root.joinpath(*parts)
            target.parent.mkdir(parents=True, exist_ok=True)
            with z.open(info) as source, open(target, 'wb') as out:
                shutil.copyfileobj(source, out, 1 << 20)
            count += 1
    return count


def unpack(apks, out_dir):
    have_lib = False
    for apk in apks:
        print('Unpacking %s ...' % apk.name)
        with zipfile.ZipFile(apk) as z:
            names = z.namelist()
        have_lib |= all('lib/arm64-v8a/' + lib in names for lib in LIBS)
        unpack_zip(apk, out_dir, lambda n: n.startswith('assets/') or n in ['lib/arm64-v8a/' + l for l in LIBS]
                   or re.fullmatch(r'res/mipmap-[\w-]+/ic_launcher\.png', n) is not None)
    if not have_lib or not (out_dir / 'lib' / 'arm64-v8a' / 'libGame.so').exists():
        fail('the 64-bit ARM libraries (split_config.arm64_v8a.apk) are missing; '
             'the phone must run the 64-bit version of the game')


def merge_tree(src, dst):
    for path in sorted(src.rglob('*')):
        target = dst / path.relative_to(src)
        if path.is_dir():
            target.mkdir(parents=True, exist_ok=True)
        else:
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.move(str(path), str(target))  # replaces an existing file


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--dest', required=True, type=Path)
    group = ap.add_mutually_exclusive_group()
    group.add_argument('--apks', type=Path, help='folder with the .apk files')
    group.add_argument('--apk', type=Path, help='one merged .apk')
    ap.add_argument('--obb', type=Path, help='legacy main.*.obb (radio stations)')
    ap.add_argument('--adb', help='path to adb')
    args = ap.parse_args()

    print('GTA: Liberty City Stories PC - game data setup\nThe data is copied from your own copy of the Android game.\n')
    dest = args.dest.resolve()
    dest.mkdir(parents=True, exist_ok=True)
    stage = dest / '.setup-temp'
    shutil.rmtree(stage, ignore_errors=True)
    stage.mkdir()
    try:
        obb = args.obb
        if args.apk:
            if not args.apk.is_file():
                fail('APK not found: %s' % args.apk)
            apks = [args.apk.resolve()]
        elif args.apks:
            apks = sorted(args.apks.resolve().glob('*.apk'))
            if not apks:
                fail('no .apk files in %s' % args.apks)
        else:
            apk_dir, obb = pull_from_phone(stage, args.adb)
            apks = sorted(apk_dir.glob('*.apk'))
        unpacked = stage / 'unpacked'
        unpacked.mkdir()
        unpack(apks, unpacked)
        (dest / 'lib').mkdir(exist_ok=True)
        merge_tree(unpacked / 'lib' / 'arm64-v8a', dest / 'lib')
        merge_tree(unpacked / 'assets', dest / 'assets')
        if (unpacked / 'res').exists():
            merge_tree(unpacked / 'res', dest / 'res')
        base_wad, music = dest / 'assets' / 'data_main.wad', dest / 'assets' / 'data_music.wad'
        if not base_wad.exists():
            fail('data_main.wad is missing: the game\'s data pack was not installed on the phone '
                 '(start the game once on the phone so it finishes downloading)')
        if obb and not music.exists():
            sys.path.insert(0, str(HERE.parent.parent / 'tools'))
            import extract_radio_wad
            print('Radio: building data_music.wad from %s ...' % Path(obb).name)
            extract_radio_wad.build(Path(obb), base_wad, music)
            music.with_suffix('.manifest.json').unlink(missing_ok=True)
        elif not music.exists():
            print('Radio: no main.*.obb found; the game runs without radio stations.')
    finally:
        shutil.rmtree(stage, ignore_errors=True)
    print('\nDone. Game data is in %s' % dest)


if __name__ == '__main__':
    main()
