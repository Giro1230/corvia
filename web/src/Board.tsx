import type { Status, TaskRow } from './api'
import { ago, firstLine, need, NEED_LABEL } from './needs'
import { Link } from './Link'
import { StatusBadge as Badge } from '@/components/StatusBadge'

const COLUMNS: { title: string; has: (t: TaskRow) => boolean }[] = [
  { title: '대기', has: (t) => t.status === 'queued' },
  { title: '실행 중', has: (t) => t.status === 'running' || t.status === 'applying' },
  { title: '확인 필요', has: (t) => need(t) !== null && t.status !== 'queued' },
  { title: '완료', has: (t) => !(['queued', 'running', 'applying'] as Status[]).includes(t.status) && need(t) === null },
]

/** Read-only kanban: the system moves cards, so there is no dragging. */
export function Board({ tasks }: { tasks?: TaskRow[] }) {
  return (
    <div className="board">
      {COLUMNS.map((col) => {
        const cards = tasks?.filter(col.has) ?? []
        return (
          <section key={col.title} className="column" aria-label={col.title}>
            <h3>
              {col.title} <span className="muted">{cards.length}</span>
            </h3>
            <ul className="plain cards">
              {cards.map((t) => {
                const n = need(t)
                return (
                  <li key={t.id}>
                    <Link to={`/tasks/${t.id}`} className="card-link">
                      <span>{firstLine(t.body)}</span>
                      <span className="meta">
                        {n ? <span className="badge failed">{NEED_LABEL[n]}</span> : <Badge status={t.status} />}
                        {t.project && <span className="muted small">{t.project}</span>}
                        <span className="muted small">{ago(t.updated_at)}</span>
                      </span>
                    </Link>
                  </li>
                )
              })}
              {cards.length === 0 && <li className="muted small">없음</li>}
            </ul>
          </section>
        )
      })}
    </div>
  )
}
