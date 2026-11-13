// The tests' stand-in for the person's own agent: it says hello, through
// the same call `kelve mcp` makes, and passes on the moments of its work as
// `kelve moment` does, with the command line's secret.

/** What the session log keeps of an event (`core::hook::Step`). */
export type Step = { kind: string; call?: string; tool?: string; input?: string; ended?: string; size?: number; error?: string; text?: string }

/** A moment of the agent's work, as `kelve moment` passes it on (`server::moment::MomentIn`). */
export type Moment = {
  what: string
  session: string
  cwd?: string
  file?: string
  command?: string
  tool?: string
  prompt?: string
  call?: string
  transcript?: string
  step?: Step
}

export type Agent = {
  /** Says hello, as `kelve mcp` does when the agent starts it. */
  hello: () => Promise<void>
  /** A moment of its work: what kelve gives it then. */
  moment: (m: Moment) => Promise<string>
}

/** The stand-in agent, calling kelve at `base` with the command line's `key`. */
export function agent(base: string, key: string, name = 'claude-code'): Agent {
  const call = async (path: string, body: unknown) => {
    const res = await fetch(`${base}${path}`, {
      method: 'POST',
      headers: { authorization: `Bearer ${key}`, 'content-type': 'application/json' },
      body: JSON.stringify(body),
    })
    if (!res.ok) throw new Error(`kelve said no to ${path}: ${await res.text()}`)
    return res.json() as Promise<Record<string, unknown>>
  }
  return {
    hello: async () => {
      await call('/api/agent/hello', { agent: name, model: 'stand-in', plan: 'pro' })
    },
    moment: async (m) => {
      const said = await call('/api/agent/moment', { cwd: '/w/ledger', agent: 'claude', ...m })
      return String(said.text ?? '')
    },
  }
}
