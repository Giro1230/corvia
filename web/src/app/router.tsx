import { createBrowserRouter, Navigate, useRouteError } from 'react-router'
import { Login } from '@/features/auth/Login'
import { Setup } from '@/features/auth/Setup'
import { Button } from '@/components/ui/button'
import { errorText } from '@/lib/api'
import { Layout } from './Layout'
import { RequireAuth } from './RequireAuth'

// Screens load on first visit (each brings its own chunk).
const page =
  <M extends Record<string, unknown>>(load: () => Promise<M>, name: keyof M) =>
  async () => ({ Component: (await load())[name] as React.ComponentType })
const legacy = (name: keyof typeof import('./legacy')) => async () => ({
  Component: (await import('./legacy'))[name],
})

export const router = createBrowserRouter([
  { path: '/setup', Component: Setup },
  { path: '/login', Component: Login },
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
          { path: 'team/:name?', lazy: legacy('TeamPage') },
          { path: 'skills/:name?', lazy: legacy('SkillsPage') },
          { path: 'settings', lazy: legacy('SettingsPage') },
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
      <h1 className="text-lg font-semibold">이 화면을 표시하지 못했습니다</h1>
      <p className="break-words text-muted-foreground">{errorText(error)}</p>
      <div>
        <Button variant="outline" onClick={() => location.reload()}>
          새로고침
        </Button>
      </div>
    </div>
  )
}
