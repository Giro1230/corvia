import { useWorkspace } from '@/app/workspace'
import { useApi } from '@/lib/query'
import type { Agent } from '@/lib/types'
import type { Step } from './handoffs'

export type Working = { agent: string; task_id: string; task: string; activity: string; planning?: boolean }
export type Activity = { agents: Agent[]; working: Working[]; queued: number; steps: Step[] }

/** Who in the office is working on what, right now. */
export function useActivity(officeId?: string) {
  const { base } = useWorkspace()
  return useApi<Activity>(officeId ? `${base}/offices/${officeId}/activity` : null, { refetchInterval: 2000 })
}
