import { lazy, Suspense } from 'react'
import { Link, useNavigate } from 'react-router'
import { useWorkspace } from '@/app/workspace'
import { AgentAvatar } from '@/components/AgentAvatar'
import { Callout } from '@/components/Callout'
import { useWidth } from '@/components/Resizer'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { cn, firstLine } from '@/lib/utils'
import { useActivity, type Working } from './api'
import { t } from './texts'

const Scene = lazy(() => import('./Scene'))

/** The team at work as pixel people in a night office. The side panel says it in words and is the keyboard way in. */
export function OfficePage() {
  const side = useWidth({ key: 'office', initial: 320, min: 240, max: 560, edge: 'left', gap: 24, show: 'xl' })
  const { office, offices, chooseOffice } = useWorkspace()
  const { data: a } = useActivity(office?.id)
  const navigate = useNavigate()
  if (!office || !a) return null

  const busy = new Map<string, Working>()
  for (const w of a.working) if (!busy.has(w.agent)) busy.set(w.agent, w)
  const resting = a.agents.filter((x) => !busy.has(x.name))
  const summary = busy.size === 0 ? t('summaryIdle', { office: office.name }) : t('summaryBusy', { office: office.name, names: [...busy.keys()].join(', ') })
  const cliOf = (name: string) => a.agents.find((x) => x.name === name)?.cli
  const open = (name: string) => {
    const w = busy.get(name)
    navigate(w ? `/tasks/${w.task_id}` : `/team/${name}`)
  }

  return (
    <div className="grid items-start gap-6 p-4 lg:p-6 xl:grid-cols-[minmax(0,1fr)_var(--w)]" style={side.style}>
      <div role="img" aria-label={summary} className="w-full overflow-hidden rounded-xl">
        <Suspense fallback={null}>
          <Scene agents={a.agents} busy={busy} steps={a.steps} onOpen={open} />
        </Suspense>
      </div>

      <aside className="relative grid content-start gap-4 xl:self-stretch">
        {side.handle}
        {(offices?.length ?? 0) > 1 ? (
          <Select value={office.id} onValueChange={chooseOffice}>
            <SelectTrigger aria-label={t('office')} className="h-auto w-full py-2 text-base font-semibold">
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
          {t('ofTotal', { n: a.agents.length })} <span className={cn(busy.size > 0 && 'text-lamp')}>{t('busyN', { n: busy.size })}</span>
          {a.queued > 0 && t('queuedN', { n: a.queued })}
        </p>

        {a.working.length === 0 ? (
          <Callout>
            {t('allResting')} <Link to="/">{t('assignLink')}</Link>{t('afterAssign')}
          </Callout>
        ) : (
          <ul className="grid gap-2" aria-label={t('nowDoing')}>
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
              {t('resting')}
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
