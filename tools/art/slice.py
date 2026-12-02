"""Cut a generated sheet into clean pixel-art cells.

    python3 tools/art/slice.py <sheet> <image.png>      e.g.  slice.py o01 ~/Downloads/o01.png

1. Drops the magenta background and the pink fringe around it.
2. Splits the image into the sheet's grid (tools/art/common.py SHEETS).
   Pixels go by connected object, not by cell rectangle: an object belongs to the cell
   holding its centre, so one that pokes over the border stays whole.
3. Scales the cells. By default one box around the drawings of all cells, so every cell is
   scaled the same and stands on the same baseline (frames of one animation stay aligned).
   A sheet that must match another (character act frames) is scaled by one reference figure.
   A scene sheet with per-item widths scales each item to its own width (the generator draws
   every item as big as its cell, so a mug would come out as wide as a desk).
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


def objects(opaque, w, h, cols, rows, cw, ch):
    """owner[y][x] = the cell a source pixel belongs to, or -1. Pixels are grouped into
    connected objects (8-neighbour), and each object goes to the cell holding its centre,
    so a desk that pokes into the next cell stays whole. Specks under 1/2000 of a cell are dropped."""
    owner = [[-1] * w for _ in range(h)]
    seen = [[False] * w for _ in range(h)]
    least = cw * ch / 2000
    for y0 in range(h):
        for x0 in range(w):
            if not opaque[y0][x0] or seen[y0][x0]:
                continue
            seen[y0][x0] = True
            stack, blob = [(x0, y0)], []
            while stack:
                x, y = stack.pop()
                blob.append((x, y))
                for ny in (y - 1, y, y + 1):
                    for nx in (x - 1, x, x + 1):
                        if 0 <= nx < w and 0 <= ny < h and opaque[ny][nx] and not seen[ny][nx]:
                            seen[ny][nx] = True
                            stack.append((nx, ny))
            if len(blob) < least:
                continue
            xs, ys = [b[0] for b in blob], [b[1] for b in blob]
            col = min(cols - 1, int((min(xs) + max(xs)) / 2 / cw))
            row = min(rows - 1, int((min(ys) + max(ys)) / 2 / ch))
            for x, y in blob:
                owner[y][x] = row * cols + col
    return owner


def main(sheet, path):
    if sheet not in SHEETS:
        raise SystemExit(f"unknown sheet {sheet!r}; one of: {', '.join(SHEETS)}")
    cols, rows, out, names, kind, scaling = SHEETS[sheet]
    w, h, px = read_png(path)
    cw, ch = w / cols, h / rows
    if scaling == "tile":
        # tiles fill their cell edge to edge with no background: take the whole cell,
        # minus a thin border where the generator may draw grid lines
        m = max(2, cw / 100)
        inside = lambda v, c: m <= v % c < c - m
        owner = [[int(y // ch) * cols + int(x // cw) if inside(x, cw) and inside(y, ch) else -1 for x in range(w)] for y in range(h)]
    else:
        opaque = [[not background(*p) for p in row] for row in px]
        owner = objects(opaque, w, h, cols, rows, cw, ch)

    boxes = [[w, h, 0, 0] for _ in names]  # each cell's drawing, in source px
    for y in range(h):
        for x in range(w):
            i = owner[y][x]
            if i >= 0:
                b = boxes[i]
                b[0], b[1], b[2], b[3] = min(b[0], x), min(b[1], y), max(b[2], x + 1), max(b[3], y + 1)
    boxes = [b if b[2] else None for b in boxes]
    if not any(boxes):
        raise SystemExit(f"{path}: nothing found on the magenta background")

    # per cell: (source px per art px, centre x, bottom y), the centre and bottom relative to the cell corner
    corner = [((i % cols) * cw, (i // cols) * ch) for i in range(len(names))]
    local = [b and (b[0] - corner[i][0], b[1] - corner[i][1], b[2] - corner[i][0], b[3] - corner[i][1]) for i, b in enumerate(boxes)]
    if scaling == "tile":
        fit = [(cw / out, cw / 2, ch)] * len(names)
    elif isinstance(scaling, dict):
        # scene items drawn to fill their cells: each gets its real width in art px
        fit = []
        for i, (name, b) in enumerate(zip(names, local)):
            width = scaling.get(name, scaling.get("*"))
            fit.append(b and ((b[2] - b[0]) / width, (b[0] + b[2]) / 2, b[3]))
    else:
        if isinstance(scaling, tuple):
            # match another sheet: my reference figure gets that sheet's figure height, and anchors the cells
            other, their_cell, my_cell = scaling
            meta = CELLS / other / "meta.json"
            if not meta.exists():
                raise SystemExit(f"slice {other} first: {sheet} is sized to match it")
            ref = json.loads(meta.read_text())
            b = local[names.index(my_cell)]
            scale = (b[3] - b[1]) / ref["heights"][their_cell]
        else:
            # one box around every cell's drawing: all cells share one scale and baseline
            b = [min(b[0] for b in local if b), min(b[1] for b in local if b), max(b[2] for b in local if b), max(b[3] for b in local if b)]
            fit_px = scaling or out
            scale = max((b[2] - b[0]) / fit_px, (b[3] - b[1]) / fit_px)
        fit = [(scale, (b[0] + b[2]) / 2, b[3])] * len(names)

    pal = palette(kind)
    cache = {}

    def nearest(c):
        if c not in cache:
            cache[c] = min(pal, key=lambda p: 2 * (p[0] - c[0]) ** 2 + 4 * (p[1] - c[1]) ** 2 + 3 * (p[2] - c[2]) ** 2)
        return cache[c]

    clipped, cells, heights = [], [], {}
    for i, name in enumerate(names):
        img = [[(0, 0, 0, 0)] * out for _ in range(out)]
        if boxes[i]:
            scale, cx, bottom = fit[i]
            ox, oy = corner[i]
            for ay in range(out):
                for ax in range(out):
                    sx0 = ox + cx + (ax - out / 2) * scale
                    sy0 = oy + bottom + (ay - out) * scale
                    votes, n = Counter(), SAMPLES * SAMPLES
                    for j in range(SAMPLES):
                        for k in range(SAMPLES):
                            x = int(sx0 + (k + 0.5) * scale / SAMPLES)
                            y = int(sy0 + (j + 0.5) * scale / SAMPLES)
                            if 0 <= x < w and 0 <= y < h and owner[y][x] == i:
                                votes[nearest(px[y][x][:3])] += 1
                    total = sum(votes.values())
                    if not total or (total * 2 < n and scaling != "tile"):  # tiles: corners lose samples to the skipped border
                        continue
                    if votes[OUTLINE] * 3 >= n:  # thin dark lines (outlines, eyes) survive the shrink
                        img[ay][ax] = OUTLINE + (255,)
                    else:
                        img[ay][ax] = votes.most_common(1)[0][0] + (255,)
        rows_used = [y for y, r in enumerate(img) if any(p[3] for p in r)]
        heights[name] = len(rows_used) and rows_used[-1] - rows_used[0] + 1
        if scaling != "tile" and any(img[0][x][3] or img[x][0][3] or img[x][-1][3] for x in range(out)):  # the bottom is the baseline
            clipped.append(name)
        write_png(CELLS / sheet / f"{name}.png", out, out, img)
        cells.append(img)

    scales = {n: round(f[0], 3) for n, f in zip(names, fit) if f}
    (CELLS / sheet / "meta.json").write_text(json.dumps({"px": scales, "source": str(path), "heights": heights}, indent=1))
    preview(sheet, cols, rows, out, cells)
    print(f"{sheet}: {len(names)} cells of {out}px, 1 art px = {min(scales.values()):.2f}..{max(scales.values()):.2f} source px → {CELLS / sheet}")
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
