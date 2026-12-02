import { api } from '@/lib/api'
import { AuthForm, Field } from './AuthForm'

/** First run: the admin account and first workspace. Needs the token from the server log. */
export function Setup() {
  const urlToken = new URLSearchParams(location.search).get('setup') ?? ''
  const send = async (f: Record<string, string>) => {
    await api('POST', '/setup', f)
    history.replaceState(null, '', '/') // drop the token from the address bar
  }
  return (
    <AuthForm title="Corvia 시작하기" intro="관리자 계정과 첫 워크스페이스를 만듭니다." submit="만들기" send={send}>
      <Field label="이름" name="name" autoComplete="name" autoFocus />
      <Field label="이메일" name="email" type="email" autoComplete="email" />
      <Field label="비밀번호" hint="8자 이상" name="password" type="password" minLength={8} autoComplete="new-password" />
      <Field label="워크스페이스 이름" name="workspace" defaultValue="My Corvia" />
      {urlToken ? (
        <input type="hidden" name="token" value={urlToken} />
      ) : (
        <Field label="설정 토큰" hint="서버 로그의 first-run setup 줄에 있습니다." name="token" autoComplete="off" />
      )}
    </AuthForm>
  )
}
