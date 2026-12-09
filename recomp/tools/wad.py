"""Read data_main.wad for modding.

  python recomp/tools/wad.py list    <data_main.wad> <libGame.so>
  python recomp/tools/wad.py extract <data_main.wad> <out folder> <path> [<path> ...]

The WAD stores no file names, only hashes. `list` recovers the names it can: it tries every path-like string in
libGame.so, then every path-like string inside the text files found that way.
"""
import re
import struct
import sys
import zlib
from pathlib import Path

PATHLIKE = re.compile(rb'[A-Za-z0-9_\-./\\]{1,80}\.[A-Za-z0-9]{2,4}')
TEXT = ('.dat', '.ide', '.cfg', '.txt', '.csv', '.zon', '.ipl')


def key(path):
    return zlib.crc32(path.replace('\\', '/').lower().encode()) ^ 0xffffffff


class Wad:
    def __init__(self, path):
        self.f = open(path, 'rb')
        if self.read(0, 4) != b'DAWL':
            sys.exit('%s is not a WAD' % path)
        pos = 2052 + 8 * struct.unpack('<I', self.read(2048, 4))[0]
        count = struct.unpack('<I', self.read(pos, 4))[0]
        table = self.read(pos + 4, count * 48)
        self.entries = {}
        for i in range(count):
            h, _, _, _, offset, size = struct.unpack_from('<4I2Q', table, i * 48)
            self.entries[h] = (offset, size)

    def read(self, offset, size):
        self.f.seek(offset)
        data = bytearray(self.f.read(size))
        for start in (0, 1):
            mask = 0x66 if (offset + start) & 1 else 0xaf
            data[start::2] = data[start::2].translate(bytes(b ^ mask for b in range(256)))
        return bytes(data)

    def get(self, path):
        entry = self.entries.get(key(path))
        return None if entry is None else self.read(*entry)


def list_names(wad, library):
    found = {}
    todo = [Path(library).read_bytes()]
    while todo:
        for m in PATHLIKE.findall(todo.pop()):
            raw = m.decode().replace('\\', '/').lower().lstrip('./')
            for name in (raw, 'data/' + raw, 'models/' + raw):
                h = key(name)
                if h in wad.entries and h not in found:
                    found[h] = name
                    if name.endswith(TEXT):
                        todo.append(wad.get(name))
    for h, name in sorted(found.items(), key=lambda kv: kv[1]):
        print('%9d  %s' % (wad.entries[h][1], name))
    print('%d of %d files named' % (len(found), len(wad.entries)), file=sys.stderr)


def main():
    if len(sys.argv) == 4 and sys.argv[1] == 'list':
        list_names(Wad(sys.argv[2]), sys.argv[3])
    elif len(sys.argv) >= 5 and sys.argv[1] == 'extract':
        wad, out = Wad(sys.argv[2]), Path(sys.argv[3]).resolve()
        missing = 0
        for path in sys.argv[4:]:
            rel = path.replace('\\', '/').lower()
            data = wad.get(rel)
            target = (out / rel).resolve()
            if data is None or out not in target.parents:
                print('not in the WAD: %s' % path)
                missing += 1
                continue
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
            print('%s (%d bytes)' % (target, len(data)))
        sys.exit(1 if missing else 0)
    else:
        sys.exit(__doc__)


if __name__ == '__main__':
    main()
