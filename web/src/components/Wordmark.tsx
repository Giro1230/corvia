import { cn } from '@/lib/utils'

/** "Corvia" with the crow; its eye is the lamp that marks live work across the app. */
export function Wordmark({ className }: { className?: string }) {
  return (
    <span className={cn('inline-flex items-center gap-2 font-semibold tracking-tight text-foreground', className)}>
      <img src="/favicon.svg" alt="" className="size-6 [image-rendering:pixelated]" />
      Corvia
    </span>
  )
}
