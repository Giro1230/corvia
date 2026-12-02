import { useState, type FormEvent } from 'react'
import { api, type Library, type WorkspaceSkill } from './api'
import { errorText, navigate, usePoll } from './hooks'
import { Link } from './Link'
import { ago } from '@/lib/utils'

const GITHUB_SEARCH = 'https://github.com/search?q=path%3A**%2FSKILL.md&type=code'

type Draft = { name: string; description: string; body: string; source?: string | null }

/** Workspace skills (editable, sent to every runner) and skills installed on runners. */
export function Skills({ base, selected }: { base: string; selected?: string }) {
  const [library, reload] = usePoll<Library>(`${base}/skills`, 0)

  return (
    <div className="layout">
      <aside>
        <section>
          <h3>워크스페이스 스킬</h3>
          <ul className="tasks">
            {library?.workspace.map((s) => (
              <li key={s.name}>
                <Link to={`/skills/${s.name}`} className={`row ${s.name === selected ? 'active' : ''}`}>
                  <span className="grow">
                    {s.name}
                    {s.source && <span className="muted small"> · GitHub</span>}
                  </span>
                  <span className="muted small">{ago(s.updated_at)}</span>
                </Link>
              </li>
            ))}
          </ul>
        </section>
        <div className="actions">
          <Link to="/skills/new" className="button ghost">+ 새 스킬</Link>
          <Link to="/skills/import" className="button ghost">GitHub에서 가져오기</Link>
        </div>
      </aside>
      <section className="detail">
        {selected === 'new' ? (
          <Editor key="new" base={base} onSaved={reload} />
        ) : selected === 'import' ? (
          <Import base={base} onSaved={reload} />
        ) : selected ? (
          <Existing key={selected} base={base} name={selected} onSaved={reload} />
        ) : (
          <Overview library={library} />
        )}
      </section>
    </div>
  )
}

function Overview({ library }: { library?: Library }) {
  return (
    <article>
      <h2>스킬</h2>
      <p className="muted">
        스킬은 에이전트 프롬프트에 붙는 지침 문서입니다. 팀 화면에서 팀원에게 배정합니다.
        <br />
        <strong>워크스페이스 스킬</strong>은 작업과 함께 러너로 보내져 어느 러너에서든 쓸 수 있고,{' '}
        <strong>러너에 설치된 스킬</strong>은 그 러너에서만 쓸 수 있습니다.
      </p>
      <h3>러너에 설치된 스킬 {library && <span className="muted">{library.installed.length}</span>}</h3>
      {library?.installed.length === 0 && <p className="note small">러너가 보고한 스킬이 없습니다.</p>}
      <table className="installed">
        <tbody>
          {library?.installed.map((s) => (
            <tr key={s.name}>
              <td><strong>{s.name}</strong></td>
              <td className="muted small">{s.cli}</td>
              <td className="muted small">{s.description}</td>
              <td className="muted small">{s.runners.join(', ')}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </article>
  )
}

function Existing({ base, name, onSaved }: { base: string; name: string; onSaved: () => void }) {
  const [skill] = usePoll<WorkspaceSkill>(`${base}/skills/${encodeURIComponent(name)}`, 0)
  return skill ? <Editor base={base} initial={skill} onSaved={onSaved} /> : null
}

function Editor({ base, initial, onSaved }: { base: string; initial?: Draft; onSaved: () => void }) {
  const isNew = !initial || !('updated_at' in initial) // import previews aren't saved yet
  const [d, setD] = useState<Draft>(initial ?? { name: '', description: '', body: '' })
  const [error, setError] = useState('')
  const [saved, setSaved] = useState(false)
  const set = (patch: Partial<Draft>) => {
    setD({ ...d, ...patch })
    setSaved(false)
  }

  async function save(e: FormEvent) {
    e.preventDefault()
    setError('')
    try {
      if (isNew) {
        await api('POST', `${base}/skills`, d)
        onSaved()
        navigate(`/skills/${d.name}`)
      } else {
        await api('PUT', `${base}/skills/${encodeURIComponent(d.name)}`, d)
        setSaved(true)
        onSaved()
      }
    } catch (err) {
      setError(errorText(err))
    }
  }

  async function remove() {
    if (!confirm(`${d.name} 스킬을 삭제할까요? 이 스킬을 쓰는 팀원은 실행할 때 찾지 못합니다.`)) return
    try {
      await api('DELETE', `${base}/skills/${encodeURIComponent(d.name)}`)
      onSaved()
      navigate('/skills')
    } catch (err) {
      setError(errorText(err))
    }
  }

  return (
    <form className="editor" onSubmit={save}>
      <h2>{isNew ? '새 스킬' : d.name}</h2>
      {d.source && (
        <p className="note small">
          GitHub에서 가져옴: <a href={d.source} target="_blank" rel="noreferrer noopener">{d.source}</a>
          <br />이 내용은 에이전트 프롬프트에 그대로 들어갑니다. 지시가 수상하지 않은지 확인하고 저장하세요.
        </p>
      )}
      {isNew && (
        <label>
          이름 <span className="muted small">영문 소문자 · 숫자 · - · _ (나중에 못 바꿈)</span>
          <input required value={d.name} pattern="[a-z0-9_\-]{1,64}" onChange={(e) => set({ name: e.target.value })} />
        </label>
      )}
      <label>
        설명
        <input value={d.description} maxLength={300} onChange={(e) => set({ description: e.target.value })} />
      </label>
      <label>
        내용 <span className="muted small">마크다운. 에이전트가 따를 규칙과 순서</span>
        <textarea required rows={16} value={d.body} onChange={(e) => set({ body: e.target.value })} />
      </label>
      {error && <p className="error" role="alert">{error}</p>}
      <div className="actions">
        <button>{isNew ? '만들기' : '저장'}</button>
        {saved && <span className="muted small" role="status">저장됨 · 다음 작업부터 적용</span>}
        <span className="spacer" />
        {!isNew && <button type="button" className="ghost danger" onClick={remove}>삭제</button>}
      </div>
    </form>
  )
}

function Import({ base, onSaved }: { base: string; onSaved: () => void }) {
  const [url, setUrl] = useState('')
  const [preview, setPreview] = useState<Draft>()
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  async function fetchPreview(e: FormEvent) {
    e.preventDefault()
    setError('')
    setBusy(true)
    try {
      setPreview(await api<Draft>('POST', `${base}/skills/import`, { url }))
    } catch (err) {
      setError(errorText(err))
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="editor">
      <h2>GitHub에서 가져오기</h2>
      <form className="row-import" onSubmit={fetchPreview}>
        <label className="grow">
          SKILL.md 또는 스킬 폴더 주소
          <input
            required
            value={url}
            placeholder="https://github.com/owner/repo/tree/main/skills/my-skill"
            onChange={(e) => setUrl(e.target.value)}
          />
        </label>
        <button disabled={busy}>{busy ? '가져오는 중…' : '미리보기'}</button>
      </form>
      <p className="muted small">
        문서(SKILL.md)만 가져오고 스크립트는 가져오지 않습니다.{' '}
        <a href={GITHUB_SEARCH} target="_blank" rel="noreferrer noopener">GitHub에서 스킬 찾아보기</a>
      </p>
      {error && <p className="error" role="alert">{error}</p>}
      {preview && <Editor key={preview.source ?? ''} base={base} initial={preview} onSaved={onSaved} />}
    </div>
  )
}
