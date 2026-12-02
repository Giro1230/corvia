"""The Corvia crow: a 16 x 16 pixel icon drawn by hand here, written out as the favicon SVG.

    python3 tools/art/icon.py [preview.png]

Colours are DESIGN.md 3 palette entries; the eye is the lamp, the app's "working" light.
A preview path also writes a PNG at x16 to look at.
"""

import sys

from common import ROOT, rgb, write_png

COLOURS = {
    "o": "0b0f13",  # outline
    "d": "1f2a33",  # night 2: far wing, shade
    "b": "2c3a45",  # night 3: body
    "w": "3d4f5c",  # wall 1: lit body
    "h": "566b7a",  # wall 2: sheen
    "k": "566b7a",  # wall 2: beak
    "K": "8a98a5",  # metal 2: beak ridge, feet
    "e": "f2c66d",  # lamp: eye
    "n": "7a5236",  # wood 2: branch
    "N": "5a3b27",  # wood 1: branch shade
}

CROW = """
................
......oooo......
.....owwhwo.....
....owwwwewooo..
....owwwwwwkKKKo
....obwwwwwkkko.
....obbwwwwoooo.
...obbbhwwwo....
..obbbhhwwwo....
.obbdbhhwwbo....
obddbbbbbbbo....
oddddbbbbbo.....
oddooobbbo......
.oo...oKoKo.....
..NnnnnnnnnnnnN.
...NNNN.........
"""


def grid():
    rows = CROW.strip("\n").split("\n")
    assert len(rows) == 16 and all(len(r) == 16 for r in rows), [len(r) for r in rows]
    assert set("".join(rows)) <= set(COLOURS) | {"."}
    return rows


def svg(rows):
    # one rect per run of a colour in a row; crispEdges keeps the pixels square at any size
    rects = []
    for y, row in enumerate(rows):
        x = 0
        while x < 16:
            c, n = row[x], 1
            while x + n < 16 and row[x + n] == c:
                n += 1
            if c != ".":
                rects.append(f'<rect x="{x}" y="{y}" width="{n}" height="1" fill="#{COLOURS[c]}"/>')
            x += n
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" shape-rendering="crispEdges">'
        + "".join(rects)
        + "</svg>\n"
    )


def main():
    rows = grid()
    (ROOT / "web" / "public" / "favicon.svg").write_text(svg(rows))
    if len(sys.argv) > 1:  # x16 on the app background, then 1x-3x on dark and light
        sizes = [16, 1, 2, 3]
        w = 16 * 16 + 8 + sum((16 * k + 8) * 2 for k in sizes[1:])
        out = [[rgb("0e1317") + (255,)] * w for _ in range(256)]
        x0 = 0
        for i, scale in enumerate(sizes):
            for bg in (["0e1317"] if i == 0 else ["0e1317", "efe7d8"]):
                for y in range(16 * scale):
                    for x in range(16 * scale):
                        c = rows[y // scale][x // scale]
                        out[y][x0 + x] = rgb(COLOURS[c] if c != "." else bg) + (255,)
                x0 += 16 * scale + 8
        write_png(sys.argv[1], w, 256, out)


if __name__ == "__main__":
    main()
