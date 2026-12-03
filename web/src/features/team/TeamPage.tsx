import { Plus, Users } from 'lucide-react'
import { Link, useParams } from 'react-router'
import { useWorkspace } from '@/app/workspace'
import { AgentAvatar } from '@/components/AgentAvatar'
import { Button } from '@/components/ui/button'
import { useWidth } from '@/components/Resizer'
import { cn } from '@/lib/utils'
import { AgentEditor } from './AgentEditor'
import { useAgent, useAgents } from './api'
import { OfficeBar } from './OfficeBar'
import { t } from './texts'

/** The chosen office's team on the left, the agent being edited on the right. */
export function TeamPage() {
  const list = useWidth({ key: 'team', initial: 352, min: 260, max: 640, show: 'lg' })
  const { name } = useParams()
  const { office } = useWorkspace()
  const { data: agents } = useAgents()

  return (
    <div className="lg:relative lg:grid lg:grid-cols-[var(--w)_minmax(0,1fr)]" style={list.style}>
      {list.handle}
      <aside
        className={cn(
          'grid grid-cols-[minmax(0,1fr)] content-start gap-4 p-4 lg:sticky lg:top-0 lg:h-svh lg:overflow-y-auto lg:border-r',
          name && 'hidden lg:grid',
        )}
      >
        <OfficeBar />
        <ul className="grid gap-px" aria-label={t('agents')}>
          {agents?.map((a) => (
            <li key={a.name}>
              <Link
                to={`/team/${a.name}`}
                aria-current={a.name === name ? 'page' : undefined}
                className={cn('flex items-center gap-3 rounded-lg px-2.5 py-2 hover:bg-shelf/70', a.name === name && 'bg-shelf')}
              >
                <AgentAvatar name={a.name} cli={a.cli} />
                <span className="grid min-w-0 flex-1">
                  <span className="truncate font-medium">{a.name}</span>
                  <span className="truncate text-xs text-muted-foreground">
                    {a.cli}
                    {a.model ? ` · ${a.model}` : ''}
                    {a.review ? ` · ${t('reviewTag')}` : ''}
                  </span>
                </span>
                <span className="text-xs text-muted-foreground">v{a.version}</span>
              </Link>
            </li>
          ))}
        </ul>
        <Button variant="outline" asChild>
          <Link to="/team/new">
            <Plus /> {t('newAgent')}
          </Link>
        </Button>
      </aside>

      <section className={cn('min-w-0', !name && 'hidden lg:block')}>
        {!office ? null : name === 'new' ? (
          <AgentEditor key={`new-${office.id}`} />
        ) : name ? (
          <Existing key={`${office.id}-${name}`} name={name} />
        ) : (
          <div className="grid h-svh place-content-center justify-items-center gap-3 px-6 text-center">
            <Users className="size-8 text-muted-foreground" aria-hidden />
            <h2 className="text-base font-semibold">{t('pickAgent')}</h2>
            <p className="max-w-sm text-muted-foreground">
              {t('pickAgentDesc')}
            </p>
          </div>
        )}
      </section>
    </div>
  )
}

function Existing({ name }: { name: string }) {
  const { data: agent } = useAgent(name)
  return agent ? <AgentEditor initial={agent} /> : null
}
