// Where everything stands in the pixel office, in art pixels (a person is 32 tall).
// y grows down the screen; a thing's y is where it touches the floor (its bottom).
// The back wall takes the top two tile rows. Desks fill the left with the head's planning
// table behind them; the lounge is on the right. People walk along "lanes" in front of each
// desk row, joined by a corridor at x = cx, so they never walk through a desk.

export type Pose = 'type' | 'sit' | 'doze' | 'stand.front' | 'stand.back'
/** A place to be: feet position, the lane it is reached from, the pose there, and a draw order if not its y. */
export type Spot = { x: number; y: number; lane: number; pose: Pose; z?: number }
/** A light that stays on: it cuts a hole in the night (radius r) and tints it. */
export type Light = { x: number; y: number; r: number; color: string }
/** A piece of furniture: an atlas cell drawn by its bottom centre. */
export type Prop = { name: string; x: number; y: number; z?: number }
export type Layout = ReturnType<typeof layout>

export const T = 32 // floor and wall tile
export const WALL = 2 * T
const DX = 64 // desk column spacing
const DY = 84 // desk row spacing

/** `n` = everyone but the orchestrator. */
export function layout(n: number) {
  const cols = Math.min(4, Math.max(1, n))
  const rows = Math.max(1, Math.ceil(n / 4))
  const deskX = (c: number) => 40 + c * DX
  const feet = (r: number) => WALL + 112 + r * DY
  const cx = deskX(cols - 1) + 52
  const lx = cx + 20 // the lounge's left edge
  const w = Math.ceil((lx + 180) / T) * T
  const h = Math.ceil(Math.max(feet(rows - 1) + 32, WALL + 180) / T) * T

  const desks: Spot[] = Array.from({ length: n }, (_, i) => {
    const y = feet(Math.floor(i / 4))
    return { x: deskX(i % 4), y, lane: y + 12, pose: 'type' }
  })
  const table = { x: (deskX(0) + deskX(cols - 1)) / 2, y: WALL + 52 }
  const head: Spot = { x: table.x, y: table.y - 16, lane: table.y + 14, pose: 'sit' }

  const sofa = { x: lx + 50, y: WALL + 40 }
  const props: Prop[] = [
    { name: 'rug', x: sofa.x, y: WALL + 92, z: -1 },
    { name: 'sofa', ...sofa },
    { name: 'coffee.table', x: sofa.x, y: WALL + 78 },
    { name: 'floor.lamp', x: lx + 8, y: WALL + 40 },
    { name: 'counter.coffee', x: lx + 120, y: WALL + 34 },
    { name: 'fridge', x: lx + 156, y: WALL + 34 },
    { name: 'armchair', x: lx + 24, y: WALL + 132 },
    { name: 'side.table', x: lx + 46, y: WALL + 132 },
    { name: 'beanbag', x: lx + 72, y: WALL + 142 },
    { name: 'vending', x: lx + 124, y: WALL + 132 },
    { name: 'plant.tall', x: lx + 160, y: WALL + 134 },
    { name: 'plant.big', x: cx, y: WALL + 22 },
    { name: 'bookcase', x: 20, y: WALL + 10 },
    { name: 'cabinet', x: 22, y: h - 8 },
    { name: 'printer', x: 22, y: h - 22, z: h - 7 },
    { name: 'plant.big', x: cx - 6, y: h - 6 },
    ...(cols >= 2 ? [{ name: 'whiteboard', x: table.x + 52, y: WALL + 30 }] : []),
    { name: 'table.round', ...table },
    { name: 'chair.front', x: head.x, y: head.y - 2, z: head.y - 1 },
  ]
  const wallProps: Prop[] = [{ name: 'tv', x: sofa.x, y: WALL - 4 }]
  const lights: Light[] = [
    { x: lx + 8, y: WALL + 14, r: 60, color: '#f2c66d' }, // floor lamp
    { x: lx + 124, y: WALL + 110, r: 30, color: '#8ab4f8' }, // vending machine
    { x: lx + 120, y: WALL + 14, r: 26, color: '#f2c66d' }, // coffee machine
  ]
  const lounge: Spot[] = [
    { x: sofa.x - 10, y: sofa.y - 4, lane: 0, pose: 'sit', z: sofa.y + 1 },
    { x: sofa.x + 10, y: sofa.y - 4, lane: 0, pose: 'sit', z: sofa.y + 1 },
    { x: lx + 24, y: WALL + 128, lane: 0, pose: 'sit', z: WALL + 133 },
    { x: lx + 72, y: WALL + 138, lane: 0, pose: 'doze', z: WALL + 143 },
    { x: lx + 120, y: WALL + 50, lane: 0, pose: 'stand.back' }, // coffee
    { x: lx + 124, y: WALL + 148, lane: 0, pose: 'stand.back' }, // vending machine
    { x: lx + 100, y: WALL + 92, lane: 0, pose: 'stand.front' }, // chatting
    { x: lx + 140, y: WALL + 94, lane: 0, pose: 'stand.front' },
  ]
  /** Somewhere open in the lounge, when every spot is taken. */
  const open = (): Spot => ({ x: lx + 96 + Math.random() * 56, y: WALL + 84 + Math.random() * 20, lane: 0, pose: 'stand.front' })
  return { w, h, cx, lx, cols, rows, desks, head, table, props, wallProps, lights, lounge, open }
}

/** Waypoints from `from` to `to`: out along the lane to the corridor, then into the target's lane. */
export function route(l: Layout, from: Spot, to: Spot) {
  const pts: { x: number; y: number }[] = []
  const inDesks = (s: Spot) => s.x < l.cx - 1
  if (inDesks(from)) pts.push({ x: from.x, y: from.lane }, { x: l.cx, y: from.lane })
  if (inDesks(to)) pts.push({ x: l.cx, y: to.lane }, { x: to.x, y: to.lane })
  pts.push({ x: to.x, y: to.y })
  return pts
}
