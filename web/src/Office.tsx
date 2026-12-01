import type { Agent } from './api'
import { navigate, usePoll } from './hooks'
import { Link } from './Link'
import type { OfficeProps } from './OfficeBar'

type Working = { agent: string; task_id: string; task: string; activity: string }
type Activity = { agents: Agent[]; working: Working[]; queued: number }

const CLI_COLOR: Record<string, string> = { claude: '#c9a7f5', codex: '#7dd3b0', agy: '#8ab4f8' }
const color = (cli: string) => CLI_COLOR[cli] ?? '#9aa7b2'
const firstLine = (s: string) => s.split('\n')[0]

// Floor plan in a 1000 × 600 box: the orchestrator at the round planning table,
// everyone else at desks below, at most four to a row.
const W = 1000
const TABLE = { x: 500, y: 190 }
function deskSpots(n: number) {
  const rows = Math.ceil(n / 4)
  return Array.from({ length: n }, (_, i) => {
    const row = Math.floor(i / 4)
    const inRow = Math.min(4, n - row * 4)
    const col = i % 4
    const gap = 800 / inRow
    return { x: 100 + gap * (col + 0.5), y: rows === 1 ? 400 : 360 + row * 150 }
  })
}

/** The team at work: a desk lamp is on while its owner works. */
export function Office({ base, office, offices, chooseOffice }: { base: string } & OfficeProps) {
  const [a] = usePoll<Activity>(office ? `${base}/offices/${office.id}/activity` : null, 2000)
  if (!office || !a) return null

  const busy = new Map<string, Working>()
  for (const w of a.working) if (!busy.has(w.agent)) busy.set(w.agent, w)
  const orchestrator = a.agents.find((x) => x.name === 'orchestrator')
  const others = a.agents.filter((x) => x.name !== 'orchestrator')
  const spots = deskSpots(others.length)
  const height = others.length > 4 ? 640 : 560
  const summary =
    a.working.length === 0
      ? `${office.name}: 모두 쉬는 중`
      : `${office.name}: ${[...busy.keys()].join(', ')} 일하는 중`

  const open = (name: string) => {
    const w = busy.get(name)
    navigate(w ? `/tasks/${w.task_id}` : `/team/${name}`)
  }

  return (
    <div className="office">
      <svg viewBox={`0 0 ${W} ${height}`} className="floor" role="img" aria-label={summary}>
        <defs>
          <radialGradient id="lamp">
            <stop offset="0" stopColor="#f2c66d" stopOpacity=".55" />
            <stop offset=".55" stopColor="#f2c66d" stopOpacity=".14" />
            <stop offset="1" stopColor="#f2c66d" stopOpacity="0" />
          </radialGradient>
          <pattern id="boards" width="80" height="24" patternUnits="userSpaceOnUse">
            <path d="M0 23.5H80M40 0V24" stroke="#1a232a" strokeWidth="1" />
          </pattern>
        </defs>

        <rect x="16" y="16" width={W - 32} height={height - 32} rx="28" fill="#141c22" />
        <rect x="16" y="16" width={W - 32} height={height - 32} rx="28" fill="url(#boards)" />
        <rect x="16" y="16" width={W - 32} height={height - 32} rx="28" fill="none" stroke="#2a3742" strokeWidth="2" />
        {/* night windows along the back wall */}
        {[0, 1, 2, 3, 4].map((i) => (
          <rect key={i} x={110 + i * 165} y="16" width="120" height="6" rx="3" fill="#24384a" />
        ))}

        {orchestrator && (
          <Seat
            agent={orchestrator}
            x={TABLE.x}
            y={TABLE.y}
            work={busy.get('orchestrator')}
            table
            onOpen={open}
          />
        )}
        {others.map((agent, i) => (
          <Seat key={agent.name} agent={agent} {...spots[i]} work={busy.get(agent.name)} onOpen={open} />
        ))}
      </svg>

      <aside className="office-side">
        {(offices?.length ?? 0) > 1 && (
          <label>
            <span className="sr-only">오피스</span>
            <select value={office.id} onChange={(e) => chooseOffice(e.target.value)}>
              {offices?.map((o) => (
                <option key={o.id} value={o.id}>{o.name}</option>
              ))}
            </select>
          </label>
        )}
        <h2>{office.name}</h2>
        <p className="muted">
          {a.agents.length}명 중 {busy.size}명 일하는 중{a.queued > 0 && `, 대기 중인 작업 ${a.queued}개`}
        </p>

        {a.working.length === 0 ? (
          <p className="note">
            지금은 모두 쉬고 있습니다. <Link to="/">작업을 맡기면</Link> 맡은 팀원의 불이 켜집니다.
          </p>
        ) : (
          <ul className="plain now">
            {a.working.map((w) => (
              <li key={`${w.task_id}-${w.agent}`}>
                <span className="who">
                  <span className="dot" style={{ background: color(a.agents.find((x) => x.name === w.agent)?.cli ?? '') }} />
                  <strong>{w.agent}</strong>
                </span>
                <Link to={`/tasks/${w.task_id}`}>{firstLine(w.task)}</Link>
                <span className="muted small">{w.activity}</span>
              </li>
            ))}
          </ul>
        )}
      </aside>
    </div>
  )
}

function Seat({
  agent,
  x,
  y,
  work,
  table,
  onOpen,
}: {
  agent: Agent
  x: number
  y: number
  work?: Working
  table?: boolean
  onOpen: (name: string) => void
}) {
  const on = !!work
  const c = color(agent.cli)
  const label = `${agent.name} (${agent.cli}${agent.review ? ', 검토' : ''}) — ${on ? `일하는 중: ${work.activity}` : '쉬는 중'}`
  // person sits below the desk / to the left of the planning table; labels always below
  const px = table ? x - 118 : x
  const py = table ? y : y + 62
  return (
    <g
      className={`seat ${on ? 'on' : ''}`}
      role="button"
      tabIndex={0}
      aria-label={label}
      onClick={() => onOpen(agent.name)}
      onKeyDown={(e) => (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), onOpen(agent.name))}
    >
      <title>{label}</title>
      {on && <ellipse className="glow" cx={x} cy={y} rx={table ? 190 : 150} ry={table ? 150 : 95} fill="url(#lamp)" />}
      {table ? (
        <circle cx={x} cy={y} r="70" fill="#1f2a33" stroke="#33434f" strokeWidth="2" />
      ) : (
        <>
          <rect x={x - 78} y={y - 34} width="156" height="68" rx="10" fill="#1f2a33" stroke="#33434f" strokeWidth="2" />
          {/* monitor: lights in the agent's colour while it works */}
          <rect x={x - 30} y={y - 26} width="60" height="9" rx="3" fill={on ? c : '#2c3a45'} />
          {/* desk lamp */}
          <circle cx={x + 58} cy={y - 18} r="7" fill={on ? '#f2c66d' : '#2c3a45'} />
        </>
      )}
      {table && <circle cx={x} cy={y} r="9" fill={on ? '#f2c66d' : '#2c3a45'} />}

      <circle cx={px} cy={py} r="24" fill={c} opacity={on ? 1 : 0.4} />
      <text x={px} y={py + 6} textAnchor="middle" className="initial">{agent.name[0].toUpperCase()}</text>
      {agent.review && (
        <g transform={`translate(${px + 18} ${py - 18})`}>
          <circle r="10" fill="#141c22" stroke={c} strokeWidth="2" />
          <path d="M-4 0l3 3 5-6" stroke={c} strokeWidth="2" fill="none" strokeLinecap="round" />
        </g>
      )}
      {on && (
        <g className="typing" transform={`translate(${px + 30} ${py - 30})`}>
          <rect x="0" y="-12" width="40" height="22" rx="11" fill="#f2c66d" />
          <circle cx="11" cy="-1" r="3" fill="#141c22" />
          <circle cx="20" cy="-1" r="3" fill="#141c22" />
          <circle cx="29" cy="-1" r="3" fill="#141c22" />
        </g>
      )}
      <text x={px} y={py + 46} textAnchor="middle" className={`name ${on ? '' : 'idle'}`}>
        {agent.name}
      </text>
      <text x={px} y={py + 64} textAnchor="middle" className="cli">
        {agent.cli}
      </text>
    </g>
  )
}
