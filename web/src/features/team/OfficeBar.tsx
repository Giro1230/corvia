import { Copy, Download, Ellipsis, Pencil, Plus, Trash2, Upload } from 'lucide-react'
import { useRef, useState, type FormEvent } from 'react'
import { useNavigate } from 'react-router'
import { useWorkspace } from '@/app/workspace'
import { Confirm } from '@/components/Confirm'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { api } from '@/lib/api'
import { useSend } from '@/lib/query'
import { cn } from '@/lib/utils'
import { usePresets } from './api'

type Mode = 'new' | 'copy' | 'rename' | 'delete' | null

/** Pick the office (team) being edited; create / rename / copy / export / import / delete it. */
export function OfficeBar() {
  const { base, office, offices, chooseOffice } = useWorkspace()
  const [mode, setMode] = useState<Mode>(null)
  const file = useRef<HTMLInputElement>(null)
  const navigate = useNavigate()
  // offices and their agents change together (counts, the chosen office's team)
  const send = useSend<{ id: string }>(`${base}/offices`, `${base}/agents`)

  const created = ({ id }: { id: string }) => {
    chooseOffice(id)
    setMode(null)
    navigate('/team')
  }

  const exportOffice = async () => {
    if (!office) return
    const data = await api('GET', `${base}/offices/${office.id}/export`)
    const url = URL.createObjectURL(new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' }))
    Object.assign(document.createElement('a'), { href: url, download: `${office.name}.corvia.json` }).click()
    URL.revokeObjectURL(url)
  }

  const importOffice = async (f?: File) => {
    if (!f) return
    let data: unknown
    try {
      data = JSON.parse(await f.text())
    } catch {
      data = null // the server explains what's wrong with it
    }
    send.mutate({ method: 'POST', path: `${base}/offices/import`, body: data }, { onSuccess: created })
  }

  return (
    <div className="flex items-center gap-1.5">
      <Select value={office?.id} onValueChange={(id) => (chooseOffice(id), navigate('/team'))}>
        <SelectTrigger aria-label="편집할 오피스" className="min-w-0 flex-1 font-semibold">
          <SelectValue placeholder="오피스" />
        </SelectTrigger>
        <SelectContent>
          {offices?.map((o) => (
            <SelectItem key={o.id} value={o.id}>
              {o.name} <span className="text-muted-foreground">{o.agents}명</span>
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="outline" size="icon" aria-label="오피스 메뉴">
            <Ellipsis />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-44">
          <DropdownMenuItem onSelect={() => setMode('new')}>
            <Plus /> 새 오피스
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => setMode('copy')}>
            <Copy /> 복제
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => setMode('rename')}>
            <Pencil /> 이름 바꾸기
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem onSelect={exportOffice}>
            <Download /> 내보내기
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => file.current?.click()}>
            <Upload /> 가져오기
          </DropdownMenuItem>
          {(offices?.length ?? 0) > 1 && (
            <>
              <DropdownMenuSeparator />
              <DropdownMenuItem variant="destructive" onSelect={() => setMode('delete')}>
                <Trash2 /> 삭제
              </DropdownMenuItem>
            </>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
      <input
        ref={file}
        type="file"
        accept=".json,application/json"
        className="hidden"
        onChange={(e) => {
          importOffice(e.target.files?.[0])
          e.target.value = ''
        }}
      />

      {(mode === 'new' || mode === 'copy' || mode === 'rename') && (
        <OfficeDialog
          key={mode}
          mode={mode}
          busy={send.isPending}
          onClose={() => setMode(null)}
          onSubmit={(name, from) => {
            if (mode === 'rename' && office) {
              send.mutate({ method: 'PUT', path: `${base}/offices/${office.id}`, body: { name } }, { onSuccess: () => setMode(null) })
              return
            }
            const [kind, value] = from.split(':')
            const body = kind === 'preset' ? { name, preset: value } : kind === 'copy' ? { name, copy_of: value } : { name }
            send.mutate({ method: 'POST', path: `${base}/offices`, body }, { onSuccess: created })
          }}
        />
      )}
      {office && (
        <Confirm
          open={mode === 'delete'}
          onOpenChange={(o) => !o && setMode(null)}
          title={`${office.name}을(를) 삭제할까요?`}
          description="오피스와 팀원 설정이 삭제됩니다. 지난 작업 기록은 남습니다."
          action="삭제"
          danger
          onConfirm={() =>
            send.mutate(
              { method: 'DELETE', path: `${base}/offices/${office.id}` },
              { onSuccess: () => (chooseOffice(''), navigate('/team')) },
            )
          }
        />
      )}
    </div>
  )
}

function OfficeDialog({
  mode,
  busy,
  onClose,
  onSubmit,
}: {
  mode: 'new' | 'copy' | 'rename'
  busy: boolean
  onClose: () => void
  onSubmit: (name: string, from: string) => void
}) {
  const { office } = useWorkspace()
  const { data: presets } = usePresets()
  const [name, setName] = useState(mode === 'rename' ? (office?.name ?? '') : mode === 'copy' ? `${office?.name} 복사본` : '')
  const [from, setFrom] = useState(mode === 'copy' ? `copy:${office?.id}` : 'preset:dev')
  const submit = (e: FormEvent) => {
    e.preventDefault()
    onSubmit(name.trim(), from)
  }
  const title = mode === 'rename' ? '오피스 이름 바꾸기' : mode === 'copy' ? `${office?.name} 복제` : '새 오피스'

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-md">
        <form onSubmit={submit} className="grid gap-5">
          <DialogHeader>
            <DialogTitle>{title}</DialogTitle>
            {mode === 'new' && <DialogDescription>오피스는 하나의 팀입니다. 프리셋으로 시작하고 팀 화면에서 바꿀 수 있습니다.</DialogDescription>}
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor="office-name">이름</Label>
            <Input id="office-name" required maxLength={40} value={name} onChange={(e) => setName(e.target.value)} autoFocus />
          </div>
          {mode === 'new' && (
            <div className="grid gap-2">
              <Label>팀 구성</Label>
              <div className="grid gap-2" role="radiogroup" aria-label="팀 구성">
                {presets?.map((p) => (
                  <Choice key={p.key} value={`preset:${p.key}`} from={from} setFrom={setFrom} title={p.name}>
                    {p.description} · {p.agents.join(', ')}
                  </Choice>
                ))}
                <Choice value="empty:" from={from} setFrom={setFrom} title="빈 오피스">
                  orchestrator만 두고 직접 채웁니다
                </Choice>
              </div>
            </div>
          )}
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              취소
            </Button>
            <Button type="submit" disabled={busy || !name.trim()}>
              {mode === 'rename' ? '저장' : '만들기'}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

function Choice({
  value,
  from,
  setFrom,
  title,
  children,
}: {
  value: string
  from: string
  setFrom: (v: string) => void
  title: string
  children: React.ReactNode
}) {
  const on = value === from
  return (
    <button
      type="button"
      role="radio"
      aria-checked={on}
      onClick={() => setFrom(value)}
      className={cn(
        'grid grid-cols-[1rem_minmax(0,1fr)] items-start gap-x-3 gap-y-0.5 rounded-lg border px-3 py-2.5 text-left hover:bg-shelf',
        on && 'border-mint/60 bg-mint/5 hover:bg-mint/10',
      )}
    >
      <span
        aria-hidden
        className={cn('row-span-2 mt-0.5 grid size-4 place-items-center rounded-full border', on ? 'border-mint' : 'border-muted-foreground/50')}
      >
        {on && <span className="size-2 rounded-full bg-mint" />}
      </span>
      <span className="font-medium">{title}</span>
      <span className="text-xs text-muted-foreground">{children}</span>
    </button>
  )
}
