import { ArrowLeft, BookOpen, Download, Link2, Plus } from 'lucide-react'
import { useState, type FormEvent, type ReactNode } from 'react'
import { Link, useNavigate, useParams } from 'react-router'
import { useWorkspace } from '@/app/workspace'
import { Callout } from '@/components/Callout'
import { Confirm } from '@/components/Confirm'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import { api } from '@/lib/api'
import { useSend } from '@/lib/query'
import type { Library } from '@/lib/types'
import { ago, cn } from '@/lib/utils'
import { useLibrary, useSkill } from './api'

const GITHUB_SEARCH = 'https://github.com/search?q=path%3A**%2FSKILL.md&type=code'

type Draft = { name: string; description: string; body: string; source?: string | null; updated_at?: number }

/** Workspace skills (editable, sent to every runner) and skills installed on runners. */
export function SkillsPage() {
  const { name } = useParams()
  const { data: library } = useLibrary()

  return (
    <div className="lg:grid lg:grid-cols-[22rem_minmax(0,1fr)]">
      <aside
        className={cn(
          'grid content-start gap-4 p-4 lg:sticky lg:top-0 lg:h-svh lg:overflow-y-auto lg:border-r',
          name && 'hidden lg:grid',
        )}
      >
        <h2 className="px-2.5 text-xs font-medium text-muted-foreground">워크스페이스 스킬</h2>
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
                  {s.source && <Link2 className="size-3.5 shrink-0 text-muted-foreground" aria-label="GitHub에서 가져옴" />}
                  <span className="ml-auto shrink-0 text-xs text-muted-foreground">{ago(s.updated_at)}</span>
                </span>
                {s.description && <span className="truncate text-xs text-muted-foreground">{s.description}</span>}
              </Link>
            </li>
          ))}
          {library?.workspace.length === 0 && <li className="px-2.5 text-muted-foreground">아직 없습니다.</li>}
        </ul>
        <div className="grid grid-cols-2 gap-2">
          <Button variant="outline" asChild>
            <Link to="/skills/new">
              <Plus /> 새 스킬
            </Link>
          </Button>
          <Button variant="outline" asChild>
            <Link to="/skills/import">
              <Download /> 가져오기
            </Link>
          </Button>
        </div>
      </aside>

      <section className={cn('min-w-0', !name && 'hidden lg:block')}>
        {name && (
          <Link to="/skills" className="flex items-center gap-1.5 px-4 pt-4 text-muted-foreground hover:text-foreground lg:hidden">
            <ArrowLeft className="size-4" /> 스킬 목록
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
          <BookOpen className="size-5 text-muted-foreground" aria-hidden /> 스킬
        </h1>
        <p className="leading-relaxed text-muted-foreground">
          스킬은 에이전트 프롬프트에 붙는 지침 문서입니다. 팀 화면에서 팀원에게 배정합니다.{' '}
          <strong className="font-medium text-foreground">워크스페이스 스킬</strong>은 작업과 함께 러너로 보내져 어느 러너에서든 쓸 수
          있고, <strong className="font-medium text-foreground">러너에 설치된 스킬</strong>은 그 러너에서만 쓸 수 있습니다.
        </p>
      </header>
      <section aria-labelledby="installed-h" className="grid gap-3">
        <h2 id="installed-h" className="flex items-baseline gap-2 font-semibold">
          러너에 설치된 스킬 {library && <span className="text-xs font-normal text-muted-foreground">{library.installed.length}</span>}
        </h2>
        {library?.installed.length === 0 && <Callout>러너가 보고한 스킬이 없습니다.</Callout>}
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
      {!initial?.source && <h1 className="text-lg font-semibold">{isNew ? '새 스킬' : d.name}</h1>}
      {d.source && (
        <Callout tone="warn">
          GitHub에서 가져옴:{' '}
          <a href={d.source} target="_blank" rel="noreferrer noopener" className="break-all">
            {d.source}
          </a>
          <br />이 내용은 에이전트 프롬프트에 그대로 들어갑니다. 수상한 지시가 없는지 읽어 보고 저장하세요.
        </Callout>
      )}
      {isNew && (
        <div className="grid gap-2">
          <Label htmlFor="skill-name" className="flex items-baseline gap-2">
            이름 <span className="text-xs font-normal text-muted-foreground">영문 소문자 · 숫자 · - · _ (나중에 바꿀 수 없음)</span>
          </Label>
          <Input id="skill-name" required pattern="[a-z0-9_\-]{1,64}" value={d.name} onChange={(e) => set({ name: e.target.value })} />
        </div>
      )}
      <div className="grid gap-2">
        <Label htmlFor="skill-desc">설명</Label>
        <Input id="skill-desc" maxLength={300} value={d.description} onChange={(e) => set({ description: e.target.value })} />
      </div>
      <div className="grid gap-2">
        <Label htmlFor="skill-body" className="flex items-baseline gap-2">
          내용 <span className="text-xs font-normal text-muted-foreground">마크다운. 에이전트가 따를 규칙과 순서</span>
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
          {isNew ? '만들기' : '저장'}
        </Button>
        {saved && (
          <span role="status" className="text-xs text-mint">
            저장됨 · 다음 작업부터 적용
          </span>
        )}
        {!isNew && (
          <Confirm
            title={`${d.name} 스킬을 삭제할까요?`}
            description="이 스킬을 쓰는 팀원은 실행할 때 찾지 못해 실패합니다."
            action="삭제"
            danger
            onConfirm={() => send.mutate({ method: 'DELETE', path }, { onSuccess: () => navigate('/skills') })}
          >
            <Button type="button" variant="ghost" className="ml-auto text-alarm hover:text-alarm">
              삭제
            </Button>
          </Confirm>
        )}
      </div>
    </form>
  )
}

function Import() {
  const { base } = useWorkspace()
  const [url, setUrl] = useState('')
  const [preview, setPreview] = useState<Draft>()
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  const fetchPreview = async (e: FormEvent) => {
    e.preventDefault()
    setError('')
    setBusy(true)
    try {
      setPreview(await api<Draft>('POST', `${base}/skills/import`, { url }))
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }

  return (
    <Page>
      <header className="grid gap-1">
        <h1 className="text-lg font-semibold">GitHub에서 가져오기</h1>
        <p className="text-muted-foreground">
          문서(SKILL.md)만 가져오고 스크립트는 가져오지 않습니다.{' '}
          <a href={GITHUB_SEARCH} target="_blank" rel="noreferrer noopener" className="text-mint underline underline-offset-2">
            GitHub에서 스킬 찾아보기
          </a>
        </p>
      </header>
      <form onSubmit={fetchPreview} className="flex gap-2">
        <Label htmlFor="import-url" className="sr-only">
          SKILL.md 또는 스킬 폴더 주소
        </Label>
        <Input
          id="import-url"
          required
          value={url}
          placeholder="https://github.com/owner/repo/tree/main/skills/my-skill"
          onChange={(e) => setUrl(e.target.value)}
        />
        <Button type="submit" disabled={busy}>
          {busy ? '가져오는 중…' : '미리보기'}
        </Button>
      </form>
      {error && <Callout tone="error">{error}</Callout>}
      {preview && <SkillEditor key={preview.source ?? ''} initial={preview} />}
    </Page>
  )
}
