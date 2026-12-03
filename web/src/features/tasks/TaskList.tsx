import { Link } from 'react-router'
import { StatusDot } from '@/components/StatusBadge'
import { ago, cn, firstLine } from '@/lib/utils'
import type { TaskRow } from '@/lib/types'
import { need, NEED_LABEL } from '@/features/inbox/need'
import { statusLabel } from './status'
import { t as tr } from './texts'

export function TaskList({ tasks, selected }: { tasks?: TaskRow[]; selected?: string }) {
  if (tasks?.length === 0) {
    return <p className="px-2 py-6 text-center text-muted-foreground">{tr('noTasks')}</p>
  }
  return (
    <ul className="grid gap-px">
      {tasks?.map((t) => {
        const n = need(t)
        return (
          <li key={t.id}>
            <Link
              to={`/tasks/${t.id}`}
              aria-current={t.id === selected ? 'page' : undefined}
              className={cn(
                'grid grid-cols-[auto_minmax(0,1fr)] items-baseline gap-x-3 gap-y-0.5 rounded-lg px-2.5 py-2 hover:bg-shelf/70',
                t.id === selected && 'bg-shelf',
              )}
            >
              <span className="translate-y-[-1px]">
                <StatusDot status={t.status} />
              </span>
              <span className="truncate">{firstLine(t.body)}</span>
              <span />
              <span className="flex gap-1.5 truncate text-xs text-muted-foreground">
                <span className={cn(n === 'approve' && 'text-mint', (n === 'failed' || n === 'review_failed') && 'text-alarm', t.status === 'running' && 'text-lamp')}>
                  {n ? NEED_LABEL[n] : statusLabel(t.status)}
                </span>
                {t.project && <span>· {t.project}</span>}
                <span>· {ago(t.updated_at)}</span>
              </span>
            </Link>
          </li>
        )
      })}
    </ul>
  )
}
