import { createContext, useContext, useState, type ReactNode } from 'react'
import { useApi } from '@/lib/query'
import type { Me, Office, Workspace } from '@/lib/types'

type Ctx = {
  me: Me
  ws: Workspace
  /** API prefix for this workspace: `/w/<id>` */
  base: string
  offices?: Office[]
  /** The office being edited / given new work, remembered per workspace. */
  office?: Office
  chooseOffice: (id: string) => void
}

const WorkspaceCtx = createContext<Ctx | null>(null)

export function WorkspaceProvider({ me, children }: { me: Me; children: ReactNode }) {
  // ponytail: first workspace only; a switcher when members can join several (Step 9)
  const ws = me.workspaces[0]
  const base = `/w/${ws.id}`
  const storeKey = `crew.office.${ws.id}`
  const [officeId, setOfficeId] = useState(() => localStorage.getItem(storeKey) ?? '')
  const { data: offices } = useApi<Office[]>(`${base}/offices`)
  const office = offices?.find((o) => o.id === officeId) ?? offices?.[0]
  const chooseOffice = (id: string) => {
    localStorage.setItem(storeKey, id)
    setOfficeId(id)
  }
  return (
    <WorkspaceCtx.Provider value={{ me, ws, base, offices, office, chooseOffice }}>{children}</WorkspaceCtx.Provider>
  )
}

export function useWorkspace() {
  const c = useContext(WorkspaceCtx)
  if (!c) throw new Error('useWorkspace outside WorkspaceProvider')
  return c
}
