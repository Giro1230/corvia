import { useMutation } from '@tanstack/react-query'
import { Link, useNavigate, useParams } from 'react-router'
import { Wordmark } from '@/components/Wordmark'
import { Button } from '@/components/ui/button'
import { api, errorText } from '@/lib/api'
import { invalidate, useApi } from '@/lib/query'
import type { Me } from '@/lib/types'
import { AuthForm, Field } from './AuthForm'

const ROLE = { owner: '소유자', member: '멤버' } as Record<string, string>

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

  if (invite.error) return <Notice title="초대 링크를 쓸 수 없습니다" text={errorText(invite.error)} />
  if (!invite.data || me.isPending) return null
  const what = `${invite.data.workspace} 워크스페이스에 ${ROLE[invite.data.role] ?? invite.data.role}로 초대받았습니다.`

  if (me.data)
    return (
      <Notice title="초대" text={what}>
        <p className="text-muted-foreground">{me.data.email} 계정으로 들어갑니다.</p>
        {join.error && (
          <p role="alert" className="text-alarm">
            {errorText(join.error)}
          </p>
        )}
        <Button size="lg" onClick={() => join.mutate()} disabled={join.isPending}>
          들어가기
        </Button>
      </Notice>
    )

  const signup = async (f: Record<string, string>) => {
    await api('POST', `/invites/${token}/signup`, f)
    localStorage.removeItem('corvia.workspace') // a new account has only this one
  }
  return (
    <AuthForm
      title="초대"
      intro={
        <>
          {what} 계정을 만드세요.{' '}
          <Link to="/login" state={{ from: `/invite/${token}` }} className="text-mint underline underline-offset-2">
            이미 계정이 있으면 로그인
          </Link>
        </>
      }
      submit="계정 만들고 들어가기"
      send={signup}
    >
      <Field label="이름" name="name" autoComplete="name" autoFocus />
      <Field label="이메일" name="email" type="email" autoComplete="email" />
      <Field label="비밀번호" hint="8자 이상" name="password" type="password" minLength={8} autoComplete="new-password" />
    </AuthForm>
  )
}

function Notice({ title, text, children }: { title: string; text: string; children?: React.ReactNode }) {
  return (
    <main className="grid min-h-svh place-items-center px-4 py-12">
      <div className="grid w-full max-w-sm gap-5">
        <Wordmark className="text-lg" />
        <div className="grid gap-4 rounded-xl border bg-card p-6">
          <h1 className="text-xl font-semibold">{title}</h1>
          <p>{text}</p>
          {children}
        </div>
      </div>
    </main>
  )
}
