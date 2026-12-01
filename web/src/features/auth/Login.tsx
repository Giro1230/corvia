import { api } from '@/lib/api'
import { AuthForm, Field } from './AuthForm'

export function Login() {
  return (
    <AuthForm title="로그인" submit="로그인" send={(f) => api('POST', '/login', f)}>
      <Field label="이메일" name="email" type="email" autoComplete="email" autoFocus />
      <Field label="비밀번호" name="password" type="password" autoComplete="current-password" />
    </AuthForm>
  )
}
