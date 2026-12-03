import { useState, type CSSProperties, type KeyboardEvent, type PointerEvent } from 'react'
import { cn } from '@/lib/utils'
import { t } from './texts'

type Opts = {
  /** remembered on this browser under `corvia.width.<key>` */
  key: string
  initial: number
  min: number
  max: number
  /** 'right': a left column; the handle goes in the grid (or the column), at `var(--w)` from its left.
   *  'left': a right column; the handle goes in the column, `gap` px out from its left edge. */
  edge?: 'right' | 'left'
  gap?: number
  /** from which screen width the handle shows (the grid's own breakpoint) */
  show?: 'md' | 'lg' | 'xl'
}

const SHOW = { md: 'md:block', lg: 'lg:block', xl: 'xl:block' }

/** A panel width the user drags (or arrow-keys) between `min` and `max` px.
 *  Returns the width as a CSS variable for the grid (`--w`) and the handle, which goes in a
 *  positioned element (see `edge`). Double-click puts it back. */
export function useWidth({ key, initial, min, max, edge = 'right', gap = 0, show = 'md' }: Opts) {
  const store = `corvia.width.${key}`
  const [width, setWidth] = useState(() => Number(localStorage.getItem(store)) || initial)
  const set = (w: number) => {
    const v = Math.round(Math.min(max, Math.max(min, w)))
    setWidth(v)
    localStorage.setItem(store, String(v))
  }
  const sign = edge === 'right' ? 1 : -1

  const drag = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return
    e.preventDefault()
    const el = e.currentTarget
    el.setPointerCapture(e.pointerId)
    const [x0, w0] = [e.clientX, width]
    const move = (m: globalThis.PointerEvent) => set(w0 + sign * (m.clientX - x0))
    const up = () => {
      el.removeEventListener('pointermove', move)
      document.body.style.removeProperty('cursor')
    }
    el.addEventListener('pointermove', move)
    el.addEventListener('pointerup', up, { once: true })
    el.addEventListener('lostpointercapture', up, { once: true })
    document.body.style.cursor = 'col-resize'
  }
  const keys = (e: KeyboardEvent) => {
    const step = e.shiftKey ? 64 : 16
    if (e.key === 'ArrowLeft') set(width - sign * step)
    else if (e.key === 'ArrowRight') set(width + sign * step)
    else if (e.key === 'Home') set(min)
    else if (e.key === 'End') set(max)
    else return
    e.preventDefault()
  }

  const handle = (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={t('resize')}
      aria-valuenow={width}
      aria-valuemin={min}
      aria-valuemax={max}
      tabIndex={0}
      onPointerDown={drag}
      onKeyDown={keys}
      onDoubleClick={() => set(initial)}
      style={{ left: edge === 'right' ? 'calc(var(--w) - 4px)' : -(gap / 2 + 4) }}
      className={cn('group absolute inset-y-0 z-20 hidden w-2 cursor-col-resize touch-none outline-none', SHOW[show])}
    >
      <span
        aria-hidden
        className="mx-auto block h-full w-px bg-transparent transition-colors group-hover:bg-mint/60 group-focus-visible:bg-mint group-active:bg-mint"
      />
    </div>
  )
  return { style: { '--w': `${width}px` } as CSSProperties, handle }
}
