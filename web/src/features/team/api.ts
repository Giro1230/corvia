import { useWorkspace } from '@/app/workspace'
import { useApi } from '@/lib/query'
import type { Agent } from '@/lib/types'

/** The team of an office (the chosen one by default), orchestrator first. */
export function useAgents(officeId?: string) {
  const { base, office } = useWorkspace()
  const id = officeId ?? office?.id
  return useApi<Agent[]>(id ? `${base}/agents?office=${id}` : null)
}
