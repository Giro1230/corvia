// The language pack: Korean, English, Japanese.
// Each feature keeps its own texts next to its code: `const t = texts({ko}, {en}, {ja})`, then
// `t('save')` or `t('count', { n: 3 })` while rendering. TypeScript makes every language carry
// every key. Changing the language re-mounts the app (main.tsx), so `t` simply reads the current one.
import { useSyncExternalStore } from 'react'

export const LANGS = { ko: '한국어', en: 'English', ja: '日本語' } as const
export type Lang = keyof typeof LANGS

const KEY = 'corvia.lang'
const isLang = (s: string | null | undefined): s is Lang => !!s && s in LANGS

function first(): Lang {
  const saved = localStorage.getItem(KEY)
  if (isLang(saved)) return saved
  for (const l of navigator.languages ?? [navigator.language]) {
    const two = l.slice(0, 2).toLowerCase()
    if (isLang(two)) return two
  }
  return 'en'
}

let current: Lang = first()
document.documentElement.lang = current
const listeners = new Set<() => void>()

export const lang = () => current

export function setLang(l: Lang) {
  current = l
  localStorage.setItem(KEY, l)
  document.documentElement.lang = l
  for (const f of listeners) f()
}

/** The current language; a component using it re-renders when it changes. */
export const useLang = () =>
  useSyncExternalStore(
    (f) => {
      listeners.add(f)
      return () => listeners.delete(f)
    },
    () => current,
  )

type Vars = Record<string, string | number>
/** A text, or a function for texts that change with a number (English plurals). */
export type Text = string | ((v: Vars) => string)

const fill = (s: string, v?: Vars) => (v ? s.replace(/\{(\w+)\}/g, (m, k: string) => (k in v ? String(v[k]) : m)) : s)

/** Texts in three languages; returns `t(key, vars?)` for the current one. `{name}` in a text is filled from `vars`. */
export function texts<const K extends string>(ko: Record<K, Text>, en: Record<K, Text>, ja: Record<K, Text>) {
  const all = { ko, en, ja }
  return (key: K, vars?: Vars) => {
    const x = all[current][key]
    return typeof x === 'function' ? x(vars ?? {}) : fill(x, vars)
  }
}

/** "just now", "3 min ago", … from the browser's own translations. */
export const relative = (seconds: number) => {
  const f = new Intl.RelativeTimeFormat(current, { numeric: 'auto', style: 'short' })
  if (seconds < 60) return f.format(0, 'second')
  if (seconds < 3600) return f.format(-Math.floor(seconds / 60), 'minute')
  return f.format(-Math.floor(seconds / 3600), 'hour')
}
