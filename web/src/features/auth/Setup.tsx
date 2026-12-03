import { api } from '@/lib/api'
import { AuthForm, Field } from './AuthForm'
import { t } from './texts'

/** First run: the admin account and first workspace. Needs the token from the server log. */
export function Setup() {
  const urlToken = new URLSearchParams(location.search).get('setup') ?? ''
  const send = async (f: Record<string, string>) => {
    await api('POST', '/setup', f)
    history.replaceState(null, '', '/') // drop the token from the address bar
  }
  return (
    <AuthForm title={t('setupTitle')} intro={t('setupIntro')} submit={t('create')} send={send}>
      <Field label={t('name')} name="name" autoComplete="name" autoFocus />
      <Field label={t('email')} name="email" type="email" autoComplete="email" />
      <Field label={t('password')} hint={t('min8')} name="password" type="password" minLength={8} autoComplete="new-password" />
      <Field label={t('workspaceName')} name="workspace" defaultValue="My Corvia" />
      {urlToken ? (
        <input type="hidden" name="token" value={urlToken} />
      ) : (
        <Field label={t('setupToken')} hint={t('setupTokenHint')} name="token" autoComplete="off" />
      )}
    </AuthForm>
  )
}
