"""The Corvia crow, face on: a 32 x 32 pixel icon, written out as the favicon SVG.

    python3 tools/art/icon.py [preview.png]

The head is a lit sphere banded into the night ramp; the tuft, eyes and beak are stamped on by hand
below. Colours are DESIGN.md 3 palette entries; the eyes are the lamp, the app's "working" light.
A preview path also writes a PNG (x8, then 16, 32 and 64 px on dark and light) to look at.
"""

import math
import sys

from common import ROOT, rgb, write_png

N = 32
COLOURS = {
    "o": "0b0f13",  # outline
    "1": "141b22",  # night 1: rim shadow
    "2": "1f2a33",  # night 2: shade
    "3": "2c3a45",  # night 3: face
    "4": "3d4f5c",  # wall 1: lit
    "5": "566b7a",  # wall 2: sheen
    "k": "5b6b78",  # metal 1: beak
    "K": "8a98a5",  # metal 2: beak ridge
    "e": "f2c66d",  # lamp: eyes
    "f": "f8dc9a",  # lamp light: eye glow
    "E": "efe7d8",  # cream: eye shine
    "r": "bf3a34",  # red: blush
}

# stamps: (left, top, rows); "." leaves the head as it is, letters paint over it
TUFT = (11, 1, """
.oo....oo.
o45o..o44o
o454oo443o
.o445443o.
..o4444o..
...o443o..
""")
EYE = """
..oo..
.oooo.
oEEooo
oEEooo
ooooEo
oeeeeo
oeffeo
.oeeo.
"""
BEAK = (13, 18, """
oKKkko
oKKkko
.oKko.
.oKko.
..oo..
""")
STAMPS = [TUFT, (8, 11, EYE), (18, 11, EYE), BEAK, (8, 20, "rr"), (22, 20, "rr")]


def head():
    cx, cy, r = 15.5, 18, 12.5
    lx, ly, lz = -0.55, -0.6, 0.58  # light from the upper left, as everywhere in the art
    g = [["."] * N for _ in range(N)]
    for y in range(N):
        for x in range(N):
            nx, ny = (x - cx) / r, (y - cy) / r
            d = nx * nx + ny * ny
            if d > 1:
                continue
            lit = nx * lx + ny * ly + math.sqrt(1 - d) * lz
            g[y][x] = "5" if lit > 0.96 else "4" if lit > 0.72 else "3" if lit > 0.3 else "2" if lit > -0.15 else "1"
    # 1px outline on every head pixel that touches the outside
    edge = [
        (x, y)
        for y in range(N)
        for x in range(N)
        if g[y][x] != "."
        and any(
            not (0 <= x + dx < N and 0 <= y + dy < N) or g[y + dy][x + dx] == "."
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))
        )
    ]
    for x, y in edge:
        g[y][x] = "o"
    return g


def grid():
    g = head()
    for left, top, art in STAMPS:
        for dy, row in enumerate(art.strip("\n").split("\n")):
            for dx, c in enumerate(row):
                if c != ".":
                    g[top + dy][left + dx] = c
    assert all(c in COLOURS or c == "." for row in g for c in row)
    return ["".join(row) for row in g]


def svg(rows):
    # one rect per run of a colour in a row; crispEdges keeps the pixels square
    rects = []
    for y, row in enumerate(rows):
        x = 0
        while x < N:
            c, n = row[x], 1
            while x + n < N and row[x + n] == c:
                n += 1
            if c != ".":
                rects.append(f'<rect x="{x}" y="{y}" width="{n}" height="1" fill="#{COLOURS[c]}"/>')
            x += n
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {N} {N}" shape-rendering="crispEdges">'
        + "".join(rects)
        + "</svg>\n"
    )


def main():
    rows = grid()
    (ROOT / "web" / "public" / "favicon.svg").write_text(svg(rows))
    if len(sys.argv) > 1:
        sizes = [8, 0.5, 1, 2]  # x8 on the app background, then 16, 32, 64 px on dark and light
        w = (N * 8 + 8) + sum((int(N * k) + 8) * 2 for k in sizes[1:])
        out = [[rgb("0e1317") + (255,)] * w for _ in range(N * 8)]
        x0 = 0
        for i, k in enumerate(sizes):
            for bg in ["0e1317"] if i == 0 else ["0e1317", "efe7d8"]:
                s = int(N * k)
                for y in range(s):
                    for x in range(s):
                        c = rows[int(y / k)][int(x / k)]  # half size drops pixels, like a 16px tab
                        out[y][x0 + x] = rgb(COLOURS[c] if c != "." else bg) + (255,)
                x0 += s + 8
        write_png(sys.argv[1], w, N * 8, out)
        print("\n".join(rows))


if __name__ == "__main__":
    main()
