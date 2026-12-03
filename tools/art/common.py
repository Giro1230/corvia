"""Shared bits for the office art tools: sheet specs, the palette, and a tiny PNG codec.

Standard library only, so the tools run on any Python 3.9+ with nothing to install.
The specs and palette mirror DESIGN.md sections 3 and 5; change both together.
"""

import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CELLS = ROOT / "art" / "cells"  # slice.py output, one folder per sheet
ATLAS = ROOT / "web" / "public" / "office"  # pack.py output

# ---- palette (DESIGN.md 3) ----

SCENE = [
    "0b0f13",  # outline
    "141b22", "1f2a33", "2c3a45",  # night 1-3
    "3d4f5c", "566b7a",  # wall
    "1d3146", "4f7a9a",  # outside
    "5a3b27", "7a5236", "9c6b45",  # wood
    "5b6b78", "8a98a5",  # metal
    "f2c66d", "f8dc9a",  # lamp
    "7dd3b0",  # mint
    "bf3a34",  # red: reject, heart
    "2f5e47", "4f8f6a",  # green
    "efe7d8", "d4c6ae",  # cream, and its shade (plastic, clock faces)
    # no skin: only characters have it, and warm cream (clock faces, paper) would speckle into it
    "203040",  # screen: code repaints it with the CLI colour when the owner works
]
# characters are drawn grey and recoloured in the browser, so their sheets keep a grey ramp
GREYS = ["3a3a3a", "5a5a5a", "7a7a7a", "9a9a9a", "bababa", "dadada"]


def rgb(h):
    return tuple(int(h[i : i + 2], 16) for i in (0, 2, 4))


# ---- sheets (DESIGN.md 5) ----

# art px per scene unit: the scene is laid out in 384 x 256 units (web layout.ts), and every
# picture is drawn DENSITY times finer than that, so shrinking a generated image keeps its detail
DENSITY = 2



def _char_walk(c):
    names = [f"{c}.walk.{d}.{i}" for d in ("down", "up", "side") for i in range(4)]
    return names + [f"{c}.stand.front.0", f"{c}.stand.front.1", f"{c}.stand.back.0", f"{c}.stand.back.1"]


def _char_act(c):
    return (
        [f"{c}.type.back.{i}" for i in range(4)]
        + [f"{c}.sit.front.0", f"{c}.sit.front.1", f"{c}.doze.front.0", f"{c}.doze.front.1"]
        + [f"{c}.give.side.0", f"{c}.give.side.1", f"{c}.take.side.0", f"{c}.take.side.1"]
        + [f"{c}.cheer.front.0", f"{c}.cheer.front.1", f"{c}.shake.front.0", f"{c}.shake.front.1"]
    )


# name: (columns, rows, output cell px, cell names in reading order, palette, how to scale)
# how to scale: None = the drawings of all cells together fit the cell;
#   an int = they fit that many px (characters: 32-unit tall figures in 40-unit cells, room for raised arms);
#   (sheet, its cell, my cell) = my cell's figure is as tall as that sheet's cell, and anchors there;
SHEETS = {
    "i01": (4, 4, 20 * DENSITY, [
        "paper", "bubble", "think", "read",
        "edit", "run", "pass", "reject",
        "waiting", "error", "coffee", "zzz",
        "star", "heart", "check", "blank",
    ], "scene", 19 * DENSITY),  # one scale for all icons; 20 units is the size the generator draws them at
}
for _c in ("c1", "c2", "c3", "c4"):
    SHEETS[f"{_c}-walk"] = (4, 4, 40 * DENSITY, _char_walk(_c), "character", 32 * DENSITY)
    # the generator draws each sheet at a slightly different size, so act frames are
    # scaled to make the standing figure (shake) as tall as the walk sheet's standing one
    SHEETS[f"{_c}-act"] = (4, 4, 40 * DENSITY, _char_act(_c), "character", (f"{_c}-walk", f"{_c}.stand.front.0", f"{_c}.shake.front.0"))


# characters use only what they wear: outline, trousers (night 1-3), paper, skin and the grey ramp,
# so grey hair never snaps to a bluish wall or metal colour
CHARACTER = ["0b0f13", "141b22", "1f2a33", "2c3a45", "efe7d8", "f1c7a0", "d39a6f", "8d5b3e"] + GREYS
OUTLINE = rgb("0b0f13")


def palette(kind):
    return [rgb(h) for h in (CHARACTER if kind == "character" else SCENE)]


# ---- PNG: 8-bit, non-interlaced; reads grey, RGB, RGBA and indexed; writes RGBA ----


def read_png(path):
    """Returns (width, height, rows) where rows[y] is a list of (r, g, b, a)."""
    data = Path(path).read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise SystemExit(f"{path}: not a PNG (save it as PNG, e.g. `sips -s format png in.webp --out out.png`)")
    pos, idat, plte, trns = 8, b"", None, None
    while pos < len(data):
        n, kind = struct.unpack(">I4s", data[pos : pos + 8])
        body = data[pos + 8 : pos + 8 + n]
        pos += 12 + n
        if kind == b"IHDR":
            w, h, depth, ctype, _, _, interlace = struct.unpack(">IIBBBBB", body)
        elif kind == b"PLTE":
            plte = [tuple(body[i : i + 3]) for i in range(0, len(body), 3)]
        elif kind == b"tRNS":
            trns = body
        elif kind == b"IDAT":
            idat += body
    if depth != 8 or interlace:
        raise SystemExit(f"{path}: only 8-bit, non-interlaced PNGs are supported")
    bpp = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[ctype]
    raw = zlib.decompress(idat)
    stride = w * bpp
    rows, prev, i = [], bytearray(stride), 0
    for _ in range(h):
        f, line = raw[i], bytearray(raw[i + 1 : i + 1 + stride])
        i += 1 + stride
        _unfilter(f, line, prev, bpp)
        rows.append(_pixels(line, ctype, plte, trns))
        prev = line
    return w, h, rows


def _unfilter(f, line, prev, bpp):
    n = len(line)
    if f == 1:
        for x in range(bpp, n):
            line[x] = (line[x] + line[x - bpp]) & 255
    elif f == 2:
        for x in range(n):
            line[x] = (line[x] + prev[x]) & 255
    elif f == 3:
        for x in range(n):
            left = line[x - bpp] if x >= bpp else 0
            line[x] = (line[x] + ((left + prev[x]) >> 1)) & 255
    elif f == 4:
        for x in range(n):
            a = line[x - bpp] if x >= bpp else 0
            b = prev[x]
            c = prev[x - bpp] if x >= bpp else 0
            p = a + b - c
            pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
            line[x] = (line[x] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255


def _pixels(line, ctype, plte, trns):
    if ctype == 6:
        return [tuple(line[x : x + 4]) for x in range(0, len(line), 4)]
    if ctype == 2:
        return [(line[x], line[x + 1], line[x + 2], 255) for x in range(0, len(line), 3)]
    if ctype == 0:
        return [(v, v, v, 255) for v in line]
    if ctype == 4:
        return [(line[x], line[x], line[x], line[x + 1]) for x in range(0, len(line), 2)]
    return [plte[v] + ((trns[v] if trns and v < len(trns) else 255),) for v in line]


def _filtered(lines, bpp):
    """Each scanline with the PNG filter that leaves the smallest numbers (the usual heuristic)."""
    prev = bytes(len(lines[0]))
    out = []
    for line in lines:
        n = len(line)
        left = bytes(bpp) + line[:-bpp]
        upleft = bytes(bpp) + prev[:-bpp]
        paeth = bytearray(n)
        for i in range(n):
            a, b, c = left[i], prev[i], upleft[i]
            pa, pb, pc = abs(b - c), abs(a - c), abs(a + b - 2 * c)
            paeth[i] = (line[i] - (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        options = [
            line,
            bytes((x - y) & 255 for x, y in zip(line, left)),
            bytes((x - y) & 255 for x, y in zip(line, prev)),
            bytes((x - ((y + z) >> 1)) & 255 for x, y, z in zip(line, left, prev)),
            bytes(paeth),
        ]
        cost = [sum(v if v < 128 else 256 - v for v in o) for o in options]
        best = cost.index(min(cost))
        out.append(bytes([best]) + options[best])
        prev = line
    return b"".join(out)


def write_png(path, w, h, rows):
    """RGBA rows → the smallest plain PNG: a palette when there are ≤256 colors, RGB when
    nothing is see-through, RGBA otherwise; the same pixels either way."""
    colors = sorted({px for row in rows for px in row})

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

    extra = b""
    if len(colors) <= 256:
        index = {c: i for i, c in enumerate(colors)}
        lines = [bytes(index[px] for px in row) for row in rows]
        ctype, bpp = 3, 1
        extra = chunk(b"PLTE", bytes(v for c in colors for v in c[:3]))
        if any(c[3] < 255 for c in colors):
            extra += chunk(b"tRNS", bytes(c[3] for c in colors))
        data = b"".join(b"\x00" + line for line in lines)  # filters rarely help indexed art
    elif all(px[3] == 255 for row in rows for px in row):
        ctype, bpp = 2, 3
        data = _filtered([bytes(c for px in row for c in px[:3]) for row in rows], bpp)
    else:
        ctype, bpp = 6, 4
        data = _filtered([bytes(c for px in row for c in px) for row in rows], bpp)

    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, ctype, 0, 0, 0))
        + extra
        + chunk(b"IDAT", zlib.compress(data, 9))
        + chunk(b"IEND", b"")
    )
