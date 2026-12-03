import { createBrowserRouter, Navigate, useRouteError } from 'react-router'
import { Login } from '@/features/auth/Login'
import { Setup } from '@/features/auth/Setup'
import { Invite } from '@/features/auth/Invite'
import { Button } from '@/components/ui/button'
import { errorText } from '@/lib/api'
import { Layout } from './Layout'
import { RequireAuth } from './RequireAuth'
import { t } from './texts'

// Screens load on first visit (each brings its own chunk).
const page =
  <M extends Record<string, unknown>>(load: () => Promise<M>, name: keyof M) =>
  async () => ({ Component: (await load())[name] as React.ComponentType })

export const router = createBrowserRouter([
  { path: '/setup', Component: Setup },
  { path: '/login', Component: Login },
  { path: '/invite/:token', Component: Invite },
  {
    Component: RequireAuth,
    ErrorBoundary: RouteError,
    children: [
      {
        Component: Layout,
        ErrorBoundary: RouteError,
        children: [
          { index: true, lazy: page(() => import('@/features/tasks/TasksPage'), 'TasksPage') },
          { path: 'tasks/:taskId', lazy: page(() => import('@/features/tasks/TasksPage'), 'TasksPage') },
          { path: 'office', lazy: page(() => import('@/features/office/OfficePage'), 'OfficePage') },
          { path: 'board', lazy: page(() => import('@/features/board/BoardPage'), 'BoardPage') },
          { path: 'inbox', lazy: page(() => import('@/features/inbox/InboxPage'), 'InboxPage') },
          { path: 'team/:name?', lazy: page(() => import('@/features/team/TeamPage'), 'TeamPage') },
          { path: 'skills/:name?', lazy: page(() => import('@/features/skills/SkillsPage'), 'SkillsPage') },
          { path: 'settings', lazy: page(() => import('@/features/settings/SettingsPage'), 'SettingsPage') },
          { path: '*', element: <Navigate to="/" replace /> },
        ],
      },
    ],
  },
])

/** A screen that crashed shows this instead of blanking the app. */
function RouteError() {
  const error = useRouteError()
  return (
    <div role="alert" className="mx-auto grid max-w-md gap-3 px-6 py-24 text-center">
      <h1 className="text-lg font-semibold">{t('crashed')}</h1>
      <p className="break-words text-muted-foreground">{errorText(error)}</p>
      <div>
        <Button variant="outline" onClick={() => location.reload()}>
          {t('reload')}
        </Button>
      </div>
    </div>
  )
}
