import { useWorkspace } from '@/app/workspace'
import { useApi } from '@/lib/query'
import type { Agent, Preset } from '@/lib/types'

/** API path of the chosen office's agents (or one of them). Null until offices load. */
export function useAgentsPath(name?: string) {
  const { base, office } = useWorkspace()
  if (!office) return null
  return `${base}/agents${name ? `/${encodeURIComponent(name)}` : ''}?office=${office.id}`
}

/** The team of the chosen office, orchestrator first. */
export function useAgents() {
  return useApi<Agent[]>(useAgentsPath())
}

export function useAgent(name: string) {
  return useApi<Agent>(useAgentsPath(name))
}

export function usePresets() {
  const { base } = useWorkspace()
  return useApi<Preset[]>(`${base}/offices/presets`, { staleTime: Infinity })
}
