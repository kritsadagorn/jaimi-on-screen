#!/usr/bin/env python3
"""The Android app's icons from the mascot sheet (assets/mascot/out/jaimi.png), sharp pixels, no libraries.

    python3 scripts/android-icon.py

Writes into apps/android/app/src/main/res:
- mipmap-xxxhdpi/ic_launcher_fg.png: Jaimi's first idle frame on a clear 432 px square (adaptive icon foreground)
- mipmap-xxxhdpi/ic_launcher_mono.png: the same shape in white (themed icons)
- drawable-xxxhdpi/ic_stat_jaimi.png: the white shape at 96 px, for notifications
"""
import json
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SHEET = os.path.join(ROOT, "assets/mascot/out")
RES = os.path.join(ROOT, "apps/android/app/src/main/res")


def read_png(path):
    data = open(path, "rb").read()
    assert data[:8] == b"\x89PNG\r\n\x1a\n"
    pos, idat, w = 8, b"", 0
    while pos < len(data):
        n, kind = struct.unpack(">I4s", data[pos:pos + 8])
        body = data[pos + 8:pos + 8 + n]
        if kind == b"IHDR":
            w, h, depth, color, _, _, interlace = struct.unpack(">IIBBBBB", body)
            assert (depth, color, interlace) == (8, 6, 0), "8-bit RGBA, not interlaced"
        elif kind == b"IDAT":
            idat += body
        pos += 12 + n
    raw, stride, rows, prev = zlib.decompress(idat), w * 4, [], bytearray(w * 4)
    for y in range(h):
        f, line = raw[y * (stride + 1)], bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for i in range(stride):
            a = line[i - 4] if i >= 4 else 0
            b, c = prev[i], prev[i - 4] if i >= 4 else 0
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
        rows.append(line)
        prev = line
    return w, h, rows


def write_png(path, size, pixel):
    raw = b"".join(b"\0" + bytes(c for x in range(size) for c in pixel(x, y)) for y in range(size))
    chunk = lambda k, b: struct.pack(">I", len(b)) + k + b + struct.pack(">I", zlib.crc32(k + b))
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def main():
    meta = json.load(open(os.path.join(SHEET, "jaimi.json")))
    cw, ch = meta["cell"]
    frame = meta["states"]["idle"]["frames"][0]
    cols = meta["columns"]
    _, _, rows = read_png(os.path.join(SHEET, meta["image"]))
    fx, fy = frame % cols * cw, frame // cols * ch
    cell = [[tuple(rows[fy + y][(fx + x) * 4:(fx + x) * 4 + 4]) for x in range(cw)] for y in range(ch)]
    # the shape without the floor shadow (translucent): solid pixels only
    solid = lambda p: p[3] >= 200
    ys = [y for y in range(ch) if any(solid(p) for p in cell[y])]
    xs = [x for x in range(cw) if any(solid(cell[y][x]) for y in range(ch))]
    top, left = min(ys), min(xs)
    bw, bh = max(xs) - left + 1, max(ys) - top + 1

    def placed(size, scale):
        ox, oy = (size - bw * scale) // 2, (size - bh * scale) // 2
        def at(x, y):
            cx, cy = (x - ox) // scale, (y - oy) // scale
            if 0 <= cx < bw and 0 <= cy < bh and x >= ox and y >= oy:
                return cell[top + cy][left + cx]
            return (0, 0, 0, 0)
        return at

    # 432 px = 108 dp at xxxhdpi; the visible circle is the middle 66 dp, so Jaimi fits in ~264 px
    fg = placed(432, 264 // max(bw, bh))
    write_png(os.path.join(RES, "mipmap-xxxhdpi/ic_launcher_fg.png"), 432,
              lambda x, y: fg(x, y) if solid(fg(x, y)) else (0, 0, 0, 0))
    write_png(os.path.join(RES, "mipmap-xxxhdpi/ic_launcher_mono.png"), 432,
              lambda x, y: (255, 255, 255, 255) if solid(fg(x, y)) else (0, 0, 0, 0))
    st = placed(96, 96 // max(bw, bh))
    write_png(os.path.join(RES, "drawable-xxxhdpi/ic_stat_jaimi.png"), 96,
              lambda x, y: (255, 255, 255, 255) if solid(st(x, y)) else (0, 0, 0, 0))
    print(f"frame {frame}: {bw}x{bh} px")


if __name__ == "__main__":
    main()
