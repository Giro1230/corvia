import { useState, type ChangeEvent, type FormEvent } from 'react'
import { api, type Office, type Preset } from './api'
import { errorText, navigate, usePoll } from './hooks'

export type OfficeProps = {
  office?: Office
  offices?: Office[]
  chooseOffice: (id: string) => void
  reloadOffices: () => void
}

/** Pick the office (team) being edited, and create / rename / copy / export / import / delete. */
export function OfficeBar({ base, office, offices, chooseOffice, reloadOffices }: { base: string } & OfficeProps) {
  const [presets] = usePoll<Preset[]>(`${base}/offices/presets`, 0)
  const [mode, setMode] = useState<'new' | 'rename' | null>(null)
  const [name, setName] = useState('')
  const [from, setFrom] = useState('preset:dev')
  const [error, setError] = useState('')

  async function run(fn: () => Promise<void>) {
    setError('')
    try {
      await fn()
    } catch (err) {
      setError(errorText(err))
    }
  }

  const created = (id: string) => {
    reloadOffices()
    chooseOffice(id)
    setMode(null)
    navigate('/team')
  }

  const submit = (e: FormEvent) => {
    e.preventDefault()
    run(async () => {
      if (mode === 'rename' && office) {
        await api('PUT', `${base}/offices/${office.id}`, { name })
        reloadOffices()
        setMode(null)
        return
      }
      const [kind, value] = from.split(':')
      const body = kind === 'preset' ? { name, preset: value } : kind === 'copy' ? { name, copy_of: value } : { name }
      created((await api<{ id: string }>('POST', `${base}/offices`, body)).id)
    })
  }

  const exportOffice = () =>
    run(async () => {
      if (!office) return
      const data = await api('GET', `${base}/offices/${office.id}/export`)
      const url = URL.createObjectURL(new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' }))
      const a = Object.assign(document.createElement('a'), { href: url, download: `${office.name}.crew.json` })
      a.click()
      URL.revokeObjectURL(url)
    })

  const importOffice = (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0]
    e.target.value = ''
    if (!file) return
    run(async () => {
      const data = JSON.parse(await file.text())
      created((await api<{ id: string }>('POST', `${base}/offices/import`, data)).id)
    })
  }

  const remove = () =>
    run(async () => {
      if (!office || !confirm(`${office.name}과(와) 팀원을 삭제할까요? 지난 작업 기록은 남습니다.`)) return
      await api('DELETE', `${base}/offices/${office.id}`)
      reloadOffices()
      chooseOffice('')
      navigate('/team')
    })

  return (
    <section className="office-bar">
      <label>
        <span className="sr-only">오피스</span>
        <select value={office?.id ?? ''} onChange={(e) => (chooseOffice(e.target.value), navigate('/team'))}>
          {offices?.map((o) => (
            <option key={o.id} value={o.id}>
              {o.name} ({o.agents}명)
            </option>
          ))}
        </select>
      </label>
      <div className="actions small-actions">
        <button className="ghost small" onClick={() => (setMode('new'), setName(''))}>+ 새 오피스</button>
        <button className="ghost small" onClick={() => (setMode('rename'), setName(office?.name ?? ''))}>이름</button>
        <button className="ghost small" onClick={exportOffice}>내보내기</button>
        <label className="button ghost small file">
          가져오기
          <input type="file" accept=".json,application/json" onChange={importOffice} />
        </label>
        {(offices?.length ?? 0) > 1 && <button className="ghost small danger" onClick={remove}>삭제</button>}
      </div>
      {mode && (
        <form className="note office-form" onSubmit={submit}>
          <label>
            {mode === 'new' ? '새 오피스 이름' : '오피스 이름'}
            <input required maxLength={40} value={name} onChange={(e) => setName(e.target.value)} autoFocus />
          </label>
          {mode === 'new' && (
            <label>
              팀 구성
              <select value={from} onChange={(e) => setFrom(e.target.value)}>
                {presets?.map((p) => (
                  <option key={p.key} value={`preset:${p.key}`}>
                    {p.name} — {p.description} ({p.agents.join(', ')})
                  </option>
                ))}
                {office && <option value={`copy:${office.id}`}>{office.name} 복제</option>}
                <option value="empty:">빈 오피스 (orchestrator만)</option>
              </select>
            </label>
          )}
          <div className="actions">
            <button>{mode === 'new' ? '만들기' : '저장'}</button>
            <button type="button" className="ghost" onClick={() => setMode(null)}>취소</button>
          </div>
        </form>
      )}
      {error && <p className="error small" role="alert">{error}</p>}
    </section>
  )
}
