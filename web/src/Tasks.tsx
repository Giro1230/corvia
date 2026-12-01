import { Component, lazy, Suspense, useEffect, useRef, useState, type FormEvent, type ReactNode } from 'react'
import { api, type Agent, type Project, type Runner, type Status, type TaskDetail, type TaskRow } from './api'
import { errorText, navigate, usePoll } from './hooks'
import { Link } from './Link'
import type { OfficeProps } from './OfficeBar'

// Loaded on first use: markdown + code highlighting is most of the bundle.
const Markdown = lazy(() => import('./Markdown'))

const STATUS: Record<Status, string> = {
  queued: '대기',
  running: '실행 중',
  done: '완료',
  failed: '실패',
  review: '확인 대기',
  applying: '반영 중',
  applied: '반영 완료',
  rejected: '버림',
  canceled: '취소됨',
  pr: 'PR 생성됨',
}
const SETTLED: Status[] = ['done', 'failed', 'review', 'applied', 'rejected', 'canceled', 'pr'] // nothing changes without the user
export const PR_CONFIRM =
  '이 브랜치를 러너 PC 저장소의 origin에 push하고 GitHub PR을 만듭니다. 외부에 공개됩니다. 계속할까요?'
const RERUNNABLE: Status[] = ['done', 'failed', 'applied', 'rejected', 'canceled', 'pr']
const passed = (review: string) => review.trimStart().replace(/^[`*]+/, '').toUpperCase().startsWith('LGTM')
// running steps stream their live text, so poll faster while something runs
const detailInterval = (t?: TaskDetail) => (!t ? 1500 : SETTLED.includes(t.status) ? 0 : t.status === 'running' ? 1000 : 1500)

export function Badge({ status }: { status: Status }) {
  return <span className={`badge ${status}`}>{STATUS[status]}</span>
}

const firstLine = (s: string) => s.split('\n')[0].slice(0, 80)
const time = (epoch: number) => new Date(epoch * 1000).toLocaleString()
const secs = (a: number, b: number | null) => (b ? `${Math.round(b - a)}초` : '')

export function Tasks({
  base,
  taskId,
  tasks,
  reloadTasks,
  office,
  offices,
  chooseOffice,
}: {
  base: string
  taskId?: string
  tasks?: TaskRow[]
  reloadTasks: () => void
} & OfficeProps) {
  const [runners] = usePoll<Runner[]>(`${base}/runners`, 5000)
  const [agents] = usePoll<Agent[]>(office ? `${base}/agents?office=${office.id}` : null, 0)
  const online = runners?.filter((r) => r.online).length ?? 0

  return (
    <div className="layout">
      <aside>
        <section>
          {runners && online === 0 ? (
            <p className="note small">
              연결된 러너가 없어 작업이 대기합니다. <Link to="/settings">러너 연결하기</Link>
            </p>
          ) : (
            <p className="muted small"><span className="dot on" /> 러너 {online}개 연결됨</p>
          )}
        </section>
        {(offices?.length ?? 0) > 1 && (
          <label className="small">
            <span className="sr-only">오피스</span>
            <select value={office?.id ?? ''} onChange={(e) => chooseOffice(e.target.value)}>
              {offices?.map((o) => (
                <option key={o.id} value={o.id}>{o.name}에 맡기기</option>
              ))}
            </select>
          </label>
        )}
        <Composer
          base={base}
          office={office?.id}
          onCreated={(id) => {
            reloadTasks()
            navigate(`/tasks/${id}`)
          }}
        />
        <section>
          <h3>{office?.name ?? '팀'} <Link to="/team" className="small">편집</Link></h3>
          <ul className="plain chips">
            {agents?.map((a) => (
              <li key={a.name} title={a.description}>
                {a.name} <span className="muted small">{a.cli}{a.model ? ` · ${a.model}` : ''}</span>
              </li>
            ))}
          </ul>
        </section>
        <section>
          <h3>작업</h3>
          {tasks?.length === 0 && <p className="muted">아직 작업이 없습니다.</p>}
          <ul className="tasks">
            {tasks?.map((t) => (
              <li key={t.id}>
                <Link to={`/tasks/${t.id}`} className={`row ${t.id === taskId ? 'active' : ''}`}>
                  <span className="grow">
                    {t.project && <span className="muted small">{t.project} · </span>}
                    {firstLine(t.body)}
                  </span>
                  <Badge status={t.status} />
                </Link>
              </li>
            ))}
          </ul>
        </section>
      </aside>
      <section className="detail">
        {taskId ? (
          <Guard key={taskId}>
            <Detail path={`${base}/tasks/${taskId}`} />
          </Guard>
        ) : (
          <div className="empty">
            <h2>팀에게 일을 맡겨 보세요</h2>
            <p className="muted">왼쪽에 작업을 입력하면 팀장이 나눠서 팀원에게 맡깁니다.</p>
          </div>
        )}
      </section>
    </div>
  )
}

function Composer({ base, office, onCreated }: { base: string; office?: string; onCreated: (id: string) => void }) {
  const [body, setBody] = useState('')
  const [error, setError] = useState('')
  const [projects] = usePoll<Project[]>(`${base}/projects`, 10000)
  const [projectKey, setProjectKey] = useState('') // "runner_id/name", '' = no project
  async function submit(e: FormEvent) {
    e.preventDefault()
    setError('')
    const [runner_id, name] = projectKey.split('/')
    const project = projectKey ? { runner_id, name } : undefined
    try {
      const { id } = await api<{ id: string }>('POST', `${base}/tasks`, { body, project, office })
      setBody('')
      onCreated(id)
    } catch (err) {
      setError(errorText(err))
    }
  }
  return (
    <form onSubmit={submit} className="composer">
      <label htmlFor="task" className="sr-only">새 작업</label>
      <textarea
        id="task"
        value={body}
        onChange={(e) => setBody(e.target.value)}
        placeholder="예: 섭씨→화씨 변환 함수를 짜고 리뷰해줘"
        rows={3}
        onKeyDown={(e) => {
          if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) e.currentTarget.form?.requestSubmit()
        }}
      />
      <label className="small">
        <span className="sr-only">프로젝트</span>
        <select value={projectKey} onChange={(e) => setProjectKey(e.target.value)}>
          <option value="">프로젝트 없음 (답변만)</option>
          {projects?.map((p) => (
            <option key={`${p.runner_id}/${p.name}`} value={`${p.runner_id}/${p.name}`}>
              {p.name} · {p.runner}{p.online ? '' : ' (꺼짐)'}
            </option>
          ))}
        </select>
      </label>
      {projectKey && <p className="muted small">에이전트가 별도 브랜치에서 코드를 고치고, 반영 전에 확인을 받습니다.</p>}
      {error && <p className="error" role="alert">{error}</p>}
      <button disabled={!body.trim()}>맡기기 (⌘↵)</button>
    </form>
  )
}

function Detail({ path }: { path: string }) {
  const [run, setRun] = useState<string>() // a past run; undefined = latest
  const [task, reload] = usePoll<TaskDetail>(run ? `${path}?run=${run}` : path, detailInterval)
  const [applyError, setApplyError] = useState('')
  if (!task) return null
  const latest = !run || run === task.runs.at(-1)?.id

  async function act(what: 'rerun' | 'cancel') {
    setApplyError('')
    try {
      await api('POST', `${path}/${what}`)
      setRun(undefined)
      reload()
    } catch (err) {
      setApplyError(errorText(err))
    }
  }

  async function apply(action: 'merge' | 'discard' | 'pr') {
    if (action === 'discard' && !confirm('이 변경을 버릴까요? 브랜치가 삭제됩니다.')) return
    if (action === 'pr' && !confirm(PR_CONFIRM)) return
    setApplyError('')
    try {
      await api('POST', `${path}/apply`, { action })
      reload() // now `applying`: polls until the runner reports back
    } catch (err) {
      setApplyError(errorText(err))
    }
  }

  return (
    <article>
      <div className="title">
        <h2>{firstLine(task.body)}</h2>
        <Badge status={task.status} />
        <span className="spacer" />
        {latest && (task.status === 'queued' || task.status === 'running') && (
          <button className="ghost small danger" onClick={() => act('cancel')}>취소</button>
        )}
        {latest && RERUNNABLE.includes(task.status) && (
          <button className="ghost small" onClick={() => act('rerun')}>다시 실행</button>
        )}
      </div>
      {task.runs.length > 1 && (
        <nav className="runs" aria-label="실행 기록">
          {task.runs.map((r, i) => (
            <button
              key={r.id}
              className={`ghost small ${r.id === (run ?? task.runs.at(-1)?.id) ? 'active' : ''}`}
              aria-pressed={r.id === (run ?? task.runs.at(-1)?.id)}
              onClick={() => setRun(i === task.runs.length - 1 ? undefined : r.id)}
            >
              실행 {i + 1} · {STATUS[r.status]}
            </button>
          ))}
        </nav>
      )}
      <p className="muted small">
        {time(task.created_at)}
        {task.office && ` · ${task.office}`}
        {task.runner && ` · 러너 ${task.runner}`}
        {task.started_at && task.finished_at && ` · ${secs(task.started_at, task.finished_at)}`}
      </p>
      {task.body.includes('\n') && <pre className="body">{task.body}</pre>}
      {task.status === 'queued' && <p className="note">연결된 러너를 기다리는 중입니다.</p>}
      {task.notice && <p className="note">{task.notice}</p>}
      {task.error && <p className="error" role="alert">{task.error}</p>}
      {task.review_failed && task.status !== 'running' && (
        <p className="note">검토를 정해진 횟수 안에 통과하지 못했습니다. 마지막 지적을 확인하고 다시 실행하거나, 이대로 반영할지 정하세요.</p>
      )}
      {applyError && !task.project && <p className="error" role="alert">{applyError}</p>}
      {task.plan && (
        <details>
          <summary>팀장의 계획</summary>
          <pre>{task.plan}</pre>
        </details>
      )}
      <ol className="steps">
        {task.steps.map((s) => (
          <li key={s.idx} className={`step ${s.status}`}>
            <div className="title">
              <strong>{s.agent_name}</strong>
              {s.agent_snapshot?.review && s.output && (
                <span className={`badge ${passed(s.output) ? 'done' : 'failed'}`}>{passed(s.output) ? '통과' : '수정 요청'}</span>
              )}
              <span className="muted small">
                {s.agent_snapshot?.cli}
                {s.agent_snapshot?.model ? ` · ${s.agent_snapshot.model}` : ''}
                {s.finished_at && ` · ${secs(s.started_at, s.finished_at)}`}
              </span>
              <span className="spacer" />
              <Badge status={s.status} />
            </div>
            <p className="instruction">{s.instruction}</p>
            {s.output ? (
              <Suspense fallback={<pre>{s.output}</pre>}>
                <Markdown text={s.output} />
              </Suspense>
            ) : s.live ? (
              <Live text={s.live} />
            ) : (
              s.status === 'running' && <p className="muted">작업 중…</p>
            )}
            {s.agent_snapshot && (
              <details>
                <summary className="small">실행 당시 설정</summary>
                <p className="small muted">
                  CLI {s.agent_snapshot.cli} · 모델 {s.agent_snapshot.model ?? '기본값'}
                  {s.agent_snapshot.skills?.length > 0 && ` · 스킬 ${s.agent_snapshot.skills.join(', ')}`}
                </p>
                <pre>{s.agent_snapshot.persona}</pre>
              </details>
            )}
          </li>
        ))}
        {task.status === 'running' && task.steps.length === 0 && <li className="muted">팀장이 계획을 세우는 중…</li>}
      </ol>
      {task.project && SETTLED.concat('applying').includes(task.status) && task.status !== 'failed' && (
        <section className="changes">
          <div className="title">
            <h3>변경 사항</h3>
            <span className="muted small">
              {task.project}
              {task.branch && ` · ${task.branch} → ${task.base_branch}`}
            </span>
          </div>
          {!task.branch && <p className="muted">파일 변경이 없습니다.</p>}
          {task.diff_stat && <pre>{task.diff_stat}</pre>}
          {task.diff && <Diff text={task.diff} />}
          {task.result && !task.pr_url && <p className={task.status === 'review' ? 'error' : 'note'} role="status">{task.result}</p>}
          {applyError && <p className="error" role="alert">{applyError}</p>}
          {task.status === 'review' && (
            <div className="actions">
              <button onClick={() => apply('merge')}>{task.base_branch}에 반영</button>
              <button className="ghost" onClick={() => apply('pr')}>PR 만들기</button>
              <button className="ghost danger" onClick={() => apply('discard')}>버리기</button>
              <span className="muted small">반영은 러너 PC의 저장소가 {task.base_branch} 브랜치이고 커밋 안 된 변경이 없을 때만 됩니다.</span>
            </div>
          )}
          {task.status === 'applying' && <p className="muted">러너가 처리하는 중…</p>}
          {task.pr_url && (
            <p className="note">
              PR을 만들었습니다:{' '}
              <a href={task.pr_url} target="_blank" rel="noreferrer noopener">{task.pr_url}</a>
            </p>
          )}
        </section>
      )}
    </article>
  )
}

function Diff({ text }: { text: string }) {
  return (
    <pre className="diff">
      {text.split('\n').map((line, i) => {
        const kind = line.startsWith('+') && !line.startsWith('+++') ? 'add'
          : line.startsWith('-') && !line.startsWith('---') ? 'del'
          : line.startsWith('@@') ? 'hunk'
          : line.startsWith('diff ') ? 'file' : ''
        return <span key={i} className={kind}>{line}{'\n'}</span>
      })}
    </pre>
  )
}

/** A running step's live text, kept scrolled to the newest line. Tool lines start with ▸. */
function Live({ text }: { text: string }) {
  const ref = useRef<HTMLPreElement>(null)
  useEffect(() => {
    if (ref.current) ref.current.scrollTop = ref.current.scrollHeight
  }, [text])
  return (
    <pre ref={ref} className="live" aria-label="진행 중인 출력">
      {text.split('\n').map((line, i) => (
        <span key={i} className={line.startsWith('▸') ? 'tool' : undefined}>
          {line}
          {'\n'}
        </span>
      ))}
      <span className="cursor" aria-hidden="true">▍</span>
    </pre>
  )
}

/** A task whose data the page can't render shows an error here instead of blanking the app. */
class Guard extends Component<{ children: ReactNode }, { error?: Error }> {
  state: { error?: Error } = {}
  static getDerivedStateFromError(error: Error) {
    return { error }
  }
  render() {
    return this.state.error ? (
      <p className="error" role="alert">이 작업을 표시하지 못했습니다: {this.state.error.message}</p>
    ) : (
      this.props.children
    )
  }
}
