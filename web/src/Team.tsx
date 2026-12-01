import { useState, type FormEvent } from 'react'
import { api, type Agent, type Library, type Runner } from './api'
import { errorText, navigate, usePoll } from './hooks'
import { Link } from './Link'
import { OfficeBar, type OfficeProps } from './OfficeBar'

const CLIS = ['claude', 'codex', 'agy']

export function Team({ base, selected, ...officeProps }: { base: string; selected?: string } & OfficeProps) {
  const q = officeProps.office ? `?office=${officeProps.office.id}` : null
  // agents of the selected office; `null` until offices load
  const agentUrl = (name?: string) => q && `${base}/agents${name ? `/${encodeURIComponent(name)}` : ''}${q}`
  const [agents, reload] = usePoll<Agent[]>(agentUrl(), 0)
  const onSaved = () => {
    reload()
    officeProps.reloadOffices()
  }

  return (
    <div className="layout">
      <aside>
        <OfficeBar base={base} {...officeProps} />
        <section>
          <h3>팀원</h3>
          <ul className="tasks">
            {agents?.map((a) => (
              <li key={a.name}>
                <Link to={`/team/${a.name}`} className={`row ${a.name === selected ? 'active' : ''}`}>
                  <span className="grow">
                    {a.name}
                    <span className="muted small">
                      {' '}
                      {a.cli}
                      {a.model ? ` · ${a.model}` : ''}
                      {a.review ? ' · 검토' : ''}
                    </span>
                  </span>
                  <span className="muted small">v{a.version}</span>
                </Link>
              </li>
            ))}
          </ul>
        </section>
        <Link to="/team/new" className="button ghost">+ 새 에이전트</Link>
      </aside>
      <section className="detail">
        {!q ? null : selected === 'new' ? (
          <Editor key={`new${q}`} base={base} agentUrl={agentUrl} onSaved={onSaved} />
        ) : selected ? (
          <Existing key={selected + q} base={base} agentUrl={agentUrl} name={selected} onSaved={onSaved} />
        ) : (
          <div className="empty">
            <h2>팀원을 골라 역할을 바꿔 보세요</h2>
            <p className="muted">CLI · 모델 · 페르소나 · 스킬을 바꾸면 다음 작업부터 적용됩니다. 지난 작업 기록은 그대로 남습니다.</p>
          </div>
        )}
      </section>
    </div>
  )
}

type AgentUrl = (name?: string) => string | null

function Existing({ base, agentUrl, name, onSaved }: { base: string; agentUrl: AgentUrl; name: string; onSaved: () => void }) {
  const [agent] = usePoll<Agent>(agentUrl(name), 0)
  return agent ? <Editor base={base} agentUrl={agentUrl} initial={agent} onSaved={onSaved} /> : null
}

function Editor({
  base,
  agentUrl,
  initial,
  onSaved,
}: {
  base: string
  agentUrl: AgentUrl
  initial?: Agent
  onSaved: () => void
}) {
  const isNew = !initial
  const [a, setA] = useState<Agent>(
    initial ?? {
      name: '',
      cli: 'claude',
      model: null,
      description: '',
      skills: [],
      persona: '',
      version: 0,
      timeout_secs: null,
      review: false,
    },
  )
  const [error, setError] = useState('')
  const [saved, setSaved] = useState(false)
  const [runners] = usePoll<Runner[]>(`${base}/runners`, 0)
  const [library] = usePoll<Library>(`${base}/skills`, 0)
  // workspace skills first: they go to every runner
  const skills = library && [
    ...library.workspace.map((s) => ({ name: s.name, description: s.description, tag: '워크스페이스' })),
    ...library.installed
      .filter((i) => !library.workspace.some((w) => w.name === i.name))
      .map((s) => ({ name: s.name, description: s.description, tag: `${s.cli} · ${s.runners.join(', ')}` })),
  ]
  const set = (patch: Partial<Agent>) => {
    setA({ ...a, ...patch })
    setSaved(false)
  }

  const runnerClis = new Set(runners?.flatMap((r) => r.info.clis?.map((c) => c.name) ?? []))
  const cliMissing = runners && !runnerClis.has(a.cli)
  const known = new Set(skills?.map((s) => s.name))
  const missingSkills = a.skills.filter((s) => skills && !known.has(s))

  async function save(e: FormEvent) {
    e.preventDefault()
    setError('')
    try {
      const path = (isNew ? agentUrl() : agentUrl(a.name))!
      const res = await api<Agent>(isNew ? 'POST' : 'PUT', path, a)
      setA(res)
      setSaved(true)
      onSaved()
      if (isNew) navigate(`/team/${res.name}`)
    } catch (err) {
      setError(errorText(err))
    }
  }

  async function remove() {
    if (!confirm(`${a.name}을(를) 삭제할까요? 지난 작업 기록은 남습니다.`)) return
    try {
      await api('DELETE', agentUrl(a.name)!)
      onSaved()
      navigate('/team')
    } catch (err) {
      setError(errorText(err))
    }
  }

  const toggleSkill = (name: string) =>
    set({ skills: a.skills.includes(name) ? a.skills.filter((s) => s !== name) : [...a.skills, name] })

  return (
    <form className="editor" onSubmit={save}>
      <div className="title">
        <h2>{isNew ? '새 에이전트' : a.name}</h2>
        {!isNew && <span className="muted small">v{a.version}</span>}
      </div>

      {isNew && (
        <label>
          이름 <span className="muted small">영문 소문자 · 숫자 · - · _ (나중에 못 바꿈)</span>
          <input required value={a.name} onChange={(e) => set({ name: e.target.value })} pattern="[a-z0-9_\-]{1,32}" />
        </label>
      )}
      <label>
        설명 <span className="muted small">팀장이 일을 나눌 때 보는 한 줄</span>
        <input value={a.description} maxLength={200} onChange={(e) => set({ description: e.target.value })} />
      </label>

      <div className="row-fields">
        <label>
          CLI
          <select value={a.cli} onChange={(e) => set({ cli: e.target.value })}>
            {CLIS.map((c) => (
              <option key={c} value={c}>{c}{runners && !runnerClis.has(c) ? ' (러너에 없음)' : ''}</option>
            ))}
          </select>
        </label>
        <label>
          모델 <span className="muted small">비우면 CLI 기본값</span>
          <input value={a.model ?? ''} placeholder="예: opus, gpt-6" onChange={(e) => set({ model: e.target.value || null })} />
        </label>
        <label>
          타임아웃(초)
          <input
            type="number"
            min={10}
            max={3600}
            value={a.timeout_secs ?? ''}
            placeholder="300"
            onChange={(e) => set({ timeout_secs: e.target.value ? Number(e.target.value) : null })}
          />
        </label>
      </div>
      {cliMissing && (
        <p className="note small">연결했던 어떤 러너에도 {a.cli}가 없습니다. 이 에이전트는 작업에서 빠집니다.</p>
      )}

      <label className="check">
        <input type="checkbox" checked={a.review} onChange={(e) => set({ review: e.target.checked })} />
        검토 역할
        <span className="muted small">
          결과가 LGTM이 아니면 바로 앞 단계 팀원에게 고치게 하고 다시 검토 (최대 2회)
        </span>
      </label>

      <fieldset>
        <legend>
          스킬 <span className="muted small">스킬 문서를 프롬프트에 붙입니다 · <Link to="/skills">스킬 관리</Link></span>
        </legend>
        {skills?.length === 0 && <p className="muted small">스킬이 없습니다. 스킬 화면에서 만들거나 가져오세요.</p>}
        <div className="skills">
          {skills?.map((s) => (
            <label key={s.name} className="check" title={s.description}>
              <input type="checkbox" checked={a.skills.includes(s.name)} onChange={() => toggleSkill(s.name)} />
              {s.name} <span className="muted small">{s.tag}</span>
            </label>
          ))}
        </div>
        {missingSkills.length > 0 && (
          <p className="note small">
            어디에도 없는 스킬: {missingSkills.join(', ')} — 이대로 실행하면 실패합니다.{' '}
            <button type="button" className="ghost small" onClick={() => set({ skills: a.skills.filter((s) => known.has(s)) })}>
              빼기
            </button>
          </p>
        )}
      </fieldset>

      <label>
        페르소나 <span className="muted small">이 에이전트의 역할과 말투</span>
        <textarea required rows={10} value={a.persona} onChange={(e) => set({ persona: e.target.value })} />
      </label>

      {error && <p className="error" role="alert">{error}</p>}
      <div className="actions">
        <button>{isNew ? '만들기' : '저장'}</button>
        {saved && <span className="muted small" role="status">저장됨 · 다음 작업부터 적용</span>}
        <span className="spacer" />
        {!isNew && a.name !== 'orchestrator' && (
          <button type="button" className="ghost danger" onClick={remove}>삭제</button>
        )}
      </div>
    </form>
  )
}
