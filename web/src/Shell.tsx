import { type Me } from './api'
import { usePath } from './hooks'
import { Link } from './Link'
import { Settings } from './Settings'
import { Tasks } from './Tasks'
import { Team } from './Team'

export function Shell({ me, onLogout }: { me: Me; onLogout: () => void }) {
  const ws = me.workspaces[0]
  const base = `/w/${ws.id}`
  const [section = '', id] = usePath().split('/').filter(Boolean).map(decodeURIComponent)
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
          {tab('/team', '팀', section === 'team')}
          {tab('/settings', '설정', section === 'settings')}
        </nav>
        <span className="spacer" />
        <span className="muted">{me.name}</span>
        <button className="ghost" onClick={onLogout}>로그아웃</button>
      </header>
      {section === 'team' ? (
        <Team base={base} selected={id} />
      ) : section === 'settings' ? (
        <Settings base={base} />
      ) : (
        <Tasks base={base} taskId={section === 'tasks' ? id : undefined} />
      )}
    </main>
  )
}
