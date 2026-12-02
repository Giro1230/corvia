import { CornerDownLeft, SlidersHorizontal } from 'lucide-react'
import { useState, type FormEvent } from 'react'
import { useNavigate } from 'react-router'
import { useWorkspace } from '@/app/workspace'
import { Button } from '@/components/ui/button'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
import { useAgents } from '@/features/team/api'
import type { Override } from '@/lib/types'
import { useProjects, useTaskSend } from './api'

const NONE = 'none'
const CLIS = ['claude', 'codex', 'agy']
const TEAM = 'team' // keep the team's CLI

/** New task: what to do, which office, and optionally a project the agents may edit. */
export function Composer() {
  const { base, office, offices, chooseOffice } = useWorkspace()
  const { data: projects } = useProjects()
  const [body, setBody] = useState('')
  const [projectKey, setProjectKey] = useState(NONE) // "runner_id/name"
  const [tweaking, setTweaking] = useState(false)
  const [overrides, setOverrides] = useState<Record<string, Override>>({})
  const { data: team } = useAgents()
  const tweak = (name: string, patch: Override) => setOverrides({ ...overrides, [name]: { ...overrides[name], ...patch } })
  const tweaked = Object.values(overrides).filter((o) => o.cli || o.model).length
  const send = useTaskSend<{ id: string }>()
  const navigate = useNavigate()

  const submit = (e: FormEvent) => {
    e.preventDefault()
    if (!body.trim()) return
    const [runner_id, name] = projectKey.split('/')
    const project = projectKey === NONE ? undefined : { runner_id, name }
    send.mutate(
      { method: 'POST', path: `${base}/tasks`, body: { body, project, office: office?.id, overrides } },
      {
        onSuccess: ({ id }) => {
          setBody('')
          setOverrides({})
          setTweaking(false)
          navigate(`/tasks/${id}`)
        },
      },
    )
  }

  return (
    <form onSubmit={submit} className="grid gap-2 rounded-xl border bg-card p-3 focus-within:border-mint/40">
      <label htmlFor="task" className="sr-only">
        새 작업
      </label>
      <Textarea
        id="task"
        value={body}
        onChange={(e) => setBody(e.target.value)}
        placeholder="팀에게 맡길 일을 적어 주세요. 예: 섭씨→화씨 변환 함수를 짜고 리뷰해줘"
        rows={3}
        className="min-h-20 resize-none border-0 bg-transparent p-1 shadow-none focus-visible:ring-0 dark:bg-transparent"
        onKeyDown={(e) => {
          if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) e.currentTarget.form?.requestSubmit()
        }}
      />
      <div className="flex items-center gap-2">
        {(offices?.length ?? 0) > 1 && (
          <Select value={office?.id} onValueChange={chooseOffice}>
            <SelectTrigger size="sm" aria-label="맡길 오피스" className="min-w-0 shrink">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {offices?.map((o) => (
                <SelectItem key={o.id} value={o.id}>
                  {o.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        )}
        <Select value={projectKey} onValueChange={setProjectKey}>
          <SelectTrigger size="sm" aria-label="프로젝트" className="min-w-0 shrink">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={NONE}>프로젝트 없음 (답변만)</SelectItem>
            {projects?.map((p) => (
              <SelectItem key={`${p.runner_id}/${p.name}`} value={`${p.runner_id}/${p.name}`}>
                {p.name} · {p.runner}
                {p.online ? '' : ' (꺼짐)'}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <Button
          type="button"
          size="sm"
          variant={tweaked ? 'outline' : 'ghost'}
          aria-expanded={tweaking}
          aria-controls="overrides"
          onClick={() => setTweaking(!tweaking)}
          className="shrink-0"
        >
          <SlidersHorizontal /> 이번만{tweaked > 0 && ` ${tweaked}`}
        </Button>
        <Button type="submit" size="sm" className="ml-auto shrink-0" disabled={!body.trim() || send.isPending}>
          맡기기
          <kbd className="flex items-center gap-0.5 text-[0.7rem] opacity-70">
            ⌘<CornerDownLeft className="size-3" />
          </kbd>
        </Button>
      </div>
      {tweaking && (
        <fieldset id="overrides" className="grid gap-2 rounded-lg border bg-background/40 p-3">
          <legend className="px-1 text-xs text-muted-foreground">이 작업에만 쓸 CLI · 모델 (팀 설정은 그대로)</legend>
          {team?.map((a) => (
            <div key={a.name} className="grid grid-cols-[minmax(0,1fr)_8rem_9rem] items-center gap-2">
              <span className="truncate">{a.name}</span>
              <Select value={overrides[a.name]?.cli ?? TEAM} onValueChange={(v) => tweak(a.name, { cli: v === TEAM ? undefined : v })}>
                <SelectTrigger size="sm" aria-label={`${a.name} CLI`}>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value={TEAM}>{a.cli} (팀)</SelectItem>
                  {CLIS.filter((c) => c !== a.cli).map((c) => (
                    <SelectItem key={c} value={c}>
                      {c}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              <Input
                aria-label={`${a.name} 모델`}
                className="h-8"
                placeholder={overrides[a.name]?.cli ? 'CLI 기본 모델' : (a.model ?? 'CLI 기본 모델')}
                value={overrides[a.name]?.model ?? ''}
                onChange={(e) => tweak(a.name, { model: e.target.value || undefined })}
              />
            </div>
          ))}
        </fieldset>
      )}
      {projectKey !== NONE && (
        <p className="px-1 text-xs text-muted-foreground">
          에이전트가 별도 브랜치에서 코드를 고치고, 반영 전에 확인을 받습니다.
        </p>
      )}
    </form>
  )
}
