// The agents connected, as the example's Settings shows them, with no
// server.

import type { AgentSettings } from '../api/types'

const EXAMPLE_SETTINGS: AgentSettings = {
  connected: [
    { agent: 'claude', name: 'Claude Code', on: true, works: 'works best' },
    { agent: 'codex', name: 'Codex', on: true, works: 'lines at most moments' },
  ],
  startAgent: true,
}

/** Settings for the agents connected, as the example shows them. The same object each time, so the page settles. */
export const exampleSettings = (_as: string | null): AgentSettings => EXAMPLE_SETTINGS
