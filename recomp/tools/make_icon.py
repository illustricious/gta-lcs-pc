"""Build recomp/res/lcs.ico from the launcher icon of the user's own APK (PNG-in-ICO).

The Android icons have a wide transparent margin and stop at 192 px. Windows asks for 16 to 256 px, so the largest
one is cropped to its visible part and resampled to every size (no extra Python packages: the installer has none).
"""
import struct
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RES = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'local' / 'extracted' / 'base' / 'res'
OUT = Path(sys.argv[2]) if len(sys.argv) > 2 else ROOT / 'recomp' / 'res' / 'lcs.ico'
SIZES = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)


def read_png(data):
    """8-bit, non-interlaced PNG -> (width, height, rows of (r, g, b, a))."""
    pos, idat, palette, trns = 8, b'', b'', b''
    while pos < len(data):
        n, kind = struct.unpack_from('>I4s', data, pos)
        body = data[pos + 8:pos + 8 + n]
        if kind == b'IHDR':
            w, h, depth, color, _, _, interlace = struct.unpack('>IIBBBBB', body)
        elif kind == b'PLTE':
            palette = body
        elif kind == b'tRNS':
            trns = body
        elif kind == b'IDAT':
            idat += body
        pos += 12 + n
    if depth != 8 or interlace or color not in (0, 2, 3, 4, 6):
        raise ValueError('unsupported PNG')
    bpp = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[color]
    raw, stride, prev, rows = zlib.decompress(idat), w * bpp, bytearray(w * bpp), []
    for y in range(h):
        f = raw[y * (stride + 1)]
        line = bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for i in range(stride):
            a = line[i - bpp] if i >= bpp else 0
            b, c = prev[i], prev[i - bpp] if i >= bpp else 0
            if f == 1:
                line[i] = (line[i] + a) & 255
            elif f == 2:
                line[i] = (line[i] + b) & 255
            elif f == 3:
                line[i] = (line[i] + (a + b) // 2) & 255
            elif f == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        prev = line
        row = []
        for x in range(w):
            v = line[x * bpp:(x + 1) * bpp]
            if color == 6:
                row.append(tuple(v))
            elif color == 2:
                row.append((v[0], v[1], v[2], 255))
            elif color == 0:
                row.append((v[0], v[0], v[0], 255))
            elif color == 4:
                row.append((v[0], v[0], v[0], v[1]))
            else:
                i = v[0]
                row.append(tuple(palette[3 * i:3 * i + 3]) + (trns[i] if i < len(trns) else 255,))
        rows.append(row)
    return w, h, rows


def crop(rows):
    """The square around the visible pixels."""
    ys = [y for y, r in enumerate(rows) if any(p[3] > 16 for p in r)]
    xs = [x for x in range(len(rows[0])) if any(r[x][3] > 16 for r in rows)]
    side = max(xs[-1] - xs[0], ys[-1] - ys[0]) + 1
    x0, y0 = (xs[0] + xs[-1] + 1 - side) // 2, (ys[0] + ys[-1] + 1 - side) // 2
    return [[rows[y][x] if 0 <= y < len(rows) and 0 <= x < len(rows[0]) else (0, 0, 0, 0)
             for x in range(x0, x0 + side)] for y in range(y0, y0 + side)]


def resize(rows, size):
    """Area average when shrinking, bilinear when enlarging; colour weighted by alpha."""
    def weights(n):
        scale, out = len(rows) / n, []
        for i in range(n):
            if scale >= 1:
                a, b = i * scale, (i + 1) * scale
                out.append([(j, min(b, j + 1) - max(a, j)) for j in range(int(a), min(len(rows), int(b - 1e-9) + 1))])
            else:
                c = min(max((i + 0.5) * scale - 0.5, 0), len(rows) - 1)
                j = int(c)
                out.append([(j, 1 - (c - j)), (min(j + 1, len(rows) - 1), c - j)])
        return out

    w = weights(size)
    result = []
    for wy in w:
        row = []
        for wx in w:
            acc, alpha, total = [0.0, 0.0, 0.0], 0.0, 0.0
            for y, ky in wy:
                for x, kx in wx:
                    p, k = rows[y][x], ky * kx
                    total += k
                    alpha += k * p[3]
                    for c in range(3):
                        acc[c] += k * p[3] * p[c]
            row.append(tuple(int(acc[c] / alpha + 0.5) if alpha else 0 for c in range(3)) + (int(alpha / total + 0.5),))
        result.append(row)
    return result


def write_png(rows):
    def chunk(kind, body):
        return struct.pack('>I', len(body)) + kind + body + struct.pack('>I', zlib.crc32(kind + body))

    size = len(rows)
    raw = b''.join(b'\0' + bytes(v for p in r for v in p) for r in rows)
    return (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', size, size, 8, 6, 0, 0, 0))
            + chunk(b'IDAT', zlib.compress(raw, 9)) + chunk(b'IEND', b''))


def main():
    sources = [d / 'ic_launcher.png' for d in RES.glob('mipmap-*dpi-v4') if (d / 'ic_launcher.png').exists()]
    if not sources:
        sys.exit('launcher icon not found under %s' % RES)
    best = max(sources, key=lambda p: struct.unpack('>I', p.read_bytes()[16:20])[0])
    art = crop(read_png(best.read_bytes())[2])
    images = [(s, write_png(resize(art, s))) for s in SIZES]
    out = struct.pack('<HHH', 0, 1, len(images))
    offset = 6 + 16 * len(images)
    for s, data in images:
        out += struct.pack('<BBBBHHII', s & 255, s & 255, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    out += b''.join(data for _, data in images)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    if not OUT.exists() or OUT.read_bytes() != out:
        OUT.write_bytes(out)
    print('icon: %s (%s)' % (OUT.name, ', '.join(str(s) for s, _ in images)))


main()
