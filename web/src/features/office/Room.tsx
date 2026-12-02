import { Canvas, useLoader, useThree } from '@react-three/fiber'
import { Suspense, useEffect, useMemo, useState } from 'react'
import { Box3, Vector3 } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { modelUrl, parse } from '@/features/characters/models'
import { cliColor } from '@/lib/cli'
import type { Agent } from '@/lib/types'
import type { Working } from './api'
import { F, layout, type Layout } from './layout'
import { Walker } from './Walker'

const LAMP = '#f2c66d'
const FURNITURE = [
  'bookcaseOpen', 'books', 'chairDesk', 'computerKeyboard', 'computerScreen', 'desk', 'kitchenCabinet',
  'kitchenCoffeeMachine', 'lampRoundFloor', 'lampSquareTable', 'loungeChair', 'loungeSofa', 'plantSmall1',
  'pottedPlant', 'rugRectangle', 'tableCoffee', 'tableRound', 'wall', 'wallWindow',
]
// fetch everything at once; otherwise each model suspends the next and they load one by one
for (const n of FURNITURE) useLoader.preload(GLTFLoader, `/models/furniture/${n}.glb`)

/** The team as characters in a 3D room. Loaded lazily: it pulls in three.js. */
export default function Room({
  agents,
  busy,
  onOpen,
}: {
  agents: Agent[]
  busy: Map<string, Working>
  onOpen: (name: string) => void
}) {
  const head = agents.find((a) => a.name === 'orchestrator')
  const others = agents.filter((a) => a !== head)
  const l = useMemo(() => layout(others.length), [others.length])
  for (const a of agents) useLoader.preload(GLTFLoader, modelUrl(parse(a.character, a.name)))
  const [taken] = useState(() => new Set<number>()) // lounge spots in use, shared by the walkers

  return (
    <Canvas orthographic dpr={[1, 2]} gl={{ alpha: true }}>
      <Camera l={l} />
      <ambientLight intensity={0.8} color="#8ea3bb" />
      <hemisphereLight args={['#c4d4e8', '#2a2420', 1.2]} />
      <directionalLight position={[-4, 8, 3]} intensity={1.2} color="#d6e0ff" />
      <Suspense fallback={null}>
        <Shell l={l} />
        {others.map((a, i) => (
          <Desk key={a.name} x={l.desks[i].x} z={l.desks[i].z} on={busy.has(a.name)} color={cliColor(a.cli)} />
        ))}
        <PlanningTable l={l} on={!!head && busy.has(head.name)} />
        {head && <Walker key={head.name} agent={head} model={parse(head.character, head.name)} seat={l.head} l={l} work={busy.get(head.name)} taken={taken} onOpen={onOpen} />}
        {others.map((a, i) => (
          <Walker key={a.name} agent={a} model={parse(a.character, a.name)} seat={l.desks[i]} l={l} work={busy.get(a.name)} taken={taken} onOpen={onOpen} />
        ))}
      </Suspense>
    </Canvas>
  )
}

/** Isometric camera that keeps the whole room in view as the canvas resizes. */
function Camera({ l }: { l: Layout }) {
  const { camera, size } = useThree()
  useEffect(() => {
    const c = new Vector3(l.w / 2, 0, l.d / 2)
    camera.position.set(c.x + 10, 11, c.z + 10)
    camera.lookAt(c.x, 0.4, c.z)
    // the room's footprint spans about (w + d) · 0.71 across and (w + d) · 0.42 + wall height down
    // oxlint-disable-next-line react/immutability -- three.js cameras are meant to be moved
    camera.zoom = Math.min(size.width / ((l.w + l.d) * 0.74), size.height / ((l.w + l.d) * 0.44 + 1.6))
    camera.updateProjectionMatrix()
  }, [camera, size, l])
  return null
}

/** A furniture model, centred on its footprint and standing on y = 0 (+ `y`). */
function Prop({ name, x, z, y = 0, rot = 0, sx = 1, sy = 1 }: { name: string; x: number; z: number; y?: number; rot?: number; sx?: number; sy?: number }) {
  const { scene } = useLoader(GLTFLoader, `/models/furniture/${name}.glb`)
  const obj = useMemo(() => {
    const o = scene.clone()
    const b = new Box3().setFromObject(o)
    const c = b.getCenter(new Vector3())
    o.position.set(-c.x, -b.min.y, -c.z)
    return o
  }, [scene])
  return (
    <group position={[x, y, z]} rotation-y={rot} scale={[F * sx, F * sy, F]}>
      <primitive object={obj} />
    </group>
  )
}

function Shell({ l }: { l: Layout }) {
  const tiles = (len: number) => Math.ceil(len / F)
  const back = tiles(l.w)
  const left = tiles(l.d)
  return (
    <>
      <mesh rotation-x={-Math.PI / 2} position={[l.w / 2, 0, l.d / 2]}>
        <planeGeometry args={[l.w, l.d]} />
        <meshStandardMaterial color="#4a4038" roughness={0.9} />
      </mesh>
      {/* back wall: windows over the desks, plain wall behind the lounge */}
      {Array.from({ length: back }, (_, i) => {
        const tw = l.w / back
        return <Prop key={`b${i}`} name={i % 2 ? 'wallWindow' : 'wall'} x={tw * (i + 0.5)} z={-0.05} sx={tw / F} sy={0.8} />
      })}
      {Array.from({ length: left }, (_, i) => {
        const tw = l.d / left
        return <Prop key={`l${i}`} name="wall" x={-0.05} z={tw * (i + 0.5)} rot={Math.PI / 2} sx={tw / F} sy={0.8} />
      })}
      {/* lounge */}
      <Prop name="rugRectangle" x={l.sofa.x} z={1.2} />
      <Prop name="loungeSofa" x={l.sofa.x} z={l.sofa.z} />
      <Prop name="tableCoffee" x={l.sofa.x} z={1.1} />
      <Prop name="plantSmall1" x={l.sofa.x + 0.1} z={1.1} y={0.23} />
      <Prop name="kitchenCabinet" x={l.w - 0.25} z={1.1} rot={-Math.PI / 2} />
      <Prop name="kitchenCoffeeMachine" x={l.w - 0.25} z={1.1} y={0.45} rot={-Math.PI / 2} />
      <Prop name="lampRoundFloor" x={l.w - 0.25} z={0.3} />
      <Prop name="pottedPlant" x={l.cx + 0.8} z={l.d - 0.35} />
      <Prop name="loungeChair" x={l.w - 0.35} z={l.d - 0.7} rot={-Math.PI / 2} />
      <Prop name="bookcaseOpen" x={0.2} z={l.d - 0.5} rot={Math.PI / 2} />
      <pointLight position={[l.w - 0.25, 1, 0.4]} color={LAMP} intensity={1.2} distance={3} />
    </>
  )
}

/** A desk facing the camera, with its chair behind. The screen and lamp light up while its owner works. */
function Desk({ x, z, on, color }: { x: number; z: number; on: boolean; color: string }) {
  const dz = z + 0.4 // desk in front of the chair
  return (
    <>
      <Prop name="chairDesk" x={x} z={z - 0.05} rot={Math.PI} />
      <Prop name="desk" x={x} z={dz} />
      <Prop name="computerScreen" x={x} z={dz + 0.05} y={0.38} rot={Math.PI} />
      <Prop name="computerKeyboard" x={x} z={dz - 0.12} y={0.38} />
      <Prop name="lampSquareTable" x={x + 0.27} z={dz + 0.05} y={0.38} />
      {/* screen face, towards the sitter */}
      <mesh position={[x, 0.53, dz]} rotation-y={Math.PI}>
        <planeGeometry args={[0.33, 0.2]} />
        <meshBasicMaterial color={on ? color : '#1b242c'} />
      </mesh>
      {on && <pointLight position={[x + 0.25, 0.8, dz]} color={LAMP} intensity={1.4} distance={1.8} />}
    </>
  )
}

function PlanningTable({ l, on }: { l: Layout; on: boolean }) {
  return (
    <>
      <Prop name="chairDesk" x={l.head.x} z={l.head.z - 0.05} rot={Math.PI} />
      <Prop name="tableRound" x={l.table.x} z={l.table.z} />
      <Prop name="books" x={l.table.x + 0.18} z={l.table.z + 0.08} y={0.37} />
      <Prop name="lampSquareTable" x={l.table.x - 0.2} z={l.table.z} y={0.37} />
      {on && <pointLight position={[l.table.x, 1.2, l.table.z]} color={LAMP} intensity={2} distance={3} />}
    </>
  )
}
