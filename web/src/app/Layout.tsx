import {
  BookOpen,
  Columns3,
  Inbox,
  LampDesk,
  ListTodo,
  LogOut,
  Menu,
  Settings,
  Users,
  type LucideIcon,
} from 'lucide-react'
import { useState } from 'react'
import { Link, Outlet, useLocation, useNavigate } from 'react-router'
import { Wordmark } from '@/components/Wordmark'
import { Button } from '@/components/ui/button'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Sheet, SheetContent, SheetTitle, SheetTrigger } from '@/components/ui/sheet'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { useRunners } from '@/features/settings/api'
import { useTasks } from '@/features/tasks/api'
import { api } from '@/lib/api'
import { queryClient } from '@/lib/query'
import { cn } from '@/lib/utils'
import { need } from '@/features/inbox/need'
import { useWorkspace } from './workspace'

type Item = { to: string; label: string; icon: LucideIcon; also?: string }

const NAV: Item[] = [
  { to: '/', label: '작업', icon: ListTodo, also: '/tasks' },
  { to: '/office', label: '오피스', icon: LampDesk },
  { to: '/board', label: '보드', icon: Columns3 },
  { to: '/inbox', label: '수신함', icon: Inbox },
  { to: '/team', label: '팀', icon: Users },
  { to: '/skills', label: '스킬', icon: BookOpen },
  { to: '/settings', label: '설정', icon: Settings },
]

const isActive = (path: string, { to, also }: Item) =>
  to === '/' ? path === '/' || (!!also && path.startsWith(also)) : path === to || path.startsWith(`${to}/`)

/** Signed-in frame: sidebar on wide screens, a top bar with a slide-out menu on narrow ones. */
export function Layout() {
  const [open, setOpen] = useState(false)
  const { ws } = useWorkspace()
  const { data: tasks } = useTasks()
  const waiting = tasks?.filter((t) => need(t)).length ?? 0

  return (
    <div className="min-h-svh md:grid md:grid-cols-[15rem_minmax(0,1fr)]">
      <a
        href="#main"
        className="sr-only z-50 rounded-md bg-mint px-3 py-2 text-primary-foreground focus:not-sr-only focus:fixed focus:top-2 focus:left-2"
      >
        본문으로 건너뛰기
      </a>
      <aside className="sticky top-0 hidden h-svh border-r bg-desk/50 md:block">
        <Sidebar />
      </aside>
      <div className="min-w-0">
        <header className="sticky top-0 z-30 flex h-12 items-center gap-2 border-b bg-background/90 px-2 backdrop-blur md:hidden">
          <Sheet open={open} onOpenChange={setOpen}>
            <SheetTrigger asChild>
              <Button variant="ghost" size="icon" aria-label="메뉴 열기">
                <Menu />
              </Button>
            </SheetTrigger>
            <SheetContent
              side="left"
              className="w-64 p-0"
              // start on the current page's item, not the last button in the panel
              onOpenAutoFocus={(e) => {
                e.preventDefault()
                const panel = e.currentTarget as HTMLElement
                ;(panel.querySelector<HTMLElement>('nav [aria-current="page"]') ?? panel.querySelector<HTMLElement>('nav a'))?.focus()
              }}
            >
              <SheetTitle className="sr-only">{ws.name} 메뉴</SheetTitle>
              <Sidebar onNavigate={() => setOpen(false)} />
            </SheetContent>
          </Sheet>
          <Wordmark />
          <span className="flex-1" />
          {waiting > 0 && (
            <Button asChild variant="ghost" size="sm">
              <Link to="/inbox" aria-label={`수신함, 처리할 일 ${waiting}개`}>
                <Inbox />
                <Count n={waiting} />
              </Link>
            </Button>
          )}
        </header>
        <main id="main" tabIndex={-1} className="outline-none">
          <Outlet />
        </main>
      </div>
    </div>
  )
}

function Count({ n, className }: { n: number; className?: string }) {
  return (
    <span className={cn('min-w-5 rounded-full bg-mint px-1.5 text-center text-xs font-semibold leading-5 text-primary-foreground', className)}>
      {n}
    </span>
  )
}

function Sidebar({ onNavigate }: { onNavigate?: () => void }) {
  const { me, ws, chooseWorkspace } = useWorkspace()
  const { pathname } = useLocation()
  const navigate = useNavigate()
  const { data: tasks } = useTasks()
  const { data: runners } = useRunners()
  const waiting = tasks?.filter((t) => need(t)).length ?? 0
  const running = tasks?.filter((t) => t.status === 'running' || t.status === 'applying').length ?? 0
  const online = runners?.filter((r) => r.online).length

  const logout = async () => {
    await api('POST', '/logout')
    queryClient.clear()
    navigate('/login', { replace: true })
  }

  return (
    <div className="flex h-full flex-col gap-6 p-3">
      <div className="grid gap-0.5 px-2 pt-2">
        <Wordmark className="text-base" />
        {me.workspaces.length > 1 ? (
          <Select value={ws.id} onValueChange={chooseWorkspace}>
            <SelectTrigger size="sm" aria-label="워크스페이스" className="ml-[10px] h-7 w-[calc(100%-10px)] border-0 px-2 text-xs text-muted-foreground shadow-none">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {me.workspaces.map((w) => (
                <SelectItem key={w.id} value={w.id}>
                  {w.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        ) : (
          <span className="truncate pl-[18px] text-xs text-muted-foreground">{ws.name}</span>
        )}
      </div>

      <nav aria-label="메인" className="grid gap-0.5">
        {NAV.map((item) => {
          const active = isActive(pathname, item)
          const Icon = item.icon
          return (
            <Link
              key={item.to}
              to={item.to}
              onClick={onNavigate}
              aria-current={active ? 'page' : undefined}
              className={cn(
                'flex h-9 items-center gap-3 rounded-md px-2.5 text-muted-foreground transition-colors hover:bg-shelf hover:text-foreground',
                active && 'bg-shelf font-medium text-foreground',
              )}
            >
              <Icon className="size-4 shrink-0" aria-hidden />
              <span className="flex-1">{item.label}</span>
              {item.to === '/' && running > 0 && (
                <span className="flex items-center gap-1.5 text-xs text-lamp" aria-label={`${running}개 실행 중`}>
                  <span className="size-1.5 animate-lamp rounded-full bg-lamp" aria-hidden />
                  {running}
                </span>
              )}
              {item.to === '/inbox' && waiting > 0 && <Count n={waiting} />}
            </Link>
          )
        })}
      </nav>

      <div className="mt-auto grid gap-1 border-t pt-3">
        <Link
          to="/settings"
          onClick={onNavigate}
          className="flex items-center gap-2 rounded-md px-2.5 py-1.5 text-xs text-muted-foreground hover:bg-shelf hover:text-foreground"
        >
          <span
            aria-hidden
            className={cn('size-2 rounded-full', online ? 'bg-mint' : online === 0 ? 'bg-alarm' : 'bg-line')}
          />
          {online === undefined ? '러너 확인 중' : online ? `러너 ${online}개 연결됨` : '연결된 러너 없음'}
        </Link>
        <div className="flex items-center gap-2 px-2.5">
          <span className="flex-1 truncate text-sm">{me.name}</span>
          <Tooltip>
            <TooltipTrigger asChild>
              <Button variant="ghost" size="icon-sm" onClick={logout} aria-label="로그아웃">
                <LogOut />
              </Button>
            </TooltipTrigger>
            <TooltipContent>로그아웃</TooltipContent>
          </Tooltip>
        </div>
      </div>
    </div>
  )
}
