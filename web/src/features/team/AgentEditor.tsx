import { ArrowLeft, Trash2 } from 'lucide-react'
import { useState, type FormEvent, type ReactNode } from 'react'
import { Link, useNavigate } from 'react-router'
import { useWorkspace } from '@/app/workspace'
import { AgentAvatar } from '@/components/AgentAvatar'
import { Callout } from '@/components/Callout'
import { Confirm } from '@/components/Confirm'
import { ModelInput } from '@/components/ModelInput'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import { Textarea } from '@/components/ui/textarea'
import { useRunners } from '@/features/settings/api'
import { useLibrary } from '@/features/skills/api'
import { useSend } from '@/lib/query'
import type { Agent } from '@/lib/types'
import { CharacterPicker } from '@/features/characters/CharacterPicker'
import { AgentHistory } from './AgentHistory'
import { useAgentsPath } from './api'
import { t } from './texts'

const CLIS = ['claude', 'codex', 'agy']
const BLANK: Agent = {
  name: '',
  cli: 'claude',
  model: null,
  description: '',
  skills: [],
  persona: '',
  version: 0,
  timeout_secs: null,
  review: false,
}

/** Edits one agent (or makes a new one). Saved settings apply from the next task on. */
export function AgentEditor({ initial }: { initial?: Agent }) {
  const isNew = !initial
  const { base } = useWorkspace()
  const [a, setA] = useState<Agent>(initial ?? BLANK)
  const [saved, setSaved] = useState(false)
  const list = useAgentsPath()!
  const one = useAgentsPath(a.name)!
  const navigate = useNavigate()
  const send = useSend<Agent>(`${base}/agents`, `${base}/offices`)
  const { data: runners } = useRunners()
  const { data: library } = useLibrary()

  const set = (patch: Partial<Agent>) => {
    setA({ ...a, ...patch })
    setSaved(false)
  }
  // workspace skills first: they go to every runner
  const skills = library && [
    ...library.workspace.map((s) => ({ name: s.name, description: s.description, tag: t('workspace') })),
    ...library.installed
      .filter((i) => !library.workspace.some((w) => w.name === i.name))
      .map((s) => ({ name: s.name, description: s.description, tag: `${s.cli} · ${s.runners.join(', ')}` })),
  ]
  const runnerClis = new Set(runners?.flatMap((r) => r.info.clis?.map((c) => c.name) ?? []))
  const cliMissing = runners && !runnerClis.has(a.cli)
  const known = new Set(skills?.map((s) => s.name))
  const missingSkills = a.skills.filter((s) => skills && !known.has(s))
  const toggleSkill = (name: string) =>
    set({ skills: a.skills.includes(name) ? a.skills.filter((s) => s !== name) : [...a.skills, name] })

  const save = (e: FormEvent) => {
    e.preventDefault()
    send.mutate(
      { method: isNew ? 'POST' : 'PUT', path: isNew ? list : one, body: a },
      {
        onSuccess: (res) => {
          setA(res)
          setSaved(true)
          if (isNew) navigate(`/team/${res.name}`)
        },
      },
    )
  }
  const remove = () => send.mutate({ method: 'DELETE', path: one }, { onSuccess: () => navigate('/team') })

  return (
    <form onSubmit={save} className="mx-auto grid max-w-3xl gap-6 px-4 py-6 lg:px-8">
      <Link to="/team" className="flex items-center gap-1.5 text-muted-foreground hover:text-foreground lg:hidden">
        <ArrowLeft className="size-4" /> {t('backToList')}
      </Link>
      <header className="flex items-center gap-3">
        <AgentAvatar name={a.name || '?'} cli={a.cli} className="size-10 text-base" />
        <div className="grid">
          <h1 className="text-lg font-semibold">{isNew ? t('newAgent') : a.name}</h1>
          {!isNew && <span className="text-xs text-muted-foreground">{t('versionN', { n: a.version })}</span>}
        </div>
      </header>

      {isNew && (
        <Field id="name" label={t('name')} hint={t('nameHint')}>
          <Input id="name" required pattern="[a-z0-9_\-]{1,32}" value={a.name} onChange={(e) => set({ name: e.target.value })} autoFocus />
        </Field>
      )}
      <Field id="description" label={t('description')} hint={t('descriptionHint')}>
        <Input id="description" maxLength={200} value={a.description} onChange={(e) => set({ description: e.target.value })} />
      </Field>

      <div className="grid gap-4 sm:grid-cols-3">
        <Field id="cli" label="CLI">
          <Select value={a.cli} onValueChange={(cli) => set({ cli, model: null })}>
            <SelectTrigger id="cli" className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {CLIS.map((c) => (
                <SelectItem key={c} value={c}>
                  {c}
                  {runners && !runnerClis.has(c) && <span className="text-muted-foreground"> ({t('notOnRunner')})</span>}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        <Field id="model" label={t('model')} hint={t('modelHint')}>
          <ModelInput cli={a.cli} id="model" placeholder={t('modelPlaceholder')} value={a.model ?? ''} onChange={(e) => set({ model: e.target.value || null })} />
        </Field>
        <Field id="timeout" label={t('timeoutSecs')} hint="10~3600">
          <Input
            id="timeout"
            type="number"
            min={10}
            max={3600}
            placeholder="300"
            value={a.timeout_secs ?? ''}
            onChange={(e) => set({ timeout_secs: e.target.value ? Number(e.target.value) : null })}
          />
        </Field>
      </div>
      {cliMissing && <Callout tone="warn">{t('cliMissing', { cli: a.cli })}</Callout>}

      <div className="flex items-start justify-between gap-4 rounded-xl border bg-card p-4">
        <div className="grid gap-1">
          <Label htmlFor="review">{t('reviewer')}</Label>
          <p className="text-xs text-muted-foreground">
            {t('reviewerHint')}
          </p>
        </div>
        <Switch id="review" checked={a.review} onCheckedChange={(review) => set({ review })} />
      </div>

      <fieldset className="grid gap-3">
        <legend className="mb-3 flex w-full items-baseline gap-2">
          <span className="font-medium">{t('skills')}</span>
          <span className="text-xs text-muted-foreground">{t('skillsHint')}</span>
          <Link to="/skills" className="ml-auto text-xs text-muted-foreground hover:text-foreground">
            {t('manageSkills')}
          </Link>
        </legend>
        {skills?.length === 0 && <p className="text-muted-foreground">{t('noSkills')}</p>}
        <div className="grid max-h-80 gap-1 overflow-y-auto rounded-xl border bg-card p-1.5 sm:grid-cols-2">
          {skills?.map((s) => (
            <label
              key={s.name}
              title={s.description}
              className="flex cursor-pointer items-start gap-2.5 rounded-lg px-2.5 py-2 hover:bg-shelf has-[[data-state=checked]]:bg-mint/5"
            >
              <Checkbox checked={a.skills.includes(s.name)} onCheckedChange={() => toggleSkill(s.name)} className="mt-0.5" />
              <span className="grid min-w-0">
                <span className="truncate">{s.name}</span>
                <span className="truncate text-xs text-muted-foreground">{s.tag}</span>
              </span>
            </label>
          ))}
        </div>
        {missingSkills.length > 0 && (
          <Callout tone="warn" className="flex flex-wrap items-center gap-2">
            {t('missingSkills', { list: missingSkills.join(', ') })}
            <Button type="button" size="xs" variant="outline" onClick={() => set({ skills: a.skills.filter((s) => known.has(s)) })}>
              {t('removeMissing')}
            </Button>
          </Callout>
        )}
      </fieldset>

      <section aria-labelledby="character-h" className="grid gap-3">
        <h2 id="character-h" className="flex items-baseline gap-2 font-medium">
          {t('character')} <span className="text-xs font-normal text-muted-foreground">{t('characterHint')}</span>
        </h2>
        <CharacterPicker name={a.name} value={a.character} onChange={(character) => set({ character })} />
      </section>

      <Field id="persona" label={t('persona')} hint={t('personaHint')}>
        <Textarea id="persona" required rows={12} value={a.persona} onChange={(e) => set({ persona: e.target.value })} className="min-h-48 leading-relaxed" />
      </Field>

      {!isNew && (
        <AgentHistory
          name={a.name}
          current={a.version}
          onRestored={(res) => {
            setA(res)
            setSaved(true)
          }}
        />
      )}

      <div className="sticky bottom-0 -mx-4 flex items-center gap-3 border-t bg-background/90 px-4 py-3 backdrop-blur lg:-mx-8 lg:px-8">
        <Button type="submit" disabled={send.isPending}>
          {isNew ? t('create') : t('save')}
        </Button>
        {saved && (
          <span role="status" className="text-xs text-mint">
            {t('saved')}
          </span>
        )}
        {!isNew && a.name !== 'orchestrator' && (
          <Confirm
            title={t('deleteTitle', { name: a.name })}
            description={t('agentDeleteDesc')}
            action={t('delete')}
            danger
            onConfirm={remove}
          >
            <Button type="button" variant="ghost" className="ml-auto text-alarm hover:text-alarm">
              <Trash2 /> {t('delete')}
            </Button>
          </Confirm>
        )}
      </div>
    </form>
  )
}

function Field({ id, label, hint, children }: { id: string; label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="grid content-start gap-2">
      <Label htmlFor={id} className="flex items-baseline gap-2">
        {label}
        {hint && <span className="text-xs font-normal text-muted-foreground">{hint}</span>}
      </Label>
      {children}
    </div>
  )
}
