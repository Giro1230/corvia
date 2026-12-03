// The office atlas (web/public/office, made by tools/art/pack.py) and recoloured copies of it.
// Every cell is drawn by its bottom centre, the way the cells are cut (DESIGN.md 3).
// Positions are scene units (layout.ts, 384 × 256); the pictures are DENSITY times finer than that.

import { recolor, stringify, type Look } from '@/features/characters/look'

/** Art px per scene unit (tools/art/common.py DENSITY). */
export const DENSITY = 2

export type Atlas = { img: HTMLImageElement; room: HTMLImageElement; at: Record<string, [number, number, number, number]> }
type Src = HTMLImageElement | HTMLCanvasElement

let loading: Promise<Atlas> | undefined
const image = (src: string) =>
  new Promise<HTMLImageElement>((ok, fail) => {
    const img = new Image()
    img.onload = () => ok(img)
    img.onerror = fail
    img.src = src
  })

/** Loads the sprites, the room background and the scene font once; pass to React's `use()`. */
export function atlas() {
  loading ??= Promise.all([
    fetch('/office/atlas.json').then((r) => r.json()),
    image('/office/atlas.png'),
    image('/office/room.png'),
    document.fonts.load('700 12px Galmuri11').catch(() => {}), // the canvas only uses a font once loaded
  ]).then(
    ([at, img, room]) => ({ img, room, at }),
  )
  return loading
}

/** Draws cell `name` with its bottom centre at x, y (scene units); `flip` mirrors it (the side frames face left). */
export function draw(c: CanvasRenderingContext2D, a: Atlas, name: string, x: number, y: number, flip = false, src: Src = a.img) {
  const r = a.at[name]
  if (!r) return
  const [sx, sy, w, h] = r
  const [dw, dh] = [w / DENSITY, h / DENSITY]
  // snapped to the art pixel grid, so pictures never land between pixels
  const left = Math.round(x * DENSITY - w / 2) / DENSITY
  const top = Math.round(y * DENSITY - h) / DENSITY
  if (!flip) return c.drawImage(src, sx, sy, w, h, left, top, dw, dh)
  c.save()
  c.scale(-1, 1)
  c.drawImage(src, sx, sy, w, h, -left - dw, top, dw, dh)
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
