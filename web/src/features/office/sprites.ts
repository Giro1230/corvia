// The office atlas (web/public/office, made by tools/art/pack.py) and recoloured copies of it.
// Every cell is drawn by its bottom centre, the way the cells are cut (DESIGN.md 3).

import { recolor, stringify, type Look } from '@/features/characters/look'

export type Atlas = { img: HTMLImageElement; at: Record<string, [number, number, number, number]> }
type Src = HTMLImageElement | HTMLCanvasElement

let loading: Promise<Atlas> | undefined
/** Loads once; pass to React's `use()`. */
export function atlas() {
  loading ??= Promise.all([
    fetch('/office/atlas.json').then((r) => r.json()),
    new Promise<HTMLImageElement>((ok, fail) => {
      const img = new Image()
      img.onload = () => ok(img)
      img.onerror = fail
      img.src = '/office/atlas.png'
    }),
  ]).then(([at, img]) => ({ img, at }))
  return loading
}

/** Draws cell `name` with its bottom centre at x, y; `flip` mirrors it (the side frames face left). */
export function draw(c: CanvasRenderingContext2D, a: Atlas, name: string, x: number, y: number, flip = false, src: Src = a.img) {
  const r = a.at[name]
  if (!r) return
  const [sx, sy, w, h] = r
  const left = Math.round(x - w / 2)
  const top = Math.round(y - h)
  if (!flip) return c.drawImage(src, sx, sy, w, h, left, top, w, h)
  c.save()
  c.scale(-1, 1)
  c.drawImage(src, sx, sy, w, h, -left - w, top, w, h)
  c.restore()
}

const copies = new Map<string, HTMLCanvasElement>()

function copy(a: Atlas, id: string, change: (d: Uint8ClampedArray, w: number) => void) {
  let c = copies.get(id)
  if (!c) {
    c = document.createElement('canvas')
    c.width = a.img.width
    c.height = a.img.height
    const x = c.getContext('2d', { willReadFrequently: true })!
    x.drawImage(a.img, 0, 0)
    const data = x.getImageData(0, 0, c.width, c.height)
    change(data.data, c.width)
    x.putImageData(data, 0, 0)
    copies.set(id, c)
  }
  return c
}

/** The atlas with this look's base character recoloured: draw its frames from here. */
export const lookSheet = (a: Atlas, look: Look) =>
  copy(a, stringify(look), (d, w) => {
    for (const [name, [x, y, size]] of Object.entries(a.at)) if (name.startsWith(`${look.base}.`)) recolor(d, w, x, y, size, look)
  })

/**
 * The atlas with the monitor's screen lit in `color`. The screen is the largest patch of the
 * screen colour (#203040) or night 3 (#2c3a45) in the monitor cell: the generator painted it night 3.
 */
export const litScreen = (a: Atlas, color: string) =>
  copy(a, `screen ${color}`, (d, w) => {
    const [x0, y0, s] = a.at.monitor
    const to = [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16))
    const dim = (x: number, y: number) => {
      const p = (y * w + x) * 4
      const c = (d[p] << 16) | (d[p + 1] << 8) | d[p + 2]
      return d[p + 3] > 0 && (c === 0x203040 || c === 0x2c3a45)
    }
    const seen = new Set<number>()
    let best: number[] = []
    for (let y = y0; y < y0 + s; y++)
      for (let x = x0; x < x0 + s; x++) {
        if (seen.has(y * w + x) || !dim(x, y)) continue
        const patch = [y * w + x]
        seen.add(y * w + x)
        for (let k = 0; k < patch.length; k++) {
          const px = patch[k] % w
          const py = (patch[k] - px) / w
          for (const [nx, ny] of [[px + 1, py], [px - 1, py], [px, py + 1], [px, py - 1]])
            if (nx >= x0 && ny >= y0 && nx < x0 + s && ny < y0 + s && !seen.has(ny * w + nx) && dim(nx, ny)) {
              seen.add(ny * w + nx)
              patch.push(ny * w + nx)
            }
        }
        if (patch.length > best.length) best = patch
      }
    for (const i of best) [d[i * 4], d[i * 4 + 1], d[i * 4 + 2]] = to
  })
