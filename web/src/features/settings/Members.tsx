import { Link2, LogOut, Trash2 } from 'lucide-react'
import { useNavigate } from 'react-router'
import { useWorkspace } from '@/app/workspace'
import { Confirm } from '@/components/Confirm'
import { Button } from '@/components/ui/button'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { useApi, useSend, invalidate } from '@/lib/query'
import { ago } from '@/lib/utils'
import { Command } from './Command'

type MemberRow = { id: string; name: string; email: string; role: string; joined_at: number }
type InviteRow = { id: string; role: string; created_by: string | null; expires_at: number }
const ROLE: Record<string, string> = { owner: '소유자', member: '멤버' }

/** Who is in the workspace. Owners invite with a link, change roles and remove people; anyone can leave. */
export function Members() {
  const { base, me, ws } = useWorkspace()
  const isOwner = ws.role === 'owner'
  const { data: members } = useApi<MemberRow[]>(`${base}/members`)
  const { data: invites } = useApi<InviteRow[]>(isOwner ? `${base}/invites` : null)
  const send = useSend(`${base}/members`, `${base}/invites`, `${base}/audit`, '/me')
  const make = useSend<{ token: string }>(`${base}/invites`, `${base}/audit`)
  const navigate = useNavigate()
  const link = make.data && `${location.origin}/invite/${make.data.token}`

  const leave = () =>
    send.mutate(
      { method: 'DELETE', path: `${base}/members/${me.id}` },
      {
        onSuccess: async () => {
          localStorage.removeItem('corvia.workspace')
          await invalidate('/me')
          navigate('/', { replace: true })
        },
      },
    )

  return (
    <section aria-labelledby="members-h" className="grid gap-3">
      <header className="flex flex-wrap items-center gap-2">
        <h2 id="members-h" className="flex-1 text-lg font-semibold">
          멤버 {members && <span className="text-sm font-normal text-muted-foreground">{members.length}</span>}
        </h2>
        {isOwner && (
          <>
            <Button variant="outline" size="sm" onClick={() => make.mutate({ method: 'POST', path: `${base}/invites`, body: { role: 'member' } })} disabled={make.isPending}>
              <Link2 /> 멤버 초대 링크
            </Button>
            <Button variant="ghost" size="sm" onClick={() => make.mutate({ method: 'POST', path: `${base}/invites`, body: { role: 'owner' } })} disabled={make.isPending}>
              소유자로 초대
            </Button>
          </>
        )}
      </header>
      {link && (
        <div className="grid gap-2 rounded-xl border border-mint/40 bg-mint/5 p-4">
          <p>이 링크를 초대할 사람에게 보내세요. 한 번만, 7일 동안 쓸 수 있고, 지금만 보입니다.</p>
          <Command text={link} label="초대 링크 복사" />
        </div>
      )}
      <ul className="divide-y rounded-xl border bg-card">
        {members?.map((m) => {
          const you = m.id === me.id
          return (
            <li key={m.id} className="flex flex-wrap items-center gap-3 px-4 py-3">
              <span className="grid min-w-0 flex-1">
                <span className="truncate font-medium">
                  {m.name}
                  {you && <span className="text-xs font-normal text-muted-foreground"> (나)</span>}
                </span>
                <span className="truncate text-xs text-muted-foreground">
                  {m.email} · {ago(m.joined_at)} 합류
                </span>
              </span>
              {isOwner ? (
                <Select value={m.role} onValueChange={(role) => send.mutate({ method: 'PUT', path: `${base}/members/${m.id}`, body: { role } })}>
                  <SelectTrigger size="sm" aria-label={`${m.name} 역할`} className="w-24">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="owner">소유자</SelectItem>
                    <SelectItem value="member">멤버</SelectItem>
                  </SelectContent>
                </Select>
              ) : (
                <span className="text-xs text-muted-foreground">{ROLE[m.role] ?? m.role}</span>
              )}
              {you ? (
                <Confirm title={`${ws.name}에서 나갈까요?`} description="다시 들어오려면 초대 링크가 필요합니다." action="나가기" danger onConfirm={leave}>
                  <Button variant="ghost" size="icon-sm" aria-label="워크스페이스에서 나가기" className="text-muted-foreground hover:text-alarm">
                    <LogOut />
                  </Button>
                </Confirm>
              ) : (
                isOwner && (
                  <Confirm
                    title={`${m.name}을(를) 내보낼까요?`}
                    description="이 워크스페이스의 작업 · 팀 · 러너에 더는 접근하지 못합니다. 남긴 작업 기록은 그대로입니다."
                    action="내보내기"
                    danger
                    onConfirm={() => send.mutate({ method: 'DELETE', path: `${base}/members/${m.id}` })}
                  >
                    <Button variant="ghost" size="icon-sm" aria-label={`${m.name} 내보내기`} className="text-muted-foreground hover:text-alarm">
                      <Trash2 />
                    </Button>
                  </Confirm>
                )
              )}
            </li>
          )
        })}
      </ul>
      {isOwner && invites && invites.length > 0 && (
        <div className="grid gap-2">
          <h3 className="text-sm font-medium text-muted-foreground">아직 안 쓴 초대 링크</h3>
          <ul className="divide-y rounded-xl border bg-card">
            {invites.map((i) => (
              <li key={i.id} className="flex items-center gap-3 px-4 py-2.5 text-sm">
                <span className="flex-1">
                  {ROLE[i.role] ?? i.role} 초대{i.created_by && ` · ${i.created_by}`} ·{' '}
                  <span className="text-muted-foreground">{new Date(i.expires_at * 1000).toLocaleDateString()}까지</span>
                </span>
                <Button variant="ghost" size="xs" onClick={() => send.mutate({ method: 'DELETE', path: `${base}/invites/${i.id}` })}>
                  취소
                </Button>
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  )
}
