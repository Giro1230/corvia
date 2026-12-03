import { ArrowLeft, LampDesk } from 'lucide-react'
import { lazy, Suspense } from 'react'
import { Link, useParams } from 'react-router'
import { useWorkspace } from '@/app/workspace'
import { AgentAvatar } from '@/components/AgentAvatar'
import { Callout } from '@/components/Callout'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { useRunners } from '@/features/settings/api'
import { useAgents } from '@/features/team/api'
import { useWidth } from '@/components/Resizer'
import { cn } from '@/lib/utils'
import { useTasks } from './api'
import { Composer } from './Composer'
import { TaskList } from './TaskList'
import { t } from './texts'

const TaskDetail = lazy(() => import('./TaskDetail'))

/** Tasks: compose + list on the left, the open task on the right. On narrow screens, one at a time. */
export function TasksPage() {
  const list = useWidth({ key: 'tasks', initial: 352, min: 260, max: 640, show: 'lg' })
  const { taskId } = useParams()
  const { data: tasks } = useTasks()

  return (
    <div className="lg:relative lg:grid lg:grid-cols-[var(--w)_minmax(0,1fr)]" style={list.style}>
      {list.handle}
      <aside
        className={cn(
          'grid grid-cols-[minmax(0,1fr)] content-start gap-5 p-4 lg:sticky lg:top-0 lg:h-svh lg:overflow-y-auto lg:border-r',
          taskId && 'hidden lg:grid',
        )}
      >
        <RunnerNotice />
        <Composer />
        <Team />
        <section aria-labelledby="tasks-h" className="grid gap-1">
          <h2 id="tasks-h" className="px-2.5 text-xs font-medium text-muted-foreground">
            {t('tasks')} {tasks && tasks.length > 0 && <span className="text-foreground/60">{tasks.length}</span>}
          </h2>
          <TaskList tasks={tasks} selected={taskId} />
        </section>
      </aside>

      <section className={cn('min-w-0', !taskId && 'hidden lg:block')}>
        {taskId ? (
          <>
            <Link to="/" className="flex items-center gap-1.5 px-4 pt-4 text-muted-foreground hover:text-foreground lg:hidden">
              <ArrowLeft className="size-4" /> {t('taskList')}
            </Link>
            <Suspense>
              <TaskDetail key={taskId} id={taskId} />
            </Suspense>
          </>
        ) : (
          <div className="grid h-svh place-content-center justify-items-center gap-3 px-6 text-center">
            <LampDesk className="size-8 text-lamp/70" aria-hidden />
            <h2 className="text-base font-semibold">{t('emptyTitle')}</h2>
            <p className="max-w-xs text-muted-foreground">
              {t('emptyBody')}
            </p>
          </div>
        )}
      </section>
    </div>
  )
}

function RunnerNotice() {
  const { data: runners } = useRunners(5000)
  if (!runners || runners.some((r) => r.online)) return null
  return (
    <Callout tone="warn">
      {t('noRunner')} <Link to="/settings">{t('connectRunner')}</Link>
    </Callout>
  )
}

function Team() {
  const { office } = useWorkspace()
  const { data: agents } = useAgents()
  return (
    <section aria-label={t('team')} className="flex items-center gap-3 px-1">
      <div className="flex -space-x-1.5">
        {agents?.map((a) => (
          <Tooltip key={a.name}>
            <TooltipTrigger asChild>
              <Link to={`/team/${a.name}`} className="rounded-full ring-2 ring-background">
                <AgentAvatar name={a.name} cli={a.cli} />
                <span className="sr-only">
                  {a.name} ({a.cli})
                </span>
              </Link>
            </TooltipTrigger>
            <TooltipContent>
              {a.name} · {a.cli}
              {a.model ? ` · ${a.model}` : ''}
              {a.review ? ` · ${t('reviewer')}` : ''}
            </TooltipContent>
          </Tooltip>
        ))}
      </div>
      <span className="truncate text-xs text-muted-foreground">{office?.name}</span>
      <Link to="/team" className="ml-auto text-xs text-muted-foreground hover:text-foreground">
        {t('editTeam')}
      </Link>
    </section>
  )
}
