import { useWorkspace } from '@/app/workspace'
import { useApi } from '@/lib/query'
import type { TaskRow } from '@/lib/types'

/** The task list. One poll feeds the nav badges, tasks, board and inbox. */
export function useTasks() {
  const { base } = useWorkspace()
  return useApi<TaskRow[]>(`${base}/tasks`, { refetchInterval: 2000 })
}
