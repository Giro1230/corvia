"""Cut a generated sheet into clean pixel-art cells.

    python3 tools/art/slice.py <sheet> <image.png>      e.g.  slice.py o01 ~/Downloads/o01.png

1. Drops the magenta background and the pink fringe around it.
2. Splits the image into the sheet's grid (tools/art/common.py SHEETS).
3. Finds one box around the drawings of all cells, so every cell is scaled the same
   and stands on the same baseline (frames of one animation stay aligned). A sheet that
   must match another (character act frames) is scaled by one reference figure instead.
4. Shrinks each cell to the sheet's pixel size: every art pixel takes the most common
   palette colour among samples of its source block, except that the outline colour wins
   with a third of the samples, so one-pixel eyes and outlines are kept.

Writes art/cells/<sheet>/<name>.png, meta.json (the scale) and _preview.png (x4, for a look).
"""

import json
import sys
from collections import Counter

from common import CELLS, OUTLINE, SHEETS, palette, read_png, write_png

SAMPLES = 3  # samples per axis inside each source block


def background(r, g, b, a):
    # magenta and the pink it bleeds into the edges; the palette has nothing magenta-ish
    return a < 128 or (r - g > 60 and b - g > 60)


def main(sheet, path):
    if sheet not in SHEETS:
        raise SystemExit(f"unknown sheet {sheet!r}; one of: {', '.join(SHEETS)}")
    cols, rows, out, names, kind, scaling = SHEETS[sheet]
    w, h, px = read_png(path)
    cw, ch = w / cols, h / rows
    opaque = [[not background(*p) for p in row] for row in px]

    def bbox(i):
        """The drawing in cell i, relative to the cell's corner (None if empty)."""
        x0, y0 = int((i % cols) * cw), int((i // cols) * ch)
        x1, y1 = int(x0 + cw), int(y0 + ch)
        xs = [x for y in range(y0, y1) for x in range(x0, x1) if opaque[y][x]]
        if not xs:
            return None
        ys = [y for y in range(y0, y1) if any(opaque[y][x0:x1])]
        return (min(xs) - x0, min(ys) - y0, max(xs) - x0 + 1, max(ys) - y0 + 1)

    boxes = [bbox(i) for i in range(cols * rows)]
    if not any(boxes):
        raise SystemExit(f"{path}: nothing found on the magenta background")

    if isinstance(scaling, tuple):
        # match another sheet: my reference figure gets that sheet's figure height, and anchors the cells
        other, their_cell, my_cell = scaling
        meta = CELLS / other / "meta.json"
        if not meta.exists():
            raise SystemExit(f"slice {other} first: {sheet} is sized to match it")
        ref = json.loads(meta.read_text())
        b = boxes[names.index(my_cell)]
        scale = (b[3] - b[1]) / ref["heights"][their_cell]
        cx, bottom = (b[0] + b[2]) / 2, b[3]
    else:
        # one box around every cell's drawing: all cells share one scale and baseline
        box = [min(b[0] for b in boxes if b), min(b[1] for b in boxes if b), max(b[2] for b in boxes if b), max(b[3] for b in boxes if b)]
        fit = scaling or out
        scale = max((box[2] - box[0]) / fit, (box[3] - box[1]) / fit)
        cx, bottom = (box[0] + box[2]) / 2, box[3]

    pal = palette(kind)
    cache = {}

    def nearest(c):
        if c not in cache:
            cache[c] = min(pal, key=lambda p: 2 * (p[0] - c[0]) ** 2 + 4 * (p[1] - c[1]) ** 2 + 3 * (p[2] - c[2]) ** 2)
        return cache[c]

    clipped, cells, heights = [], [], {}
    for i, name in enumerate(names):
        ox, oy = (i % cols) * cw, (i // cols) * ch
        img = []
        for ay in range(out):
            row = []
            for ax in range(out):
                sx0 = ox + cx + (ax - out / 2) * scale
                sy0 = oy + bottom + (ay - out) * scale
                votes, n = Counter(), 0
                for j in range(SAMPLES):
                    for k in range(SAMPLES):
                        x = int(sx0 + (k + 0.5) * scale / SAMPLES)
                        y = int(sy0 + (j + 0.5) * scale / SAMPLES)
                        n += 1
                        if ox <= x < ox + cw and oy <= y < oy + ch and 0 <= x < w and 0 <= y < h and opaque[y][x]:
                            votes[nearest(px[y][x][:3])] += 1
                total = sum(votes.values())
                if total * 2 < n:
                    row.append((0, 0, 0, 0))
                elif votes[OUTLINE] * 3 >= n:  # thin dark lines (outlines, eyes) survive the shrink
                    row.append(OUTLINE + (255,))
                else:
                    row.append(votes.most_common(1)[0][0] + (255,))
            img.append(row)
        rows_used = [y for y, r in enumerate(img) if any(p[3] for p in r)]
        heights[name] = len(rows_used) and rows_used[-1] - rows_used[0] + 1
        if boxes[i] and any(img[0][x][3] or img[x][0][3] or img[x][-1][3] for x in range(out)):  # the bottom is the baseline
            clipped.append(name)
        write_png(CELLS / sheet / f"{name}.png", out, out, img)
        cells.append(img)

    (CELLS / sheet / "meta.json").write_text(json.dumps({"px": scale, "source": str(path), "heights": heights}, indent=1))
    preview(sheet, cols, rows, out, cells)
    print(f"{sheet}: {len(names)} cells of {out}px, 1 art px = {scale:.2f} source px → {CELLS / sheet}")
    if clipped:
        print(f"  warning: drawings touch the cell edge and may be cut: {', '.join(clipped)}")


def preview(sheet, cols, rows, out, cells, zoom=4, gap=2):
    size = out * zoom + gap
    W, H = cols * size + gap, rows * size + gap
    img = [[(40, 44, 52, 255)] * W for _ in range(H)]
    for i, cell in enumerate(cells):
        bx, by = gap + (i % cols) * size, gap + (i // cols) * size
        for y in range(out * zoom):
            for x in range(out * zoom):
                p = cell[y // zoom][x // zoom]
                check = (60, 64, 72, 255) if (x // 8 + y // 8) % 2 else (72, 76, 84, 255)
                img[by + y][bx + x] = p if p[3] else check
    write_png(CELLS / sheet / "_preview.png", W, H, img)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    main(sys.argv[1], sys.argv[2])
