import { useWorkspace } from '@/app/workspace'
import { useApi } from '@/lib/query'
import { ago } from '@/lib/utils'
import { t } from './texts'

type Entry = { id: number; actor: string | null; action: string; params: Record<string, string>; at: number }

/** What each logged action means; `p` are the path parameters. Unknown ones show as sent. */
const SAY: Record<string, (p: Record<string, string>) => string> = {
  'POST /agents': () => t('aAgentAdd'),
  'PUT /agents/{name}': (p) => t('aAgentEdit', p),
  'DELETE /agents/{name}': (p) => t('aAgentDelete', p),
  'POST /agents/{name}/versions/{version}/restore': (p) => t('aAgentRestore', p),
  'POST /offices': () => t('aOfficeAdd'),
  'POST /offices/import': () => t('aOfficeImport'),
  'PUT /offices/{office_id}': () => t('aOfficeRename'),
  'DELETE /offices/{office_id}': () => t('aOfficeDelete'),
  'POST /skills': () => t('aSkillAdd'),
  'PUT /skills/{name}': (p) => t('aSkillEdit', p),
  'DELETE /skills/{name}': (p) => t('aSkillDelete', p),
  'POST /runners/pairing': () => t('aPairing'),
  'DELETE /runners/{runner_id}': () => t('aRunnerDelete'),
  'POST /tasks': () => t('aTaskAdd'),
  'POST /tasks/{task_id}/apply': () => t('aTaskApply'),
  'POST /tasks/{task_id}/rerun': () => t('aTaskRerun'),
  'POST /tasks/{task_id}/cancel': () => t('aTaskCancel'),
  'POST /tasks/{task_id}/dismiss': () => t('aTaskDismiss'),
  'PUT /members/{user_id}': () => t('aMemberRole'),
  'DELETE /members/{user_id}': () => t('aMemberRemove'),
  'POST /invites': () => t('aInviteAdd'),
  'DELETE /invites/{id}': () => t('aInviteCancel'),
  join: (p) => t('aJoin', { role: t(p.role === 'owner' ? 'owner' : 'member') }),
}

/** Owners only: the newest 200 changes, who made them and when. */
export function Audit() {
  const { base, ws } = useWorkspace()
  const { data } = useApi<Entry[]>(ws.role === 'owner' ? `${base}/audit` : null)
  if (!data) return null
  return (
    <section aria-labelledby="audit-h" className="grid gap-3">
      <h2 id="audit-h" className="text-lg font-semibold">
        {t('history')}
      </h2>
      <p className="text-muted-foreground">{t('historyIntro')}</p>
      {data.length === 0 ? (
        <p className="text-muted-foreground">{t('historyEmpty')}</p>
      ) : (
        <ol className="divide-y rounded-xl border bg-card text-sm">
          {data.map((e) => (
            <li key={e.id} className="flex flex-wrap items-baseline gap-x-3 px-4 py-2.5">
              <span className="font-medium">{e.actor ?? t('deletedAccount')}</span>
              <span className="flex-1">{SAY[e.action]?.(e.params) ?? e.action}</span>
              <time dateTime={new Date(e.at * 1000).toISOString()} title={new Date(e.at * 1000).toLocaleString()} className="text-xs text-muted-foreground">
                {ago(e.at)}
              </time>
            </li>
          ))}
        </ol>
      )}
    </section>
  )
}
