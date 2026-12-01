// ponytail: route wrappers for screens not yet moved to features/ (W-2..W-4); deleted in W-5.
import type { ReactNode } from 'react'
import { useParams } from 'react-router'
import { Board } from '@/Board'
import { Inbox } from '@/Inbox'
import { Office } from '@/Office'
import { Settings } from '@/Settings'
import { Skills } from '@/Skills'
import { Tasks } from '@/Tasks'
import { Team } from '@/Team'
import { useTasks } from '@/features/tasks/api'
import { invalidate } from '@/lib/query'
import { useWorkspace } from './workspace'

function useLegacy() {
  const { base, office, offices, chooseOffice } = useWorkspace()
  const { data: tasks } = useTasks()
  return {
    base,
    tasks,
    reloadTasks: () => void invalidate(`${base}/tasks`),
    office,
    offices,
    chooseOffice,
    reloadOffices: () => void invalidate(`${base}/offices`),
  }
}

// legacy.css applies only inside `.legacy`
const L = ({ children }: { children: ReactNode }) => <div className="legacy">{children}</div>

export function TasksPage() {
  const p = useLegacy()
  return <L><Tasks {...p} taskId={useParams().taskId} /></L>
}
export function OfficePage() {
  return <L><Office {...useLegacy()} /></L>
}
export function BoardPage() {
  return <L><Board tasks={useLegacy().tasks} /></L>
}
export function InboxPage() {
  const { base, tasks, reloadTasks } = useLegacy()
  return <L><Inbox base={base} tasks={tasks} reload={reloadTasks} /></L>
}
export function TeamPage() {
  return <L><Team {...useLegacy()} selected={useParams().name} /></L>
}
export function SkillsPage() {
  return <L><Skills base={useLegacy().base} selected={useParams().name} /></L>
}
export function SettingsPage() {
  return <L><Settings base={useLegacy().base} /></L>
}
