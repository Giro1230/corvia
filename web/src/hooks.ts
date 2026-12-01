import { useCallback, useEffect, useState, useSyncExternalStore } from 'react'
import { api } from './api'

// ponytail: polling; switch to SSE when CLIs stream partial output.
/** Fetches `path`, then again every `ms` (0 = once). `ms` may depend on the data just
 *  fetched, so polling stops and restarts on what the server says, never on stale state.
 *  Pass a stable `ms` (a number or a module-level function). */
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

// ponytail: pushState router for 3 screens; react-router once routes nest.
const subscribe = (cb: () => void) => {
  addEventListener('popstate', cb)
  return () => removeEventListener('popstate', cb)
}
export const usePath = () => useSyncExternalStore(subscribe, () => location.pathname)

export function navigate(to: string) {
  history.pushState(null, '', to)
  dispatchEvent(new PopStateEvent('popstate'))
}

export const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e))
