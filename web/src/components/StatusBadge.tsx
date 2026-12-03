import { statusLabel } from '@/features/tasks/status'
import type { Status } from '@/lib/types'
import { cn } from '@/lib/utils'

type Tone = 'live' | 'yours' | 'bad' | 'ok' | 'quiet'

const TONE: Record<Status | 'running', Tone> = {
  queued: 'quiet',
  running: 'live',
  applying: 'live',
  review: 'yours',
  failed: 'bad',
  done: 'ok',
  applied: 'ok',
  pr: 'ok',
  rejected: 'quiet',
  canceled: 'quiet',
}

const TONE_CLASS: Record<Tone, string> = {
  live: 'border-lamp/40 bg-lamp/10 text-lamp',
  yours: 'border-mint/40 bg-mint/10 text-mint',
  bad: 'border-alarm/40 bg-alarm/10 text-alarm',
  ok: 'border-line text-foreground/80',
  quiet: 'border-line text-muted-foreground',
}

/** A pill with the state's colour; live states carry the pulsing lamp. */
export function Pill({ tone, children, className }: { tone: Tone; children: React.ReactNode; className?: string }) {
  return (
    <span
      className={cn(
        'inline-flex h-6 shrink-0 items-center gap-1.5 rounded-full border px-2.5 text-xs font-medium whitespace-nowrap',
        TONE_CLASS[tone],
        className,
      )}
    >
      {tone === 'live' && <span aria-hidden className="size-1.5 animate-lamp rounded-full bg-lamp" />}
      {children}
    </span>
  )
}

export function StatusBadge({ status, className }: { status: Status; className?: string }) {
  return (
    <Pill tone={TONE[status]} className={className}>
      {statusLabel(status)}
    </Pill>
  )
}

/** The small dot used in lists. */
export function StatusDot({ status }: { status: Status }) {
  const tone = TONE[status]
  return (
    <span
      aria-hidden
      className={cn(
        'inline-block size-2 shrink-0 rounded-full',
        tone === 'live' && 'animate-lamp bg-lamp shadow-[0_0_8px] shadow-lamp/60',
        tone === 'yours' && 'bg-mint',
        tone === 'bad' && 'bg-alarm',
        tone === 'ok' && 'bg-foreground/40',
        tone === 'quiet' && 'border border-muted-foreground/60',
      )}
    />
  )
}
