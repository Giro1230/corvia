import { useEffect, useState } from 'react'
import { cn } from '@/lib/utils'
import type { Character } from './parts'
import { ANIM, FRAME, ROW, sheet, type Anim, type Facing } from './sheet'

const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches

/** An LPC character, `scale` × 64 px, playing `anim` facing `facing`. Pixel-crisp. */
export function Sprite({
  character,
  anim = 'idle',
  facing = 'down',
  scale = 1,
  frame: fixed,
  className,
}: {
  character: Character
  anim?: Anim
  facing?: Facing
  scale?: number
  /** Show this frame instead of playing. */
  frame?: number
  className?: string
}) {
  const [url, setUrl] = useState<string>()
  const [tick, setTick] = useState(0)
  const a = ANIM[anim]

  useEffect(() => {
    let live = true
    sheet(character, anim).then((u) => live && setUrl(u))
    return () => {
      live = false
    }
  }, [character, anim])

  useEffect(() => {
    if (fixed !== undefined || !a.fps || still()) return
    const t = setInterval(() => setTick((n) => n + 1), 1000 / a.fps)
    return () => clearInterval(t)
  }, [a.fps, fixed])

  const [lo, hi] = a.loop
  const frame = fixed ?? lo + (tick % (hi - lo + 1))
  const size = FRAME * scale
  return (
    <div
      aria-hidden
      className={cn('shrink-0 [image-rendering:pixelated]', className)}
      style={{
        width: size,
        height: size,
        backgroundImage: url ? `url(${url})` : undefined,
        backgroundSize: `${a.frames * size}px ${4 * size}px`,
        backgroundPosition: `${-frame * size}px ${-ROW[facing] * size}px`,
      }}
    />
  )
}
