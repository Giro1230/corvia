import { QueryCache, QueryClient, useMutation, useQuery, type UseQueryOptions } from '@tanstack/react-query'
import { toast } from 'sonner'
import { api, ApiError, errorText } from './api'

/** A query key is the API path, split: `/w/1/tasks/2?run=3` → ['w', '1', 'tasks', '2', { run: '3' }].
 *  So invalidating `/w/1/tasks` refreshes the list and every task under it. */
export function keyOf(path: string): unknown[] {
  const [p, q] = path.split('?')
  const key: unknown[] = p.split('/').filter(Boolean)
  if (q) key.push(Object.fromEntries(new URLSearchParams(q)))
  return key
}

function pathOf(key: readonly unknown[]) {
  const last = key.at(-1)
  const query = typeof last === 'object' && last ? `?${new URLSearchParams(last as Record<string, string>)}` : ''
  const parts = query ? key.slice(0, -1) : key
  return `/${parts.map((s) => encodeURIComponent(String(s))).join('/')}${query}`
}

export const queryClient = new QueryClient({
  queryCache: new QueryCache({
    // a session that expired mid-use sends everyone back through the login check
    onError: (e, q) => {
      if (e instanceof ApiError && e.status === 401 && q.queryKey[0] !== 'me') queryClient.invalidateQueries({ queryKey: ['me'] })
    },
  }),
  defaultOptions: {
    queries: {
      queryFn: ({ queryKey }) => api('GET', pathOf(queryKey)),
      retry: (n, e) => !(e instanceof ApiError && e.status < 500) && n < 2,
      staleTime: 1000,
    },
  },
})

type Opts<T> = Omit<UseQueryOptions<T>, 'queryKey' | 'queryFn'>

/** GET `path` (null = not yet). Polling: `refetchInterval`, which may look at the data. */
export const useApi = <T,>(path: string | null, opts?: Opts<T>) =>
  useQuery<T>({ queryKey: path ? keyOf(path) : ['off'], enabled: !!path, ...opts })

export const invalidate = (...paths: string[]) =>
  Promise.all(paths.map((p) => queryClient.invalidateQueries({ queryKey: keyOf(p) })))

type Call = { method: 'POST' | 'PUT' | 'DELETE'; path: string; body?: unknown }

/** A change to the server. Refreshes `refresh` paths after it; failures show as a toast. */
export function useSend<T = unknown>(...refresh: string[]) {
  return useMutation({
    mutationFn: ({ method, path, body }: Call) => api<T>(method, path, body),
    onSuccess: () => invalidate(...refresh),
    onError: (e) => toast.error(errorText(e)),
  })
}
