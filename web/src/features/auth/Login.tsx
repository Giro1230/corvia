import { api } from '@/lib/api'
import { AuthForm, Field } from './AuthForm'
import { t } from './texts'

export function Login() {
  return (
    <AuthForm title={t('login')} submit={t('login')} send={(f) => api('POST', '/login', f)}>
      <Field label={t('email')} name="email" type="email" autoComplete="email" autoFocus />
      <Field label={t('password')} name="password" type="password" autoComplete="current-password" />
    </AuthForm>
  )
}
