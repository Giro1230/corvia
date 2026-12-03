import { Plus, Trash2, X } from 'lucide-react'
import { useWorkspace } from '@/app/workspace'
import { Callout } from '@/components/Callout'
import { LangSelect } from '@/components/LangSelect'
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
import { t } from './texts'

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
          <h1 className="text-lg font-semibold">{t('runners')}</h1>
          <p className="max-w-prose leading-relaxed text-muted-foreground">
            {t('runnersIntro')}
          </p>
        </div>
        <Button onClick={() => pair.mutate({ method: 'POST', path: `${base}/runners/pairing` })} disabled={pair.isPending}>
          <Plus /> {t('connect')}
        </Button>
      </header>

      {code && (
        <section aria-label={t('pairHow')} className="relative grid gap-3 rounded-xl border border-mint/40 bg-mint/5 p-4">
          <Button variant="ghost" size="icon-sm" className="absolute top-2 right-2" aria-label={t('close')} onClick={() => pair.reset()}>
            <X />
          </Button>
          <p>{t('pairRun')}</p>
          <Command text={`corvia runner login ${location.origin} ${code}\ncorvia runner install`} />
          <p className="text-xs text-muted-foreground">
            {t('pairInstall')} <code className="font-mono break-all">curl -fsSL https://raw.githubusercontent.com/Giro1230/corvia/main/install.sh | sh</code>
          </p>
        </section>
      )}

      {runners?.length === 0 && !code && <Callout>{t('noRunners')}</Callout>}
      <ul className="grid gap-3">
        {runners?.map((r) => (
          <RunnerCard key={r.id} runner={r} />
        ))}
      </ul>

      <details className="rounded-xl border bg-card">
        <summary className="cursor-pointer px-4 py-3 font-medium select-none">{t('projectsSummary')}</summary>
        <div className="grid gap-3 border-t px-4 py-3">
          <p className="leading-relaxed text-muted-foreground">
            {t('projectsBefore')}
            <code className="font-mono">corvia/…</code>
            {t('projectsAfter')}
          </p>
          <Command text={`corvia runner project add ~/code/my-app`} />
        </div>
      </details>

      <section aria-labelledby="lang-h" className="flex flex-wrap items-center gap-3 rounded-xl border bg-card px-4 py-3">
        <div className="grid flex-1 gap-1">
          <h2 id="lang-h" className="font-medium">
            {t('lang')}
          </h2>
          <p className="max-w-prose text-muted-foreground">{t('langText')}</p>
        </div>
        <LangSelect plain className="w-36" />
      </section>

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
          {r.online ? t('connected') : t('offline', { when: r.last_seen ? ago(r.last_seen) : t('none') })}
          {r.info.version && ` · v${r.info.version}`}
        </span>
        <Confirm
          title={t('removeRunnerTitle', { name: r.name })}
          description={t('removeRunnerDesc')}
          action={t('remove')}
          danger
          onConfirm={() => remove.mutate({ method: 'DELETE', path: `${base}/runners/${r.id}` })}
        >
          <Button variant="ghost" size="icon-sm" className="ml-auto text-muted-foreground hover:text-alarm" aria-label={t('removeRunnerAria', { name: r.name })}>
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
        <dt className="text-muted-foreground">{t('projects')}</dt>
        <dd className="grid gap-1">
          {projects.length === 0 && <span className="text-muted-foreground">{t('none')}</span>}
          {projects.map((p) => (
            <span key={p.name} className="min-w-0">
              <span className="font-medium">{p.name}</span>{' '}
              <span className="text-xs text-muted-foreground">
                {p.branch} · <span className="break-all font-mono">{p.path}</span>
              </span>
            </span>
          ))}
        </dd>
        <dt className="text-muted-foreground">{t('skillsInstalled')}</dt>
        <dd>{t('skillCount', { n: r.info.skills?.length ?? 0 })}</dd>
      </dl>
    </li>
  )
}
