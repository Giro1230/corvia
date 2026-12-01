export type Workspace = { id: string; name: string; role: string }
export type Me = { id: string; email: string; name: string; workspaces: Workspace[] }

export class ApiError extends Error {
  status: number
  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}

export async function api<T>(method: string, path: string, body?: unknown): Promise<T> {
  const res = await fetch(`/api${path}`, {
    method,
    headers: body ? { 'content-type': 'application/json' } : undefined,
    body: body ? JSON.stringify(body) : undefined,
  })
  const data = res.status === 204 ? null : await res.json().catch(() => null)
  if (!res.ok) throw new ApiError(res.status, data?.error ?? res.statusText)
  return data as T
}

export type Agent = {
  name: string
  cli: string
  model: string | null
  description: string
  skills: string[]
  persona: string
  timeout_secs: number | null
  review: boolean
  version: number
}
export type Runner = {
  id: string
  name: string
  online: boolean
  last_seen: number | null
  info: { clis?: { name: string; version: string }[]; skills?: unknown[]; version?: string; projects?: { name: string; path: string; branch: string }[] }
}
export type Status =
  | 'queued'
  | 'running'
  | 'done'
  | 'failed'
  | 'review'
  | 'applying'
  | 'applied'
  | 'rejected'
  | 'canceled'
  | 'pr'
export type TaskRow = {
  id: string
  body: string
  status: Status
  project: string | null
  office: string | null
  created_at: number
  updated_at: number
  review_failed: boolean
  dismissed: boolean
  waiting_runner: boolean
}
export type Project = { runner_id: string; runner: string; online: boolean; name: string; path: string; branch: string }
export type Step = {
  idx: number
  agent_name: string
  agent_snapshot: Omit<Agent, 'version'> | null
  instruction: string
  output: string | null
  live: string | null
  status: 'running' | 'done' | 'failed'
  started_at: number
  finished_at: number | null
}
export type TaskDetail = {
  id: string
  body: string
  status: Status
  plan: string | null
  notice: string | null
  error: string | null
  runner: string | null
  project: string | null
  office: string | null
  branch: string | null
  base_branch: string | null
  diff_stat: string | null
  diff: string | null
  result: string | null
  pr_url: string | null
  review_failed: boolean
  created_at: number
  started_at: number | null
  finished_at: number | null
  steps: Step[]
  runs: { id: string; status: Status; created_at: number }[]
}

export type WorkspaceSkill = { name: string; description: string; body: string; source: string | null; updated_at: number }
export type InstalledSkill = { name: string; description: string; cli: string; runners: string[] }
export type Library = { workspace: WorkspaceSkill[]; installed: InstalledSkill[] }

export type Office = { id: string; name: string; template: string | null; agents: number }
export type Preset = { key: string; name: string; description: string; agents: string[] }
