import { use, useEffect, useLayoutEffect, useRef } from 'react'
import { parse, type Look } from '@/features/characters/look'
import { cliColor } from '@/lib/cli'
import type { Agent } from '@/lib/types'
import type { Working } from './api'
import { errands, type Errand, type Step } from './handoffs'
import { DESKS, H, HEAD, LOUNGE, open, route, TABLE, W, type Pose, type Spot } from './layout'
import { atlas, DENSITY, draw, lookSheet, type Atlas } from './sprites'

const SPEED = 40 // art px per second
const LAMP = '#f2c66d'
/** The icon for what someone is doing, from their activity line (a CLI tool line starts with ▸). */
function iconOf(activity: string) {
  if (!activity.startsWith('▸')) return activity === '작업을 나누는 중' ? 'think' : 'bubble'
  const tool = activity.slice(1).trim().toLowerCase()
  if (/^(\$|bash|shell|run|exec|command)/.test(tool)) return 'run'
  if (/^(edit|write|patch|replace|create|multiedit|apply)/.test(tool)) return 'edit'
  return 'read'
}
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
  errands: (Errand & { started?: boolean })[] // hand-offs and gestures to do before anything else
  act?: { cell: string; until: number } // a gesture playing now, until this time (s)
  carry: boolean // holding the paper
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
 * The team as pixel people in the night office: the room is one generated background
 * (layout.ts says where things are in it), and people, lit screens and lamp light are drawn
 * on top, on one canvas scaled by whole numbers. Working: walks to its desk, sits and types;
 * the monitor takes the CLI's colour and the lamp comes on. Resting: wanders between free
 * lounge spots. Clicking someone opens their work. The room has 8 desks: anyone past them
 * stays in the lounge (the side panel still says what they do). When a step ends, its person
 * carries the paper to the next one's desk (handoffs.ts); a reviewer cheers or shakes their head.
 */
export default function Scene({
  agents,
  busy,
  steps,
  onOpen,
}: {
  agents: Agent[]
  busy: Map<string, Working>
  steps: Step[]
  onOpen: (name: string) => void
}) {
  const a = use(atlas())
  const canvas = useRef<HTMLCanvasElement>(null)
  const head = agents.find((x) => x.name === 'orchestrator')
  const others = agents.filter((x) => x !== head)

  // the loop reads the latest props from here instead of restarting
  const now = useRef({ agents, others, head, busy, steps, onOpen })
  useLayoutEffect(() => {
    now.current = { agents, others, head, busy, steps, onOpen }
  })
  const scale = useRef({ s: 1, css: 1 }) // canvas px and CSS px per scene unit
  const hover = useRef<string>(undefined)
  const walkers = useRef(new Map<string, Walker>())

  useEffect(() => {
    const c = canvas.current!
    const g = c.getContext('2d')!
    const taken = new Set<number>()
    walkers.current.clear()
    let last = performance.now()
    let seen: Step[] | undefined // steps as last acted out; the first look only sets this
    let raf = 0

    const fit = () => {
      // whole device pixels per art pixel (DESIGN.md 3); too narrow even for 1, fill the width instead
      const dpr = devicePixelRatio || 1
      const avail = c.parentElement!.clientWidth
      const art = Math.max(1, Math.floor((avail * dpr) / (W * DENSITY)))
      const fits = W * DENSITY * art <= avail * dpr
      // when it doesn't fit the CSS width follows the container, so a scrollbar coming and going can't loop this
      c.style.width = fits ? `${(W * DENSITY * art) / dpr}px` : '100%'
      if (c.width !== W * DENSITY * art) {
        c.width = W * DENSITY * art // (setting it clears the canvas, so only when it changes)
        c.height = H * DENSITY * art
      }
      scale.current.s = art * DENSITY // canvas px per scene unit
    }
    fit()
    const ro = new ResizeObserver(fit)
    ro.observe(c.parentElement!)

    const frame = (t: number) => {
      const dt = Math.min(0.1, (t - last) / 1000)
      last = t
      const { others, head, busy, steps } = now.current
      if (steps !== seen) {
        if (seen) for (const [who, e] of errands(seen, steps)) walkers.current.get(who)?.errands.push(e)
        seen = steps
      }
      const seats = new Map<string, Spot | undefined>(others.map((x, i) => [x.name, DESKS[i]]))
      if (head) seats.set(head.name, HEAD)
      for (const [name, seat] of seats) move(walkers.current, name, seat, busy.get(name), taken, dt, t / 1000, seats)
      for (const name of walkers.current.keys()) if (!seats.has(name)) walkers.current.delete(name)
      scale.current.css = c.clientWidth / W || 1
      paint(g, a, scale.current, t / 1000, now.current.agents, others, busy, walkers.current, hover.current)
      raf = requestAnimationFrame(frame)
    }
    raf = requestAnimationFrame(frame)
    return () => {
      cancelAnimationFrame(raf)
      ro.disconnect()
    }
  }, [a])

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
function move(
  all: Map<string, Walker>,
  name: string,
  seat: Spot | undefined,
  work: Working | undefined,
  taken: Set<number>,
  dt: number,
  t: number,
  seats: Map<string, Spot | undefined>,
) {
  if (!seat) work = undefined // no desk left for them: they stay in the lounge
  const pickLounge = () => {
    const free = LOUNGE.map((_, i) => i).filter((i) => !taken.has(i))
    const i = free.length ? free[Math.floor(Math.random() * free.length)] : -1
    if (i >= 0) taken.add(i)
    return { spot: i >= 0 ? LOUNGE[i] : open(), i }
  }
  let w = all.get(name)
  if (!w) {
    // first sight: already in place, no walking in
    const { spot, i } = work && seat ? { spot: seat, i: -1 } : pickLounge()
    all.set(name, { x: spot.x, y: spot.y, at: spot, path: [], spot: i, wait: 3 + Math.random() * 6, dir: 'down', flip: false, phase: Math.random() * 10, errands: [], carry: false })
    return
  }
  const go = (to: Spot, i: number) => {
    if (w!.spot >= 0) taken.delete(w!.spot)
    w!.path = route({ ...w!.at, x: w!.x, y: w!.y }, to)
    w!.at = to
    w!.spot = i
    w!.wait = 4 + Math.random() * 8
  }
  if (w.act) {
    if (t < w.act.until) return
    // gesture over: on with the next errand, or back to work / the lounge right away
    w.act = undefined
    w.carry = false
    w.errands.shift()
    w.wait = 0
  }
  if (w.path.length === 0 && w.errands.length) {
    const e = w.errands[0]
    if (!e.started) {
      e.started = true
      // hand the paper over standing beside the receiver's chair; gesture standing up, not in the chair
      const to = 'give' in e ? seats.get(e.give) : seat?.pose === 'type' && w.at === seat ? seat : undefined
      if ('give' in e && !to) return void w.errands.shift() // they left the office
      w.carry = 'give' in e
      if (to) return go({ x: to.x + ('give' in e ? 14 : 0), y: to.lane, lane: to.lane, pose: 'stand.front' }, -1)
    }
    w.act = 'give' in e ? { cell: 'give.side', until: t + 1.2 } : { cell: `${e.act}.front`, until: t + 2 }
    return
  }
  if (w.path.length === 0) {
    if (work && seat && w.at !== seat) go(seat, -1)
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

function paint(
  g: CanvasRenderingContext2D,
  a: Atlas,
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
  g.drawImage(a.room, 0, 0, W, H)

  // working desks: the screen lights up in the CLI's colour, the lamp shade glows
  const lights: { x: number; y: number; r: number; color: string }[] = []
  others.forEach((x, i) => {
    const d = DESKS[i]
    if (!d || !busy.has(x.name)) return
    const color = cliColor(x.cli)
    const [sx, sy, sw, sh] = d.screen
    g.fillStyle = color
    g.fillRect(sx + 1, sy + 1, sw - 2, sh - 2)
    g.fillStyle = 'rgba(11,15,19,0.25)' // faint lines of text
    for (let y = sy + 3; y < sy + sh - 2; y += 2) g.fillRect(sx + 3, y, ((y * 7 + i * 5) % (sw - 8)) + 3, 1)
    g.fillStyle = LAMP
    g.fillRect(d.lamp[0] - 2, d.lamp[1] - 1, 4, 2)
    lights.push({ x: d.lamp[0], y: d.lamp[1] + 4, r: 40, color: LAMP }, { x: sx + sw / 2, y: sy + sh / 2, r: 22, color })
  })
  if (busy.has('orchestrator')) lights.push({ x: TABLE.x, y: TABLE.y, r: 44, color: LAMP })

  const still_ = still()
  for (const [name, w] of [...walkers].sort((p, q) => p[1].y - q[1].y)) {
    const agent = agents.find((x) => x.name === name)
    if (!agent) continue
    const look: Look = parse(agent.character, agent.name)
    const walking = w.path.length > 0
    const [sheet, fps, n] = w.act ? [w.act.cell, 3, 2] : POSES[walking ? 'walk' : w.at.pose]
    const f = still_ ? 0 : Math.floor((t + w.phase) * fps) % n
    const cell = walking ? `${look.base}.walk.${w.dir}.${f}` : `${look.base}.${sheet}.${f}`
    draw(g, a, cell, w.x, w.y, walking && w.flip, lookSheet(a, look))
    // the paper in hand: held out while giving, at the side when walking sideways, in front otherwise
    if (w.carry && (walking || w.act)) {
      const dx = w.act ? -11 : walking && w.dir === 'side' ? (w.flip ? 7 : -7) : 0
      draw(g, a, 'paper', w.x + dx, w.y - (w.act ? 9 : 6))
    }
  }

  g.globalCompositeOperation = 'lighter'
  for (const { x, y, r, color } of lights) {
    const gr = g.createRadialGradient(x, y, 0, x, y, r)
    gr.addColorStop(0, `${color}38`)
    gr.addColorStop(1, `${color}00`)
    g.fillStyle = gr
    g.fillRect(x - r, y - r, r * 2, r * 2)
  }
  g.globalCompositeOperation = 'source-over'

  // name tags: only for whoever is working or under the pointer (the side panel lists everyone)
  const px = 12 / css // 12 CSS px in art px: Galmuri11 is drawn for 12px
  g.font = `700 ${px}px Galmuri11, Pretendard, system-ui, sans-serif`
  g.textAlign = 'center'
  g.textBaseline = 'middle'
  // front to back; a tag that would cover one already placed moves up above it
  const placed: { x0: number; x1: number; top: number; bottom: number }[] = []
  const lh = px * 1.6
  for (const [name, w] of [...walkers].sort((p, q) => q[1].y - p[1].y)) {
    const job = busy.get(name)
    const on = !!job
    if (!on && name !== hovered) continue
    // under the pointer, a working tag also says what they are doing
    const full = job && name === hovered ? `${name} · ${job.activity.replace(/^▸\s*/, '')}` : name
    const text = full.length > 40 ? `${full.slice(0, 39)}…` : full
    const tw = g.measureText(text).width + px
    const x = Math.min(W - tw / 2, Math.max(tw / 2, w.x)) // keep long hover tags inside the room
    let y = w.y - (w.path.length === 0 && w.at.pose === 'type' ? 64 : 38) // at a desk: above the monitor
    const up = job ? 23 : 0 // room for the icon bubble above the tag
    for (let moved = true; moved; ) {
      moved = false
      for (const p of placed)
        if (p.x0 < x + tw / 2 && x - tw / 2 < p.x1 && y - lh / 2 - up < p.bottom - 0.01 && p.top < y + lh / 2 - 0.01) {
          y = p.top - lh / 2
          moved = true
        }
    }
    placed.push({ x0: x - tw / 2, x1: x + tw / 2, top: y - lh / 2 - up, bottom: y + lh / 2 })
    // what they are doing, as an icon over the tag (bobbing a pixel unless motion is reduced)
    // on a dark bubble so a brown book still shows over a brown table
    if (job) {
      const bottom = Math.round(y - px * 0.75 - 2 + (still_ ? 0 : Math.sin(t * 3 + w.phase)))
      g.fillStyle = 'rgba(14,19,23,0.85)'
      g.beginPath()
      g.roundRect(w.x - 12, bottom - 22, 24, 22, 5)
      g.fill()
      draw(g, a, iconOf(job.activity), w.x, bottom - 1)
    }
    g.fillStyle = on ? LAMP : 'rgba(14,19,23,0.85)'
    g.beginPath()
    g.roundRect(x - tw / 2, y - px * 0.75, tw, px * 1.5, px * 0.75)
    g.fill()
    g.fillStyle = on ? '#0e1317' : '#e4eaef'
    g.fillText(text, x, y + px * 0.05)
  }

  // dozing in the lounge: a small z drifts up (DESIGN.md 5: the zzz icon breaks when shrunk)
  if (!still_) {
    g.font = `700 ${px}px Galmuri11, Pretendard, system-ui, sans-serif`
    g.fillStyle = '#c9d4de'
    for (const w of walkers.values())
      if (w.path.length === 0 && !w.act && w.at.pose === 'doze') {
        const k = (t * 0.6 + w.phase) % 1
        g.globalAlpha = 1 - k
        g.fillText('z', w.x + 6 + k * 4, w.y - 26 - k * 8)
      }
    g.globalAlpha = 1
  }
}
