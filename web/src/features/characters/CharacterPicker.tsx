import { Dices } from 'lucide-react'
import { lazy, Suspense, useState } from 'react'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import { MODELS, parse, previewUrl, stringify, type Anim } from './models'

const Preview = lazy(() => import('./Preview'))

const ANIMS: [Anim, string][] = [
  ['walk', '걷기'],
  ['idle', '서 있기'],
  ['sit', '앉기'],
  ['emote-yes', '좋아요'],
]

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
  const model = parse(value, name || 'agent')
  const [anim, setAnim] = useState<Anim>('walk')

  return (
    <div className="@container rounded-xl border bg-card p-4">
      <div className="grid gap-5 @md:grid-cols-[11rem_minmax(0,1fr)]">
        <div className="grid content-start justify-items-center gap-3">
          <div className="size-44 rounded-lg bg-[#1a2229] bg-[radial-gradient(circle_at_50%_85%,rgb(242_198_109/0.18),transparent_60%)]">
            <Suspense fallback={<img src={previewUrl(model)} alt="" className="size-full object-contain p-6 [image-rendering:pixelated]" />}>
              <Preview model={model} anim={anim} />
            </Suspense>
          </div>
          <div className="flex flex-wrap justify-center gap-1" role="group" aria-label="미리보기 동작">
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
          <Button type="button" variant="outline" size="sm" onClick={() => onChange(stringify(MODELS[Math.floor(Math.random() * MODELS.length)]))}>
            <Dices /> 무작위
          </Button>
        </div>

        <div className="grid content-start grid-cols-[repeat(auto-fill,minmax(3.5rem,1fr))] gap-2" role="radiogroup" aria-label="캐릭터">
          {MODELS.map((m, i) => (
            <button
              key={m}
              type="button"
              role="radio"
              aria-checked={model === m}
              aria-label={m === 'robot' ? '로봇' : m.startsWith('female') ? `여성 ${i + 1}` : `남성 ${i - 5}`}
              onClick={() => onChange(stringify(m))}
              className={cn(
                'grid aspect-square place-items-center rounded-lg border bg-[#1a2229] hover:border-mint/40',
                model === m && 'border-mint/70 bg-mint/10 ring-1 ring-mint/40',
              )}
            >
              <img src={previewUrl(m)} alt="" className="size-12" />
            </button>
          ))}
        </div>
      </div>
    </div>
  )
}
