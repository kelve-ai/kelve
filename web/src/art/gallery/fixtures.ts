// What the gallery plays: a short session, the gallery's own copy, to show
// the art moving; a session comes from the agent's own record.

import type { Step } from '../index'

/** A short session: asked, read, a reminder from kelve, an edit, a test that fails, an edit, a pass, and the report. */
export const SESSION: Step[] = [
  { do: 'you' },
  { do: 'read', i: 2 },
  { do: 'think' },
  { do: 'kelve', then: { next: 'run', way: 'careful' } },
  { do: 'edit', slot: 1 },
  { do: 'run', lamps: 'ggr' },
  { do: 'edit', slot: 2 },
  { do: 'run', lamps: 'ggg' },
  { do: 'say', n: 2 },
]
