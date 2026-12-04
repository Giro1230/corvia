import { ArrowLeft, BookOpen, Download, FolderSearch, Link2, Plus, Search, Star } from 'lucide-react'
import { useState, type FormEvent, type ReactNode } from 'react'
import { Link, useNavigate, useParams } from 'react-router'
import { useWorkspace } from '@/app/workspace'
import { Callout } from '@/components/Callout'
import { Confirm } from '@/components/Confirm'
import { useWidth } from '@/components/Resizer'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import { api } from '@/lib/api'
import { useSend } from '@/lib/query'
import type { Library } from '@/lib/types'
import { ago, cn } from '@/lib/utils'
import { useLibrary, useSkill } from './api'
import { t } from './texts'

const GITHUB_SEARCH = 'https://github.com/search?q=path%3A**%2FSKILL.md&type=code'

type Draft = { name: string; description: string; body: string; source?: string | null; updated_at?: number }

/** Workspace skills (editable, sent to every runner) and skills installed on runners. */
export function SkillsPage() {
  const list = useWidth({ key: 'skills', initial: 352, min: 260, max: 640, show: 'lg' })
  const { name } = useParams()
  const { data: library } = useLibrary()

  return (
    <div className="lg:relative lg:grid lg:grid-cols-[var(--w)_minmax(0,1fr)]" style={list.style}>
      {list.handle}
      <aside
        className={cn(
          'grid grid-cols-[minmax(0,1fr)] content-start gap-4 p-4 lg:sticky lg:top-0 lg:h-svh lg:overflow-y-auto lg:border-r',
          name && 'hidden lg:grid',
        )}
      >
        <h2 className="px-2.5 text-xs font-medium text-muted-foreground">{t('workspace_skills')}</h2>
        <ul className="grid gap-px">
          {library?.workspace.map((s) => (
            <li key={s.name}>
              <Link
                to={`/skills/${s.name}`}
                aria-current={s.name === name ? 'page' : undefined}
                className={cn('grid gap-0.5 rounded-lg px-2.5 py-2 hover:bg-shelf/70', s.name === name && 'bg-shelf')}
              >
                <span className="flex items-center gap-2">
                  <span className="truncate font-medium">{s.name}</span>
                  {s.source && <Link2 className="size-3.5 shrink-0 text-muted-foreground" aria-label={t('from_github')} />}
                  <span className="ml-auto shrink-0 text-xs text-muted-foreground">{ago(s.updated_at)}</span>
                </span>
                {s.description && <span className="truncate text-xs text-muted-foreground">{s.description}</span>}
              </Link>
            </li>
          ))}
          {library?.workspace.length === 0 && <li className="px-2.5 text-muted-foreground">{t('none_yet')}</li>}
        </ul>
        <div className="grid grid-cols-2 gap-2">
          <Button variant="outline" asChild>
            <Link to="/skills/new">
              <Plus /> {t('new_skill')}
            </Link>
          </Button>
          <Button variant="outline" asChild>
            <Link to="/skills/import">
              <Download /> {t('import')}
            </Link>
          </Button>
        </div>
      </aside>

      <section className={cn('min-w-0', !name && 'hidden lg:block')}>
        {name && (
          <Link to="/skills" className="flex items-center gap-1.5 px-4 pt-4 text-muted-foreground hover:text-foreground lg:hidden">
            <ArrowLeft className="size-4" /> {t('skill_list')}
          </Link>
        )}
        {name === 'new' ? (
          <Page>
            <SkillEditor key="new" />
          </Page>
        ) : name === 'import' ? (
          <Import />
        ) : name ? (
          <Page>
            <Existing key={name} name={name} />
          </Page>
        ) : (
          <Overview library={library} />
        )}
      </section>
    </div>
  )
}

function Page({ children }: { children: ReactNode }) {
  return <div className="mx-auto grid max-w-3xl gap-6 px-4 py-6 lg:px-8">{children}</div>
}

function Overview({ library }: { library?: Library }) {
  return (
    <Page>
      <header className="grid gap-2">
        <h1 className="flex items-center gap-2 text-lg font-semibold">
          <BookOpen className="size-5 text-muted-foreground" aria-hidden /> {t('skills')}
        </h1>
        <p className="leading-relaxed text-muted-foreground">
          {t('intro')}{' '}
          <strong className="font-medium text-foreground">{t('workspace_skills')}</strong>
          {t('intro_ws')}
          <strong className="font-medium text-foreground">{t('installed_skills')}</strong>
          {t('intro_installed')}
        </p>
      </header>
      <section aria-labelledby="installed-h" className="grid gap-3">
        <h2 id="installed-h" className="flex items-baseline gap-2 font-semibold">
          {t('installed_skills')} {library && <span className="text-xs font-normal text-muted-foreground">{library.installed.length}</span>}
        </h2>
        {library?.installed.length === 0 && <Callout>{t('none_reported')}</Callout>}
        <ul className="divide-y rounded-xl border bg-card">
          {library?.installed.map((s) => (
            <li key={`${s.cli}-${s.name}`} className="grid gap-1 px-4 py-3">
              <span className="flex items-baseline gap-2">
                <span className="font-medium">{s.name}</span>
                <span className="text-xs text-muted-foreground">
                  {s.cli} · {s.runners.join(', ')}
                </span>
              </span>
              <span className="line-clamp-2 text-xs leading-relaxed text-muted-foreground">{s.description}</span>
            </li>
          ))}
        </ul>
      </section>
    </Page>
  )
}

function Existing({ name }: { name: string }) {
  const { data: skill } = useSkill(name)
  return skill ? <SkillEditor initial={skill} /> : null
}

/** New skill, an import preview (not saved yet), or an existing one. */
function SkillEditor({ initial }: { initial?: Draft }) {
  const isNew = !initial?.updated_at
  const { base } = useWorkspace()
  const [d, setD] = useState<Draft>(initial ?? { name: '', description: '', body: '' })
  const [saved, setSaved] = useState(false)
  const navigate = useNavigate()
  const send = useSend(`${base}/skills`)
  const path = `${base}/skills/${encodeURIComponent(d.name)}`
  const set = (patch: Partial<Draft>) => {
    setD({ ...d, ...patch })
    setSaved(false)
  }
  const save = (e: FormEvent) => {
    e.preventDefault()
    if (isNew) send.mutate({ method: 'POST', path: `${base}/skills`, body: d }, { onSuccess: () => navigate(`/skills/${d.name}`) })
    else send.mutate({ method: 'PUT', path, body: d }, { onSuccess: () => setSaved(true) })
  }

  return (
    <form onSubmit={save} className="grid gap-5">
      {!initial?.source && <h1 className="text-lg font-semibold">{isNew ? t('new_skill') : d.name}</h1>}
      {d.source && (
        <Callout tone="warn">
          {t('imported_from')}{' '}
          <a href={d.source} target="_blank" rel="noreferrer noopener" className="break-all">
            {d.source}
          </a>
          <br />
          {t('imported_warn')}
        </Callout>
      )}
      {isNew && (
        <div className="grid gap-2">
          <Label htmlFor="skill-name" className="flex items-baseline gap-2">
            {t('name')} <span className="text-xs font-normal text-muted-foreground">{t('name_hint')}</span>
          </Label>
          <Input id="skill-name" required pattern="[a-z0-9_\-]{1,64}" value={d.name} onChange={(e) => set({ name: e.target.value })} />
        </div>
      )}
      <div className="grid gap-2">
        <Label htmlFor="skill-desc">{t('description')}</Label>
        <Input id="skill-desc" maxLength={300} value={d.description} onChange={(e) => set({ description: e.target.value })} />
      </div>
      <div className="grid gap-2">
        <Label htmlFor="skill-body" className="flex items-baseline gap-2">
          {t('body')} <span className="text-xs font-normal text-muted-foreground">{t('body_hint')}</span>
        </Label>
        <Textarea
          id="skill-body"
          required
          rows={18}
          value={d.body}
          onChange={(e) => set({ body: e.target.value })}
          className="min-h-80 font-mono text-[0.8rem] leading-relaxed"
        />
      </div>
      <div className="flex items-center gap-3">
        <Button type="submit" disabled={send.isPending}>
          {isNew ? t('create') : t('save')}
        </Button>
        {saved && (
          <span role="status" className="text-xs text-mint">
            {t('saved')}
          </span>
        )}
        {!isNew && (
          <Confirm
            title={t('delete_title', { name: d.name })}
            description={t('delete_desc')}
            action={t('delete')}
            danger
            onConfirm={() => send.mutate({ method: 'DELETE', path }, { onSuccess: () => navigate('/skills') })}
          >
            <Button type="button" variant="ghost" className="ml-auto text-alarm hover:text-alarm">
              {t('delete')}
            </Button>
          </Confirm>
        )}
      </div>
    </form>
  )
}

/** The preview opens below a long result list, so bring it into view. */
const reveal = (el: HTMLElement | null) => {
  el?.scrollIntoView()
}

function Import() {
  const { base } = useWorkspace()
  const [url, setUrl] = useState('')
  const [preview, setPreview] = useState<Draft>()
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  const load = async (address: string) => {
    setError('')
    setBusy(true)
    try {
      setPreview(await api<Draft>('POST', `${base}/skills/import`, { url: address }))
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }
  const fetchPreview = (e: FormEvent) => {
    e.preventDefault()
    load(url)
  }
  const pick = (address: string) => {
    setUrl(address)
    load(address)
  }

  return (
    <Page>
      <header className="grid gap-1">
        <h1 className="text-lg font-semibold">{t('import_title')}</h1>
        <p className="text-muted-foreground">
          {t('import_hint')}{' '}
          <a href={GITHUB_SEARCH} target="_blank" rel="noreferrer noopener" className="text-mint underline underline-offset-2">
            {t('browse_github')}
          </a>
        </p>
      </header>
      <form onSubmit={fetchPreview} className="flex gap-2">
        <Label htmlFor="import-url" className="sr-only">
          {t('url_label')}
        </Label>
        <Input
          id="import-url"
          required
          value={url}
          placeholder="https://github.com/owner/repo/tree/main/skills/my-skill"
          onChange={(e) => setUrl(e.target.value)}
        />
        <Button type="submit" disabled={busy}>
          {busy ? t('fetching') : t('preview')}
        </Button>
      </form>
      <GitHubSearch onPick={pick} busy={busy} />
      {error && <Callout tone="error">{error}</Callout>}
      {preview && (
        <div key={preview.source} ref={reveal} className="scroll-mt-4">
          <SkillEditor initial={preview} />
        </div>
      )}
    </Page>
  )
}

type Hit = { repo: string; skill?: string; installs?: number; path?: string; url?: string; description: string | null; stars?: number }

/** Finds skills through the server: by name in the skills.sh directory, or on GitHub if that fails.
 *  Picking one previews it; when its file isn't obvious, the repository's SKILL.md files are listed. */
function GitHubSearch({ onPick, busy }: { onPick: (url: string) => void; busy: boolean }) {
  const { base } = useWorkspace()
  const [q, setQ] = useState('')
  const [result, setResult] = useState<{ files: boolean; hits: Hit[] }>()
  const [inside, setInside] = useState<{ repo: string; files: Hit[] }>()
  const [error, setError] = useState('')
  const [searching, setSearching] = useState(false)

  const call = async <T,>(path: string, then: (r: T) => void) => {
    setError('')
    setSearching(true)
    try {
      then(await api<T>('GET', path))
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    } finally {
      setSearching(false)
    }
  }
  const search = (e: FormEvent) => {
    e.preventDefault()
    setInside(undefined)
    call<{ files: boolean; hits: Hit[] }>(`${base}/skills/search?q=${encodeURIComponent(q)}`, setResult)
  }
  const open = ({ repo, skill = '' }: Hit) =>
    call<Hit[]>(`${base}/skills/search/files?repo=${encodeURIComponent(repo)}&skill=${encodeURIComponent(skill)}`, (files) => {
      const sure = skill && (files.length === 1 || files[0]?.path?.split('/').at(-2) === skill)
      if (sure) onPick(files[0].url!)
      else setInside({ repo, files })
    })

  const fileRow = (h: Hit) => (
    <li key={h.url} className="flex items-center gap-3 px-4 py-2.5">
      <span className="grid min-w-0 flex-1">
        <span className="truncate">{h.path}</span>
        <span className="truncate text-xs text-muted-foreground">{h.repo}</span>
      </span>
      <Button type="button" size="xs" variant="outline" disabled={busy} onClick={() => onPick(h.url!)}>
        {t('preview')}
      </Button>
    </li>
  )

  return (
    <section aria-labelledby="gh-search-h" className="grid gap-3">
      <h2 id="gh-search-h" className="font-medium">
        {t('search_title')}
      </h2>
      <form onSubmit={search} className="flex gap-2" role="search">
        <Label htmlFor="gh-q" className="sr-only">
          {t('search_label')}
        </Label>
        <Input id="gh-q" required maxLength={100} value={q} placeholder={t('search_placeholder')} onChange={(e) => setQ(e.target.value)} />
        <Button type="submit" variant="outline" disabled={searching}>
          <Search /> {searching ? t('searching') : t('search')}
        </Button>
      </form>
      {error && <Callout tone="error">{error}</Callout>}
      {result && !result.files && !result.hits[0]?.skill && !inside && (
        <p className="text-xs text-muted-foreground">
          {t('repos_found')}
          <code>CORVIA_GITHUB_TOKEN</code>
          {t('token_after')}
        </p>
      )}
      {result && result.hits.length === 0 && <Callout>{t('no_results')}</Callout>}
      {inside ? (
        <div className="grid gap-2">
          <Button type="button" variant="ghost" size="sm" className="justify-self-start" onClick={() => setInside(undefined)}>
            <ArrowLeft /> {inside.repo}
          </Button>
          {inside.files.length === 0 ? (
            <Callout>{t('no_skill_md')}</Callout>
          ) : (
            <ul className="divide-y rounded-xl border bg-card">{inside.files.map(fileRow)}</ul>
          )}
        </div>
      ) : (
        result &&
        result.hits.length > 0 && (
          <ul className="divide-y rounded-xl border bg-card">
            {result.files
              ? result.hits.map(fileRow)
              : result.hits.map((h) => (
                  <li key={`${h.repo}/${h.skill}`} className="flex items-center gap-3 px-4 py-2.5">
                    <span className="grid min-w-0 flex-1">
                      <span className="flex items-center gap-2">
                        <span className="truncate font-medium">{h.skill ?? h.repo}</span>
                        {h.installs !== undefined && (
                          <span className="shrink-0 text-xs text-muted-foreground">{t('installs', { n: h.installs.toLocaleString() })}</span>
                        )}
                        {h.stars !== undefined && (
                          <span className="flex shrink-0 items-center gap-0.5 text-xs text-muted-foreground">
                            <Star className="size-3" aria-label={t('stars')} /> {h.stars}
                          </span>
                        )}
                      </span>
                      {(h.skill || h.description) && (
                        <span className="truncate text-xs text-muted-foreground">{h.skill ? h.repo : h.description}</span>
                      )}
                    </span>
                    <Button type="button" size="xs" variant="outline" disabled={searching || busy} onClick={() => open(h)}>
                      {h.skill ? t('preview') : <><FolderSearch /> {t('open')}</>}
                    </Button>
                  </li>
                ))}
          </ul>
        )
      )}
    </section>
  )
}
