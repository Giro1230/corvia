import { cn } from '@/lib/utils'

/** "Corvia" with the desk lamp that marks live work across the app. */
export function Wordmark({ className }: { className?: string }) {
  return (
    <span className={cn('inline-flex items-center gap-2 font-semibold tracking-tight text-foreground', className)}>
      <span aria-hidden className="size-2.5 rounded-full bg-lamp shadow-[0_0_12px_2px] shadow-lamp/50" />
      Corvia
    </span>
  )
}
