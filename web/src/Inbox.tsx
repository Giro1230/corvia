import { useState } from 'react'
import { api, type TaskRow } from './api'
import { errorText } from './hooks'
import { ago, firstLine, need, NEED_LABEL, type Need } from './needs'
import { Link } from './Link'
import { PR_CONFIRM } from '@/features/tasks/status'

const HINT: Record<Need, string> = {
  approve: '에이전트가 만든 변경을 확인하고 반영하거나 버리세요.',
  failed: '실행이 실패했습니다. 원인을 보고 다시 실행하세요.',
  review_failed: '검토를 정해진 횟수 안에 통과하지 못했습니다. 마지막 지적을 확인하세요.',
  waiting_runner: '이 작업을 실행할 러너가 꺼져 있습니다.',
}

/** What needs the user: approvals, failures, failed reviews, tasks stuck without a runner. */
export function Inbox({ base, tasks, reload }: { base: string; tasks?: TaskRow[]; reload: () => void }) {
  const [error, setError] = useState('')
  const items = tasks?.flatMap((t) => {
    const n = need(t)
    return n ? [{ t, n }] : []
  })

  async function act(t: TaskRow, path: string, body?: unknown) {
    const action = path === 'apply' ? (body as { action: string }).action : ''
    if (action === 'discard' && !confirm('이 변경을 버릴까요?')) return
    if (action === 'pr' && !confirm(PR_CONFIRM)) return
    setError('')
    try {
      await api('POST', `${base}/tasks/${t.id}/${path}`, body)
      reload()
    } catch (err) {
      setError(errorText(err))
    }
  }

  return (
    <div className="page">
      <div className="title">
        <h2>수신함</h2>
        <span className="muted">{items?.length ?? ''}</span>
      </div>
      {error && <p className="error" role="alert">{error}</p>}
      {items?.length === 0 && <p className="note">처리할 일이 없습니다.</p>}
      <ul className="plain inbox">
        {items?.map(({ t, n }) => (
          <li key={t.id} className={`step need-${n}`}>
            <div className="title">
              <span className={`badge ${n === 'waiting_runner' ? 'running' : n === 'approve' ? 'done' : 'failed'}`}>
                {NEED_LABEL[n]}
              </span>
              <Link to={`/tasks/${t.id}`} className="grow">{firstLine(t.body)}</Link>
              <span className="muted small">
                {t.project && `${t.project} · `}
                {ago(t.updated_at)}
              </span>
            </div>
            <p className="muted small">
              {HINT[n]}
              {n === 'approve' && t.review_failed && ' 검토를 통과하지 못한 변경입니다.'}
            </p>
            <div className="actions">
              {n === 'approve' && (
                <>
                  <button onClick={() => act(t, 'apply', { action: 'merge' })}>반영</button>
                  <button className="ghost" onClick={() => act(t, 'apply', { action: 'pr' })}>PR 만들기</button>
                  <button className="ghost danger" onClick={() => act(t, 'apply', { action: 'discard' })}>버리기</button>
                </>
              )}
              {(n === 'failed' || n === 'review_failed') && (
                <>
                  <button onClick={() => act(t, 'rerun')}>다시 실행</button>
                  <button className="ghost" onClick={() => act(t, 'dismiss')}>확인함</button>
                </>
              )}
              {n === 'waiting_runner' && <Link to="/settings" className="button ghost">러너 연결하기</Link>}
              <Link to={`/tasks/${t.id}`} className="small">자세히</Link>
            </div>
          </li>
        ))}
      </ul>
    </div>
  )
}
