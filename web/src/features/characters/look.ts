// An agent's look in the office (DESIGN.md 6): one of four grey base characters,
// recoloured in the browser. Stored on the agent as `base=c2 skin=2 hair=brown cloth=navy`.

export const BASES = ['c1', 'c2', 'c3', 'c4'] as const
export const SKINS = [
  ['#f1c7a0', '#d39a6f', '#8d5b3e'], // as drawn
  ['#e0a77a', '#b97c52', '#7a4a2e'],
  ['#b47a50', '#8e5a36', '#5e3a22'],
  ['#7d5034', '#603a24', '#3b2216'],
] as const
export const HAIR = {
  black: '#2a2320', brown: '#5e3b29', chestnut: '#8a5a3c', blonde: '#d9b26a',
  gray: '#9aa3ab', red: '#a8483a', blue: '#4a6fa5', pink: '#d58fb0',
} as const
export const CLOTH = {
  navy: '#2c4566', teal: '#2f6b6b', forest: '#2f5e47', olive: '#6b6a3a', maroon: '#6e2f3a',
  plum: '#5a3f6e', sky: '#5f8fb8', sand: '#bfa27a', charcoal: '#3a3f45', cream: '#e6dcc8',
} as const

export type Base = (typeof BASES)[number]
export type Look = { base: Base; skin: number; hair: keyof typeof HAIR; cloth: keyof typeof CLOTH }

const pick = <T extends string>(all: readonly T[], v: string | undefined, d: T) => (all as readonly string[]).includes(v ?? '') ? (v as T) : d

/** Reads the stored string; a missing or unknown key falls back to the name's look, key by key. */
export function parse(s: string | null | undefined, name: string): Look {
  const kv = Object.fromEntries((s ?? '').split(/\s+/).map((p) => p.split('=')))
  const d = fallback(name)
  const skin = Number(kv.skin) - 1
  return {
    base: pick(BASES, kv.base, d.base),
    skin: skin >= 0 && skin < SKINS.length ? skin : d.skin,
    hair: pick(Object.keys(HAIR) as Look['hair'][], kv.hair, d.hair),
    cloth: pick(Object.keys(CLOTH) as Look['cloth'][], kv.cloth, d.cloth),
  }
}

export const stringify = (l: Look) => `base=${l.base} skin=${l.skin + 1} hair=${l.hair} cloth=${l.cloth}`

export function random(): Look {
  const any = <T,>(a: readonly T[]) => a[Math.floor(Math.random() * a.length)]
  return { base: any(BASES), skin: Math.floor(Math.random() * SKINS.length), hair: any(Object.keys(HAIR) as Look['hair'][]), cloth: any(Object.keys(CLOTH) as Look['cloth'][]) }
}

/** A stable look for an agent that never picked one, so each still looks different. */
function fallback(name: string): Look {
  let h = 2166136261
  for (const ch of name) h = Math.imul(h ^ ch.charCodeAt(0), 16777619) >>> 0
  const hairs = Object.keys(HAIR) as Look['hair'][]
  const cloths = Object.keys(CLOTH) as Look['cloth'][]
  return { base: BASES[h % 4], skin: (h >>> 3) % SKINS.length, hair: hairs[(h >>> 5) % hairs.length], cloth: cloths[(h >>> 9) % cloths.length] }
}

// ---- recolouring (DESIGN.md 6) ----

type RGB = [number, number, number]
const rgb = (h: string): RGB => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)) as RGB
const mix = (c: RGB, to: number, t: number): RGB => c.map((v) => Math.round(v + (to - v) * t)) as RGB
const key = (r: number, g: number, b: number) => (r << 16) | (g << 8) | b
const grey = (v: number) => key(v, v, v)
const DARK = new Set([grey(0x3a), grey(0x5a)])
const LIGHT = new Set([grey(0x9a), grey(0xba), grey(0xda)])
const MID = grey(0x7a)

/** Recolours one character frame in place: `d` is the RGBA of the whole image `w` wide, the frame at x, y, size × size. */
export function recolor(d: Uint8ClampedArray, w: number, x: number, y: number, size: number, look: Look) {
  const at = (i: number, j: number) => ((y + j) * w + x + i) * 4
  const col = (i: number, j: number) => {
    const p = at(i, j)
    return d[p + 3] ? key(d[p], d[p + 1], d[p + 2]) : -1
  }
  // 1 = hair, 2 = cloth
  const part = new Int8Array(size * size)
  let top = size
  for (let j = 0; j < size && top === size; j++) for (let i = 0; i < size; i++) if (col(i, j) >= 0) top = j
  // hair: dark grey joined to the top of the head (shoes and headphones are dark grey too)
  const stack: number[] = []
  for (let j = top; j < Math.min(size, top + size / 5); j++) // the top fifth of the cell
    for (let i = 0; i < size; i++)
      if (DARK.has(col(i, j))) {
        part[j * size + i] = 1
        stack.push(j * size + i)
      }
  while (stack.length) {
    const n = stack.pop()!
    const i0 = n % size
    const j0 = (n - i0) / size
    for (let j = j0 - 1; j <= j0 + 1; j++)
      for (let i = i0 - 1; i <= i0 + 1; i++)
        if (i >= 0 && j >= 0 && i < size && j < size && !part[j * size + i] && DARK.has(col(i, j))) {
          part[j * size + i] = 1
          stack.push(j * size + i)
        }
  }
  for (let j = 0; j < size; j++) for (let i = 0; i < size; i++) if (LIGHT.has(col(i, j))) part[j * size + i] = 2
  // the middle grey shades both: it follows whichever of its 8 neighbours wins
  const mids: number[] = []
  for (let j = 0; j < size; j++)
    for (let i = 0; i < size; i++) {
      if (col(i, j) !== MID) continue
      let hair = 0
      let cloth = 0
      for (let b = j - 1; b <= j + 1; b++)
        for (let a = i - 1; a <= i + 1; a++) {
          const q = a >= 0 && b >= 0 && a < size && b < size ? part[b * size + a] : 0
          if (q === 1) hair++
          else if (q === 2) cloth++
        }
      mids.push(j * size + i, hair > cloth ? 1 : 2)
    }
  for (let k = 0; k < mids.length; k += 2) part[mids[k]] = mids[k + 1]

  const h = rgb(HAIR[look.hair])
  const c = rgb(CLOTH[look.cloth])
  const to = new Map<number, RGB>([
    [key(...rgb('#f1c7a0')), rgb(SKINS[look.skin][0])],
    [key(...rgb('#d39a6f')), rgb(SKINS[look.skin][1])],
    [key(...rgb('#8d5b3e')), rgb(SKINS[look.skin][2])],
  ])
  const hairOf = new Map<number, RGB>([[grey(0x3a), mix(h, 0, 0.3)], [grey(0x5a), h], [MID, mix(h, 255, 0.2)]])
  const clothOf = new Map<number, RGB>([[MID, mix(c, 0, 0.4)], [grey(0x9a), mix(c, 0, 0.22)], [grey(0xba), c], [grey(0xda), mix(c, 255, 0.3)]])
  for (let j = 0; j < size; j++)
    for (let i = 0; i < size; i++) {
      const k = col(i, j)
      const q = part[j * size + i]
      const n = q === 1 ? hairOf.get(k) : q === 2 ? clothOf.get(k) : to.get(k)
      if (!n) continue
      const p = at(i, j)
      ;[d[p], d[p + 1], d[p + 2]] = n
    }
}
