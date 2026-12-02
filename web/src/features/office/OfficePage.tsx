import { Link, useNavigate } from 'react-router'
import { useWorkspace } from '@/app/workspace'
import { AgentAvatar } from '@/components/AgentAvatar'
import { Callout } from '@/components/Callout'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { cliColor } from '@/lib/cli'
import type { Agent } from '@/lib/types'
import { cn, firstLine } from '@/lib/utils'
import { useActivity, type Working } from './api'

// The floor's own palette: the app tokens, a shade apart so furniture reads on the floor.
const FLOOR = '#121a20'
const BOARDS = '#18222a'
const WALL = '#27323c'
const DESK = '#1c262e'
const EDGE = '#31404b'
const OFF = '#2a3741'
const LAMP = '#f2c66d'

// Floor plan in a 1000 × 560 box: the orchestrator at the round planning table,
// everyone else at desks below, at most four to a row.
const W = 1000
const TABLE = { x: 500, y: 190 }
function deskSpots(n: number) {
  const rows = Math.ceil(n / 4)
  return Array.from({ length: n }, (_, i) => {
    const row = Math.floor(i / 4)
    const inRow = Math.min(4, n - row * 4)
    const gap = 800 / inRow
    return { x: 100 + gap * ((i % 4) + 0.5), y: rows === 1 ? 400 : 360 + row * 150 }
  })
}

/** The team at work: a desk lamp is on while its owner works. The side panel says it in words. */
export function OfficePage() {
  const { office, offices, chooseOffice } = useWorkspace()
  const { data: a } = useActivity(office?.id)
  const navigate = useNavigate()
  if (!office || !a) return null

  const busy = new Map<string, Working>()
  for (const w of a.working) if (!busy.has(w.agent)) busy.set(w.agent, w)
  const orchestrator = a.agents.find((x) => x.name === 'orchestrator')
  const others = a.agents.filter((x) => x.name !== 'orchestrator')
  const spots = deskSpots(others.length)
  const height = others.length > 4 ? 640 : 560
  const summary = busy.size === 0 ? `${office.name}: 모두 쉬는 중` : `${office.name}: ${[...busy.keys()].join(', ')} 일하는 중`
  const cliOf = (name: string) => a.agents.find((x) => x.name === name)?.cli
  const open = (name: string) => {
    const w = busy.get(name)
    navigate(w ? `/tasks/${w.task_id}` : `/team/${name}`)
  }

  return (
    <div className="grid items-start gap-6 p-4 lg:p-6 xl:grid-cols-[minmax(0,1fr)_20rem]">
      <svg viewBox={`0 0 ${W} ${height}`} role="img" aria-label={summary} className="block h-auto w-full">
        <defs>
          <radialGradient id="lamp">
            <stop offset="0" stopColor={LAMP} stopOpacity=".5" />
            <stop offset=".55" stopColor={LAMP} stopOpacity=".12" />
            <stop offset="1" stopColor={LAMP} stopOpacity="0" />
          </radialGradient>
          <pattern id="boards" width="80" height="24" patternUnits="userSpaceOnUse">
            <path d="M0 23.5H80M40 0V24" stroke={BOARDS} strokeWidth="1" />
          </pattern>
        </defs>
        <rect x="16" y="16" width={W - 32} height={height - 32} rx="28" fill={FLOOR} />
        <rect x="16" y="16" width={W - 32} height={height - 32} rx="28" fill="url(#boards)" />
        <rect x="16" y="16" width={W - 32} height={height - 32} rx="28" fill="none" stroke={WALL} strokeWidth="2" />
        {/* night windows along the back wall */}
        {[0, 1, 2, 3, 4].map((i) => (
          <rect key={i} x={110 + i * 165} y="16" width="120" height="6" rx="3" fill="#24384a" />
        ))}
        {orchestrator && <Seat agent={orchestrator} {...TABLE} work={busy.get('orchestrator')} table onOpen={open} />}
        {others.map((agent, i) => (
          <Seat key={agent.name} agent={agent} {...spots[i]} work={busy.get(agent.name)} onOpen={open} />
        ))}
      </svg>

      <aside className="grid content-start gap-4">
        {(offices?.length ?? 0) > 1 ? (
          <Select value={office.id} onValueChange={chooseOffice}>
            <SelectTrigger aria-label="오피스" className="h-auto w-full py-2 text-base font-semibold">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {offices?.map((o) => (
                <SelectItem key={o.id} value={o.id}>
                  {o.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        ) : (
          <h1 className="text-lg font-semibold">{office.name}</h1>
        )}
        <p className="text-muted-foreground">
          {a.agents.length}명 중 <span className={cn(busy.size > 0 && 'text-lamp')}>{busy.size}명 일하는 중</span>
          {a.queued > 0 && `, 대기 중인 작업 ${a.queued}개`}
        </p>

        {a.working.length === 0 ? (
          <Callout>
            지금은 모두 쉬고 있습니다. <Link to="/">작업을 맡기면</Link> 맡은 팀원의 불이 켜집니다.
          </Callout>
        ) : (
          <ul className="grid gap-2" aria-label="지금 하는 일">
            {a.working.map((w) => (
              <li key={`${w.task_id}-${w.agent}`} className="grid gap-1.5 rounded-xl border border-lamp/25 bg-card p-3">
                <span className="flex items-center gap-2">
                  <AgentAvatar name={w.agent} cli={cliOf(w.agent)} className="size-6 text-[0.7rem]" />
                  <strong className="font-semibold">{w.agent}</strong>
                </span>
                <Link to={`/tasks/${w.task_id}`} className="truncate hover:underline">
                  {firstLine(w.task)}
                </Link>
                {w.activity && <span className="truncate font-mono text-xs text-lamp/90">{w.activity}</span>}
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
  const c = cliColor(agent.cli)
  const label = `${agent.name} (${agent.cli}${agent.review ? ', 검토' : ''}) — ${on ? `일하는 중: ${work.activity}` : '쉬는 중'}`
  // person sits below the desk / to the left of the planning table; labels always below
  const px = table ? x - 118 : x
  const py = table ? y : y + 62
  return (
    <g
      role="button"
      tabIndex={0}
      aria-label={label}
      className="group cursor-pointer outline-none"
      onClick={() => onOpen(agent.name)}
      onKeyDown={(e) => (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), onOpen(agent.name))}
    >
      <title>{label}</title>
      {on && <ellipse className="animate-glow" cx={x} cy={y} rx={table ? 190 : 150} ry={table ? 150 : 95} fill="url(#lamp)" />}
      {table ? (
        <circle cx={x} cy={y} r="70" fill={DESK} stroke={EDGE} strokeWidth="2" className="group-focus-visible:stroke-mint" />
      ) : (
        <>
          <rect x={x - 78} y={y - 34} width="156" height="68" rx="10" fill={DESK} stroke={EDGE} strokeWidth="2" className="group-focus-visible:stroke-mint" />
          {/* monitor: lights in the agent's colour while it works */}
          <rect x={x - 30} y={y - 26} width="60" height="9" rx="3" fill={on ? c : OFF} />
          {/* desk lamp */}
          <circle cx={x + 58} cy={y - 18} r="7" fill={on ? LAMP : OFF} />
        </>
      )}
      {table && <circle cx={x} cy={y} r="9" fill={on ? LAMP : OFF} />}

      <circle cx={px} cy={py} r="24" fill={c} opacity={on ? 1 : 0.4} className="group-hover:opacity-100" />
      <text x={px} y={py + 7} textAnchor="middle" className="fill-ink text-[22px] font-bold">
        {agent.name[0].toUpperCase()}
      </text>
      {agent.review && (
        <g transform={`translate(${px + 18} ${py - 18})`}>
          <circle r="10" fill={FLOOR} stroke={c} strokeWidth="2" />
          <path d="M-4 0l3 3 5-6" stroke={c} strokeWidth="2" fill="none" strokeLinecap="round" />
        </g>
      )}
      {on && (
        <g transform={`translate(${px + 30} ${py - 30})`}>
          <rect x="0" y="-12" width="40" height="22" rx="11" fill={LAMP} />
          {[11, 20, 29].map((cx, i) => (
            <circle key={cx} cx={cx} cy="-1" r="3" fill={FLOOR} className="animate-dot" style={{ animationDelay: `${i * 0.2}s` }} />
          ))}
        </g>
      )}
      <text x={px} y={py + 46} textAnchor="middle" className={cn('text-[17px] font-semibold', on ? 'fill-foreground' : 'fill-muted-foreground')}>
        {agent.name}
      </text>
      <text x={px} y={py + 64} textAnchor="middle" className="fill-muted-foreground text-[13px]">
        {agent.cli}
      </text>
    </g>
  )
}
