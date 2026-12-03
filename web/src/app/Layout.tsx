import {
  BookOpen,
  Columns3,
  Inbox,
  LampDesk,
  ListTodo,
  LogOut,
  Menu,
  PanelLeftClose,
  PanelLeftOpen,
  Settings,
  Users,
  type LucideIcon,
} from 'lucide-react'
import { useState } from 'react'
import { Link, Outlet, useLocation, useNavigate } from 'react-router'
import { LangSelect } from '@/components/LangSelect'
import { useWidth } from '@/components/Resizer'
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
import { t } from './texts'

type Item = { to: string; label: 'tasks' | 'office' | 'board' | 'inbox' | 'team' | 'skills' | 'settings'; icon: LucideIcon; also?: string }

const NAV: Item[] = [
  { to: '/', label: 'tasks', icon: ListTodo, also: '/tasks' },
  { to: '/office', label: 'office', icon: LampDesk },
  { to: '/board', label: 'board', icon: Columns3 },
  { to: '/inbox', label: 'inbox', icon: Inbox },
  { to: '/team', label: 'team', icon: Users },
  { to: '/skills', label: 'skills', icon: BookOpen },
  { to: '/settings', label: 'settings', icon: Settings },
]

const MINI = 'corvia.nav.mini'

const isActive = (path: string, { to, also }: Item) =>
  to === '/' ? path === '/' || (!!also && path.startsWith(also)) : path === to || path.startsWith(`${to}/`)

/** Signed-in frame: sidebar on wide screens, a top bar with a slide-out menu on narrow ones. */
export function Layout() {
  const [open, setOpen] = useState(false)
  const [mini, setMini] = useState(() => localStorage.getItem(MINI) === '1')
  const toggle = () => {
    localStorage.setItem(MINI, mini ? '0' : '1')
    setMini(!mini)
  }
  const nav = useWidth({ key: 'nav', initial: 240, min: 200, max: 360 })
  const { ws } = useWorkspace()
  const { data: tasks } = useTasks()
  const waiting = tasks?.filter((t) => need(t)).length ?? 0

  return (
    <div
      className={cn('min-h-svh md:grid', mini ? 'md:grid-cols-[3.5rem_minmax(0,1fr)]' : 'md:grid-cols-[var(--w)_minmax(0,1fr)]')}
      style={nav.style}
    >
      <a
        href="#main"
        className="sr-only z-50 rounded-md bg-mint px-3 py-2 text-primary-foreground focus:not-sr-only focus:fixed focus:top-2 focus:left-2"
      >
        {t('skip')}
      </a>
      <aside className="sticky top-0 hidden h-svh border-r bg-desk/50 md:block">
        <Sidebar mini={mini} onToggle={toggle} />
        {!mini && nav.handle}
      </aside>
      <div className="min-w-0">
        <header className="sticky top-0 z-30 flex h-12 items-center gap-2 border-b bg-background/90 px-2 backdrop-blur md:hidden">
          <Sheet open={open} onOpenChange={setOpen}>
            <SheetTrigger asChild>
              <Button variant="ghost" size="icon" aria-label={t('openMenu')}>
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
              <SheetTitle className="sr-only">{t('menu', { ws: ws.name })}</SheetTitle>
              <Sidebar onNavigate={() => setOpen(false)} />
            </SheetContent>
          </Sheet>
          <Wordmark />
          <span className="flex-1" />
          {waiting > 0 && (
            <Button asChild variant="ghost" size="sm">
              <Link to="/inbox" aria-label={t('inboxWaiting', { n: waiting })}>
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

/** The menu. `mini`: icons only, with the names as tooltips. */
function Sidebar({ onNavigate, mini = false, onToggle }: { onNavigate?: () => void; mini?: boolean; onToggle?: () => void }) {
  const { me, ws, chooseWorkspace } = useWorkspace()
  const { pathname } = useLocation()
  const navigate = useNavigate()
  const { data: tasks } = useTasks()
  const { data: runners } = useRunners()
  const waiting = tasks?.filter((t) => need(t)).length ?? 0
  const running = tasks?.filter((t) => t.status === 'running' || t.status === 'applying').length ?? 0
  const online = runners?.filter((r) => r.online).length
  const runnerText = online === undefined ? t('runnersChecking') : online ? t('runnersOnline', { n: online }) : t('runnersNone')

  const logout = async () => {
    await api('POST', '/logout')
    queryClient.clear()
    navigate('/login', { replace: true })
  }
  const toggle = onToggle && (
    <Tip text={mini ? t('expand') : t('collapse')} side={mini ? 'right' : 'bottom'}>
      <Button variant="ghost" size="icon-sm" onClick={onToggle} aria-label={mini ? t('expand') : t('collapse')} aria-expanded={!mini}>
        {mini ? <PanelLeftOpen /> : <PanelLeftClose />}
      </Button>
    </Tip>
  )

  return (
    <div className={cn('flex h-full flex-col gap-6 p-3', mini && 'items-center px-2')}>
      {mini ? (
        <div className="grid justify-items-center gap-2 pt-2">
          <img src="/favicon.svg" alt="Corvia" className="size-8 [image-rendering:pixelated]" />
          {toggle}
        </div>
      ) : (
        <div className="grid gap-0.5 px-2 pt-2">
          <div className="flex items-center justify-between gap-2">
            <Wordmark className="text-base" />
            {toggle}
          </div>
          {me.workspaces.length > 1 ? (
            <Select value={ws.id} onValueChange={chooseWorkspace}>
              <SelectTrigger size="sm" aria-label={t('workspace')} className="ml-[10px] h-7 w-[calc(100%-10px)] border-0 px-2 text-xs text-muted-foreground shadow-none">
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
      )}

      <nav aria-label={t('main')} className="grid gap-0.5">
        {NAV.map((item) => {
          const active = isActive(pathname, item)
          const Icon = item.icon
          const live = item.to === '/' && running > 0
          const count = item.to === '/inbox' && waiting > 0
          const link = (
            <Link
              key={item.to}
              to={item.to}
              onClick={onNavigate}
              aria-current={active ? 'page' : undefined}
              aria-label={mini ? t(item.label) : undefined}
              className={cn(
                'relative flex h-9 items-center gap-3 rounded-md px-2.5 text-muted-foreground transition-colors hover:bg-shelf hover:text-foreground',
                mini && 'w-9 justify-center px-0',
                active && 'bg-shelf font-medium text-foreground',
              )}
            >
              <Icon className="size-4 shrink-0" aria-hidden />
              {mini ? (
                (live || count) && (
                  <span aria-hidden className={cn('absolute top-1.5 right-1.5 size-2 rounded-full', live ? 'animate-lamp bg-lamp' : 'bg-mint')} />
                )
              ) : (
                <>
                  <span className="flex-1">{t(item.label)}</span>
                  {live && (
                    <span className="flex items-center gap-1.5 text-xs text-lamp" aria-label={t('running', { n: running })}>
                      <span className="size-1.5 animate-lamp rounded-full bg-lamp" aria-hidden />
                      {running}
                    </span>
                  )}
                  {count && <Count n={waiting} />}
                </>
              )}
            </Link>
          )
          return mini ? (
            <Tip key={item.to} text={t(item.label)} side="right">
              {link}
            </Tip>
          ) : (
            link
          )
        })}
      </nav>

      <div className={cn('mt-auto grid gap-1 border-t pt-3', mini && 'justify-items-center')}>
        <Tip text={runnerText} side="right" off={!mini}>
          <Link
            to="/settings"
            onClick={onNavigate}
            aria-label={mini ? runnerText : undefined}
            className={cn(
              'flex items-center gap-2 rounded-md px-2.5 py-1.5 text-xs text-muted-foreground hover:bg-shelf hover:text-foreground',
              mini && 'size-9 justify-center p-0',
            )}
          >
            <span aria-hidden className={cn('size-2 rounded-full', online ? 'bg-mint' : online === 0 ? 'bg-alarm' : 'bg-line')} />
            {!mini && runnerText}
          </Link>
        </Tip>
        <div className={cn('flex items-center gap-2 px-2.5', mini && 'px-0')}>
          {!mini && (
            <>
              <span className="flex-1 truncate text-sm">{me.name}</span>
              <LangSelect />
            </>
          )}
          <Tip text={t('logout')} side={mini ? 'right' : 'top'}>
            <Button variant="ghost" size="icon-sm" onClick={logout} aria-label={t('logout')}>
              <LogOut />
            </Button>
          </Tip>
        </div>
      </div>
    </div>
  )
}

function Tip({ text, side, off, children }: { text: string; side: 'right' | 'bottom' | 'top'; off?: boolean; children: React.ReactElement }) {
  if (off) return children
  return (
    <Tooltip>
      <TooltipTrigger asChild>{children}</TooltipTrigger>
      <TooltipContent side={side}>{text}</TooltipContent>
    </Tooltip>
  )
}
