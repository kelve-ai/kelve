// The agents connected, as the example's Settings shows them, with no
// server.

import type { AgentSettings } from '../api/types'

const EXAMPLE_SETTINGS: AgentSettings = {
  connected: [
    { agent: 'claude', name: 'Claude Code' },
    { agent: 'codex', name: 'Codex' },
  ],
  checkRuns: 'Claude Code',
  checkRunsCant: null,
}

/** Settings for the agents connected, as the example shows them. The same object each time, so the page settles. */
export const exampleSettings = (_as: string | null): AgentSettings => EXAMPLE_SETTINGS
