import { BASE, layers, type Character, type Material } from './parts'

/** LPC sheets: 64 px frames; rows face up, left, down, right. */
export const FRAME = 64
export type Anim = 'walk' | 'idle' | 'sit' | 'emote'
export type Facing = 'up' | 'left' | 'down' | 'right'
export const ROW: Record<Facing, number> = { up: 0, left: 1, down: 2, right: 3 }
/** Frames per sheet and the ones that play. Walk's frame 0 is a standing pose; sit's frames
 *  are poses (floor, kneel, chair: we use the chair); emote's last frame is both arms up. */
export const ANIM: Record<Anim, { frames: number; loop: [number, number]; fps: number }> = {
  walk: { frames: 9, loop: [1, 8], fps: 10 },
  idle: { frames: 2, loop: [0, 1], fps: 1.5 },
  sit: { frames: 3, loop: [2, 2], fps: 0 },
  emote: { frames: 3, loop: [2, 2], fps: 0 },
}

const palettes: Partial<Record<Material, Promise<Record<string, string[]>>>> = {}
export const palette = (m: Material): Promise<Record<string, string[]>> =>
  (palettes[m] ??= fetch(`/characters/lpc/palette_definitions/${m}/${m}_ulpc.json`).then((r) => r.json()))

const images = new Map<string, Promise<HTMLImageElement>>()
function image(src: string) {
  let p = images.get(src)
  if (!p) {
    p = new Promise((ok, fail) => {
      const img = new Image()
      img.onload = () => ok(img)
      img.onerror = () => fail(new Error(`sprite ${src}`))
      img.src = src
    })
    images.set(src, p)
  }
  return p
}

const hex = (s: string) => parseInt(s.slice(1), 16)

/** One layer in its chosen colour: each pixel of the base palette becomes the same slot in `color`. */
async function layer(src: string, material: Material, color: string) {
  const [img, pal] = await Promise.all([image(src), palette(material)])
  const canvas = new OffscreenCanvas(img.width, img.height)
  const ctx = canvas.getContext('2d')!
  ctx.drawImage(img, 0, 0)
  const from = pal[BASE[material]]
  const to = pal[color]
  if (!from || !to || color === BASE[material]) return canvas
  const map = new Map<number, number>(from.map((c, i) => [hex(c), hex(to[i] ?? c)]))
  const data = ctx.getImageData(0, 0, img.width, img.height)
  const px = data.data
  for (let i = 0; i < px.length; i += 4) {
    if (!px[i + 3]) continue
    const v = map.get((px[i] << 16) | (px[i + 1] << 8) | px[i + 2])
    if (v === undefined) continue
    px[i] = v >> 16
    px[i + 1] = (v >> 8) & 255
    px[i + 2] = v & 255
  }
  ctx.putImageData(data, 0, 0)
  return canvas
}

const sheets = new Map<string, Promise<string>>()

/** The character's full sheet for `anim`, as a data: URL (the CSP allows data: images, not blob:). */
export function sheet(c: Character, anim: Anim): Promise<string> {
  const key = `${JSON.stringify(c)}|${anim}`
  let p = sheets.get(key)
  if (!p) {
    p = (async () => {
      const parts = await Promise.all(layers(c).map(([dir, m, color]) => layer(`${dir}/${anim}.png`, m, color)))
      const out = document.createElement('canvas')
      out.width = parts[0].width
      out.height = parts[0].height
      const ctx = out.getContext('2d')!
      for (const p of parts) ctx.drawImage(p, 0, 0)
      return out.toDataURL()
    })()
    sheets.set(key, p)
    p.catch(() => sheets.delete(key))
  }
  return p
}
