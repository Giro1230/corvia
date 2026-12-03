import { useEffect } from 'react'
import { Navigate, Outlet, useLocation } from 'react-router'
import { ApiError } from '@/lib/api'
import { lang, setLang } from '@/lib/i18n'
import { useApi } from '@/lib/query'
import type { Me } from '@/lib/types'
import { WorkspaceProvider } from './workspace'

/** Signed-in area. No session → /login, or /setup on a server with no users yet. */
export function RequireAuth() {
  const me = useApi<Me>('/me', { retry: false, staleTime: Infinity })
  const signedOut = me.error instanceof ApiError && me.error.status === 401
  const setup = useApi<{ needs_setup: boolean }>(signedOut ? '/setup' : null)
  const { pathname, search } = useLocation()
  // the account's language wins over this browser's
  const saved = me.data?.lang
  useEffect(() => {
    if (saved && saved !== lang()) setLang(saved)
  }, [saved])

  if (me.data) {
    return (
      <WorkspaceProvider me={me.data}>
        <Outlet />
      </WorkspaceProvider>
    )
  }
  if (me.error && !signedOut) throw me.error // shown by the route error screen
  if (setup.data) {
    // keep `?setup=<token>` from the first-run link
    const to = setup.data.needs_setup ? `/setup${search}` : '/login'
    return <Navigate to={to} replace state={{ from: pathname }} />
  }
  return null
}
