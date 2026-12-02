import { History } from 'lucide-react'
import { useWorkspace } from '@/app/workspace'
import { Confirm } from '@/components/Confirm'
import { Button } from '@/components/ui/button'
import { useApi, useSend } from '@/lib/query'
import type { Agent } from '@/lib/types'
import { ago, dateTime } from '@/lib/utils'

type Version = { version: number; at: number; agent: Omit<Agent, 'version'> }

const FIELDS: [keyof Version['agent'], string][] = [
  ['cli', 'CLI'],
  ['model', '모델'],
  ['timeout_secs', '타임아웃'],
  ['review', '검토 역할'],
  ['skills', '스킬'],
  ['description', '설명'],
  ['character', '캐릭터'],
  ['persona', '페르소나'],
]
const short = (v: unknown) => (v === null || v === undefined || v === '' ? '없음' : typeof v === 'boolean' ? (v ? '켬' : '끔') : String(v))

/** What changed from `older` to `v`: short values as "old → new", long ones by name. */
function changes(v: Version['agent'], older?: Version['agent']) {
  if (!older) return '처음 만든 설정'
  const diff = FIELDS.filter(([k]) => JSON.stringify(v[k] ?? null) !== JSON.stringify(older[k] ?? null)).map(([k, label]) =>
    ['cli', 'model', 'timeout_secs', 'review'].includes(k) ? `${label} ${short(older[k])} → ${short(v[k])}` : label,
  )
  return diff.length ? diff.join(', ') : '바뀐 것 없음'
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
        수정 이력 <span className="text-xs font-normal text-muted-foreground">저장할 때마다 버전이 남습니다</span>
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
              <span className="text-xs text-muted-foreground">지금</span>
            ) : (
              <Confirm
                title={`v${v.version} 설정으로 되돌릴까요?`}
                description={`지금 설정(v${current})은 이력에 남고, v${v.version}의 설정이 v${current + 1}로 저장됩니다. 다음 작업부터 적용됩니다.`}
                action="되돌리기"
                onConfirm={() => restore(v.version)}
              >
                <Button type="button" size="xs" variant="outline" disabled={send.isPending}>
                  <History /> 되돌리기
                </Button>
              </Confirm>
            )}
          </li>
        ))}
      </ol>
    </section>
  )
}
