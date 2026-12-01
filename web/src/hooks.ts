import { useCallback, useEffect, useState, useSyncExternalStore } from 'react'
import { api } from './api'

// ponytail: polling; switch to SSE when CLIs stream partial output.
export function usePoll<T>(path: string | null, ms: number): [T | undefined, () => void] {
  const [data, setData] = useState<T>()
  const load = useCallback(() => {
    if (path) api<T>('GET', path).then(setData).catch(() => {})
  }, [path])
  useEffect(() => {
    load()
    if (!ms) return
    const t = setInterval(load, ms)
    return () => clearInterval(t)
  }, [load, ms])
  return [data, load]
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
