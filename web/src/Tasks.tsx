import { useState, type FormEvent } from 'react'
import { api, type Agent, type Runner, type Status, type TaskDetail, type TaskRow } from './api'
import { errorText, navigate, usePoll } from './hooks'
import { Link } from './Link'

const STATUS: Record<Status, string> = { queued: '대기', running: '실행 중', done: '완료', failed: '실패' }

export function Badge({ status }: { status: Status }) {
  return <span className={`badge ${status}`}>{STATUS[status]}</span>
}

const firstLine = (s: string) => s.split('\n')[0].slice(0, 80)
const time = (epoch: number) => new Date(epoch * 1000).toLocaleString()
const secs = (a: number, b: number | null) => (b ? `${Math.round(b - a)}초` : '')

export function Tasks({ base, taskId }: { base: string; taskId?: string }) {
  const [tasks, reloadTasks] = usePoll<TaskRow[]>(`${base}/tasks`, 2000)
  const [runners] = usePoll<Runner[]>(`${base}/runners`, 5000)
  const [agents] = usePoll<Agent[]>(`${base}/agents`, 0)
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
        <Composer
          base={base}
          onCreated={(id) => {
            reloadTasks()
            navigate(`/tasks/${id}`)
          }}
        />
        <section>
          <h3>팀 <Link to="/team" className="small">편집</Link></h3>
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
                  <span className="grow">{firstLine(t.body)}</span>
                  <Badge status={t.status} />
                </Link>
              </li>
            ))}
          </ul>
        </section>
      </aside>
      <section className="detail">
        {taskId ? (
          <Detail key={taskId} path={`${base}/tasks/${taskId}`} />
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

function Composer({ base, onCreated }: { base: string; onCreated: (id: string) => void }) {
  const [body, setBody] = useState('')
  const [error, setError] = useState('')
  async function submit(e: FormEvent) {
    e.preventDefault()
    setError('')
    try {
      const { id } = await api<{ id: string }>('POST', `${base}/tasks`, { body })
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
      {error && <p className="error" role="alert">{error}</p>}
      <button disabled={!body.trim()}>맡기기 (⌘↵)</button>
    </form>
  )
}

function Detail({ path }: { path: string }) {
  const [finished, setFinished] = useState(false)
  const [task] = usePoll<TaskDetail>(path, finished ? 0 : 1500)
  if (!task) return null
  if (!finished && (task.status === 'done' || task.status === 'failed')) setFinished(true) // stop polling

  return (
    <article>
      <div className="title">
        <h2>{firstLine(task.body)}</h2>
        <Badge status={task.status} />
      </div>
      <p className="muted small">
        {time(task.created_at)}
        {task.runner && ` · 러너 ${task.runner}`}
        {task.started_at && task.finished_at && ` · ${secs(task.started_at, task.finished_at)}`}
      </p>
      {task.body.includes('\n') && <pre className="body">{task.body}</pre>}
      {task.status === 'queued' && <p className="note">연결된 러너를 기다리는 중입니다.</p>}
      {task.notice && <p className="note">{task.notice}</p>}
      {task.error && <p className="error" role="alert">{task.error}</p>}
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
              <span className="muted small">
                {s.agent_snapshot?.cli}
                {s.agent_snapshot?.model ? ` · ${s.agent_snapshot.model}` : ''}
                {s.finished_at && ` · ${secs(s.started_at, s.finished_at)}`}
              </span>
              <span className="spacer" />
              <Badge status={s.status} />
            </div>
            <p className="instruction">{s.instruction}</p>
            {s.output ? <pre>{s.output}</pre> : s.status === 'running' && <p className="muted">작업 중…</p>}
            {s.agent_snapshot && (
              <details>
                <summary className="small">실행 당시 설정</summary>
                <p className="small muted">
                  CLI {s.agent_snapshot.cli} · 모델 {s.agent_snapshot.model ?? '기본값'}
                  {s.agent_snapshot.skills.length > 0 && ` · 스킬 ${s.agent_snapshot.skills.join(', ')}`}
                </p>
                <pre>{s.agent_snapshot.persona}</pre>
              </details>
            )}
          </li>
        ))}
        {task.status === 'running' && task.steps.length === 0 && <li className="muted">팀장이 계획을 세우는 중…</li>}
      </ol>
    </article>
  )
}
