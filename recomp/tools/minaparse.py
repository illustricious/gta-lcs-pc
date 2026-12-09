"""Parse the `mina` (ANIM) chunks of a PS2 GTA3PS2.IMG.  usage: minaparse.py GTA3PS2.IMG [summary|dump N]

Chunk layout (offsets from the start of the 32-byte chunk header; the data is a relocatable image):
  +0x00 'mina', 0, size, ...   +0x20: u32 pointers to the anim records (consecutive records are 40 bytes apart)
  anim record (40 bytes): u32 nodes_ptr, char name[24], u32 node_count, f32 duration, u32 data_bytes
  node (12 bytes):       u16 type, u16 key_count, u32 data_offset, u16 bone_id, u16 bone_hash
  keys: type 9 = 10 bytes per key: 4 half floats (quaternion x y z w) + 1 half float (time); padded to 4 bytes
"""
import re
import struct
import sys
from collections import Counter


def chunks(d):
    o = 0
    while o + 16 <= len(d):
        tag, _, size = struct.unpack_from('<4sII', d, o)
        if size == 0 or o + size > len(d) + 0x800 or not re.fullmatch(rb'[a-z]{3,4}\x00?', tag):
            return
        yield o, tag.rstrip(b'\0').decode(), size
        o = (o + size + 0x7ff) & ~0x7ff


def half(h):
    return struct.unpack('<e', struct.pack('<H', h))[0]


def parse(c):
    """c = the chunk bytes. Returns a list of anims: dict(name, duration, nodes=[dict(type, nkeys, off, bone, hash)])"""
    ptrs = []
    p0 = struct.unpack_from('<I', c, 0x20)[0]
    i = 0
    while True:
        p = struct.unpack_from('<I', c, 0x20 + 4 * i)[0]
        if p != p0 + 40 * i:
            break
        ptrs.append(p)
        i += 1
    anims = []
    for p in ptrs:
        nptr, = struct.unpack_from('<I', c, p)
        name = c[p + 4:p + 28].split(b'\0')[0].decode('latin1')
        nn, dur, nbytes = struct.unpack_from('<IfI', c, p + 28)
        nodes = []
        for k in range(nn):
            t, nk, off, bone, h = struct.unpack_from('<HHIHH', c, nptr + 12 * k)
            nodes.append(dict(type=t, nkeys=nk, off=off, bone=bone, hash=h))
        anims.append(dict(name=name, duration=dur, nbytes=nbytes, nodes=nodes))
    return anims


def keys(c, node):
    out = []
    for k in range(node['nkeys']):
        x, y, z, w, t = struct.unpack_from('<5H', c, node['off'] + 10 * k)
        out.append((half(t), (half(x), half(y), half(z), half(w))))
    return out


def main():
    d = open(sys.argv[1], 'rb').read()
    mode = sys.argv[2] if len(sys.argv) > 2 else 'summary'
    n = 0
    types = Counter()
    for o, tag, size in chunks(d):
        if tag != 'mina':
            continue
        c = d[o:o + size]
        try:
            anims = parse(c)
        except Exception as e:  # noqa
            print('%#x: parse failed: %s' % (o, e))
            continue
        for a in anims:
            for nd in a['nodes']:
                types[nd['type']] += 1
        if mode == 'summary':
            print('%#x size %d anims %d nodes/anim %s names %s' % (
                o, size, len(anims), sorted(set(len(a['nodes']) for a in anims))[:6],
                [a['name'] for a in anims][:3]))
        elif mode == 'dump' and n == int(sys.argv[3]):
            for a in anims:
                print(a['name'], a['duration'], len(a['nodes']))
                for nd in a['nodes'][:4]:
                    print('  ', nd, keys(c, nd)[:2] if nd['type'] == 9 else '')
        n += 1
    print('node types:', dict(types))


main()
