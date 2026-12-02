// Where things are in the room background (web/public/office/room.png, made from art/source/b01.png
// by tools/art/room.py), in its art pixels: 384 × 256, a person is 32 tall, y grows down the
// screen and a spot's y is where the feet touch the floor. Read off the picture; if the
// background is regenerated, these move with it.
// People walk along "lanes": the open floor in front of each desk row, joined by an aisle at x = CX
// between the desks and the lounge, so they never walk through a desk.

export type Pose = 'type' | 'sit' | 'doze' | 'stand.front' | 'stand.back'
/** A place to be: feet position, the lane it is reached from, and the pose there. */
export type Spot = { x: number; y: number; lane: number; pose: Pose }
/** A desk: where its person sits, its monitor screen (x, y, w, h) and its lamp's shade. */
export type Desk = Spot & { screen: [number, number, number, number]; lamp: [number, number] }

export const W = 384
export const H = 256
const CX = 245 // the aisle between desks and lounge

const desk = (col: number, row: number): Desk => {
  const x = 39 + col * 56
  const y = row ? 236 : 163
  return { x, y, lane: y + 9, pose: 'type', screen: [x - 12, y - 57, 20, 12], lamp: [x + 15, y - 54] }
}

/** Eight desks, 4 a row; the room has no more. */
export const DESKS: Desk[] = [0, 1].flatMap((row) => [0, 1, 2, 3].map((col) => desk(col, row)))
/** The head's chair at the round planning table. */
export const HEAD: Spot = { x: 151, y: 94, lane: 98, pose: 'sit' }
export const TABLE = { x: 126, y: 76 } // where its light hangs when the head works
export const LOUNGE: Spot[] = [
  { x: 294, y: 90, lane: 0, pose: 'sit' }, // sofa
  { x: 318, y: 90, lane: 0, pose: 'sit' },
  { x: 288, y: 214, lane: 0, pose: 'sit' }, // armchair
  { x: 352, y: 240, lane: 0, pose: 'doze' }, // bean bag
  { x: 351, y: 104, lane: 0, pose: 'stand.back' }, // coffee machine
  { x: 340, y: 218, lane: 0, pose: 'stand.back' }, // vending machine
  { x: 300, y: 158, lane: 0, pose: 'stand.front' }, // chatting
  { x: 322, y: 160, lane: 0, pose: 'stand.front' },
]
/** Somewhere open in the lounge, when every spot is taken. */
export const open = (): Spot => ({ x: 286 + Math.random() * 50, y: 150 + Math.random() * 24, lane: 0, pose: 'stand.front' })

/** Waypoints from `from` to `to`: out along the lane to the aisle, then into the target's lane. */
export function route(from: Spot, to: Spot) {
  const pts: { x: number; y: number }[] = []
  const inDesks = (s: Spot) => s.x < CX - 1
  if (inDesks(from)) pts.push({ x: from.x, y: from.lane }, { x: CX, y: from.lane })
  if (inDesks(to)) pts.push({ x: CX, y: to.lane }, { x: to.x, y: to.lane })
  pts.push({ x: to.x, y: to.y })
  return pts
}
