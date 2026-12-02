// ponytail: route wrappers for screens not yet moved to features/ (W-2..W-4); deleted in W-5.
import type { ReactNode } from 'react'
import { useParams } from 'react-router'
import { Settings } from '@/Settings'
import { Skills } from '@/Skills'
import { Team } from '@/Team'
import { invalidate } from '@/lib/query'
import { useWorkspace } from './workspace'

function useLegacy() {
  const { base, office, offices, chooseOffice } = useWorkspace()
  return {
    base,
    office,
    offices,
    chooseOffice,
    reloadOffices: () => void invalidate(`${base}/offices`),
  }
}

// legacy.css applies only inside `.legacy`
const L = ({ children }: { children: ReactNode }) => <div className="legacy">{children}</div>

export function TeamPage() {
  return <L><Team {...useLegacy()} selected={useParams().name} /></L>
}
export function SkillsPage() {
  return <L><Skills base={useLegacy().base} selected={useParams().name} /></L>
}
export function SettingsPage() {
  return <L><Settings base={useLegacy().base} /></L>
}
