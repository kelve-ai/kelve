// What to say to your agent to have it do what's waiting.

/** What to say to your agent to have it do what's waiting. */
export const DO_WAITING = 'Do kelve’s jobs.'

/** How to start what's waiting, wherever something is asked of your agent. */
export const START_NOW = `To start now, tell it: ${DO_WAITING}`

/** What to tell a session of any agent with kelve's tools to make it
 *  kelve's jobs session: kelve's instructions say the rest. The same words
 *  as `kelve wait --help` (crates/cli). */
export const AS_THEY_COME = 'Do kelve’s jobs as they come.'
