import { clsx, type ClassValue } from 'clsx'
import { twMerge } from 'tailwind-merge'
import { lang, relative, texts } from './i18n'

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs))
}

export const firstLine = (s: string, max = 80) => s.split('\n')[0].slice(0, max)

/** "just now", "3 min ago", … then a date, in the current language. `epoch` is in seconds (server timestamps). */
export function ago(epoch: number) {
  const s = Math.round(Date.now() / 1000 - epoch)
  if (s < 86400) return relative(Math.max(0, s))
  return new Date(epoch * 1000).toLocaleDateString(lang())
}

export const dateTime = (epoch: number) => new Date(epoch * 1000).toLocaleString(lang())

const t = texts(
  { s: '{s}초', ms: '{m}분 {s}초' },
  { s: '{s}s', ms: '{m}m {s}s' },
  { s: '{s}秒', ms: '{m}分{s}秒' },
)

/** Seconds between two server timestamps, as "42s" / "3m 5s". */
export function took(from: number, to: number | null) {
  if (!to) return ''
  const s = Math.round(to - from)
  return s < 60 ? t('s', { s }) : t('ms', { m: Math.floor(s / 60), s: s % 60 })
}
