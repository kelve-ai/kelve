// The probe's own hook on the person's message: adds the arm's text
// (`EVAL_ADD_TEXT`, a file), as kelve's hook adds its own there. With
// nothing in the file, it adds nothing.

import { readFileSync } from 'node:fs'

const text = process.env.EVAL_ADD_TEXT ? readFileSync(process.env.EVAL_ADD_TEXT, 'utf8').trim() : ''
if (text) console.log(JSON.stringify({ hookSpecificOutput: { hookEventName: 'UserPromptSubmit', additionalContext: text } }))
