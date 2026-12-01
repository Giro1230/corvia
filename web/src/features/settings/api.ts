import { useWorkspace } from '@/app/workspace'
import { useApi } from '@/lib/query'
import type { Runner } from '@/lib/types'

export function useRunners(refetchInterval = 10_000) {
  const { base } = useWorkspace()
  return useApi<Runner[]>(`${base}/runners`, { refetchInterval })
}
