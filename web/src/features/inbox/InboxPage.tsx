import { GitMerge, GitPullRequest, Inbox, RotateCw, Trash2 } from 'lucide-react'
import { Link } from 'react-router'
import { useWorkspace } from '@/app/workspace'
import { Confirm } from '@/components/Confirm'
import { Pill } from '@/components/StatusBadge'
import { Button } from '@/components/ui/button'
import { useTasks, useTaskSend } from '@/features/tasks/api'
import { prConfirm } from '@/features/tasks/status'
import type { TaskRow } from '@/lib/types'
import { ago, cn, firstLine } from '@/lib/utils'
import { need, NEED_LABEL, type Need } from './need'
import { t as tx } from './texts'

const TONE = { approve: 'yours', failed: 'bad', review_failed: 'bad', waiting_runner: 'yours' } as const
const RAIL = { approve: 'bg-mint', failed: 'bg-alarm', review_failed: 'bg-alarm', waiting_runner: 'bg-mint' }

/** What needs the user: approvals, failures, failed reviews, tasks stuck without a runner. */
export function InboxPage() {
  const { data: tasks } = useTasks()
  const items = tasks?.flatMap((t) => {
    const n = need(t)
    return n ? [{ t, n }] : []
  })

  return (
    <div className="mx-auto grid max-w-3xl gap-5 px-4 py-6 lg:px-8">
      <header className="flex items-baseline gap-2">
        <h1 className="text-lg font-semibold">{tx('title')}</h1>
        {items && items.length > 0 && <span className="text-muted-foreground">{items.length}</span>}
      </header>
      {items?.length === 0 && (
        <div className="grid justify-items-center gap-2 rounded-xl border border-dashed py-16 text-center">
          <Inbox className="size-7 text-muted-foreground" aria-hidden />
          <p className="font-medium">{tx('empty')}</p>
          <p className="text-muted-foreground">{tx('empty_hint')}</p>
        </div>
      )}
      <ul className="grid gap-3">
        {items?.map(({ t, n }) => (
          <Item key={t.id} t={t} n={n} />
        ))}
      </ul>
    </div>
  )
}

function Item({ t, n }: { t: TaskRow; n: Need }) {
  const { base } = useWorkspace()
  const send = useTaskSend()
  const post = (path: string, body?: unknown) => send.mutate({ method: 'POST', path: `${base}/tasks/${t.id}/${path}`, body })
  const busy = send.isPending

  return (
    <li className="relative overflow-hidden rounded-xl border bg-card p-4 pl-5">
      <span aria-hidden className={cn('absolute inset-y-0 left-0 w-1', RAIL[n])} />
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
        <Pill tone={TONE[n]}>{NEED_LABEL[n]}</Pill>
        <Link to={`/tasks/${t.id}`} className="min-w-0 flex-1 truncate font-medium hover:underline">
          {firstLine(t.body)}
        </Link>
        <span className="text-xs text-muted-foreground">
          {t.project && `${t.project} · `}
          {ago(t.updated_at)}
        </span>
      </div>
      <p className="mt-2 text-muted-foreground">
        {tx(`hint_${n}`)}
        {n === 'approve' && t.review_failed && tx('review_not_passed')}
      </p>
      <div className="mt-3 flex flex-wrap items-center gap-2">
        {n === 'approve' && (
          <>
            <Button size="sm" disabled={busy} onClick={() => post('apply', { action: 'merge' })}>
              <GitMerge /> {tx('merge')}
            </Button>
            <Confirm title={tx('pr_title')} description={prConfirm()} action={tx('pr_make')} onConfirm={() => post('apply', { action: 'pr' })}>
              <Button size="sm" variant="outline" disabled={busy}>
                <GitPullRequest /> {tx('pr_make')}
              </Button>
            </Confirm>
            <Confirm
              title={tx('discard_title')}
              description={tx('discard_desc')}
              action={tx('discard')}
              danger
              onConfirm={() => post('apply', { action: 'discard' })}
            >
              <Button size="sm" variant="ghost" className="text-alarm hover:text-alarm" disabled={busy}>
                <Trash2 /> {tx('discard')}
              </Button>
            </Confirm>
          </>
        )}
        {(n === 'failed' || n === 'review_failed') && (
          <>
            <Button size="sm" disabled={busy} onClick={() => post('rerun')}>
              <RotateCw /> {tx('rerun')}
            </Button>
            <Button size="sm" variant="outline" disabled={busy} onClick={() => post('dismiss')}>
              {tx('dismiss')}
            </Button>
          </>
        )}
        {n === 'waiting_runner' && (
          <Button size="sm" variant="outline" asChild>
            <Link to="/settings">{tx('connect_runner')}</Link>
          </Button>
        )}
        <Button size="sm" variant="link" asChild className="ml-auto text-muted-foreground">
          <Link to={`/tasks/${t.id}`}>{tx('details')}</Link>
        </Button>
      </div>
    </li>
  )
}
