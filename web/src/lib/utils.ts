import { clsx, type ClassValue } from 'clsx'
import { twMerge } from 'tailwind-merge'

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs))
}

export const firstLine = (s: string, max = 80) => s.split('\n')[0].slice(0, max)

/** "방금", "3분 전", … then a date. `epoch` is in seconds (server timestamps). */
export function ago(epoch: number) {
  const s = Math.round(Date.now() / 1000 - epoch)
  if (s < 60) return '방금'
  if (s < 3600) return `${Math.floor(s / 60)}분 전`
  if (s < 86400) return `${Math.floor(s / 3600)}시간 전`
  return new Date(epoch * 1000).toLocaleDateString()
}

export const dateTime = (epoch: number) => new Date(epoch * 1000).toLocaleString()

/** Seconds between two server timestamps, as "42초" / "3분 5초". */
export function took(from: number, to: number | null) {
  if (!to) return ''
  const s = Math.round(to - from)
  return s < 60 ? `${s}초` : `${Math.floor(s / 60)}분 ${s % 60}초`
}
