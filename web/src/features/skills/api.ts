import { useWorkspace } from '@/app/workspace'
import { useApi } from '@/lib/query'
import type { Library, WorkspaceSkill } from '@/lib/types'

/** Workspace skills + skills the runners reported. */
export function useLibrary() {
  const { base } = useWorkspace()
  return useApi<Library>(`${base}/skills`)
}

export function useSkill(name: string) {
  const { base } = useWorkspace()
  return useApi<WorkspaceSkill>(`${base}/skills/${encodeURIComponent(name)}`)
}
