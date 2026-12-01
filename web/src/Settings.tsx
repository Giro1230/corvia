import { useState } from 'react'
import { api, type Runner } from './api'
import { usePoll } from './hooks'

const ago = (epoch: number | null) => {
  if (!epoch) return '없음'
  const s = Math.round(Date.now() / 1000 - epoch)
  return s < 60 ? '방금' : s < 3600 ? `${Math.round(s / 60)}분 전` : new Date(epoch * 1000).toLocaleString()
}

export function Settings({ base }: { base: string }) {
  const [runners, reload] = usePoll<Runner[]>(`${base}/runners`, 3000)
  const [code, setCode] = useState<string>()

  async function pair() {
    setCode((await api<{ code: string }>('POST', `${base}/runners/pairing`)).code)
  }
  async function remove(r: Runner) {
    if (!confirm(`러너 ${r.name}을(를) 제거할까요? 그 PC는 다시 로그인해야 합니다.`)) return
    await api('DELETE', `${base}/runners/${r.id}`)
    reload()
  }

  return (
    <div className="page">
      <section>
        <div className="title">
          <h2>러너</h2>
          <span className="spacer" />
          <button onClick={pair}>+ 러너 연결</button>
        </div>
        <p className="muted">러너는 내 PC에서 claude · codex · agy를 실행하는 프로그램입니다. 내 로그인 그대로 쓰고, 코드는 PC 밖으로 나가지 않습니다.</p>

        {code && (
          <div className="note pairing">
            <p>러너를 연결할 PC의 터미널에서 실행하세요. 코드는 10분 동안 한 번만 쓸 수 있습니다.</p>
            <p className="small muted">crew가 없다면 Crew 소스 폴더에서 먼저 설치: <code>cargo install --path crates/crew</code></p>
            <pre>{`crew runner login ${location.origin} ${code}\ncrew runner`}</pre>
            <button className="ghost small" onClick={() => setCode(undefined)}>닫기</button>
          </div>
        )}

        {runners?.length === 0 && !code && <p className="note">아직 연결된 러너가 없습니다.</p>}
        <details>
          <summary>에이전트가 코드를 고칠 프로젝트 등록하기</summary>
          <p className="small">러너 PC에서 git 저장소를 등록하고 러너를 다시 켭니다. 등록한 폴더만 수정할 수 있고, 작업마다 별도 브랜치(<code>crew/…</code>)에서 고친 뒤 확인을 받아 반영합니다.</p>
          <pre>{`crew runner project add ~/code/my-app\ncrew runner`}</pre>
        </details>
        <ul className="plain runners">
          {runners?.map((r) => (
            <li key={r.id} className="step">
              <div className="title">
                <span className={`dot ${r.online ? 'on' : ''}`} />
                <strong>{r.name}</strong>
                <span className="muted small">{r.online ? '연결됨' : `끊김 · 마지막 ${ago(r.last_seen)}`}</span>
                <span className="spacer" />
                <button className="ghost small danger" onClick={() => remove(r)}>제거</button>
              </div>
              <table>
                <tbody>
                  {(r.info.clis ?? []).map((c) => (
                    <tr key={c.name}>
                      <td>{c.name}</td>
                      <td className="muted">{c.version}</td>
                    </tr>
                  ))}
                  <tr>
                    <td>스킬</td>
                    <td className="muted">{r.info.skills?.length ?? 0}개</td>
                  </tr>
                  <tr>
                    <td>프로젝트</td>
                    <td className="muted">
                      {r.info.projects?.length
                        ? r.info.projects.map((p) => `${p.name} (${p.path}, ${p.branch})`).join(' · ')
                        : '없음'}
                    </td>
                  </tr>
                  {r.info.version && (
                    <tr>
                      <td>러너 버전</td>
                      <td className="muted">{r.info.version}</td>
                    </tr>
                  )}
                </tbody>
              </table>
            </li>
          ))}
        </ul>
      </section>
    </div>
  )
}
