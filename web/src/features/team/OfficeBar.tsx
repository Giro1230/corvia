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
import { t } from './texts'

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
        <SelectTrigger aria-label={t('officeSelect')} className="min-w-0 flex-1 font-semibold">
          <SelectValue placeholder={t('office')} />
        </SelectTrigger>
        <SelectContent>
          {offices?.map((o) => (
            <SelectItem key={o.id} value={o.id}>
              {o.name} <span className="text-muted-foreground">{t('members', { n: o.agents })}</span>
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="outline" size="icon" aria-label={t('officeMenu')}>
            <Ellipsis />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-44">
          <DropdownMenuItem onSelect={() => setMode('new')}>
            <Plus /> {t('newOffice')}
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => setMode('copy')}>
            <Copy /> {t('duplicate')}
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => setMode('rename')}>
            <Pencil /> {t('rename')}
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem onSelect={exportOffice}>
            <Download /> {t('export')}
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => file.current?.click()}>
            <Upload /> {t('import')}
          </DropdownMenuItem>
          {(offices?.length ?? 0) > 1 && (
            <>
              <DropdownMenuSeparator />
              <DropdownMenuItem variant="destructive" onSelect={() => setMode('delete')}>
                <Trash2 /> {t('delete')}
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
          title={t('deleteTitle', { name: office.name })}
          description={t('officeDeleteDesc')}
          action={t('delete')}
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
  const [name, setName] = useState(mode === 'rename' ? (office?.name ?? '') : mode === 'copy' ? t('copyName', { name: office?.name ?? '' }) : '')
  const [from, setFrom] = useState(mode === 'copy' ? `copy:${office?.id}` : 'preset:dev')
  const submit = (e: FormEvent) => {
    e.preventDefault()
    onSubmit(name.trim(), from)
  }
  const title = mode === 'rename' ? t('renameOffice') : mode === 'copy' ? t('duplicateOffice', { name: office?.name ?? '' }) : t('newOffice')

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-md">
        <form onSubmit={submit} className="grid gap-5">
          <DialogHeader>
            <DialogTitle>{title}</DialogTitle>
            {mode === 'new' && <DialogDescription>{t('newOfficeDesc')}</DialogDescription>}
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor="office-name">{t('name')}</Label>
            <Input id="office-name" required maxLength={40} value={name} onChange={(e) => setName(e.target.value)} autoFocus />
          </div>
          {mode === 'new' && (
            <div className="grid gap-2">
              <Label>{t('teamSetup')}</Label>
              <div className="grid gap-2" role="radiogroup" aria-label={t('teamSetup')}>
                {presets?.map((p) => (
                  <Choice key={p.key} value={`preset:${p.key}`} from={from} setFrom={setFrom} title={p.name}>
                    {p.description} · {p.agents.join(', ')}
                  </Choice>
                ))}
                <Choice value="empty:" from={from} setFrom={setFrom} title={t('emptyOffice')}>
                  {t('emptyOfficeDesc')}
                </Choice>
              </div>
            </div>
          )}
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              {t('cancel')}
            </Button>
            <Button type="submit" disabled={busy || !name.trim()}>
              {mode === 'rename' ? t('save') : t('create')}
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
