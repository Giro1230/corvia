import { useId, type ComponentProps } from 'react'
import { Input } from '@/components/ui/input'
import { useRunners } from '@/features/settings/api'

/** A model name: pick one the runners' CLI reported, or type any other. */
export function ModelInput({ cli, ...props }: { cli: string } & ComponentProps<typeof Input>) {
  const list = useId()
  const { data: runners } = useRunners()
  const models = new Set(runners?.flatMap((r) => r.info.clis?.find((c) => c.name === cli)?.models ?? []))
  return (
    <>
      <Input list={list} autoComplete="off" {...props} />
      <datalist id={list}>
        {[...models].map((m) => (
          <option key={m} value={m} />
        ))}
      </datalist>
    </>
  )
}
