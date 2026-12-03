"""Shrink the generated room background (art/prompts.md B01) to its pixel grid.

    python3 tools/art/room.py art/source/b01.png      → web/public/office/room.png (768 × 512)

Each art pixel takes the colour most of its source block agrees on: samples are grouped by
colour (4 bits a channel) and the biggest group's average wins, so edges stay sharp and the
generator's lighting is kept (no palette snapping: the background is drawn as one piece).
"""

import sys
from collections import defaultdict

from common import ATLAS, DENSITY, read_png, write_png

W, H = 384 * DENSITY, 256 * DENSITY  # the scene's 384 x 256 units
SAMPLES = 3


def main(path):
    w, h, px = read_png(path)
    sx, sy = w / W, h / H
    out = []
    for ay in range(H):
        row = []
        for ax in range(W):
            groups = defaultdict(list)
            for j in range(SAMPLES):
                for k in range(SAMPLES):
                    p = px[min(h - 1, int((ay + (j + 0.5) / SAMPLES) * sy))][min(w - 1, int((ax + (k + 0.5) / SAMPLES) * sx))]
                    groups[(p[0] >> 4, p[1] >> 4, p[2] >> 4)].append(p)
            best = max(groups.values(), key=len)
            row.append(tuple(sum(c[i] for c in best) // len(best) for i in range(3)) + (255,))
        out.append(row)
    write_png(ATLAS / "room.png", W, H, out)
    print(f"{path}: {w}×{h} → {ATLAS / 'room.png'} ({W}×{H}, 1 art px = {sx:.2f} source px)")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    main(sys.argv[1])
