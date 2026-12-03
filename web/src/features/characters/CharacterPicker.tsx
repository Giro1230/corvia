import { Dices } from 'lucide-react'
import { Suspense, use, useEffect, useRef, useState } from 'react'
import { Button } from '@/components/ui/button'
import { atlas, DENSITY, draw, lookSheet } from '@/features/office/sprites'
import { cn } from '@/lib/utils'
import { BASES, CLOTH, HAIR, parse, random, SKINS, stringify, type Look } from './look'
import { t } from './texts'

// what the preview can show: frame name (after the base) and frames per second
const ACTS = [
  ['walk.down', 8, 4, 'act.walk'],
  ['stand.front', 1.5, 2, 'act.stand'],
  ['type.back', 6, 4, 'act.work'],
  ['cheer.front', 3, 2, 'act.cheer'],
] as const

/** Chooses an agent's look. `value` is the stored string (null = derived from `name`). */
export function CharacterPicker({ name, value, onChange }: { name: string; value?: string | null; onChange: (v: string) => void }) {
  const look = parse(value, name || 'agent')
  const set = (p: Partial<Look>) => onChange(stringify({ ...look, ...p }))
  const [act, setAct] = useState(0)

  return (
    <div className="@container rounded-xl border bg-card p-4">
      <div className="grid gap-5 @md:grid-cols-[11rem_minmax(0,1fr)]">
        <div className="grid content-start justify-items-center gap-3">
          <div className="grid size-44 place-items-center rounded-lg bg-[#1a2229] bg-[radial-gradient(circle_at_50%_85%,rgb(242_198_109/0.18),transparent_60%)]">
            <Suspense fallback={null}>
              <Sprite look={look} act={act} zoom={4} />
            </Suspense>
          </div>
          <div className="flex flex-wrap justify-center gap-1" role="group" aria-label={t('previewActs')}>
            {ACTS.map(([, , , label], i) => (
              <button
                key={label}
                type="button"
                aria-pressed={act === i}
                onClick={() => setAct(i)}
                className={cn('h-7 rounded-md px-2 text-xs text-muted-foreground hover:bg-shelf hover:text-foreground', act === i && 'bg-shelf text-foreground')}
              >
                {t(label)}
              </button>
            ))}
          </div>
          <Button type="button" variant="outline" size="sm" onClick={() => onChange(stringify(random()))}>
            <Dices /> {t('random')}
          </Button>
        </div>

        <div className="grid content-start gap-4">
          <Group label={t('base')}>
            <div className="grid grid-cols-4 gap-2">
              {BASES.map((b) => (
                <button
                  key={b}
                  type="button"
                  role="radio"
                  aria-checked={look.base === b}
                  aria-label={t(`base.${b}`)}
                  title={t(`base.${b}`)}
                  onClick={() => set({ base: b })}
                  className={cn('grid aspect-square place-items-center rounded-lg border bg-[#1a2229] hover:border-mint/40', look.base === b && 'border-mint/70 bg-mint/10 ring-1 ring-mint/40')}
                >
                  <Suspense fallback={null}>
                    <Sprite look={{ ...look, base: b }} act={1} zoom={2} still />
                  </Suspense>
                </button>
              ))}
            </div>
          </Group>
          <Group label={t('skin')}>
            {SKINS.map((s, i) => (
              <Swatch key={s[0]} color={s[0]} label={t('skinN', { n: i + 1 })} on={look.skin === i} pick={() => set({ skin: i })} />
            ))}
          </Group>
          <Group label={t('hair')}>
            {(Object.keys(HAIR) as Look['hair'][]).map((h) => (
              <Swatch key={h} color={HAIR[h]} label={t(`hair.${h}`)} on={look.hair === h} pick={() => set({ hair: h })} />
            ))}
          </Group>
          <Group label={t('cloth')}>
            {(Object.keys(CLOTH) as Look['cloth'][]).map((c) => (
              <Swatch key={c} color={CLOTH[c]} label={t(`cloth.${c}`)} on={look.cloth === c} pick={() => set({ cloth: c })} />
            ))}
          </Group>
        </div>
      </div>
    </div>
  )
}

function Group({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="grid gap-1.5">
      <span className="text-xs text-muted-foreground">{label}</span>
      <div role="radiogroup" aria-label={label} className="flex flex-wrap gap-1.5">
        {children}
      </div>
    </div>
  )
}

function Swatch({ color, label, on, pick }: { color: string; label: string; on: boolean; pick: () => void }) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={on}
      aria-label={label}
      title={label}
      onClick={pick}
      className={cn('size-7 rounded-full border-2 border-transparent ring-1 ring-line hover:ring-mint/50', on && 'border-ink ring-2 ring-mint')}
      style={{ background: color }}
    />
  )
}

/** One character in its look, `zoom` times its art size; animated unless `still` or reduced motion. */
function Sprite({ look, act, zoom, still }: { look: Look; act: number; zoom: number; still?: boolean }) {
  const a = use(atlas())
  const ref = useRef<HTMLCanvasElement>(null)
  useEffect(() => {
    const c = ref.current!
    const g = c.getContext('2d')!
    g.setTransform(DENSITY, 0, 0, DENSITY, 0, 0) // drawn in scene units, 40 a side
    g.imageSmoothingEnabled = false
    const sheet = lookSheet(a, look)
    const [name, fps, n] = ACTS[act]
    const stop = still || matchMedia('(prefers-reduced-motion: reduce)').matches
    let raf = 0
    let shown = -1
    const frame = (t: number) => {
      const f = stop ? 0 : Math.floor((t / 1000) * fps) % n
      if (f !== shown) {
        shown = f
        g.clearRect(0, 0, 40, 40)
        draw(g, a, `${look.base}.${name}.${f}`, 20, 40, false, sheet)
      }
      if (!stop) raf = requestAnimationFrame(frame)
    }
    raf = requestAnimationFrame(frame)
    return () => cancelAnimationFrame(raf)
  }, [a, look.base, look.skin, look.hair, look.cloth, act, still]) // oxlint-disable-line react-hooks/exhaustive-deps -- `look` is a new object each render
  return <canvas ref={ref} width={40 * DENSITY} height={40 * DENSITY} className="[image-rendering:pixelated]" style={{ width: 40 * zoom, height: 40 * zoom }} aria-hidden />
}
