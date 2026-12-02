"""Self-check for slice.py and pack.py on a fake "generated" sheet:
magenta background, a pink fringe, 10 source px per art pixel, slightly noisy colours.

    python3 tools/art/test_art.py
"""

import random
import tempfile
from pathlib import Path

import common
import pack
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

        # o01: 20 cells of 48 art px; the tallest drawing (40 art px) sets the scale
        shapes = [(30, 20, (122, 82, 54))] * 19 + [(10, 40, (79, 143, 106))]
        fake_sheet(tmp / "o01.png", 5, 4, 480, shapes)
        slicer.main("o01", tmp / "o01.png")
        _, _, desk = common.read_png(tmp / "cells/o01/desk.png")
        solid = [(x, y) for y, r in enumerate(desk) for x, p in enumerate(r) if p[3]]
        xs, ys = {x for x, _ in solid}, {y for _, y in solid}
        # scale 40/48: the 30×20 desk becomes 36×24 art px, centred, on the bottom edge
        assert (max(xs) - min(xs) + 1, max(ys) - min(ys) + 1) == (36, 24), (len(xs), len(ys))
        assert max(ys) == 47 and abs((min(xs) + max(xs)) / 2 - 23.5) <= 1
        assert {desk[y][x][:3] for x, y in solid} == {common.rgb("7a5236")}, "snapped to the wood colour"
        assert not any(p[3] and p[:3] != common.rgb("7a5236") for r in desk for p in r), "no pink left"

        # c1-act reuses c1-walk's scale, so a frame of the same size comes out the same size
        fake_sheet(tmp / "c1-walk.png", 4, 4, 400, [(16, 28, (154, 154, 154))] * 16)
        fake_sheet(tmp / "c1-act.png", 4, 4, 400, [(16, 20, (186, 186, 186))] * 16)
        slicer.main("c1-walk", tmp / "c1-walk.png")
        slicer.main("c1-act", tmp / "c1-act.png")
        h = lambda f: sum(any(p[3] for p in r) for r in common.read_png(f)[2])
        walk, act = h(tmp / "cells/c1-walk/c1.walk.down.0.png"), h(tmp / "cells/c1-act/c1.type.back.0.png")
        assert walk == 32 and round(act * 28 / 20) == walk, (walk, act)

        pack.main()
        import json

        spots = json.loads((tmp / "atlas/atlas.json").read_text())
        assert spots["desk"][2:] == [48, 48] and spots["c1.walk.down.0"][2:] == [32, 32]
        assert len(spots) == 20 + 16 + 16
    print("ok")


if __name__ == "__main__":
    main()
