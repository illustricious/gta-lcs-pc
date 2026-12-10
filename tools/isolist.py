"""List (and optionally extract) files of an ISO9660 image.  usage: isolist.py image.iso [extract_dir [name-substring ...]]"""
import os
import struct
import sys

SEC = 2048


def read_dir(f, lba, size, path, out):
    f.seek(lba * SEC)
    data = f.read(size)
    pos = 0
    while pos < size:
        n = data[pos]
        if n == 0:
            pos = (pos // SEC + 1) * SEC
            continue
        rec = data[pos:pos + n]
        pos += n
        elba, esize = struct.unpack_from('<I', rec, 2)[0], struct.unpack_from('<I', rec, 10)[0]
        flags = rec[25]
        name = rec[33:33 + rec[32]]
        if name in (b'\x00', b'\x01'):
            continue
        name = name.decode('latin1').split(';')[0]
        full = path + '/' + name
        if flags & 2:
            read_dir(f, elba, esize, full, out)
        else:
            out.append((full, elba, esize))


def main():
    iso = sys.argv[1]
    with open(iso, 'rb') as f:
        f.seek(16 * SEC)
        pvd = f.read(SEC)
        assert pvd[1:6] == b'CD001', 'not ISO9660'
        root = pvd[156:190]
        out = []
        read_dir(f, struct.unpack_from('<I', root, 2)[0], struct.unpack_from('<I', root, 10)[0], '', out)
        if len(sys.argv) < 3:
            for p, l, s in out:
                print('%10d  %s' % (s, p))
            return
        dst = sys.argv[2]
        pats = [a.lower() for a in sys.argv[3:]]
        for p, l, s in out:
            if pats and not any(x in p.lower() for x in pats):
                continue
            t = os.path.join(dst, p.lstrip('/'))
            os.makedirs(os.path.dirname(t), exist_ok=True)
            f.seek(l * SEC)
            with open(t, 'wb') as g:
                left = s
                while left:
                    b = f.read(min(left, 1 << 22))
                    g.write(b)
                    left -= len(b)
            print('extracted', p, s)


main()
