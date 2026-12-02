// Where everything stands in the 3D office, in world units (a character is ~0.9 tall).
// x runs right, z towards the camera; the back wall is z = 0, the left wall x = 0.
// Desks fill the left, the planning table sits behind them, the lounge is on the right.
// People walk along "lanes": a lane behind each desk row, joined by a corridor at x = cx.

import type { Anim } from '@/features/characters/models'

/** A place to be: position, the lane it is reached from, which way to face, what to do there, seat height. */
export type Spot = { x: number; z: number; lane: number; face: number; anim: Anim; y?: number }
export type Layout = ReturnType<typeof layout>

export const F = 1 // furniture scale (Kenney furniture and characters share units)
const DX = 1.4 // desk column spacing
const DZ = 1.8 // desk row spacing
const FRONT = 0 // facing +z (towards the camera)
const BACK = Math.PI
const SEAT = 0.12 // lift for the sit pose to rest on a desk chair
const SOFA = 0.1

/** `n` = everyone but the orchestrator. */
export function layout(n: number) {
  const cols = Math.min(4, Math.max(1, n))
  const rows = Math.max(1, Math.ceil(n / 4))
  const deskX = (c: number) => 0.9 + c * DX
  const cx = deskX(cols - 1) + 1
  const w = cx + 2.6
  const d = 2.2 + rows * DZ
  const table = { x: deskX((cols - 1) / 2), z: 1.1 }

  const desks: Spot[] = Array.from({ length: n }, (_, i) => {
    const z = 2.1 + Math.floor(i / 4) * DZ
    return { x: deskX(i % 4), z, lane: z - 0.5, face: FRONT, anim: 'sit', y: SEAT }
  })
  const head: Spot = { x: table.x, z: table.z - 0.6, lane: table.z - 0.6, face: FRONT, anim: 'sit', y: SEAT }

  const sofa = { x: cx + 1.3, z: 0.4 }
  const lounge: Spot[] = [
    { x: sofa.x - 0.25, z: sofa.z, lane: 0, face: FRONT, anim: 'sit', y: SOFA },
    { x: sofa.x + 0.25, z: sofa.z, lane: 0, face: FRONT, anim: 'sit', y: SOFA },
    { x: w - 0.8, z: 1.1, lane: 0, face: Math.PI / 2, anim: 'interact-right' }, // coffee machine
    { x: cx + 0.8, z: d - 0.9, lane: 0, face: BACK, anim: 'idle' }, // by the plant
    { x: cx + 1.8, z: d - 0.7, lane: 0, face: Math.PI / 2, anim: 'idle' },
    { x: cx + 0.9, z: 1.7, lane: 0, face: Math.PI * 0.75, anim: 'idle' }, // chatting by the table
    { x: cx + 1.6, z: 1.7, lane: 0, face: -Math.PI * 0.75, anim: 'idle' },
  ]
  return { w, d, cx, cols, rows, table, desks, head, sofa, lounge }
}

/** Waypoints from `from` to `to`: out along the lane to the corridor, then into the target's lane. */
export function route(l: Layout, from: Spot, to: Spot) {
  const pts: { x: number; z: number }[] = []
  const inDesks = (s: Spot) => s.x < l.cx - 0.01
  if (inDesks(from)) pts.push({ x: from.x, z: from.lane }, { x: l.cx, z: from.lane })
  if (inDesks(to)) pts.push({ x: l.cx, z: to.lane }, { x: to.x, z: to.lane })
  pts.push({ x: to.x, z: to.z })
  return pts
}
