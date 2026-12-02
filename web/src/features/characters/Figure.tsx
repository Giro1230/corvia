import { useFrame, useLoader, type ThreeElements } from '@react-three/fiber'
import { useEffect, useMemo } from 'react'
import { AnimationClip, AnimationMixer } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { clone } from 'three/addons/utils/SkeletonUtils.js'
import { modelUrl, type Anim, type Model } from './models'

/** One character in a three.js scene, playing `anim` (crossfades on change). */
export function Figure({ model, anim = 'idle', ...props }: { model: Model; anim?: Anim } & ThreeElements['group']) {
  const { scene, animations } = useLoader(GLTFLoader, modelUrl(model))
  // each Figure needs its own copy, or two agents with the same model would share one body
  const body = useMemo(() => clone(scene), [scene])
  const mixer = useMemo(() => new AnimationMixer(body), [body])
  useFrame((_, dt) => mixer.update(dt))

  useEffect(() => {
    const clip = AnimationClip.findByName(animations, anim)
    if (!clip) return
    const a = mixer.clipAction(clip).reset().fadeIn(0.2).play()
    return () => void a.fadeOut(0.2)
  }, [mixer, animations, anim])

  return (
    <group {...props}>
      <primitive object={body} />
    </group>
  )
}
