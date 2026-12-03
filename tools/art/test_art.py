"""Self-check for slice.py and pack.py on a fake "generated" sheet:
magenta background, a pink fringe, 10 source px per art pixel, slightly noisy colours.

    python3 tools/art/test_art.py
"""

import random
import tempfile
from pathlib import Path

import common
import pack
import room
import slice as slicer

PX = 10  # source pixels per art pixel in the fake sheet


def fake_sheet(path, cols, rows, cell, shapes):
    """shapes[i] = (art w, art h, colour): a block standing on a shared baseline in cell i."""
    W, H = cols * cell, rows * cell
    img = [[(255, 0, 255, 255)] * W for _ in range(H)]
    rnd = random.Random(1)
    for i, (aw, ah, col) in enumerate(shapes):
        ox, oy = (i % cols) * cell, (i // cols) * cell
        x0, y1 = ox + cell // 2 - aw * PX // 2, oy + cell - 20  # same baseline everywhere
        for y in range(y1 - ah * PX - 2, y1 + 2):
            for x in range(x0 - 2, x0 + aw * PX + 2):
                inside = x0 <= x < x0 + aw * PX and y1 - ah * PX <= y < y1
                if inside:
                    img[y][x] = tuple(min(255, max(0, c + rnd.randint(-12, 12))) for c in col) + (255,)
                else:
                    img[y][x] = (230, 120, 220, 255)  # pink fringe left by background removal
    common.write_png(path, W, H, img)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        slicer.CELLS = pack.CELLS = tmp / "cells"
        pack.ATLAS = tmp / "atlas"

        # i01: one scale for every icon; the icon in cell 1 is 21 art px wide, pokes 5 source px
        # into its neighbours' cells and must stay out of them
        cream, metal = (239, 231, 216), (91, 107, 120)
        fake_sheet(tmp / "i01.png", 4, 4, 200, [(14, 14, cream), (21, 14, metal)] + [(14, 14, cream)] * 14)
        slicer.main("i01", tmp / "i01.png")
        paper = common.read_png(tmp / "cells/i01/paper.png")[2]
        solid = [(x, y) for y, r in enumerate(paper) for x, p in enumerate(r) if p[3]]
        xs = {x for x, _ in solid}
        D = common.DENSITY
        assert max(y for _, y in solid) == 20 * D - 1 and abs((min(xs) + max(xs)) / 2 - (10 * D - 0.5)) <= 1, "centred on the baseline"
        assert {paper[y][x][:3] for x, y in solid} == {cream}, "cream only: no neighbour, no pink"

        # c1-act is drawn at another size; its standing frame is scaled to the walk sheet's height
        fake_sheet(tmp / "c1-walk.png", 4, 4, 400, [(16, 28, (154, 154, 154))] * 16)
        fake_sheet(tmp / "c1-act.png", 4, 4, 400, [(16, 20, (186, 186, 186))] * 16)
        slicer.main("c1-walk", tmp / "c1-walk.png")
        slicer.main("c1-act", tmp / "c1-act.png")
        h = lambda f: sum(any(p[3] for p in r) for r in common.read_png(f)[2])
        walk, act = h(tmp / "cells/c1-walk/c1.walk.down.0.png"), h(tmp / "cells/c1-act/c1.type.back.0.png")
        assert walk == 32 * D and act == 32 * D, (walk, act)

        # the room background shrinks to its grid (384 × 256 units, DENSITY px each) and keeps its own colours
        W, H = 1248, 832
        common.write_png(tmp / "b01.png", W, H, [[(122, 82, 54, 255) if x < W // 2 else (31, 42, 51, 255) for x in range(W)] for _ in range(H)])
        room.ATLAS = tmp / "atlas"
        room.main(tmp / "b01.png")
        bg = common.read_png(tmp / "atlas/room.png")
        assert bg[:2] == (384 * D, 256 * D) and bg[2][10][10][:3] == (122, 82, 54) and bg[2][10][380 * D][:3] == (31, 42, 51)

        pack.main()
        import json

        spots = json.loads((tmp / "atlas/atlas.json").read_text())
        assert spots["paper"][2:] == [20 * D] * 2 and spots["c1.walk.down.0"][2:] == [40 * D] * 2
        assert len(spots) == 16 + 16 + 16
    print("ok")


if __name__ == "__main__":
    main()
