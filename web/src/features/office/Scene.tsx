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
  const scale = useRef({ s: 1, css: 1 }) // canvas px and CSS px per art px
  const hover = useRef<string>(undefined)
  const walkers = useRef(new Map<string, Walker>())

  useEffect(() => {
    const c = canvas.current!
    const g = c.getContext('2d')!
    const taken = new Set<number>()
    walkers.current.clear()
    let last = performance.now()
    let raf = 0

    const fit = () => {
      // whole-number scaling (DESIGN.md 3); below 2x, fill the width instead of staying tiny
      const dpr = devicePixelRatio || 1
      const avail = c.parentElement!.clientWidth
      const s = Math.max(1, Math.floor((avail * dpr) / l.w))
      const css = s >= 2 ? s / dpr : avail / l.w
      scale.current = { s, css }
      c.width = l.w * s
      c.height = l.h * s
      c.style.width = `${l.w * css}px`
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
      paint(g, a, l, scale.current, t / 1000, now.current.agents, others, busy, walkers.current, hover.current)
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
    const x = e.nativeEvent.offsetX / scale.current.css
    const y = e.nativeEvent.offsetY / scale.current.css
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
      onMouseMove={(e) => {
        hover.current = hit(e)
        e.currentTarget.style.cursor = hover.current ? 'pointer' : ''
      }}
      onMouseLeave={() => (hover.current = undefined)}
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

const floors = new WeakMap<Layout, HTMLCanvasElement>()

/** The floor, drawn once per layout: quiet walnut planks under the desks, slate carpet in the lounge. */
function floor(l: Layout) {
  let c = floors.get(l)
  if (c) return c
  c = document.createElement('canvas')
  c.width = l.w
  c.height = l.h - WALL
  const g = c.getContext('2d')!
  const split = Math.round(l.lx - 8)
  for (let y = 0; y < c.height; y += 6) {
    const row = y / 6
    g.fillStyle = '#5a3b27'
    g.fillRect(0, y, split, 6)
    if (row % 3 === 0) {
      g.fillStyle = 'rgba(122,82,54,0.6)' // a lit plank edge now and then
      g.fillRect(0, y, split, 1)
    }
    g.fillStyle = 'rgba(11,15,19,0.55)'
    g.fillRect(0, y + 5, split, 1)
    for (let x = (row * 13) % 36; x < split; x += 36) g.fillRect(x, y, 1, 5) // plank ends
  }
  g.fillStyle = '#1f2a33'
  g.fillRect(split, 0, l.w - split, c.height)
  g.fillStyle = '#2c3a45'
  for (let y = 0; y < c.height; y++) for (let x = split; x < l.w; x++) if ((x * 5 + y * 3) % 11 === 0 && (x + y) % 2 === 0) g.fillRect(x, y, 1, 1)
  g.fillStyle = '#0b0f13'
  g.fillRect(split, 0, 1, c.height)
  floors.set(l, c)
  return c
}

let night: HTMLCanvasElement | undefined

function paint(
  g: CanvasRenderingContext2D,
  a: Atlas,
  l: Layout,
  { s, css }: { s: number; css: number },
  t: number,
  agents: Agent[],
  others: Agent[],
  busy: Map<string, Working>,
  walkers: Map<string, Walker>,
  hovered?: string,
) {
  g.setTransform(s, 0, 0, s, 0, 0)
  g.imageSmoothingEnabled = false
  g.clearRect(0, 0, l.w, l.h)
  const tile = (name: string, x: number, y: number) => draw(g, a, name, x + T / 2, y + T)

  g.drawImage(floor(l), 0, WALL)
  // back wall: plain above; a band of windows over the desks; clock, picture and TV in the lounge
  for (let x = 0; x < l.w; x += T) {
    const i = x / T
    tile(`wall.${i % 2}`, x, 0)
    const lounge = x >= l.lx - 8
    const j = i - Math.floor(l.lx / T)
    tile(lounge ? (j === 3 ? 'clock' : j === 5 ? 'poster' : 'wall.1') : `window.${i % 2}`, x, T)
  }
  for (const p of l.wallProps) draw(g, a, p.name, p.x, p.y)
  g.fillStyle = '#5a3b27' // skirting board, then the wall's shadow on the floor
  g.fillRect(0, WALL - 3, l.w, 2)
  g.fillStyle = '#0b0f13'
  g.fillRect(0, WALL - 1, l.w, 1)
  const sh = g.createLinearGradient(0, WALL, 0, WALL + 10)
  sh.addColorStop(0, 'rgba(11,15,19,0.45)')
  sh.addColorStop(1, 'rgba(11,15,19,0)')
  g.fillStyle = sh
  g.fillRect(0, WALL, l.w, 10)

  const still_ = still()
  const items: { z: number; paint: () => void }[] = l.props.map((p) => ({ z: p.z ?? p.y, paint: () => draw(g, a, p.name, p.x, p.y) }))
  const lights = [...l.lights]
  others.forEach((x, i) => {
    const d = l.desks[i]
    const on = busy.has(x.name)
    const top = d.y - 34 // the desk's top surface
    items.push(
      { z: d.y - 12, paint: () => draw(g, a, 'desk', d.x, d.y - 12) },
      { z: d.y - 11.9, paint: () => draw(g, a, 'monitor', d.x - 6, top, false, on ? litScreen(a, cliColor(x.cli)) : a.img) },
      { z: d.y - 11.8, paint: () => draw(g, a, on ? 'lamp.on' : 'lamp.off', d.x + 14, top) },
      { z: d.y - 11.7, paint: () => draw(g, a, i % 2 ? 'mug' : 'papers', d.x - 18, top + 1) },
      { z: d.y - 0.5, paint: () => draw(g, a, 'chair.back', d.x, d.y + 2) },
    )
    if (on) lights.push({ x: d.x + 14, y: top - 6, r: 44, color: '#f2c66d' }, { x: d.x - 6, y: top - 9, r: 20, color: cliColor(x.cli) })
  })
  if (busy.has('orchestrator')) lights.push({ x: l.table.x, y: l.table.y - 24, r: 48, color: '#f2c66d' })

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

  // night: the room sinks into dark blue, except where a light is on
  night ??= document.createElement('canvas')
  if (night.width !== l.w || night.height !== l.h) {
    night.width = l.w
    night.height = l.h
  }
  const n = night.getContext('2d')!
  n.globalCompositeOperation = 'source-over'
  n.clearRect(0, 0, l.w, l.h)
  n.fillStyle = 'rgba(6,10,22,0.46)'
  n.fillRect(0, 0, l.w, l.h)
  n.globalCompositeOperation = 'destination-out'
  for (const { x, y, r } of lights) {
    const gr = n.createRadialGradient(x, y, 0, x, y, r)
    gr.addColorStop(0, 'rgba(0,0,0,1)')
    gr.addColorStop(0.5, 'rgba(0,0,0,0.6)')
    gr.addColorStop(1, 'rgba(0,0,0,0)')
    n.fillStyle = gr
    n.fillRect(x - r, y - r, r * 2, r * 2)
  }
  g.drawImage(night, 0, 0)
  g.globalCompositeOperation = 'lighter'
  for (const { x, y, r, color } of lights) {
    const gr = g.createRadialGradient(x, y, 0, x, y, r * 0.7)
    gr.addColorStop(0, `${color}30`)
    gr.addColorStop(1, `${color}00`)
    g.fillStyle = gr
    g.fillRect(x - r, y - r, r * 2, r * 2)
  }
  g.globalCompositeOperation = 'source-over'

  // name tags: only for whoever is working or under the pointer (the side panel lists everyone)
  const px = 11 / css // 11 CSS px in art px
  g.font = `600 ${px}px Pretendard, system-ui, sans-serif`
  g.textAlign = 'center'
  g.textBaseline = 'middle'
  // front to back; a tag that would cover one already placed moves up above it
  const placed: { x0: number; x1: number; y: number }[] = []
  const lh = px * 1.6
  for (const [name, w] of [...walkers].sort((p, q) => q[1].y - p[1].y)) {
    const on = busy.has(name)
    if (!on && name !== hovered) continue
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
    g.fillStyle = on ? LAMP : 'rgba(14,19,23,0.85)'
    g.beginPath()
    g.roundRect(w.x - tw / 2, y - px * 0.75, tw, px * 1.5, px * 0.75)
    g.fill()
    g.fillStyle = on ? '#0e1317' : '#e4eaef'
    g.fillText(name, w.x, y + px * 0.05)
  }
}
