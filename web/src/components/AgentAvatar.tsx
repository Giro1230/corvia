import { cliColor } from '@/lib/cli'
import { cn } from '@/lib/utils'

/** An agent's initial on its CLI's colour. */
export function AgentAvatar({ name, cli, className }: { name: string; cli?: string | null; className?: string }) {
  return (
    <span
      aria-hidden
      className={cn('grid size-7 shrink-0 place-items-center rounded-full text-xs font-bold text-ink', className)}
      style={{ background: cliColor(cli) }}
    >
      {name[0]?.toUpperCase()}
    </span>
  )
}
