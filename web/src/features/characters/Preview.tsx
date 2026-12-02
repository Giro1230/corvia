import { Canvas, useFrame } from '@react-three/fiber'
import { Suspense, useRef } from 'react'
import type { Group } from 'three'
import { Figure } from './Figure'
import type { Anim, Model } from './models'

const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches

/** A slowly turning 3D preview of one character. Loaded lazily: it pulls in three.js. */
export default function Preview({ model, anim }: { model: Model; anim: Anim }) {
  return (
    <Canvas camera={{ position: [0, 0.65, 2.1], fov: 30 }}
      onCreated={({ camera }) => camera.lookAt(0, 0.42, 0)} frameloop={still() ? 'demand' : 'always'} dpr={[1, 2]}>
      <hemisphereLight args={['#fff4dc', '#1a2229', 1.6]} />
      <directionalLight position={[2, 3, 2]} intensity={1.8} color="#f2c66d" />
      <Suspense fallback={null}>
        <Turn>
          <Figure model={model} anim={still() ? 'static' : anim} />
        </Turn>
      </Suspense>
    </Canvas>
  )
}

function Turn({ children }: { children: React.ReactNode }) {
  const ref = useRef<Group>(null)
  useFrame((_, dt) => {
    if (ref.current) ref.current.rotation.y += dt * 0.5
  })
  return (
    <group ref={ref} rotation={[0, 0.5, 0]}>
      {children}
    </group>
  )
}
