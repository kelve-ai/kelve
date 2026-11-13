// The tests' stand-in for the person's own agent: it says hello, through
// the same call `kelve mcp` makes, with the command line's secret.

export type Agent = {
  /** Says hello, as `kelve mcp` does when the agent starts it. */
  hello: () => Promise<void>
}

/** The stand-in agent, calling kelve at `base` with the command line's `key`. */
export function agent(base: string, key: string, name = 'claude-code'): Agent {
  return {
    hello: async () => {
      const res = await fetch(`${base}/api/agent/hello`, {
        method: 'POST',
        headers: { authorization: `Bearer ${key}`, 'content-type': 'application/json' },
        body: JSON.stringify({ agent: name, model: 'stand-in', plan: 'pro' }),
      })
      if (!res.ok) throw new Error(`kelve said no to hello: ${await res.text()}`)
    },
  }
}
