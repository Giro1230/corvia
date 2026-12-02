import { useWorkspace } from '@/app/workspace'
import { useApi, useSend } from '@/lib/query'
import type { Project, TaskDetail, TaskRow } from '@/lib/types'
import { SETTLED } from './status'

/** The task list. One poll feeds the nav badges, tasks, board and inbox. */
export function useTasks() {
  const { base } = useWorkspace()
  return useApi<TaskRow[]>(`${base}/tasks`, { refetchInterval: 2000 })
}

/** One task, its latest run or `run`. Polls fast while it runs (live output), stops once settled. */
export function useTask(id: string, run?: string) {
  const { base } = useWorkspace()
  return useApi<TaskDetail>(`${base}/tasks/${id}${run ? `?run=${run}` : ''}`, {
    refetchInterval: (q) => {
      const t = q.state.data
      return !t ? 1500 : SETTLED.includes(t.status) ? false : t.status === 'running' ? 1000 : 1500
    },
  })
}

export function useProjects() {
  const { base } = useWorkspace()
  return useApi<Project[]>(`${base}/projects`, { refetchInterval: 10_000 })
}

/** Changes to tasks; afterwards the list and every task view refresh. */
export function useTaskSend<T = unknown>() {
  const { base } = useWorkspace()
  return useSend<T>(`${base}/tasks`)
}
