import { useFrame } from '@react-three/fiber'
import { useMemo, useRef, useState } from 'react'
import { CanvasTexture, SRGBColorSpace, type Group } from 'three'
import { Figure } from '@/features/characters/Figure'
import type { Anim, Model } from '@/features/characters/models'
import type { Agent } from '@/lib/types'
import type { Working } from './api'
import { route, type Layout, type Spot } from './layout'

const SPEED = 1.2 // units per second
const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches

/**
 * One agent. Working: walks to its seat and sits. Resting: wanders between free lounge
 * spots, lingering a few seconds at each. With reduced motion it appears there instead.
 */
export function Walker({
  agent,
  model,
  seat,
  l,
  work,
  taken,
  onOpen,
}: {
  agent: Agent
  model: Model
  seat: Spot
  l: Layout
  work?: Working
  taken: Set<number>
  onOpen: (name: string) => void
}) {
  const ref = useRef<Group>(null)
  const [pose, setPose] = useState<{ anim: Anim; y: number }>({ anim: 'idle', y: 0 })
  const setAnim = (anim: Anim, y = 0) => setPose((p) => (p.anim === anim && p.y === y ? p : { anim, y }))
  // where it is headed, the waypoints left, the lounge spot it holds, and how long it lingers
  const s = useRef<{ at: Spot; path: { x: number; z: number }[]; spot: number; wait: number } | null>(null)

  const pickLounge = () => {
    const free = l.lounge.map((_, i) => i).filter((i) => !taken.has(i))
    const i = free.length ? free[Math.floor(Math.random() * free.length)] : -1
    if (i >= 0) taken.add(i)
    // nowhere free: stand somewhere in the open part of the lounge
    const spot: Spot = i >= 0 ? l.lounge[i] : { x: l.cx + 0.8 + Math.random() * 2, z: 2.8 + Math.random() * (l.d - 4), lane: 0, face: Math.random() * 6, anim: 'idle' }
    return { spot, i }
  }

  useFrame((_, dt) => {
    const g = ref.current
    if (!g) return
    if (!s.current) {
      // first frame: already in place, no walking in
      const { spot, i } = work ? { spot: seat, i: -1 } : pickLounge()
      s.current = { at: spot, path: [], spot: i, wait: 3 + Math.random() * 6 }
      g.position.set(spot.x, 0, spot.z)
      g.rotation.y = spot.face
      setAnim(spot.anim, spot.y)
      return
    }
    const st = s.current
    const go = (to: Spot, i: number) => {
      if (st.spot >= 0) taken.delete(st.spot)
      st.path = route(l, { ...st.at, x: g.position.x, z: g.position.z }, to)
      st.at = to
      st.spot = i
      st.wait = 4 + Math.random() * 8
      setAnim('walk')
    }

    if (st.path.length === 0) {
      if (work && st.at !== seat) go(seat, -1)
      else if (!work && (st.at === seat || (st.wait -= dt) <= 0)) {
        const { spot, i } = pickLounge()
        go(spot, i)
      }
      return
    }

    // walk to the next waypoint
    let p = st.path[0]
    if (still()) {
      p = st.path[st.path.length - 1]
      st.path = [p]
    }
    const dx = p.x - g.position.x
    const dz = p.z - g.position.z
    const dist = Math.hypot(dx, dz)
    const step = still() ? dist : SPEED * dt
    if (dist > 1e-3) g.rotation.y = Math.atan2(dx, dz)
    if (dist <= step) {
      g.position.set(p.x, 0, p.z)
      st.path.shift()
      if (st.path.length === 0) {
        g.rotation.y = st.at.face
        setAnim(st.at.anim, st.at.y)
      }
    } else {
      g.position.x += (dx / dist) * step
      g.position.z += (dz / dist) * step
    }
  })

  return (
    <group
      ref={ref}
      onClick={(e) => (e.stopPropagation(), onOpen(agent.name))}
      onPointerOver={() => (document.body.style.cursor = 'pointer')}
      onPointerOut={() => (document.body.style.cursor = '')}
    >
      <Figure model={model} anim={pose.anim} position-y={pose.y} />
      <mesh rotation-x={-Math.PI / 2} position-y={0.01}>
        <circleGeometry args={[0.28, 24]} />
        <meshBasicMaterial color="#000" transparent opacity={0.25} depthWrite={false} />
      </mesh>
      <NameTag name={agent.name} on={!!work} />
    </group>
  )
}

/** The agent's name floating over its head, drawn to a canvas texture. */
function NameTag({ name, on }: { name: string; on: boolean }) {
  const tex = useMemo(() => {
    const c = document.createElement('canvas')
    const x = c.getContext('2d')!
    const font = '600 36px Pretendard, system-ui, sans-serif'
    x.font = font
    c.width = Math.ceil(x.measureText(name).width) + 40
    c.height = 56
    x.font = font
    x.fillStyle = on ? 'rgba(242,198,109,0.95)' : 'rgba(17,23,28,0.8)'
    x.beginPath()
    x.roundRect(0, 0, c.width, c.height, 28)
    x.fill()
    x.fillStyle = on ? '#11171c' : '#dfe7ec'
    x.textBaseline = 'middle'
    x.fillText(name, 20, 30)
    const t = new CanvasTexture(c)
    t.colorSpace = SRGBColorSpace
    return t
  }, [name, on])
  const h = 0.26
  return (
    <sprite position-y={0.95} scale={[(h * tex.image.width) / tex.image.height, h, 1]}>
      <spriteMaterial map={tex} depthTest={false} />
    </sprite>
  )
}
