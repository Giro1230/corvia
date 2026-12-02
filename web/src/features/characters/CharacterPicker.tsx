import { Dices } from 'lucide-react'
import { useEffect, useState } from 'react'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import {
  CLOTH_COLORS,
  HAIR_COLORS,
  HAIRS,
  parse,
  SKINS,
  stringify,
  TOPS,
  type Character,
  type Material,
} from './parts'
import { palette, type Anim, type Facing } from './sheet'
import { Sprite } from './Sprite'

const ANIMS: [Anim, string][] = [
  ['walk', '걷기'],
  ['idle', '서 있기'],
  ['sit', '앉기'],
]
const FACINGS: Facing[] = ['down', 'left', 'up', 'right']

/** Chooses an agent's look. `value` is the stored string (null = derived from `name`). */
export function CharacterPicker({
  name,
  value,
  onChange,
}: {
  name: string
  value?: string | null
  onChange: (v: string) => void
}) {
  const c = parse(value, name || 'agent')
  const set = (patch: Partial<Character>) => onChange(stringify({ ...c, ...patch }))
  const [anim, setAnim] = useState<Anim>('walk')
  const [turn, setTurn] = useState(0)
  const colors = useSwatches()

  const random = () => {
    const any = <T,>(xs: T[]) => xs[Math.floor(Math.random() * xs.length)]
    onChange(
      stringify({
        body: any(['male', 'female']),
        skin: any(SKINS),
        hair: any(Object.keys(HAIRS).filter((h) => h !== 'none')),
        hairColor: any(HAIR_COLORS),
        top: any(Object.keys(TOPS)),
        topColor: any(CLOTH_COLORS),
        legsColor: any(CLOTH_COLORS),
        shoesColor: any(CLOTH_COLORS),
      }),
    )
  }

  return (
    <div className="grid gap-5 rounded-xl border bg-card p-4 sm:grid-cols-[11rem_minmax(0,1fr)]">
      <div className="grid content-start justify-items-center gap-3">
        <button
          type="button"
          onClick={() => setTurn((t) => t + 1)}
          aria-label="캐릭터 돌려 보기"
          className="grid size-44 place-items-center rounded-lg bg-[#1a2229] bg-[radial-gradient(circle_at_50%_85%,rgb(242_198_109/0.18),transparent_60%)]"
        >
          <Sprite character={c} anim={anim} facing={FACINGS[turn % 4]} scale={2.5} />
        </button>
        <div className="flex gap-1" role="group" aria-label="미리보기 동작">
          {ANIMS.map(([a, label]) => (
            <button
              key={a}
              type="button"
              aria-pressed={anim === a}
              onClick={() => setAnim(a)}
              className={cn(
                'h-7 rounded-md px-2 text-xs text-muted-foreground hover:bg-shelf hover:text-foreground',
                anim === a && 'bg-shelf text-foreground',
              )}
            >
              {label}
            </button>
          ))}
        </div>
        <Button type="button" variant="outline" size="sm" onClick={random}>
          <Dices /> 무작위
        </Button>
      </div>

      <div className="grid content-start gap-4">
        <Row label="체형">
          <Chips options={{ male: '남', female: '여' }} value={c.body} onChange={(body) => set({ body: body as Character['body'] })} />
        </Row>
        <Row label="피부">
          <Swatches names={SKINS} hex={colors.body} value={c.skin} onChange={(skin) => set({ skin })} />
        </Row>
        <Row label="머리">
          <Chips options={HAIRS} value={c.hair} onChange={(hair) => set({ hair })} />
          {c.hair !== 'none' && <Swatches names={HAIR_COLORS} hex={colors.hair} value={c.hairColor} onChange={(hairColor) => set({ hairColor })} />}
        </Row>
        <Row label="상의">
          <Chips options={TOPS} value={c.top} onChange={(top) => set({ top })} />
          <Swatches names={CLOTH_COLORS} hex={colors.cloth} value={c.topColor} onChange={(topColor) => set({ topColor })} />
        </Row>
        <Row label="바지">
          <Swatches names={CLOTH_COLORS} hex={colors.cloth} value={c.legsColor} onChange={(legsColor) => set({ legsColor })} />
        </Row>
        <Row label="신발">
          <Swatches names={CLOTH_COLORS} hex={colors.cloth} value={c.shoesColor} onChange={(shoesColor) => set({ shoesColor })} />
        </Row>
      </div>
    </div>
  )
}

/** A representative colour per palette name, for the swatches. */
function useSwatches() {
  const [hex, setHex] = useState<Record<Material, Record<string, string>>>({ body: {}, hair: {}, cloth: {} })
  useEffect(() => {
    let live = true
    Promise.all((['body', 'hair', 'cloth'] as Material[]).map((m) => palette(m))).then(([body, hair, cloth]) => {
      const mid = (p: Record<string, string[]>) => Object.fromEntries(Object.entries(p).map(([k, v]) => [k, v[4] ?? v[0]]))
      if (live) setHex({ body: mid(body), hair: mid(hair), cloth: mid(cloth) })
    })
    return () => {
      live = false
    }
  }, [])
  return hex
}

function Row({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="grid gap-2 sm:grid-cols-[3rem_minmax(0,1fr)] sm:items-start">
      <span className="pt-1 text-xs text-muted-foreground">{label}</span>
      <div className="grid gap-2">{children}</div>
    </div>
  )
}

function Chips({ options, value, onChange }: { options: Record<string, string>; value: string; onChange: (v: string) => void }) {
  return (
    <div className="flex flex-wrap gap-1.5" role="radiogroup">
      {Object.entries(options).map(([k, label]) => (
        <button
          key={k}
          type="button"
          role="radio"
          aria-checked={value === k}
          onClick={() => onChange(k)}
          className={cn(
            'h-7 rounded-full border px-3 text-xs hover:bg-shelf',
            value === k && 'border-mint/60 bg-mint/10 text-mint hover:bg-mint/15',
          )}
        >
          {label}
        </button>
      ))}
    </div>
  )
}

function Swatches({
  names,
  hex,
  value,
  onChange,
}: {
  names: string[]
  hex: Record<string, string>
  value: string
  onChange: (v: string) => void
}) {
  return (
    <div className="flex flex-wrap gap-1.5" role="radiogroup">
      {names.map((n) => (
        <button
          key={n}
          type="button"
          role="radio"
          aria-checked={value === n}
          aria-label={n.replace('_', ' ')}
          title={n.replace('_', ' ')}
          onClick={() => onChange(n)}
          className={cn(
            'size-6 rounded-full border border-black/30 ring-offset-2 ring-offset-card hover:scale-110',
            value === n && 'ring-2 ring-mint',
          )}
          style={{ background: hex[n] ?? '#555' }}
        />
      ))}
    </div>
  )
}
