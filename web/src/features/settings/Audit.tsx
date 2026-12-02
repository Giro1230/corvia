import { useWorkspace } from '@/app/workspace'
import { useApi } from '@/lib/query'
import { ago } from '@/lib/utils'

type Entry = { id: number; actor: string | null; action: string; params: Record<string, string>; at: number }

/** What each logged action means; `p` are the path parameters. Unknown ones show as sent. */
const SAY: Record<string, (p: Record<string, string>) => string> = {
  'POST /agents': () => '에이전트를 추가했습니다',
  'PUT /agents/{name}': (p) => `에이전트 ${p.name}을(를) 고쳤습니다`,
  'DELETE /agents/{name}': (p) => `에이전트 ${p.name}을(를) 지웠습니다`,
  'POST /agents/{name}/versions/{version}/restore': (p) => `에이전트 ${p.name}을(를) v${p.version}으로 되돌렸습니다`,
  'POST /offices': () => '오피스를 만들었습니다',
  'POST /offices/import': () => '오피스를 가져왔습니다',
  'PUT /offices/{office_id}': () => '오피스 이름을 바꿨습니다',
  'DELETE /offices/{office_id}': () => '오피스를 지웠습니다',
  'POST /skills': () => '스킬을 추가했습니다',
  'PUT /skills/{name}': (p) => `스킬 ${p.name}을(를) 고쳤습니다`,
  'DELETE /skills/{name}': (p) => `스킬 ${p.name}을(를) 지웠습니다`,
  'POST /runners/pairing': () => '러너 연결 코드를 만들었습니다',
  'DELETE /runners/{runner_id}': () => '러너를 지웠습니다',
  'POST /tasks': () => '작업을 맡겼습니다',
  'POST /tasks/{task_id}/apply': () => '작업 변경을 반영했습니다',
  'POST /tasks/{task_id}/rerun': () => '작업을 다시 실행했습니다',
  'POST /tasks/{task_id}/cancel': () => '작업을 멈췄습니다',
  'POST /tasks/{task_id}/dismiss': () => '작업 알림을 치웠습니다',
  'PUT /members/{user_id}': () => '멤버 역할을 바꿨습니다',
  'DELETE /members/{user_id}': () => '멤버를 내보냈거나 나갔습니다',
  'POST /invites': () => '초대 링크를 만들었습니다',
  'DELETE /invites/{id}': () => '초대 링크를 취소했습니다',
  join: (p) => `초대 링크로 들어왔습니다 (${p.role === 'owner' ? '소유자' : '멤버'})`,
}

/** Owners only: the newest 200 changes, who made them and when. */
export function Audit() {
  const { base, ws } = useWorkspace()
  const { data } = useApi<Entry[]>(ws.role === 'owner' ? `${base}/audit` : null)
  if (!data) return null
  return (
    <section aria-labelledby="audit-h" className="grid gap-3">
      <h2 id="audit-h" className="text-lg font-semibold">
        기록
      </h2>
      <p className="text-muted-foreground">이 워크스페이스에서 누가 무엇을 바꿨는지 최근 200개를 보여줍니다. 소유자만 볼 수 있습니다.</p>
      {data.length === 0 ? (
        <p className="text-muted-foreground">아직 기록이 없습니다.</p>
      ) : (
        <ol className="divide-y rounded-xl border bg-card text-sm">
          {data.map((e) => (
            <li key={e.id} className="flex flex-wrap items-baseline gap-x-3 px-4 py-2.5">
              <span className="font-medium">{e.actor ?? '삭제된 계정'}</span>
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
