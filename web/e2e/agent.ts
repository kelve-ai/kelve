// The tests' stand-in for the person's own agent: it runs kelve's hook,
// `kelve moment`, as each agent's hook does, with the event on standard
// input, on the tests' kelve's own store. The hook reads and writes the
// store itself, so this needs nothing of kelve's service.

import { spawnSync } from 'node:child_process'

/** What the hook printed, and how it ended. */
export type Said = { out: string; err: string; code: number }

export type Agent = {
  /** Runs kelve's hook on one of the agent's events, by the agent's name for it. */
  moment: (on: string, event: Record<string, unknown>) => Said
  /** A session starts and the person sends a message, as Claude Code's hook sees them. */
  starts: (session?: string) => void
}

/** The stand-in agent (`claude`, `codex`, …), running the `kelve` at `kelve` on the store in `dataDir`. */
export function agent(w: { kelve: string; dataDir: string; secretFile: string }, name = 'claude'): Agent {
  const moment = (on: string, event: Record<string, unknown>): Said => {
    const ran = spawnSync(w.kelve, ['moment', '--agent', name, '--on', on], {
      input: JSON.stringify(event),
      env: { ...process.env, KELVE_DATA: w.dataDir, KELVE_SECRET_FILE: w.secretFile, NO_COLOR: '1' },
      encoding: 'utf8',
    })
    return { out: ran.stdout.trim(), err: ran.stderr.trim(), code: ran.status ?? -1 }
  }
  return {
    moment,
    starts: (session = 'e2e') => {
      const at = { session_id: session, cwd: process.cwd() }
      moment('SessionStart', { ...at, hook_event_name: 'SessionStart', source: 'startup' })
      const said = moment('UserPromptSubmit', { ...at, hook_event_name: 'UserPromptSubmit', prompt: 'Add a --json flag to the list command' })
      if (said.code !== 0) throw new Error(`kelve's hook failed: ${said.err}`)
    },
  }
}
