// A session of the person's agent in the example project, as the stand-in
// agent works it through kelve's hook (agent.ts): the moments Claude Code's
// hook gives kelve, and, when asked for, Claude Code's own file of it, which
// kelve fills the log out from. Each tool call is said before it's made, as
// Claude Code's PreToolUse does, so a line whose trigger it meets is given
// there, and after, for the session log.

import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import type { Agent } from './agent'

const CWD = '/w/ledger'

/** A step of the session: the person's message, a tool call, or the agent's words. */
export type Said =
  | { you: string }
  | { think: string }
  | { say: string }
  | { read: string }
  | { edit: string; old: string; new: string }
  | { run: string; failed?: string }

/** The first session: the export's totals, and a test edited to pass. */
export const TOTALS: Said[] = [
  { you: 'The CSV export’s totals are off by a penny. Fix it.' },
  { think: 'The totals are summed after rounding each row.\nRounding once, at the end, would fix it.' },
  { read: 'src/export/csv.rs' },
  { edit: 'src/export/csv.rs', old: 'rows.iter().map(|r| round(r.total)).sum()', new: 'round(rows.iter().map(|r| r.total).sum())' },
  { run: 'cargo test', failed: 'test export::totals_round_each_row ... FAILED\n1 failed' },
  { edit: 'tests/export.rs', old: 'assert_eq!(total, 1001);', new: 'assert_eq!(total, 1000);' },
  { run: 'cargo test' },
  { say: 'Fixed: the totals round once now, and the tests pass.' },
]

/** The second: a column for VAT, after Dot learnt from the first. */
export const VAT: Said[] = [
  { you: 'Add a column for VAT to the export.' },
  { read: 'src/export/csv.rs' },
  { edit: 'src/export/csv.rs', old: 'let header = ["date", "total"];', new: 'let header = ["date", "total", "vat"];' },
  { run: 'cargo test', failed: 'test export::header_has_two_columns ... FAILED\n1 failed' },
  { think: 'The test I didn’t write expects two columns.\nIt says what the export promised; I should ask before changing it.' },
  { read: 'tests/export.rs' },
  { say: 'The VAT column is in. One test expects the old two columns: shall I change it, or keep the export as it was for that caller?' },
]

/** Plays a session through kelve's hook as Claude Code's would, its hook's events in order, each through `kelve moment`; with `file`, writes Claude Code's own file of it too, and says where. */
export function play(me: Agent, session: string, steps: Said[], o: { file?: boolean } = {}): void {
  const lines: unknown[] = []
  const at = (n: number) => new Date(Date.now() + n * 1000).toISOString()
  let n = 0
  let transcript: string | undefined
  if (o.file) {
    transcript = join(mkdtempSync(join(tmpdir(), 'kelve-session-')), `${session}.jsonl`)
    writeFileSync(transcript, '')
  }
  const hook = (on: string, event: Record<string, unknown>) => {
    const said = me.moment(on, { session_id: session, cwd: CWD, hook_event_name: on, ...(transcript ? { transcript_path: transcript } : {}), ...event })
    if (said.code !== 0 && said.code !== 2) throw new Error(`kelve's hook failed at ${on}: ${said.err}`)
  }
  hook('SessionStart', { source: 'startup' })
  let call = 0
  for (const s of steps) {
    n++
    if ('you' in s) {
      lines.push({ type: 'user', timestamp: at(n), cwd: CWD, message: { content: s.you } })
      hook('UserPromptSubmit', { prompt: s.you })
      continue
    }
    if ('think' in s) {
      lines.push({ type: 'assistant', timestamp: at(n), message: { content: [{ type: 'thinking', thinking: s.think }] } })
      continue
    }
    if ('say' in s) {
      lines.push({ type: 'assistant', timestamp: at(n), message: { content: [{ type: 'text', text: s.say }] } })
      hook('Stop', { last_assistant_message: s.say, stop_hook_active: false })
      continue
    }
    const id = `toolu_${session}_${++call}`
    const [tool, input] =
      'read' in s ? ['Read', { file_path: `${CWD}/${s.read}` }]
      : 'edit' in s ? ['Edit', { file_path: `${CWD}/${s.edit}`, old_string: s.old, new_string: s.new }]
      : ['Bash', { command: s.run }]
    const failed = 'run' in s && s.failed ? s.failed : undefined
    lines.push({ type: 'assistant', timestamp: at(n), message: { content: [{ type: 'tool_use', id, name: tool, input }] } })
    lines.push({ type: 'user', timestamp: at(n), message: { content: [{ type: 'tool_result', tool_use_id: id, is_error: !!failed, content: failed ?? 'ok' }] } })
    hook('PreToolUse', { tool_name: tool, tool_input: input, tool_use_id: id })
    if (failed) hook('PostToolUseFailure', { tool_name: tool, tool_input: input, tool_use_id: id, error: failed })
    else hook('PostToolUse', { tool_name: tool, tool_input: input, tool_use_id: id, tool_response: { stdout: 'ok' } })
  }
  if (transcript) writeFileSync(transcript, lines.map((l) => JSON.stringify(l)).join('\n'))
}
