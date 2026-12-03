import type { TaskRow } from '@/lib/types'
import { t } from './texts'

/** Why a task needs the user, if it does. Derived from its latest run. */
export type Need = 'approve' | 'failed' | 'review_failed' | 'waiting_runner'

export function need(t: TaskRow): Need | null {
  if (t.status === 'review') return 'approve'
  if (t.status === 'queued' && t.waiting_runner) return 'waiting_runner'
  if (t.dismissed) return null
  if (t.status === 'failed') return 'failed'
  if (t.review_failed && (t.status === 'done' || t.status === 'applied')) return 'review_failed'
  return null
}

/** Read at render time (getters), so the current language is used. */
export const NEED_LABEL: Record<Need, string> = {
  get approve() {
    return t('need_approve')
  },
  get failed() {
    return t('need_failed')
  },
  get review_failed() {
    return t('need_review_failed')
  },
  get waiting_runner() {
    return t('need_waiting_runner')
  },
}
