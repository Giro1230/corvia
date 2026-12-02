import type { TaskRow } from '@/lib/types'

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

export const NEED_LABEL: Record<Need, string> = {
  approve: '변경 승인 대기',
  failed: '실패',
  review_failed: '리뷰 미통과',
  waiting_runner: '러너 필요',
}
