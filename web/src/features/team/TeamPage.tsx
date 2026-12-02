import { Plus, Users } from 'lucide-react'
import { Link, useParams } from 'react-router'
import { useWorkspace } from '@/app/workspace'
import { AgentAvatar } from '@/components/AgentAvatar'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import { AgentEditor } from './AgentEditor'
import { useAgent, useAgents } from './api'
import { OfficeBar } from './OfficeBar'

/** The chosen office's team on the left, the agent being edited on the right. */
export function TeamPage() {
  const { name } = useParams()
  const { office } = useWorkspace()
  const { data: agents } = useAgents()

  return (
    <div className="lg:grid lg:grid-cols-[22rem_minmax(0,1fr)]">
      <aside
        className={cn(
          'grid content-start gap-4 p-4 lg:sticky lg:top-0 lg:h-svh lg:overflow-y-auto lg:border-r',
          name && 'hidden lg:grid',
        )}
      >
        <OfficeBar />
        <ul className="grid gap-px" aria-label="팀원">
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
                    {a.review ? ' · 검토' : ''}
                  </span>
                </span>
                <span className="text-xs text-muted-foreground">v{a.version}</span>
              </Link>
            </li>
          ))}
        </ul>
        <Button variant="outline" asChild>
          <Link to="/team/new">
            <Plus /> 새 에이전트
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
            <h2 className="text-base font-semibold">팀원을 골라 역할을 바꿔 보세요</h2>
            <p className="max-w-sm text-muted-foreground">
              CLI · 모델 · 페르소나 · 스킬을 바꾸면 다음 작업부터 적용됩니다. 지난 작업 기록은 실행 당시 설정 그대로 남습니다.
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
