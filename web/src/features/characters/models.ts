// The Kenney Mini Characters we ship (web/public/models/characters) and how an
// agent's `character` string picks one: `model=female-b`. Unknown keys are ignored.

export const MODELS = [
  'female-a', 'female-b', 'female-c', 'female-d', 'female-e', 'female-f',
  'male-a', 'male-b', 'male-c', 'male-d', 'male-e', 'male-f', 'male-g', 'robot',
] as const
export type Model = (typeof MODELS)[number]

/** Animation clips every model has (a subset of the 32 in the files). */
export type Anim = 'static' | 'idle' | 'walk' | 'sit' | 'holding-right' | 'interact-right' | 'emote-yes' | 'emote-no' | 'pick-up'

export const modelUrl = (m: Model) => `/models/characters/${m}.glb`
export const previewUrl = (m: Model) => `/models/characters/previews/${m}.png`

export function parse(s: string | null | undefined, name: string): Model {
  const m = /(?:^|\s)model=([a-z-]+)/.exec(s ?? '')?.[1]
  return (MODELS as readonly string[]).includes(m ?? '') ? (m as Model) : fallback(name)
}

export const stringify = (m: Model) => `model=${m}`

/** A stable look for an agent that never picked one, so each still looks different. */
function fallback(name: string): Model {
  let h = 2166136261
  for (const ch of name) h = Math.imul(h ^ ch.charCodeAt(0), 16777619) >>> 0
  return MODELS[h % (MODELS.length - 1)] // people only; the robot is opt-in
}
