import type { Status } from '@/lib/types'

export const STATUS: Record<Status, string> = {
  queued: '대기',
  running: '실행 중',
  done: '완료',
  failed: '실패',
  review: '확인 대기',
  applying: '반영 중',
  applied: '반영 완료',
  rejected: '버림',
  canceled: '취소됨',
  pr: 'PR 생성됨',
}

/** Nothing changes in these without the user, so polling stops. */
export const SETTLED: Status[] = ['done', 'failed', 'review', 'applied', 'rejected', 'canceled', 'pr']
export const RERUNNABLE: Status[] = ['done', 'failed', 'applied', 'rejected', 'canceled', 'pr']
export const LIVE: Status[] = ['running', 'applying']

export const PR_CONFIRM =
  '이 브랜치를 러너 PC 저장소의 origin에 push하고 GitHub PR을 만듭니다. 저장소가 공개라면 누구나 볼 수 있습니다.'

/** Same rule as the runner's: a review passes when it starts with LGTM. */
export const passed = (review: string) =>
  review.trimStart().replace(/^[`*]+/, '').toUpperCase().startsWith('LGTM')
