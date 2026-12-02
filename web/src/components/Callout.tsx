import type { ReactNode } from 'react'
import { cn } from '@/lib/utils'

const TONE = {
  info: 'border-line bg-shelf/60 text-foreground/90',
  warn: 'border-lamp/30 bg-lamp/5 text-lamp',
  error: 'border-alarm/30 bg-alarm/5 text-alarm',
  ok: 'border-mint/30 bg-mint/5 text-mint',
}

/** A short message in the page: notices, errors, results. */
export function Callout({ tone = 'info', children, className }: { tone?: keyof typeof TONE; children: ReactNode; className?: string }) {
  return (
    <div
      role={tone === 'error' ? 'alert' : 'status'}
      className={cn('rounded-lg border px-3.5 py-2.5 leading-relaxed [&_a]:underline', TONE[tone], className)}
    >
      {children}
    </div>
  )
}
