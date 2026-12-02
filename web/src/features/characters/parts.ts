// The LPC parts we ship (web/public/characters/lpc) and how a character string maps to them.
// An agent's `character` is `key=value` pairs, e.g. `body=female skin=olive hair=bob:black top=polo:navy`.

export type Body = 'male' | 'female'
export type Character = {
  body: Body
  skin: string
  hair: string // style key, or 'none'
  hairColor: string
  top: string
  topColor: string
  legsColor: string
  shoesColor: string
}

export const HAIRS: Record<string, string> = {
  plain: '짧은 머리',
  bob: '단발',
  curly_short: '짧은 곱슬',
  long_straight: '긴 생머리',
  spiked: '삐죽 머리',
  none: '없음',
}
export const TOPS: Record<string, string> = { tshirt: '티셔츠', polo: '긴팔 폴로' }

// palette names from palette_definitions/*/…_ulpc.json, the natural-looking ones
export const SKINS = ['light', 'amber', 'olive', 'taupe', 'bronze', 'brown', 'black']
export const HAIR_COLORS = [
  'black', 'raven', 'dark_brown', 'chestnut', 'light_brown', 'blonde', 'platinum',
  'gray', 'ginger', 'red', 'pink', 'blue', 'purple', 'green',
]
export const CLOTH_COLORS = [
  'white', 'gray', 'charcoal', 'black', 'navy', 'blue', 'sky', 'teal', 'forest', 'green',
  'yellow', 'orange', 'red', 'maroon', 'pink', 'lavender', 'purple', 'tan', 'brown', 'leather',
]

const ROOT = '/characters/lpc/spritesheets'
const slim = (b: Body) => (b === 'male' ? 'male' : 'thin')

/** The layers to draw, bottom first: [image folder, palette material, colour]. */
export function layers(c: Character): [string, Material, string][] {
  const top =
    c.top === 'polo'
      ? `torso/clothes/longsleeve/longsleeve2_polo/${c.body}`
      : `torso/clothes/shortsleeve/tshirt/${c.body}`
  const out: [string, Material, string][] = [
    [`body/bodies/${c.body}`, 'body', c.skin],
    [`feet/shoes/basic/${slim(c.body)}`, 'cloth', c.shoesColor],
    [`legs/pants/${slim(c.body)}`, 'cloth', c.legsColor],
    [top, 'cloth', c.topColor],
    [`head/heads/human/${c.body}`, 'body', c.skin],
  ]
  if (c.hair !== 'none' && HAIRS[c.hair]) out.push([`hair/${c.hair}/adult`, 'hair', c.hairColor])
  return out.map(([dir, m, color]) => [`${ROOT}/${dir}`, m, color])
}

export type Material = 'body' | 'hair' | 'cloth'
/** The colour each material's images are drawn in (`base` in each palette_definitions meta file). */
export const BASE: Record<Material, string> = { body: 'light', hair: 'orange', cloth: 'white' }

// ---- the stored string ----

export function parse(s: string | null | undefined, name: string): Character {
  const c = fallback(name)
  for (const pair of (s ?? '').split(/\s+/)) {
    const [k, v = ''] = pair.split('=')
    const [a, b] = v.split(':')
    if (k === 'body' && (a === 'male' || a === 'female')) c.body = a
    if (k === 'skin' && SKINS.includes(a)) c.skin = a
    if (k === 'hair' && HAIRS[a]) c.hair = a
    if (k === 'hair' && HAIR_COLORS.includes(b)) c.hairColor = b
    if (k === 'top' && TOPS[a]) c.top = a
    if (k === 'top' && CLOTH_COLORS.includes(b)) c.topColor = b
    if (k === 'legs' && CLOTH_COLORS.includes(a)) c.legsColor = a
    if (k === 'shoes' && CLOTH_COLORS.includes(a)) c.shoesColor = a
  }
  return c
}

export const stringify = (c: Character) =>
  `body=${c.body} skin=${c.skin} hair=${c.hair}:${c.hairColor} top=${c.top}:${c.topColor} legs=${c.legsColor} shoes=${c.shoesColor}`

/** A stable look for an agent that never picked one, so each still looks different. */
function fallback(name: string): Character {
  let h = 2166136261
  for (const ch of name) h = Math.imul(h ^ ch.charCodeAt(0), 16777619) >>> 0
  const pick = <T,>(xs: T[], salt: number) => xs[(((h >>> salt) ^ Math.imul(h, salt + 1)) >>> 0) % xs.length]
  const body: Body = h & 1 ? 'female' : 'male'
  return {
    body,
    skin: pick(SKINS, 3),
    hair: pick(['plain', 'bob', 'curly_short', 'long_straight', 'spiked'], 7),
    hairColor: pick(['black', 'dark_brown', 'chestnut', 'light_brown', 'blonde', 'raven'], 11),
    top: pick(['tshirt', 'polo'], 13),
    topColor: pick(['navy', 'teal', 'maroon', 'forest', 'lavender', 'sky', 'charcoal', 'orange'], 17),
    legsColor: pick(['charcoal', 'black', 'navy', 'brown', 'gray'], 19),
    shoesColor: pick(['black', 'brown', 'white', 'leather'], 23),
  }
}
