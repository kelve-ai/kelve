// The tests' stand-in for the person's own agent: it says hello, takes
// kelve's jobs and hands in answers, through the same calls `kelve mcp`
// makes, with the command line's secret. It answers from what's in each
// job, the way the browser tests need: not well, but always, and at once.

import * as loop from '../../dev/example/loop'

export type Job = { job: number; kind: string; about: string; material: Record<string, unknown>; waiting: number }

/** How the stand-in agent answers a job. */
export function answer(job: Job): unknown {
  switch (job.kind) {
    case 'debrief': return loop.debrief(job)
    case 'research': return loop.research(job)
    case 'explain': return loop.explain(job)
    case 'learn': return loop.learn(job)
    case 'signal': return loop.signal(job)
    case 'judge': return loop.judge()
    case 'draw': return loop.draw(job)
    case 'question': return loop.question(job)
    default: throw new Error(`a job the stand-in agent doesn't know: ${job.kind}`)
  }
}

export type Agent = {
  /** Says hello, as `kelve mcp` does when the agent starts it. */
  hello: () => Promise<void>
  /** Hands work over, as the `open` tool does: what kelve says back. */
  open: (what: Record<string, unknown>) => Promise<{ id: number; title: string; shown: boolean; debrief?: { debrief: number | null; due: boolean; reason: string; again: boolean } }>
  /**
   * Does kelve's work until there's none left: the jobs it was given. With
   * `until`, it stops at the first job of that kind, having taken it. With
   * `holding`, it goes on from a job it stopped at.
   */
  work: (opts?: { until?: string; holding?: Job }) => Promise<Job[]>
  /** What's kept for it, as `kelve kept` reads it. */
  kept: () => Promise<Array<{ id: number; kind: string; about: string }>>
  /** Says a run of a job it holds started or finished, as the `progress` tool does. */
  progress: (job: number, run: 'started' | 'finished') => Promise<void>
}

/**
 * The stand-in agent, calling kelve at `base` with the command line's `key`.
 * `answering` answers its jobs: the tests' own, or the example's agent's.
 */
export function agent(base: string, key: string, name = 'claude-code', answering: (job: Job) => unknown = answer): Agent {
  const caller = { agent: name, model: 'stand-in', plan: 'pro' }
  const call = async <T>(path: string, body: unknown): Promise<T> => {
    const res = await fetch(`${base}${path}`, {
      method: 'POST',
      headers: { authorization: `Bearer ${key}`, 'content-type': 'application/json' },
      body: JSON.stringify(body),
    })
    if (!res.ok) throw new Error(`kelve said no to ${path}: ${await res.text()}`)
    return (await res.json()) as T
  }
  return {
    hello: async () => {
      await call('/api/agent/hello', caller)
    },
    open: (what) => call('/api/agent/open', { ...caller, ...what }),
    kept: async () => {
      const res = await fetch(`${base}/api/agent/kept`, { headers: { authorization: `Bearer ${key}` } })
      if (!res.ok) throw new Error(`kelve said no to what's kept: ${await res.text()}`)
      return res.json()
    },
    progress: async (job, run) => {
      await call('/api/agent/progress', { ...caller, job, run })
    },
    work: async ({ until, holding } = {}) => {
      const given: Job[] = []
      // Some work is scheduled a moment ahead: kelve is asked again until
      // it's been quiet for a while.
      let quiet = 0
      // An answer taken comes back with the next job, already the agent's.
      let next: Job | null = holding ?? null
      while (quiet < 6) {
        if (given.length > 400) throw new Error('kelve’s work never stopped')
        const job: Job | null = next ?? (await call<Job | null>('/api/agent/next', caller))
        next = null
        if (!job) {
          quiet += 1
          await new Promise((done) => setTimeout(done, 400))
          continue
        }
        quiet = 0
        if (job.kind === until) return [...given, job]
        // A check's runs: prepared by kelve, each started as its own agent,
        // saying as each starts and finishes, as its instructions ask.
        let answered: unknown
        if (job.kind === 'compare') {
          const specs = await loop.prepared(() => call<{ runs: loop.RunSpec[] }>('/api/agent/check/prepare', { ...caller, job: job.job, runAs: 'claude' }))
          for (const _ of specs) await call('/api/agent/progress', { ...caller, job: job.job, run: 'started' })
          answered = await loop.runs(specs)
          for (const _ of specs) await call('/api/agent/progress', { ...caller, job: job.job, run: 'finished' })
        } else {
          answered = answering(job)
        }
        const handed: { taken: string; why?: string; next: Job | null } = await call('/api/agent/answer', { ...caller, job: job.job, answer: answered })
        if (handed.taken !== 'yes') throw new Error(`kelve didn’t take the answer to ${job.about}: ${handed.why}`)
        given.push(job)
        next = handed.next
      }
      return given
    },
  }
}
