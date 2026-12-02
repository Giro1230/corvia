import { GitMerge, GitPullRequest, Inbox, RotateCw, Trash2 } from 'lucide-react'
import { Link } from 'react-router'
import { useWorkspace } from '@/app/workspace'
import { Confirm } from '@/components/Confirm'
import { Pill } from '@/components/StatusBadge'
import { Button } from '@/components/ui/button'
import { useTasks, useTaskSend } from '@/features/tasks/api'
import { PR_CONFIRM } from '@/features/tasks/status'
import type { TaskRow } from '@/lib/types'
import { ago, cn, firstLine } from '@/lib/utils'
import { need, NEED_LABEL, type Need } from './need'

const HINT: Record<Need, string> = {
  approve: '에이전트가 만든 변경을 확인하고 반영하거나 버리세요.',
  failed: '실행이 실패했습니다. 원인을 보고 다시 실행하세요.',
  review_failed: '검토를 정해진 횟수 안에 통과하지 못했습니다. 마지막 지적을 확인하세요.',
  waiting_runner: '이 작업을 실행할 러너가 꺼져 있습니다.',
}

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
        <h1 className="text-lg font-semibold">수신함</h1>
        {items && items.length > 0 && <span className="text-muted-foreground">{items.length}</span>}
      </header>
      {items?.length === 0 && (
        <div className="grid justify-items-center gap-2 rounded-xl border border-dashed py-16 text-center">
          <Inbox className="size-7 text-muted-foreground" aria-hidden />
          <p className="font-medium">처리할 일이 없습니다</p>
          <p className="text-muted-foreground">승인할 변경이나 실패한 작업이 생기면 여기에 모입니다.</p>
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
        {HINT[n]}
        {n === 'approve' && t.review_failed && ' 검토를 통과하지 못한 변경입니다.'}
      </p>
      <div className="mt-3 flex flex-wrap items-center gap-2">
        {n === 'approve' && (
          <>
            <Button size="sm" disabled={busy} onClick={() => post('apply', { action: 'merge' })}>
              <GitMerge /> 반영
            </Button>
            <Confirm title="PR을 만들까요?" description={PR_CONFIRM} action="PR 만들기" onConfirm={() => post('apply', { action: 'pr' })}>
              <Button size="sm" variant="outline" disabled={busy}>
                <GitPullRequest /> PR 만들기
              </Button>
            </Confirm>
            <Confirm
              title="이 변경을 버릴까요?"
              description="브랜치와 작업 폴더가 삭제됩니다. 되돌릴 수 없습니다."
              action="버리기"
              danger
              onConfirm={() => post('apply', { action: 'discard' })}
            >
              <Button size="sm" variant="ghost" className="text-alarm hover:text-alarm" disabled={busy}>
                <Trash2 /> 버리기
              </Button>
            </Confirm>
          </>
        )}
        {(n === 'failed' || n === 'review_failed') && (
          <>
            <Button size="sm" disabled={busy} onClick={() => post('rerun')}>
              <RotateCw /> 다시 실행
            </Button>
            <Button size="sm" variant="outline" disabled={busy} onClick={() => post('dismiss')}>
              확인함
            </Button>
          </>
        )}
        {n === 'waiting_runner' && (
          <Button size="sm" variant="outline" asChild>
            <Link to="/settings">러너 연결하기</Link>
          </Button>
        )}
        <Button size="sm" variant="link" asChild className="ml-auto text-muted-foreground">
          <Link to={`/tasks/${t.id}`}>자세히</Link>
        </Button>
      </div>
    </li>
  )
}
