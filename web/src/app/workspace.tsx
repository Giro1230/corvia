import { createContext, useContext, useState, type ReactNode } from 'react'
import { useApi } from '@/lib/query'
import type { Me, Office, Workspace } from '@/lib/types'
import { t } from './texts'

type Ctx = {
  me: Me
  ws: Workspace
  /** API prefix for this workspace: `/w/<id>` */
  base: string
  offices?: Office[]
  /** The office being edited / given new work, remembered per workspace. */
  office?: Office
  chooseOffice: (id: string) => void
  /** Switch to another workspace this user belongs to (remembered on this browser). */
  chooseWorkspace: (id: string) => void
}

const WorkspaceCtx = createContext<Ctx | null>(null)

const WS_KEY = 'corvia.workspace'

export function WorkspaceProvider({ me, children }: { me: Me; children: ReactNode }) {
  const [wsId, setWsId] = useState(() => localStorage.getItem(WS_KEY) ?? '')
  const ws = me.workspaces.find((w) => w.id === wsId) ?? me.workspaces[0]
  const chooseWorkspace = (id: string) => {
    localStorage.setItem(WS_KEY, id)
    setWsId(id)
  }
  if (!ws) return <NoWorkspace />
  return (
    <InWorkspace me={me} ws={ws} chooseWorkspace={chooseWorkspace}>
      {children}
    </InWorkspace>
  )
}

/** Signed in but in no workspace (left the last one): only an invite link brings them in. */
function NoWorkspace() {
  return (
    <main className="mx-auto grid max-w-md gap-2 px-6 py-24 text-center">
      <h1 className="text-lg font-semibold">{t('noWorkspace')}</h1>
      <p className="text-muted-foreground">{t('noWorkspaceHint')}</p>
    </main>
  )
}

function InWorkspace({
  me,
  ws,
  chooseWorkspace,
  children,
}: {
  me: Me
  ws: Workspace
  chooseWorkspace: (id: string) => void
  children: ReactNode
}) {
  const base = `/w/${ws.id}`
  const storeKey = `corvia.office.${ws.id}`
  const [officeId, setOfficeId] = useState(() => localStorage.getItem(storeKey) ?? '')
  const { data: offices } = useApi<Office[]>(`${base}/offices`)
  const office = offices?.find((o) => o.id === officeId) ?? offices?.[0]
  const chooseOffice = (id: string) => {
    localStorage.setItem(storeKey, id)
    setOfficeId(id)
  }
  return (
    <WorkspaceCtx.Provider value={{ me, ws, base, offices, office, chooseOffice, chooseWorkspace }}>{children}</WorkspaceCtx.Provider>
  )
}

export function useWorkspace() {
  const c = useContext(WorkspaceCtx)
  if (!c) throw new Error('useWorkspace outside WorkspaceProvider')
  return c
}
