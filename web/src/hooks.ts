// ponytail: helpers for screens not yet moved to features/ (W-2..W-4); deleted in W-5.
import { useCallback, useEffect, useState } from 'react'
import { router } from '@/app/router'
import { api } from './api'

/** Fetches `path`, then again every `ms` (0 = once). `ms` may depend on the data. */
export function usePoll<T>(path: string | null, ms: number | ((data: T | undefined) => number)): [T | undefined, () => void] {
  const [data, setData] = useState<T>()
  const [tick, setTick] = useState(0)
  useEffect(() => {
    if (!path) return
    let stopped = false
    let timer: ReturnType<typeof setTimeout> | undefined
    const run = async () => {
      let d: T | undefined
      try {
        d = await api<T>('GET', path)
        if (!stopped) setData(d)
      } catch {
        // keep the last data; try again on the next tick
      }
      const wait = typeof ms === 'function' ? ms(d) : ms
      if (!stopped && wait) timer = setTimeout(run, wait)
    }
    run()
    return () => {
      stopped = true
      clearTimeout(timer)
    }
  }, [path, ms, tick])
  const reload = useCallback(() => setTick((t) => t + 1), [])
  return [data, reload]
}

export const navigate = (to: string) => router.navigate(to)

export { errorText } from './lib/api'
