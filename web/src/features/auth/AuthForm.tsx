import { useMutation } from '@tanstack/react-query'
import type { FormEvent, InputHTMLAttributes, ReactNode } from 'react'
import { useLocation, useNavigate } from 'react-router'
import { LangSelect } from '@/components/LangSelect'
import { Wordmark } from '@/components/Wordmark'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { errorText } from '@/lib/api'
import { invalidate } from '@/lib/query'

/** Setup and login: one form, sent as JSON; on success the app loads the session. */
export function AuthForm({
  title,
  intro,
  submit,
  send,
  children,
}: {
  title: string
  intro?: ReactNode
  submit: string
  send: (fields: Record<string, string>) => Promise<unknown>
  children: ReactNode
}) {
  const navigate = useNavigate()
  const from = (useLocation().state as { from?: string } | null)?.from ?? '/' // back to where the session ran out
  const m = useMutation({
    mutationFn: send,
    onSuccess: async () => {
      await invalidate('/me')
      navigate(from, { replace: true })
    },
  })
  const onSubmit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault()
    m.mutate(Object.fromEntries(new FormData(e.currentTarget)) as Record<string, string>)
  }
  return (
    <main className="grid min-h-svh place-items-center px-4 py-12">
      <div className="w-full max-w-sm">
        <div className="mb-8 flex items-center justify-between">
          <Wordmark className="text-lg" />
          <LangSelect />
        </div>
        <form onSubmit={onSubmit} className="grid gap-5 rounded-xl border bg-card p-6">
          <div className="grid gap-1.5">
            <h1 className="text-xl font-semibold">{title}</h1>
            {intro && <p className="text-muted-foreground">{intro}</p>}
          </div>
          {children}
          {m.error && (
            <p role="alert" className="text-alarm">
              {errorText(m.error)}
            </p>
          )}
          <Button type="submit" size="lg" disabled={m.isPending}>
            {submit}
          </Button>
        </form>
      </div>
    </main>
  )
}

export function Field({ label, hint, ...input }: { label: string; hint?: string } & InputHTMLAttributes<HTMLInputElement>) {
  const id = `f-${input.name}`
  return (
    <div className="grid gap-2">
      <Label htmlFor={id}>{label}</Label>
      <Input id={id} required {...input} />
      {hint && <p className="text-xs text-muted-foreground">{hint}</p>}
    </div>
  )
}
