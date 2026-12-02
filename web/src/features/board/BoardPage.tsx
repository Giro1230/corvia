import { Link } from 'react-router'
import { Pill, StatusBadge } from '@/components/StatusBadge'
import { need, NEED_LABEL } from '@/features/inbox/need'
import { useTasks } from '@/features/tasks/api'
import type { Status, TaskRow } from '@/lib/types'
import { ago, cn, firstLine } from '@/lib/utils'

const BUSY: Status[] = ['queued', 'running', 'applying']

const COLUMNS: { title: string; has: (t: TaskRow) => boolean }[] = [
  { title: '대기', has: (t) => t.status === 'queued' },
  { title: '실행 중', has: (t) => t.status === 'running' || t.status === 'applying' },
  { title: '확인 필요', has: (t) => need(t) !== null && t.status !== 'queued' },
  { title: '완료', has: (t) => !BUSY.includes(t.status) && need(t) === null },
]

/** Read-only kanban: the system moves cards, so there is no dragging. */
export function BoardPage() {
  const { data: tasks } = useTasks()
  return (
    <div className="grid gap-4 p-4 sm:grid-cols-2 lg:p-6 xl:grid-cols-4">
      {COLUMNS.map((col) => {
        const cards = tasks?.filter(col.has) ?? []
        return (
          <section key={col.title} aria-label={col.title} className="grid content-start gap-2 rounded-xl bg-desk/60 p-2">
            <h2 className="flex items-baseline gap-2 px-2 pt-1 pb-1 font-medium">
              {col.title} <span className="text-xs text-muted-foreground">{cards.length}</span>
            </h2>
            {cards.map((t) => {
              const n = need(t)
              const live = t.status === 'running' || t.status === 'applying'
              return (
                <Link
                  key={t.id}
                  to={`/tasks/${t.id}`}
                  className={cn(
                    'grid gap-2.5 rounded-lg border bg-card p-3 transition-colors hover:border-foreground/25',
                    live && 'border-lamp/35 shadow-[0_0_20px_-12px] shadow-lamp/60',
                  )}
                >
                  <span className="line-clamp-2 leading-snug">{firstLine(t.body, 140)}</span>
                  <span className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
                    {n ? <Pill tone={n === 'approve' || n === 'waiting_runner' ? 'yours' : 'bad'}>{NEED_LABEL[n]}</Pill> : <StatusBadge status={t.status} />}
                    {t.project && <span>{t.project}</span>}
                    <span className="ml-auto">{ago(t.updated_at)}</span>
                  </span>
                </Link>
              )
            })}
            {cards.length === 0 && <p className="px-2 pb-2 text-xs text-muted-foreground">없음</p>}
          </section>
        )
      })}
    </div>
  )
}
