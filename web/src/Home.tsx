import { useCallback, useEffect, useState, type FormEvent } from 'react'
import { api, type Agent, type Me, type Runner, type Status, type TaskDetail, type TaskRow } from './api'

// ponytail: polling; switch to SSE when CLIs stream partial output.
function usePoll<T>(path: string | null, ms: number): [T | undefined, () => void] {
  const [data, setData] = useState<T>()
  const load = useCallback(() => {
    if (path) api<T>('GET', path).then(setData).catch(() => {})
  }, [path])
  useEffect(() => {
    load()
    if (!ms) return
    const t = setInterval(load, ms)
    return () => clearInterval(t)
  }, [load, ms])
  return [data, load]
}

const STATUS: Record<Status, string> = { queued: '대기', running: '실행 중', done: '완료', failed: '실패' }

function Badge({ status }: { status: Status | 'running' }) {
  return <span className={`badge ${status}`}>{STATUS[status]}</span>
}

const firstLine = (s: string) => s.split('\n')[0].slice(0, 80)
const time = (epoch: number) => new Date(epoch * 1000).toLocaleString()
const secs = (a: number, b: number | null) => (b ? `${Math.round(b - a)}초` : '')

export function Home({ me, onLogout }: { me: Me; onLogout: () => void }) {
  const ws = me.workspaces[0]
  const base = `/w/${ws.id}`
  const [selected, setSelected] = useState<string | null>(null)
  const [tasks, reloadTasks] = usePoll<TaskRow[]>(`${base}/tasks`, 2000)

  return (
    <main className="home">
      <header>
        <strong>Crew</strong>
        <span className="muted">{ws.name}</span>
        <span className="spacer" />
        <span className="muted">{me.name}</span>
        <button className="ghost" onClick={onLogout}>로그아웃</button>
      </header>
      <div className="layout">
        <aside>
          <Runners base={base} />
          <Team base={base} />
          <Composer
            base={base}
            onCreated={(id) => {
              reloadTasks()
              setSelected(id)
            }}
          />
          <section>
            <h3>작업</h3>
            {tasks?.length === 0 && <p className="muted">아직 작업이 없습니다.</p>}
            <ul className="tasks">
              {tasks?.map((t) => (
                <li key={t.id}>
                  <button className={`row ${t.id === selected ? 'active' : ''}`} onClick={() => setSelected(t.id)}>
                    <span className="grow">{firstLine(t.body)}</span>
                    <Badge status={t.status} />
                  </button>
                </li>
              ))}
            </ul>
          </section>
        </aside>
        <section className="detail">
          {selected ? <Detail key={selected} path={`${base}/tasks/${selected}`} /> : (
            <div className="empty">
              <h2>팀에게 일을 맡겨 보세요</h2>
              <p className="muted">왼쪽에서 작업을 입력하면 연결된 러너가 실행합니다.</p>
            </div>
          )}
        </section>
      </div>
    </main>
  )
}

function Runners({ base }: { base: string }) {
  const [runners, reload] = usePoll<Runner[]>(`${base}/runners`, 3000)
  const [code, setCode] = useState<string>()

  async function pair() {
    setCode((await api<{ code: string }>('POST', `${base}/runners/pairing`)).code)
  }
  async function remove(r: Runner) {
    if (!confirm(`러너 ${r.name}을(를) 제거할까요? 이 PC는 다시 로그인해야 합니다.`)) return
    await api('DELETE', `${base}/runners/${r.id}`)
    reload()
  }

  return (
    <section>
      <h3>러너</h3>
      {runners?.length === 0 && <p className="muted">연결된 러너가 없습니다.</p>}
      <ul className="plain">
        {runners?.map((r) => (
          <li key={r.id} className="runner">
            <span className={`dot ${r.online ? 'on' : ''}`} aria-label={r.online ? '연결됨' : '끊김'} />
            <span className="grow">
              {r.name}
              <span className="muted small"> {r.info.clis?.map((c) => c.name).join(' · ')}</span>
            </span>
            <button className="ghost small" onClick={() => remove(r)}>제거</button>
          </li>
        ))}
      </ul>
      {code ? (
        <div className="pairing">
          <p className="small">이 PC 터미널에서 실행하세요 (코드는 10분간 1회 유효):</p>
          <pre>{`crew runner login ${location.origin} ${code}\ncrew runner`}</pre>
          <button className="ghost small" onClick={() => setCode(undefined)}>닫기</button>
        </div>
      ) : (
        <button className="ghost" onClick={pair}>+ 러너 연결</button>
      )}
    </section>
  )
}

function Team({ base }: { base: string }) {
  const [agents] = usePoll<Agent[]>(`${base}/agents`, 0)
  return (
    <section>
      <h3>팀</h3>
      <ul className="plain chips">
        {agents?.map((a) => (
          <li key={a.name} title={a.description}>
            {a.name} <span className="muted small">{a.cli}{a.model ? ` · ${a.model}` : ''}</span>
          </li>
        ))}
      </ul>
    </section>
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
      setError(err instanceof Error ? err.message : String(err))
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
          </li>
        ))}
        {task.status === 'running' && task.steps.length === 0 && <li className="muted">팀장이 계획을 세우는 중…</li>}
      </ol>
    </article>
  )
}
