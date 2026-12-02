import { lazy, Suspense } from 'react'
import { Link, useNavigate } from 'react-router'
import { useWorkspace } from '@/app/workspace'
import { AgentAvatar } from '@/components/AgentAvatar'
import { Callout } from '@/components/Callout'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { cn, firstLine } from '@/lib/utils'
import { useActivity, type Working } from './api'

const Room = lazy(() => import('./Room'))

/** The team at work as characters in a 3D room. The side panel says it in words and is the keyboard way in. */
export function OfficePage() {
  const { office, offices, chooseOffice } = useWorkspace()
  const { data: a } = useActivity(office?.id)
  const navigate = useNavigate()
  if (!office || !a) return null

  const busy = new Map<string, Working>()
  for (const w of a.working) if (!busy.has(w.agent)) busy.set(w.agent, w)
  const resting = a.agents.filter((x) => !busy.has(x.name))
  const summary = busy.size === 0 ? `${office.name}: 모두 쉬는 중` : `${office.name}: ${[...busy.keys()].join(', ')} 일하는 중`
  const cliOf = (name: string) => a.agents.find((x) => x.name === name)?.cli
  const open = (name: string) => {
    const w = busy.get(name)
    navigate(w ? `/tasks/${w.task_id}` : `/team/${name}`)
  }

  return (
    <div className="grid items-start gap-6 p-4 lg:p-6 xl:grid-cols-[minmax(0,1fr)_20rem]">
      <div role="img" aria-label={summary} className="aspect-[4/3] w-full overflow-hidden rounded-xl bg-[radial-gradient(ellipse_at_50%_40%,#1a2530,transparent_70%)] lg:aspect-[16/10]">
        <Suspense fallback={null}>
          <Room agents={a.agents} busy={busy} onOpen={open} />
        </Suspense>
      </div>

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
            지금은 모두 쉬고 있습니다. <Link to="/">작업을 맡기면</Link> 맡은 팀원이 자기 책상으로 가서 앉습니다.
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

        {resting.length > 0 && (
          <section className="grid gap-2" aria-labelledby="resting">
            <h2 id="resting" className="text-xs text-muted-foreground">
              쉬는 중
            </h2>
            <ul className="flex flex-wrap gap-1.5">
              {resting.map((x) => (
                <li key={x.name}>
                  <Link to={`/team/${x.name}`} className="flex items-center gap-1.5 rounded-full border py-1 pr-3 pl-1 text-sm hover:bg-shelf">
                    <AgentAvatar name={x.name} cli={x.cli} className="size-5 text-[0.6rem]" />
                    {x.name}
                  </Link>
                </li>
              ))}
            </ul>
          </section>
        )}
      </aside>
    </div>
  )
}
