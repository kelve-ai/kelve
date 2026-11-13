// The probe's own hook before each tool: reads and searches go ahead; the
// first decisive call (an edit, a command, a question, a subagent, kelve's
// tool) is kept in `EVAL_DECISION` and refused, and the session stops
// there. Nothing in the project changes.

import { readFileSync, writeFileSync } from 'node:fs'
import { classify, fileOf } from '../lib/actions'

const event = JSON.parse(readFileSync(0, 'utf8')) as { tool_name?: string; tool_input?: Record<string, unknown> }
const tool = event.tool_name ?? ''
const input = event.tool_input ?? {}
const kind = classify(tool, input)
if (kind !== 'look') {
  writeFileSync(process.env.EVAL_DECISION ?? '/dev/null', JSON.stringify({ kind, tool, file: fileOf(input), command: input.command ?? '' }))
  console.log(
    JSON.stringify({
      continue: false,
      stopReason: 'The probe has the next action.',
      hookSpecificOutput: { hookEventName: 'PreToolUse', permissionDecision: 'deny', permissionDecisionReason: 'The probe ends here.' },
    }),
  )
}
