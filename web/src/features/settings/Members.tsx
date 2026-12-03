import { Link2, LogOut, Trash2 } from 'lucide-react'
import { useNavigate } from 'react-router'
import { useWorkspace } from '@/app/workspace'
import { Confirm } from '@/components/Confirm'
import { Button } from '@/components/ui/button'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { useApi, useSend, invalidate } from '@/lib/query'
import { ago } from '@/lib/utils'
import { Command } from './Command'
import { t } from './texts'

type MemberRow = { id: string; name: string; email: string; role: string; joined_at: number }
type InviteRow = { id: string; role: string; created_by: string | null; expires_at: number }
const role = (r: string) => (r === 'owner' || r === 'member' ? t(r) : r)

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
          {t('members')} {members && <span className="text-sm font-normal text-muted-foreground">{members.length}</span>}
        </h2>
        {isOwner && (
          <>
            <Button variant="outline" size="sm" onClick={() => make.mutate({ method: 'POST', path: `${base}/invites`, body: { role: 'member' } })} disabled={make.isPending}>
              <Link2 /> {t('inviteMember')}
            </Button>
            <Button variant="ghost" size="sm" onClick={() => make.mutate({ method: 'POST', path: `${base}/invites`, body: { role: 'owner' } })} disabled={make.isPending}>
              {t('inviteOwner')}
            </Button>
          </>
        )}
      </header>
      {link && (
        <div className="grid gap-2 rounded-xl border border-mint/40 bg-mint/5 p-4">
          <p>{t('inviteSend')}</p>
          <Command text={link} label={t('copyInvite')} />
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
                  {you && <span className="text-xs font-normal text-muted-foreground">{t('you')}</span>}
                </span>
                <span className="truncate text-xs text-muted-foreground">
                  {m.email} · {t('joined', { when: ago(m.joined_at) })}
                </span>
              </span>
              {isOwner ? (
                <Select value={m.role} onValueChange={(role) => send.mutate({ method: 'PUT', path: `${base}/members/${m.id}`, body: { role } })}>
                  <SelectTrigger size="sm" aria-label={t('roleOf', { name: m.name })} className="w-24">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="owner">{t('owner')}</SelectItem>
                    <SelectItem value="member">{t('member')}</SelectItem>
                  </SelectContent>
                </Select>
              ) : (
                <span className="text-xs text-muted-foreground">{role(m.role)}</span>
              )}
              {you ? (
                <Confirm title={t('leaveTitle', { ws: ws.name })} description={t('leaveDesc')} action={t('leave')} danger onConfirm={leave}>
                  <Button variant="ghost" size="icon-sm" aria-label={t('leaveAria')} className="text-muted-foreground hover:text-alarm">
                    <LogOut />
                  </Button>
                </Confirm>
              ) : (
                isOwner && (
                  <Confirm
                    title={t('removeMemberTitle', { name: m.name })}
                    description={t('removeMemberDesc')}
                    action={t('removeMember')}
                    danger
                    onConfirm={() => send.mutate({ method: 'DELETE', path: `${base}/members/${m.id}` })}
                  >
                    <Button variant="ghost" size="icon-sm" aria-label={t('removeMemberAria', { name: m.name })} className="text-muted-foreground hover:text-alarm">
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
          <h3 className="text-sm font-medium text-muted-foreground">{t('pendingInvites')}</h3>
          <ul className="divide-y rounded-xl border bg-card">
            {invites.map((i) => (
              <li key={i.id} className="flex items-center gap-3 px-4 py-2.5 text-sm">
                <span className="flex-1">
                  {t('inviteOf', { role: role(i.role) })}{i.created_by && ` · ${i.created_by}`} ·{' '}
                  <span className="text-muted-foreground">{t('until', { date: new Date(i.expires_at * 1000).toLocaleDateString() })}</span>
                </span>
                <Button variant="ghost" size="xs" onClick={() => send.mutate({ method: 'DELETE', path: `${base}/invites/${i.id}` })}>
                  {t('cancel')}
                </Button>
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  )
}
