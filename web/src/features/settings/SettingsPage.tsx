import { Plus, Trash2, X } from 'lucide-react'
import { useWorkspace } from '@/app/workspace'
import { Callout } from '@/components/Callout'
import { Confirm } from '@/components/Confirm'
import { Button } from '@/components/ui/button'
import { cliColor } from '@/lib/cli'
import { useSend } from '@/lib/query'
import type { Runner } from '@/lib/types'
import { ago, cn } from '@/lib/utils'
import { useRunners } from './api'
import { Command } from './Command'
import { Members } from './Members'
import { Audit } from './Audit'
import { Danger } from './Danger'

/** Runners: the PCs that run claude · codex · agy for this workspace. */
export function SettingsPage() {
  const { base } = useWorkspace()
  const { data: runners } = useRunners(3000)
  const pair = useSend<{ code: string }>()
  const code = pair.data?.code

  return (
    <div className="mx-auto grid max-w-3xl gap-6 px-4 py-6 lg:px-8">
      <header className="flex flex-wrap items-start gap-3">
        <div className="grid flex-1 gap-1">
          <h1 className="text-lg font-semibold">러너</h1>
          <p className="max-w-prose leading-relaxed text-muted-foreground">
            러너는 내 PC에서 claude · codex · agy를 실행하는 프로그램입니다. 내 로그인 그대로 쓰고, 코드는 PC 밖으로 나가지 않습니다.
          </p>
        </div>
        <Button onClick={() => pair.mutate({ method: 'POST', path: `${base}/runners/pairing` })} disabled={pair.isPending}>
          <Plus /> 러너 연결
        </Button>
      </header>

      {code && (
        <section aria-label="러너 연결 방법" className="relative grid gap-3 rounded-xl border border-mint/40 bg-mint/5 p-4">
          <Button variant="ghost" size="icon-sm" className="absolute top-2 right-2" aria-label="닫기" onClick={() => pair.reset()}>
            <X />
          </Button>
          <p>러너를 연결할 PC의 터미널에서 실행하세요. 코드는 10분 동안 한 번만 쓸 수 있습니다.</p>
          <Command text={`corvia runner login ${location.origin} ${code}\ncorvia runner`} />
          <p className="text-xs text-muted-foreground">
            corvia가 없다면 Corvia 소스 폴더에서 먼저 설치: <code className="font-mono">cargo install --path crates/corvia</code>
          </p>
        </section>
      )}

      {runners?.length === 0 && !code && <Callout>아직 연결된 러너가 없습니다. 오른쪽 위 버튼으로 연결하세요.</Callout>}
      <ul className="grid gap-3">
        {runners?.map((r) => (
          <RunnerCard key={r.id} runner={r} />
        ))}
      </ul>

      <details className="rounded-xl border bg-card">
        <summary className="cursor-pointer px-4 py-3 font-medium select-none">에이전트가 코드를 고칠 프로젝트 등록하기</summary>
        <div className="grid gap-3 border-t px-4 py-3">
          <p className="leading-relaxed text-muted-foreground">
            러너 PC에서 git 저장소를 등록하고 러너를 다시 켭니다. 등록한 폴더만 수정할 수 있고, 작업마다 별도 브랜치(
            <code className="font-mono">corvia/…</code>)에서 고친 뒤 확인을 받아 반영합니다.
          </p>
          <Command text={`corvia runner project add ~/code/my-app\ncorvia runner`} />
        </div>
      </details>

      <Members />
      <Audit />
      <Danger />
    </div>
  )
}

function RunnerCard({ runner: r }: { runner: Runner }) {
  const { base } = useWorkspace()
  const remove = useSend(`${base}/runners`)
  const projects = r.info.projects ?? []

  return (
    <li className="grid gap-4 rounded-xl border bg-card p-4">
      <div className="flex items-center gap-3">
        <span aria-hidden className={cn('size-2.5 rounded-full', r.online ? 'bg-mint shadow-[0_0_8px] shadow-mint/60' : 'bg-line')} />
        <strong className="font-semibold">{r.name}</strong>
        <span className="text-xs text-muted-foreground">
          {r.online ? '연결됨' : `끊김 · 마지막 ${r.last_seen ? ago(r.last_seen) : '없음'}`}
          {r.info.version && ` · v${r.info.version}`}
        </span>
        <Confirm
          title={`러너 ${r.name}을(를) 제거할까요?`}
          description="그 PC는 다시 로그인해야 작업을 받습니다."
          action="제거"
          danger
          onConfirm={() => remove.mutate({ method: 'DELETE', path: `${base}/runners/${r.id}` })}
        >
          <Button variant="ghost" size="icon-sm" className="ml-auto text-muted-foreground hover:text-alarm" aria-label={`${r.name} 제거`}>
            <Trash2 />
          </Button>
        </Confirm>
      </div>

      <dl className="grid gap-x-6 gap-y-3 text-sm sm:grid-cols-[8rem_minmax(0,1fr)]">
        <dt className="text-muted-foreground">CLI</dt>
        <dd className="flex flex-wrap gap-1.5">
          {(r.info.clis ?? []).map((c) => (
            <span key={c.name} title={c.version} className="inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs">
              <span aria-hidden className="size-2 rounded-full" style={{ background: cliColor(c.name) }} />
              {c.name}
              <span className="text-muted-foreground">{c.version.match(/\d+(\.\d+)+/)?.[0]}</span>
            </span>
          ))}
        </dd>
        <dt className="text-muted-foreground">프로젝트</dt>
        <dd className="grid gap-1">
          {projects.length === 0 && <span className="text-muted-foreground">없음</span>}
          {projects.map((p) => (
            <span key={p.name} className="min-w-0">
              <span className="font-medium">{p.name}</span>{' '}
              <span className="text-xs text-muted-foreground">
                {p.branch} · <span className="break-all font-mono">{p.path}</span>
              </span>
            </span>
          ))}
        </dd>
        <dt className="text-muted-foreground">설치된 스킬</dt>
        <dd>{r.info.skills?.length ?? 0}개</dd>
      </dl>
    </li>
  )
}
