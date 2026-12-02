// What happened between two looks at a run's steps (the office activity's `steps`), as errands
// for the people in the scene: the one who finished hands the paper to the next one; a reviewer
// cheers a pass, shakes their head at a reject and hands the work back.

export type Step = { run: string; agent: string; done: boolean; verdict?: 'pass' | 'reject' | null }
export type Errand = { give: string } | { act: 'cheer' | 'shake' }

/** Who should do what, in order, going from `before` to `now`. The orchestrator hands out the first step. */
export function errands(before: Step[], now: Step[]): [string, Errand][] {
  const out: [string, Errand][] = []
  for (const run of new Set(now.map((s) => s.run))) {
    const steps = now.filter((s) => s.run === run)
    const was = before.filter((s) => s.run === run)
    steps.forEach((s, i) => {
      if (!was[i]) {
        const giver = i ? steps[i - 1].agent : 'orchestrator'
        if (giver !== s.agent) out.push([giver, { give: s.agent }])
      }
      if (s.done && !was[i]?.done && s.verdict) out.push([s.agent, { act: s.verdict === 'pass' ? 'cheer' : 'shake' }])
    })
  }
  return out
}
