// What to say to your agent to have it do what's waiting.

/** What to say to your agent to have it do what's waiting. */
export const DO_WAITING = 'Do kelve’s jobs.'

/** How to start what's waiting, wherever something is asked of your agent. */
export const START_NOW = `To start now, tell it: ${DO_WAITING}`

/** What to give an agent left open, in Claude Code, to do kelve's jobs as
 *  they come: `kelve wait` ends when some are waiting, and says how to do
 *  them. The same words as `kelve wait --help` (crates/cli). */
export const AS_THEY_COME = 'Do kelve’s jobs as they come: run `kelve wait` in the background, and each time it ends, do what it says.'
