# LPC character parts

Pixel-art character parts for the office view. They come from the
[Universal LPC Spritesheet Character Generator](https://github.com/LiberatedPixelCup/Universal-LPC-Spritesheet-Character-Generator),
commit `86a3719ee4a7e2e9fb27c7c152e29a741d3e930a`, unmodified.

- `spritesheets/`: one PNG per part and animation (`walk`, `idle`, `sit`, `emote`).
  64 × 64 frames; rows face up, left, down, right.
- `palette_definitions/`: colour palettes. Parts are drawn in one base colour
  and recoloured in the browser (`web/src/features/characters/`).

## License

This art is **not** under Crew's MIT / AGPL licenses. Each file keeps its own license,
listed with its authors in [`CREDITS.csv`](CREDITS.csv). Every file here is available
under at least one attribution-only license, and Crew uses it under that one:

| License | Files |
|---|---|
| [OGA-BY 3.0](https://static.opengameart.org/OGA-BY-3.0.txt) | 56 |
| [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | 8 |
| [CC-BY 4.0](https://creativecommons.org/licenses/by/4.0/) | 4 |

Several are also offered under CC-BY-SA 3.0 and GPL 3.0. Keep `CREDITS.csv` with the
files when you copy them. Adding a part: copy its row from the generator's `CREDITS.csv`
too, and use only parts with an attribution-only license.
