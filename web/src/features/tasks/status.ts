import type { Status } from '@/lib/types'
import { t } from './texts'

/** A status label in the current language. */
export const statusLabel = (s: Status) => t(s)

/** Nothing changes in these without the user, so polling stops. */
export const SETTLED: Status[] = ['done', 'failed', 'review', 'applied', 'rejected', 'canceled', 'pr']
export const RERUNNABLE: Status[] = ['done', 'failed', 'applied', 'rejected', 'canceled', 'pr']
export const LIVE: Status[] = ['running', 'applying']

export const prConfirm = () => t('prConfirm')

/** Same rule as the runner's: a review passes when it starts with LGTM. */
export const passed = (review: string) =>
  review.trimStart().replace(/^[`*]+/, '').toUpperCase().startsWith('LGTM')
