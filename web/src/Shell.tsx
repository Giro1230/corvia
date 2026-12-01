import { useState } from 'react'
import { type Me, type Office, type TaskRow } from './api'
import { Board } from './Board'
import { usePath, usePoll } from './hooks'
import { Inbox } from './Inbox'
import { need } from './needs'
import { Office as OfficeView } from './Office'
import { Link } from './Link'
import { Settings } from './Settings'
import { Skills } from './Skills'
import { Tasks } from './Tasks'
import { Team } from './Team'

export function Shell({ me, onLogout }: { me: Me; onLogout: () => void }) {
  const ws = me.workspaces[0]
  const base = `/w/${ws.id}`
  const [section = '', id] = usePath().split('/').filter(Boolean).map(decodeURIComponent)
  // One poll of the task list feeds the nav badge, tasks, board and inbox, so an action
  // in one place shows everywhere at once.
  const [tasks, reloadTasks] = usePoll<TaskRow[]>(`${base}/tasks`, 2000)
  const waiting = tasks?.filter((t) => need(t)).length ?? 0
  // the office being edited / given new work, remembered per workspace
  const [offices, reloadOffices] = usePoll<Office[]>(`${base}/offices`, 0)
  const officeKey = `crew.office.${ws.id}`
  const [officeId, setOfficeId] = useState(() => localStorage.getItem(officeKey) ?? '')
  const office = offices?.find((o) => o.id === officeId) ?? offices?.[0]
  const chooseOffice = (id: string) => {
    localStorage.setItem(officeKey, id)
    setOfficeId(id)
  }
  const officeProps = { office, offices, chooseOffice, reloadOffices }
  const tab = (to: string, label: string, active: boolean) => (
    <Link to={to} aria-current={active ? 'page' : undefined}>{label}</Link>
  )

  return (
    <main className="home">
      <header>
        <strong>Crew</strong>
        <span className="muted">{ws.name}</span>
        <nav>
          {tab('/', '작업', section === '' || section === 'tasks')}
          {tab('/office', '오피스', section === 'office')}
          {tab('/board', '보드', section === 'board')}
          <Link to="/inbox" aria-current={section === 'inbox' ? 'page' : undefined}>
            수신함
            {waiting > 0 && <span className="count" aria-label={`처리할 일 ${waiting}개`}>{waiting}</span>}
          </Link>
          {tab('/team', '팀', section === 'team')}
          {tab('/skills', '스킬', section === 'skills')}
          {tab('/settings', '설정', section === 'settings')}
        </nav>
        <span className="spacer" />
        <span className="muted">{me.name}</span>
        <button className="ghost" onClick={onLogout}>로그아웃</button>
      </header>
      {section === 'office' ? (
        <OfficeView base={base} {...officeProps} />
      ) : section === 'board' ? (
        <Board tasks={tasks} />
      ) : section === 'inbox' ? (
        <Inbox base={base} tasks={tasks} reload={reloadTasks} />
      ) : section === 'skills' ? (
        <Skills base={base} selected={id} />
      ) : section === 'team' ? (
        <Team base={base} selected={id} {...officeProps} />
      ) : section === 'settings' ? (
        <Settings base={base} />
      ) : (
        <Tasks base={base} taskId={section === 'tasks' ? id : undefined} tasks={tasks} reloadTasks={reloadTasks} {...officeProps} />
      )}
    </main>
  )
}
