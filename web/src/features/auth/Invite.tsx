import { useMutation } from '@tanstack/react-query'
import { Link, useNavigate, useParams } from 'react-router'
import { LangSelect } from '@/components/LangSelect'
import { Wordmark } from '@/components/Wordmark'
import { Button } from '@/components/ui/button'
import { api, errorText } from '@/lib/api'
import { invalidate, useApi } from '@/lib/query'
import type { Me } from '@/lib/types'
import { AuthForm, Field } from './AuthForm'
import { t } from './texts'


/** An invite link: join with the account you are logged in with, or make one. */
export function Invite() {
  const { token = '' } = useParams()
  const invite = useApi<{ workspace: string; role: string }>(`/invites/${token}`, { retry: false })
  const me = useApi<Me>('/me', { retry: false, staleTime: Infinity })
  const navigate = useNavigate()
  const join = useMutation({
    mutationFn: () => api<{ workspace_id: string }>('POST', `/invites/${token}/join`),
    onSuccess: async ({ workspace_id }) => {
      localStorage.setItem('corvia.workspace', workspace_id)
      await invalidate('/me')
      navigate('/', { replace: true })
    },
  })

  if (invite.error) return <Notice title={t('inviteBroken')} text={errorText(invite.error)} />
  if (!invite.data || me.isPending) return null
  const role = invite.data.role === 'owner' || invite.data.role === 'member' ? t(invite.data.role) : invite.data.role
  const what = t('invited', { ws: invite.data.workspace, role })

  if (me.data)
    return (
      <Notice title={t('invite')} text={what}>
        <p className="text-muted-foreground">{t('asAccount', { email: me.data.email })}</p>
        {join.error && (
          <p role="alert" className="text-alarm">
            {errorText(join.error)}
          </p>
        )}
        <Button size="lg" onClick={() => join.mutate()} disabled={join.isPending}>
          {t('join')}
        </Button>
      </Notice>
    )

  const signup = async (f: Record<string, string>) => {
    await api('POST', `/invites/${token}/signup`, f)
    localStorage.removeItem('corvia.workspace') // a new account has only this one
  }
  return (
    <AuthForm
      title={t('invite')}
      intro={
        <>
          {what} {t('makeAccount')}{' '}
          <Link to="/login" state={{ from: `/invite/${token}` }} className="text-mint underline underline-offset-2">
            {t('haveAccount')}
          </Link>
        </>
      }
      submit={t('signupJoin')}
      send={signup}
    >
      <Field label={t('name')} name="name" autoComplete="name" autoFocus />
      <Field label={t('email')} name="email" type="email" autoComplete="email" />
      <Field label={t('password')} hint={t('min8')} name="password" type="password" minLength={8} autoComplete="new-password" />
    </AuthForm>
  )
}

function Notice({ title, text, children }: { title: string; text: string; children?: React.ReactNode }) {
  return (
    <main className="grid min-h-svh place-items-center px-4 py-12">
      <div className="grid w-full max-w-sm gap-5">
        <div className="flex items-center justify-between">
          <Wordmark className="text-lg" />
          <LangSelect />
        </div>
        <div className="grid gap-4 rounded-xl border bg-card p-6">
          <h1 className="text-xl font-semibold">{title}</h1>
          <p>{text}</p>
          {children}
        </div>
      </div>
    </main>
  )
}
