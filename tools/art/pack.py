"""Pack every sliced cell into one atlas for the web.

    python3 tools/art/pack.py

Reads art/cells/<sheet>/*.png and writes web/public/office/atlas.png plus atlas.json,
which maps each name (e.g. "c1.walk.down.0", "desk") to [x, y, w, h].
Cells are packed in shelves, tallest first, 1024px wide.
"""

import json

from common import ATLAS, CELLS, read_png, write_png

WIDTH = 1024


def main():
    cells = []
    for f in sorted(CELLS.glob("*/*.png")):
        if f.name.startswith("_"):
            continue
        w, h, rows = read_png(f)
        if any(p[3] for row in rows for p in row):  # empty cells stay out
            cells.append((f.stem, w, h, rows))
    if not cells:
        raise SystemExit(f"nothing in {CELLS}; run slice.py first")
    names = [c[0] for c in cells]
    dupes = {n for n in names if names.count(n) > 1}
    if dupes:
        raise SystemExit(f"the same name in two sheets: {', '.join(sorted(dupes))}")

    cells.sort(key=lambda c: (-c[2], c[0]))
    spots, x, y, shelf = {}, 0, 0, 0
    for name, w, h, _ in cells:
        if x + w > WIDTH:
            x, y, shelf = 0, y + shelf, 0
        spots[name] = [x, y, w, h]
        x, shelf = x + w, max(shelf, h)
    height = y + shelf

    img = [[(0, 0, 0, 0)] * WIDTH for _ in range(height)]
    for name, w, h, rows in cells:
        sx, sy = spots[name][:2]
        for j in range(h):
            img[sy + j][sx : sx + w] = rows[j]
    write_png(ATLAS / "atlas.png", WIDTH, height, img)
    (ATLAS / "atlas.json").write_text(json.dumps(dict(sorted(spots.items())), indent=1) + "\n")
    print(f"{len(cells)} cells → {ATLAS / 'atlas.png'} ({WIDTH}×{height})")


if __name__ == "__main__":
    main()
