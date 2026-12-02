import { use, useEffect, useLayoutEffect, useMemo, useRef } from 'react'
import { parse, type Look } from '@/features/characters/look'
import { cliColor } from '@/lib/cli'
import type { Agent } from '@/lib/types'
import type { Working } from './api'
import { layout, route, T, WALL, type Layout, type Pose, type Spot } from './layout'
import { atlas, draw, litScreen, lookSheet, type Atlas } from './sprites'

const SPEED = 40 // art px per second
const LAMP = '#f2c66d'
const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches

/** One person's state between frames. */
type Walker = {
  x: number
  y: number
  at: Spot // where it is headed or stays
  path: { x: number; y: number }[]
  spot: number // the lounge spot it holds, -1 for none
  wait: number // seconds left before moving on
  dir: 'down' | 'up' | 'side'
  flip: boolean
  phase: number // so people don't animate in step
}

// frames per second and frame count of each pose (DESIGN.md 5 sheet names)
const POSES: Record<Pose | 'walk', [string, number, number]> = {
  walk: ['walk', 8, 4],
  type: ['type.back', 6, 4],
  sit: ['sit.front', 1.5, 2],
  doze: ['doze.front', 1, 2],
  'stand.front': ['stand.front', 1.5, 2],
  'stand.back': ['stand.back', 1.5, 2],
}

/**
 * The team as pixel people in a night office, on one canvas scaled by whole numbers.
 * Working: walks to its seat, sits and types; the monitor takes the CLI's colour and the lamp
 * comes on. Resting: wanders between free lounge spots. Clicking someone opens their work.
 */
export default function Scene({ agents, busy, onOpen }: { agents: Agent[]; busy: Map<string, Working>; onOpen: (name: string) => void }) {
  const a = use(atlas())
  const canvas = useRef<HTMLCanvasElement>(null)
  const head = agents.find((x) => x.name === 'orchestrator')
  const others = agents.filter((x) => x !== head)
  const l = useMemo(() => layout(others.length), [others.length])

  // the loop reads the latest props from here instead of restarting
  const now = useRef({ agents, others, head, busy, onOpen })
  useLayoutEffect(() => {
    now.current = { agents, others, head, busy, onOpen }
  })
  const scale = useRef(1)
  const walkers = useRef(new Map<string, Walker>())

  useEffect(() => {
    const c = canvas.current!
    const g = c.getContext('2d')!
    const taken = new Set<number>()
    walkers.current.clear()
    let last = performance.now()
    let raf = 0

    const fit = () => {
      const dpr = devicePixelRatio || 1
      const avail = c.parentElement!.clientWidth * dpr
      const s = Math.max(1, Math.floor(avail / l.w))
      scale.current = s
      c.width = l.w * s
      c.height = l.h * s
      c.style.width = `${(l.w * s) / dpr}px`
    }
    fit()
    const ro = new ResizeObserver(fit)
    ro.observe(c.parentElement!)

    const frame = (t: number) => {
      const dt = Math.min(0.1, (t - last) / 1000)
      last = t
      const { others, head, busy } = now.current
      const seats = new Map<string, Spot>(others.map((x, i) => [x.name, l.desks[i]]))
      if (head) seats.set(head.name, l.head)
      for (const [name, seat] of seats) move(walkers.current, name, seat, busy.get(name), l, taken, dt)
      for (const name of walkers.current.keys()) if (!seats.has(name)) walkers.current.delete(name)
      paint(g, a, l, scale.current, t / 1000, now.current.agents, others, busy, walkers.current)
      raf = requestAnimationFrame(frame)
    }
    raf = requestAnimationFrame(frame)
    return () => {
      cancelAnimationFrame(raf)
      ro.disconnect()
    }
  }, [a, l])

  /** Who is under the pointer, in art px. */
  const hit = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const k = (devicePixelRatio || 1) / scale.current
    const x = e.nativeEvent.offsetX * k
    const y = e.nativeEvent.offsetY * k
    let best: string | undefined
    let bestY = -1
    for (const [name, w] of walkers.current)
      if (Math.abs(x - w.x) <= 9 && y >= w.y - 32 && y <= w.y + 1 && w.y > bestY) {
        best = name
        bestY = w.y
      }
    return best
  }

  return (
    <canvas
      ref={canvas}
      className="mx-auto block max-w-full [image-rendering:pixelated]"
      onClick={(e) => {
        const name = hit(e)
        if (name) onOpen(name)
      }}
      onMouseMove={(e) => (e.currentTarget.style.cursor = hit(e) ? 'pointer' : '')}
    />
  )
}

/** Steps one person: walk the path, or pick where to go next. */
function move(all: Map<string, Walker>, name: string, seat: Spot, work: Working | undefined, l: Layout, taken: Set<number>, dt: number) {
  const pickLounge = () => {
    const free = l.lounge.map((_, i) => i).filter((i) => !taken.has(i))
    const i = free.length ? free[Math.floor(Math.random() * free.length)] : -1
    if (i >= 0) taken.add(i)
    return { spot: i >= 0 ? l.lounge[i] : l.open(), i }
  }
  let w = all.get(name)
  if (!w) {
    // first sight: already in place, no walking in
    const { spot, i } = work ? { spot: seat, i: -1 } : pickLounge()
    all.set(name, { x: spot.x, y: spot.y, at: spot, path: [], spot: i, wait: 3 + Math.random() * 6, dir: 'down', flip: false, phase: Math.random() * 10 })
    return
  }
  const go = (to: Spot, i: number) => {
    if (w!.spot >= 0) taken.delete(w!.spot)
    w!.path = route(l, { ...w!.at, x: w!.x, y: w!.y }, to)
    w!.at = to
    w!.spot = i
    w!.wait = 4 + Math.random() * 8
  }
  if (w.path.length === 0) {
    if (work && w.at !== seat) go(seat, -1)
    else if (!work && (w.at === seat || (w.wait -= dt) <= 0)) {
      const { spot, i } = pickLounge()
      go(spot, i)
    }
    return
  }
  if (still()) {
    // no walking: appear there
    const p = w.path[w.path.length - 1]
    w.x = p.x
    w.y = p.y
    w.path = []
    return
  }
  const p = w.path[0]
  const dx = p.x - w.x
  const dy = p.y - w.y
  const dist = Math.hypot(dx, dy)
  const step = SPEED * dt
  if (Math.abs(dx) > Math.abs(dy)) {
    w.dir = 'side'
    w.flip = dx > 0
  } else if (dist > 0.01) w.dir = dy > 0 ? 'down' : 'up'
  if (dist <= step) {
    w.x = p.x
    w.y = p.y
    w.path.shift()
  } else {
    w.x += (dx / dist) * step
    w.y += (dy / dist) * step
  }
}

function paint(g: CanvasRenderingContext2D, a: Atlas, l: Layout, s: number, t: number, agents: Agent[], others: Agent[], busy: Map<string, Working>, walkers: Map<string, Walker>) {
  g.setTransform(s, 0, 0, s, 0, 0)
  g.imageSmoothingEnabled = false
  g.clearRect(0, 0, l.w, l.h)
  const tile = (name: string, x: number, y: number) => draw(g, a, name, x + T / 2, y + T)

  // floor: wood under the desks, carpet in the lounge
  for (let y = WALL; y < l.h; y += T)
    for (let x = 0; x < l.w; x += T) {
      const v = (x * 7 + y * 3) % 5 === 0 ? 1 : 0
      tile(x < l.lx - 8 ? `floor.wood.${v}` : `floor.carpet.${v}`, x, y)
    }
  // back wall: plain above, windows over the desks, a clock and a picture in the lounge
  for (let x = 0; x < l.w; x += T) {
    const i = x / T
    tile(`wall.${i % 2}`, x, 0)
    const lounge = x >= l.lx - 8
    const low = lounge ? (i === Math.floor(l.lx / T) + 3 ? 'clock' : i === Math.floor(l.lx / T) + 5 ? 'poster' : 'baseboard') : i % 2 ? `window.${(i >> 1) % 2}` : 'baseboard'
    tile(low, x, T)
  }
  for (const p of l.wallProps) draw(g, a, p.name, p.x, p.y)

  const still_ = still()
  const items: { z: number; paint: () => void }[] = l.props.map((p) => ({ z: p.z ?? p.y, paint: () => draw(g, a, p.name, p.x, p.y) }))
  const glows: { x: number; y: number }[] = []
  others.forEach((x, i) => {
    const d = l.desks[i]
    const on = busy.has(x.name)
    const top = d.y - 34 // the desk's top surface
    items.push(
      { z: d.y - 12, paint: () => draw(g, a, 'desk', d.x, d.y - 12) },
      { z: d.y - 11.9, paint: () => draw(g, a, 'monitor', d.x - 6, top, false, on ? litScreen(a, cliColor(x.cli)) : a.img) },
      { z: d.y - 11.8, paint: () => draw(g, a, on ? 'lamp.on' : 'lamp.off', d.x + 14, top) },
      { z: d.y - 0.5, paint: () => draw(g, a, 'chair.back', d.x, d.y + 2) },
    )
    if (on) glows.push({ x: d.x + 14, y: top - 8 })
  })
  if (busy.has('orchestrator')) glows.push({ x: l.table.x, y: l.table.y - 20 })

  for (const [name, w] of walkers) {
    const agent = agents.find((x) => x.name === name)
    if (!agent) continue
    const look: Look = parse(agent.character, agent.name)
    const walking = w.path.length > 0
    const pose = walking ? 'walk' : w.at.pose
    const [sheet, fps, n] = POSES[pose]
    const f = still_ ? 0 : Math.floor((t + w.phase) * fps) % n
    const cell = walking ? `${look.base}.walk.${w.dir}.${f}` : `${look.base}.${sheet}.${f}`
    items.push({ z: walking ? w.y : (w.at.z ?? w.y), paint: () => draw(g, a, cell, w.x, w.y, walking && w.flip, lookSheet(a, look)) })
  }
  items.sort((p, q) => p.z - q.z)
  for (const it of items) it.paint()

  // lamp light: a small warm pool around each lit lamp
  g.globalCompositeOperation = 'lighter'
  for (const { x, y } of glows) {
    const r = g.createRadialGradient(x, y, 0, x, y, 30)
    r.addColorStop(0, 'rgba(242,198,109,0.22)')
    r.addColorStop(1, 'rgba(242,198,109,0)')
    g.fillStyle = r
    g.fillRect(x - 30, y - 30, 60, 60)
  }
  g.globalCompositeOperation = 'source-over'

  // name tags over the heads; drawn at full resolution so the text stays sharp
  const dpr = devicePixelRatio || 1
  const px = 11 * dpr / s // 11 CSS px in art px
  g.font = `600 ${px}px Pretendard, system-ui, sans-serif`
  g.textAlign = 'center'
  g.textBaseline = 'middle'
  // front to back; a tag that would cover one already placed moves up above it
  const placed: { x0: number; x1: number; y: number }[] = []
  const lh = px * 1.6
  for (const [name, w] of [...walkers].sort((p, q) => q[1].y - p[1].y)) {
    const on = busy.has(name)
    const tw = g.measureText(name).width + px
    let y = w.y - (w.path.length === 0 && w.at.pose === 'type' ? 60 : 38) // at a desk: above the monitor
    for (let moved = true; moved; ) {
      moved = false
      for (const p of placed)
        if (p.x0 < w.x + tw / 2 && w.x - tw / 2 < p.x1 && Math.abs(p.y - y) < lh - 0.01) {
          y = p.y - lh
          moved = true
        }
    }
    placed.push({ x0: w.x - tw / 2, x1: w.x + tw / 2, y })
    g.fillStyle = on ? LAMP : 'rgba(14,19,23,0.75)'
    g.beginPath()
    g.roundRect(w.x - tw / 2, y - px * 0.75, tw, px * 1.5, px * 0.75)
    g.fill()
    g.fillStyle = on ? '#0e1317' : '#e4eaef'
    g.fillText(name, w.x, y + px * 0.05)
  }
}

