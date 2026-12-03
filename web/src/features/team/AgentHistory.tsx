import { History } from 'lucide-react'
import { useWorkspace } from '@/app/workspace'
import { Confirm } from '@/components/Confirm'
import { Button } from '@/components/ui/button'
import { useApi, useSend } from '@/lib/query'
import type { Agent } from '@/lib/types'
import { ago, dateTime } from '@/lib/utils'
import { t } from './texts'

type Version = { version: number; at: number; agent: Omit<Agent, 'version'> }

const FIELDS: [keyof Version['agent'], Parameters<typeof t>[0]][] = [
  ['cli', 'cli'],
  ['model', 'model'],
  ['timeout_secs', 'timeout'],
  ['review', 'reviewer'],
  ['skills', 'skills'],
  ['description', 'description'],
  ['character', 'character'],
  ['persona', 'persona'],
]
const short = (v: unknown) => (v === null || v === undefined || v === '' ? t('none') : typeof v === 'boolean' ? (v ? t('on') : t('off')) : String(v))

/** What changed from `older` to `v`: short values as "old → new", long ones by name. */
function changes(v: Version['agent'], older?: Version['agent']) {
  if (!older) return t('firstVersion')
  const diff = FIELDS.filter(([k]) => JSON.stringify(v[k] ?? null) !== JSON.stringify(older[k] ?? null)).map(([k, label]) =>
    ['cli', 'model', 'timeout_secs', 'review'].includes(k) ? `${t(label)} ${short(older[k])} → ${short(v[k])}` : t(label),
  )
  return diff.length ? diff.join(', ') : t('noChanges')
}

/** The agent's saved versions; an old one can be saved again as the newest. */
export function AgentHistory({ name, current, onRestored }: { name: string; current: number; onRestored: (a: Agent) => void }) {
  const { base, office } = useWorkspace()
  const path = office ? `${base}/agents/${encodeURIComponent(name)}/versions?office=${office.id}` : null
  const { data } = useApi<Version[]>(path)
  const send = useSend<Agent>(`${base}/agents`)
  if (!data || !office) return null
  const restore = (v: number) =>
    send.mutate(
      { method: 'POST', path: `${base}/agents/${encodeURIComponent(name)}/versions/${v}/restore?office=${office.id}` },
      { onSuccess: onRestored },
    )

  return (
    <section aria-labelledby="history-h" className="grid gap-3">
      <h2 id="history-h" className="flex items-baseline gap-2 font-medium">
        {t('history')} <span className="text-xs font-normal text-muted-foreground">{t('historyHint')}</span>
      </h2>
      <ol className="grid divide-y rounded-xl border bg-card">
        {data.map((v, i) => (
          <li key={v.version} className="flex items-center gap-3 px-4 py-2.5">
            <span className="w-14 shrink-0 font-medium tabular-nums">v{v.version}</span>
            <span className="grid min-w-0 flex-1">
              <span className="truncate">{changes(v.agent, data[i + 1]?.agent)}</span>
              <time className="text-xs text-muted-foreground" dateTime={new Date(v.at * 1000).toISOString()} title={dateTime(v.at)}>
                {ago(v.at)}
              </time>
            </span>
            {v.version === current ? (
              <span className="text-xs text-muted-foreground">{t('current')}</span>
            ) : (
              <Confirm
                title={t('restoreTitle', { v: v.version })}
                description={t('restoreDesc', { cur: current, v: v.version, next: current + 1 })}
                action={t('restore')}
                onConfirm={() => restore(v.version)}
              >
                <Button type="button" size="xs" variant="outline" disabled={send.isPending}>
                  <History /> {t('restore')}
                </Button>
              </Confirm>
            )}
          </li>
        ))}
      </ol>
    </section>
  )
}
