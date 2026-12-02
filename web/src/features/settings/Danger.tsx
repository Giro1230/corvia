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
        지우기
      </h2>
      <div className="divide-y rounded-xl border border-alarm/40 bg-card">
        {ws.role === 'owner' && (
          <Row
            title="워크스페이스 지우기"
            text={`${ws.name}의 팀 · 작업 · 실행 기록 · 스킬 · 러너 · 기록이 모두 지워지고 멤버 모두 접근을 잃습니다. 되돌릴 수 없습니다.`}
            label="워크스페이스 이름"
            name="name"
            hint={ws.name}
            send={(f) => api('DELETE', base, f)}
            done={gone}
          />
        )}
        <Row
          title="계정 지우기"
          text={`${me.email} 계정과 혼자 있는 워크스페이스가 지워집니다. 다른 워크스페이스에 남긴 작업은 이름 없이 남고, 내가 연결한 러너는 끊깁니다. 다른 멤버가 있는 워크스페이스의 마지막 소유자라면 먼저 다른 사람을 소유자로 정하세요.`}
          label="비밀번호"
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
                {hint && <span className="font-normal text-muted-foreground"> ({hint}을(를) 그대로 입력)</span>}
              </Label>
              <Input id={`danger-${name}`} name={name} type={type} required autoFocus autoComplete={type === 'password' ? 'current-password' : 'off'} />
            </div>
            {m.error && (
              <p role="alert" className="text-alarm">
                {errorText(m.error)}
              </p>
            )}
            <AlertDialogFooter>
              <AlertDialogCancel type="button">취소</AlertDialogCancel>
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
