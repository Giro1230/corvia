import { ExternalLink, GitBranch, GitMerge, GitPullRequest, RotateCw, Square, Trash2 } from 'lucide-react'
import { lazy, Suspense, useEffect, useRef, useState } from 'react'
import { useWorkspace } from '@/app/workspace'
import { AgentAvatar } from '@/components/AgentAvatar'
import { Callout } from '@/components/Callout'
import { Confirm } from '@/components/Confirm'
import { Pill, StatusBadge } from '@/components/StatusBadge'
import { Button } from '@/components/ui/button'
import type { Step, TaskDetail as Task } from '@/lib/types'
import { cn, dateTime, firstLine, took } from '@/lib/utils'
import { useTask, useTaskSend } from './api'
import { passed, PR_CONFIRM, RERUNNABLE, SETTLED, STATUS } from './status'

const Markdown = lazy(() => import('@/components/Markdown'))

export default function TaskDetail({ id }: { id: string }) {
  const [run, setRun] = useState<string>() // a past run; undefined = latest
  const { data: task } = useTask(id, run)
  const { base } = useWorkspace()
  const send = useTaskSend()
  if (!task) return null

  const path = `${base}/tasks/${id}`
  const latestId = task.runs.at(-1)?.id
  const latest = !run || run === latestId
  const act = (what: 'rerun' | 'cancel') =>
    send.mutate({ method: 'POST', path: `${path}/${what}` }, { onSuccess: () => setRun(undefined) })

  return (
    <article className="mx-auto grid max-w-4xl gap-5 px-4 py-6 lg:px-8">
      <header className="grid gap-3">
        <div className="flex flex-wrap items-start gap-3">
          <h1 className="min-w-0 flex-1 text-lg leading-snug font-semibold break-words">{firstLine(task.body, 200)}</h1>
          <div className="flex items-center gap-2">
            <StatusBadge status={task.status} />
            {latest && (task.status === 'queued' || task.status === 'running') && (
              <Button variant="outline" size="sm" onClick={() => act('cancel')} disabled={send.isPending}>
                <Square /> 취소
              </Button>
            )}
            {latest && RERUNNABLE.includes(task.status) && (
              <Button variant="outline" size="sm" onClick={() => act('rerun')} disabled={send.isPending}>
                <RotateCw /> 다시 실행
              </Button>
            )}
          </div>
        </div>
        <p className="flex flex-wrap gap-x-2 text-xs text-muted-foreground">
          <span>{dateTime(task.created_at)}</span>
          {task.office && <span>· {task.office}</span>}
          {task.runner && <span>· 러너 {task.runner}</span>}
          {task.started_at && task.finished_at && <span>· {took(task.started_at, task.finished_at)}</span>}
        </p>
        {task.runs.length > 1 && (
          <nav aria-label="실행 기록" className="flex flex-wrap gap-1">
            {task.runs.map((r, i) => {
              const on = r.id === (run ?? latestId)
              return (
                <button
                  key={r.id}
                  aria-pressed={on}
                  onClick={() => setRun(r.id === latestId ? undefined : r.id)}
                  className={cn(
                    'h-7 rounded-md px-2.5 text-xs text-muted-foreground hover:bg-shelf hover:text-foreground',
                    on && 'bg-shelf text-foreground',
                  )}
                >
                  실행 {i + 1} · {STATUS[r.status]}
                </button>
              )
            })}
          </nav>
        )}
      </header>

      {task.body.includes('\n') && (
        <pre className="rounded-lg border bg-card p-3 font-sans whitespace-pre-wrap">{task.body}</pre>
      )}
      {task.status === 'queued' && <Callout tone="warn">연결된 러너를 기다리는 중입니다.</Callout>}
      {task.notice && <Callout>{task.notice}</Callout>}
      {Object.keys(task.overrides ?? {}).length > 0 && (
        <Callout>
          이번 작업만:{' '}
          {Object.entries(task.overrides)
            .map(([name, o]) => `${name} → ${[o.cli, o.model && `모델 ${o.model}`].filter(Boolean).join(' · ')}`)
            .join(', ')}
        </Callout>
      )}
      {task.error && <Callout tone="error">{task.error}</Callout>}
      {task.review_failed && task.status !== 'running' && (
        <Callout tone="warn">
          검토를 정해진 횟수 안에 통과하지 못했습니다. 마지막 지적을 보고 다시 실행하거나, 이대로 반영할지 정하세요.
        </Callout>
      )}

      {task.plan && (
        <details className="group rounded-lg border bg-card">
          <summary className="cursor-pointer px-3.5 py-2.5 text-muted-foreground select-none hover:text-foreground">
            팀장의 계획
          </summary>
          <pre className="border-t px-3.5 py-3 font-sans leading-relaxed whitespace-pre-wrap">{task.plan}</pre>
        </details>
      )}

      <ol aria-label="단계" className="grid gap-4">
        {task.steps.map((s, i) => (
          <StepCard key={s.idx} step={s} last={i === task.steps.length - 1} />
        ))}
        {task.status === 'running' && task.steps.length === 0 && (
          <li className="flex items-center gap-3 text-lamp">
            <span aria-hidden className="size-2 animate-lamp rounded-full bg-lamp" />
            팀장이 계획을 세우는 중…
          </li>
        )}
      </ol>

      {task.project && SETTLED.concat('applying').includes(task.status) && !['failed', 'canceled'].includes(task.status) && (
        <Changes task={task} path={path} />
      )}
    </article>
  )
}

function StepCard({ step: s, last }: { step: Step; last: boolean }) {
  const snap = s.agent_snapshot
  const live = s.status === 'running'
  return (
    <li className="relative grid grid-cols-[1.75rem_minmax(0,1fr)] gap-3">
      <div className="relative flex justify-center">
        <AgentAvatar name={s.agent_name} cli={snap?.cli} className={cn('relative z-10', live && 'ring-2 ring-lamp/60')} />
        {!last && <span aria-hidden className="absolute top-8 -bottom-4 w-px bg-line" />}
      </div>
      <div
        className={cn(
          'min-w-0 rounded-xl border bg-card p-4',
          live && 'border-lamp/35 shadow-[0_0_24px_-12px] shadow-lamp/50',
          s.status === 'failed' && 'border-alarm/35',
        )}
      >
        <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
          <strong className="font-semibold">{s.agent_name}</strong>
          {snap?.review && s.output && (
            <Pill tone={passed(s.output) ? 'yours' : 'bad'}>{passed(s.output) ? '통과' : '수정 요청'}</Pill>
          )}
          <span className="text-xs text-muted-foreground">
            {snap?.cli}
            {snap?.model ? ` · ${snap.model}` : ''}
            {s.finished_at ? ` · ${took(s.started_at, s.finished_at)}` : ''}
          </span>
          <span className="flex-1" />
          {s.status !== 'done' && <StatusBadge status={s.status} />}
        </div>
        <p className="mt-1.5 text-muted-foreground">{s.instruction}</p>

        <div className="mt-3">
          {s.output ? (
            <Suspense fallback={<pre className="whitespace-pre-wrap">{s.output}</pre>}>
              <Markdown text={s.output} />
            </Suspense>
          ) : s.live ? (
            <Live text={s.live} />
          ) : (
            live && <p className="text-lamp/80">작업 중…</p>
          )}
        </div>

        {snap && (
          <details className="mt-3">
            <summary className="cursor-pointer text-xs text-muted-foreground select-none hover:text-foreground">
              실행 당시 설정
            </summary>
            <div className="mt-2 grid gap-2 rounded-lg bg-ink p-3 text-xs">
              <p className="text-muted-foreground">
                CLI {snap.cli} · 모델 {snap.model ?? '기본값'}
                {snap.skills?.length > 0 && ` · 스킬 ${snap.skills.join(', ')}`}
              </p>
              <pre className="font-sans leading-relaxed whitespace-pre-wrap">{snap.persona}</pre>
            </div>
          </details>
        )}
      </div>
    </li>
  )
}

/** A running step's live text, kept scrolled to the newest line. Tool lines start with ▸. */
function Live({ text }: { text: string }) {
  const ref = useRef<HTMLPreElement>(null)
  useEffect(() => {
    if (ref.current) ref.current.scrollTop = ref.current.scrollHeight
  }, [text])
  return (
    <pre
      ref={ref}
      aria-label="진행 중인 출력"
      className="max-h-72 overflow-auto rounded-lg border border-lamp/25 bg-ink p-3 font-mono text-[0.8rem] leading-relaxed whitespace-pre-wrap"
    >
      {text.split('\n').map((line, i) => (
        <span key={i} className={line.startsWith('▸') ? 'text-[#8ab4f8]' : undefined}>
          {line}
          {'\n'}
        </span>
      ))}
      <span aria-hidden className="animate-lamp text-lamp">
        ▍
      </span>
    </pre>
  )
}

function Changes({ task, path }: { task: Task; path: string }) {
  const send = useTaskSend()
  const apply = (action: 'merge' | 'discard' | 'pr') =>
    send.mutate({ method: 'POST', path: `${path}/apply`, body: { action } })
  const busy = send.isPending || task.status === 'applying'

  return (
    <section aria-labelledby="changes-h" className="grid gap-3 rounded-xl border bg-card p-4">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <h2 id="changes-h" className="font-semibold">
          변경 사항
        </h2>
        <span className="flex items-center gap-1.5 text-xs text-muted-foreground">
          {task.project}
          {task.branch && (
            <>
              <GitBranch className="size-3.5" aria-hidden /> {task.branch} → {task.base_branch}
            </>
          )}
        </span>
      </div>

      {!task.branch && <p className="text-muted-foreground">파일 변경이 없습니다.</p>}
      {task.diff_stat && <pre className="font-mono text-xs whitespace-pre-wrap text-muted-foreground">{task.diff_stat}</pre>}
      {task.diff && <Diff text={task.diff} />}
      {task.result && !task.pr_url && <Callout tone={task.status === 'review' ? 'error' : 'ok'}>{task.result}</Callout>}

      {task.status === 'review' && (
        <div className="flex flex-wrap items-center gap-2">
          <Button onClick={() => apply('merge')} disabled={busy}>
            <GitMerge /> {task.base_branch}에 반영
          </Button>
          <Confirm title="PR을 만들까요?" description={PR_CONFIRM} action="PR 만들기" onConfirm={() => apply('pr')}>
            <Button variant="outline" disabled={busy}>
              <GitPullRequest /> PR 만들기
            </Button>
          </Confirm>
          <Confirm
            title="이 변경을 버릴까요?"
            description={`${task.branch} 브랜치와 작업 폴더가 삭제됩니다. 되돌릴 수 없습니다.`}
            action="버리기"
            danger
            onConfirm={() => apply('discard')}
          >
            <Button variant="ghost" className="text-alarm hover:text-alarm" disabled={busy}>
              <Trash2 /> 버리기
            </Button>
          </Confirm>
          <p className="basis-full text-xs text-muted-foreground">
            반영은 러너 PC의 저장소가 {task.base_branch} 브랜치이고 커밋 안 된 변경이 없을 때만 됩니다.
          </p>
        </div>
      )}
      {task.status === 'applying' && (
        <p className="flex items-center gap-2 text-lamp">
          <span aria-hidden className="size-2 animate-lamp rounded-full bg-lamp" /> 러너가 처리하는 중…
        </p>
      )}
      {task.pr_url && (
        <Callout tone="ok">
          PR을 만들었습니다:{' '}
          <a href={task.pr_url} target="_blank" rel="noreferrer noopener" className="inline-flex items-center gap-1">
            {task.pr_url} <ExternalLink className="size-3.5" />
          </a>
        </Callout>
      )}
    </section>
  )
}

const DIFF_LINE = (line: string) =>
  line.startsWith('+') && !line.startsWith('+++')
    ? 'bg-[#15301f] text-[#8fe0b0]'
    : line.startsWith('-') && !line.startsWith('---')
      ? 'bg-[#3a1a1a] text-[#f3a5a5]'
      : line.startsWith('@@')
        ? 'text-[#8ab4f8]'
        : line.startsWith('diff ')
          ? 'mt-2 font-semibold text-foreground first:mt-0'
          : 'text-muted-foreground'

function Diff({ text }: { text: string }) {
  return (
    <pre className="max-h-[32rem] overflow-auto rounded-lg border bg-ink py-2 font-mono text-[0.8rem] leading-relaxed">
      {text.split('\n').map((line, i) => (
        <span key={i} className={cn('block px-3', DIFF_LINE(line))}>
          {line || ' '}
        </span>
      ))}
    </pre>
  )
}
