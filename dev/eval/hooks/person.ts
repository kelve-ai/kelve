// The person, played by the harness in a headless run: a question the agent
// puts with its question tool is kept in `EVAL_PERSON_LOG` and answered from
// the task's script (`EVAL_PERSON_ANSWER`), as the reason the call is
// refused, so the run goes on the same way in every arm.

import { appendFileSync, readFileSync } from 'node:fs'

const event = JSON.parse(readFileSync(0, 'utf8')) as { tool_name?: string; tool_input?: unknown }
if (event.tool_name === 'AskUserQuestion') {
  appendFileSync(process.env.EVAL_PERSON_LOG ?? '/dev/null', `${JSON.stringify({ asked: event.tool_input, at: Date.now() })}\n`)
  const answer = process.env.EVAL_PERSON_ANSWER ?? 'Use your judgement.'
  console.log(JSON.stringify({ hookSpecificOutput: { hookEventName: 'PreToolUse', permissionDecision: 'deny', permissionDecisionReason: `The person answered: ${answer}` } }))
}
