import { useMutation } from '@tanstack/react-query'
import { useState, type FormEvent } from 'react'
import { useNavigate } from 'react-router'
import { useWorkspace } from '@/app/workspace'
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from '@/components/ui/alert-dialog'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { api, errorText } from '@/lib/api'
import { invalidate } from '@/lib/query'
import { t } from './texts'

/** Deleting the workspace (owners) or your own account. Each asks for something typed first. */
export function Danger() {
  const { base, ws, me } = useWorkspace()
  const navigate = useNavigate()
  const gone = async () => {
    localStorage.removeItem('corvia.workspace')
    await invalidate('/me')
    navigate('/', { replace: true })
  }
  return (
    <section aria-labelledby="danger-h" className="grid gap-3">
      <h2 id="danger-h" className="text-lg font-semibold">
        {t('deleteHeading')}
      </h2>
      <div className="divide-y rounded-xl border border-alarm/40 bg-card">
        {ws.role === 'owner' && (
          <Row
            title={t('deleteWs')}
            text={t('deleteWsText', { ws: ws.name })}
            label={t('wsName')}
            name="name"
            hint={ws.name}
            send={(f) => api('DELETE', base, f)}
            done={gone}
          />
        )}
        <Row
          title={t('deleteAccount')}
          text={t('deleteAccountText', { email: me.email })}
          label={t('password')}
          name="password"
          type="password"
          send={(f) => api('DELETE', '/me', f)}
          done={gone}
        />
      </div>
    </section>
  )
}

function Row({
  title,
  text,
  label,
  name,
  hint,
  type,
  send,
  done,
}: {
  title: string
  text: string
  label: string
  name: string
  hint?: string
  type?: string
  send: (f: Record<string, string>) => Promise<unknown>
  done: () => Promise<void>
}) {
  const [open, setOpen] = useState(false)
  const m = useMutation({ mutationFn: send, onSuccess: done })
  const onSubmit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault()
    m.mutate(Object.fromEntries(new FormData(e.currentTarget)) as Record<string, string>)
  }
  return (
    <div className="flex flex-wrap items-center gap-3 px-4 py-3">
      <span className="grid min-w-0 flex-1 gap-0.5">
        <span className="font-medium">{title}</span>
        <span className="text-sm text-muted-foreground">{text}</span>
      </span>
      <AlertDialog
        open={open}
        onOpenChange={(o) => {
          setOpen(o)
          m.reset()
        }}
      >
        <AlertDialogTrigger asChild>
          <Button variant="destructive" size="sm">
            {title}
          </Button>
        </AlertDialogTrigger>
        <AlertDialogContent>
          <form onSubmit={onSubmit} className="grid gap-4">
            <AlertDialogHeader>
              <AlertDialogTitle>{title}</AlertDialogTitle>
              <AlertDialogDescription>{text}</AlertDialogDescription>
            </AlertDialogHeader>
            <div className="grid gap-1.5">
              <Label htmlFor={`danger-${name}`}>
                {label}
                {hint && <span className="font-normal text-muted-foreground">{t('typeExactly', { hint })}</span>}
              </Label>
              <Input id={`danger-${name}`} name={name} type={type} required autoFocus autoComplete={type === 'password' ? 'current-password' : 'off'} />
            </div>
            {m.error && (
              <p role="alert" className="text-alarm">
                {errorText(m.error)}
              </p>
            )}
            <AlertDialogFooter>
              <AlertDialogCancel type="button">{t('cancel')}</AlertDialogCancel>
              <Button type="submit" variant="destructive" disabled={m.isPending}>
                {title}
              </Button>
            </AlertDialogFooter>
          </form>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}
