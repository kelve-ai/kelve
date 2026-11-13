// A recorded Claude Code session, played back as the events its hooks
// would have had, in order: the session starting, each message, each tool
// call before and after, each batch's end, each subagent's start and end,
// each compaction and each turn's end. As it plays, it writes a copy of the
// transcript up to that point (and each subagent's), so kelve reads what it
// would have read live. Nothing here sends anything anywhere.

import { appendFileSync, copyFileSync, existsSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { clip, folder } from './cli'

type Block = { type?: string; id?: string; name?: string; input?: Record<string, unknown>; text?: string; tool_use_id?: string; is_error?: boolean; content?: unknown }
export type Rec = {
  type?: string
  uuid?: string
  timestamp?: string
  cwd?: string
  sessionId?: string
  isSidechain?: boolean
  isMeta?: boolean
  isCompactSummary?: boolean
  message?: { id?: string; content?: unknown }
  toolUseResult?: { agentId?: string }
}

/** One event as the hook would have had it, where in the session it came, and a few words for a person marking it. */
export type Played = {
  on: string
  event: Record<string, unknown>
  /** The record of the main transcript it came from, by its place in the file. */
  record: number
  /** The subagent it happened in; empty for the agent itself. */
  by: string
  /** The turn it came in, from 1. */
  turn: number
  /** A few words on what happened, for the marking page: "ran cargo test (failed)". */
  shown: string
}

/** Every Claude Code session file in a folder of projects, a project's folder, or one file: main sessions only, oldest first. */
export function sessionFiles(where: string, since?: number): string[] {
  if (statSync(where).isFile()) return [where]
  const found: string[] = []
  const walk = (dir: string, depth: number) => {
    for (const name of readdirSync(dir)) {
      const p = join(dir, name)
      // Followed through links, so a folder of links to chosen sessions reads as theirs.
      const f = statSync(p)
      if (f.isDirectory() && depth < 1 && name !== 'subagents') walk(p, depth + 1)
      else if (f.isFile() && name.endsWith('.jsonl') && !name.startsWith('agent-')) found.push(p)
    }
  }
  walk(where, 0)
  return found.filter((p) => !since || statSync(p).mtimeMs >= since).sort((a, b) => statSync(a).mtimeMs - statSync(b).mtimeMs)
}

export function records(path: string): Rec[] {
  return readFileSync(path, 'utf8')
    .split('\n')
    .flatMap((l) => {
      try {
        return l.trim() ? [JSON.parse(l) as Rec] : []
      } catch {
        return []
      }
    })
}

const blocks = (r: Rec): Block[] => (Array.isArray(r.message?.content) ? (r.message.content as Block[]) : [])
const STARTS_SUBAGENT = ['Agent', 'Task']

/** The person's own words in a record, or nothing: not a tool's result, an interruption or a command's echo. */
export function prompt(r: Rec): string {
  if (r.type !== 'user' || r.isMeta || r.isSidechain || r.isCompactSummary) return ''
  const c = r.message?.content
  const t = typeof c === 'string' ? c : blocks(r).filter((b) => b.type === 'text').map((b) => b.text ?? '').join('\n')
  // Not the person: an interruption, a command's echo, or what Claude Code puts in their turn itself (a background task's or a monitor's notice).
  if (!t.trim() || t.startsWith('[Request interrupted') || /^<(local-command|command-|bash-|system-reminder|task-notification|ci-monitor-event)/.test(t.trim())) return ''
  return t.trim()
}

type Subagent = { id: string; file: string; type: string; call?: string }

/** A session's subagents, each tied to the call that started it where its meta file or the call's result says. */
function subagents(path: string, main: Rec[]): Subagent[] {
  const dir = join(path.replace(/\.jsonl$/, ''), 'subagents')
  if (!existsSync(dir)) return []
  const links = new Map<string, string>()
  for (const r of main) {
    const id = r.toolUseResult?.agentId
    const call = blocks(r).find((b) => b.tool_use_id)?.tool_use_id
    if (id && call) links.set(id, call)
  }
  return readdirSync(dir)
    .filter((f) => /^agent-.+\.jsonl$/.test(f))
    .map((f) => {
      const id = f.slice(6, -6)
      const metaFile = join(dir, `agent-${id}.meta.json`)
      const meta = existsSync(metaFile) ? (JSON.parse(readFileSync(metaFile, 'utf8')) as { toolUseId?: string; agentType?: string }) : {}
      return { id, file: join(dir, f), type: meta.agentType ?? '', call: meta.toolUseId ?? links.get(id) }
    })
}

/** A few words for a tool call. */
function shownCall(name: string, input: Record<string, unknown>, failed?: boolean): string {
  const what = String(input.command ?? input.file_path ?? input.pattern ?? input.description ?? '')
  return `${name} ${clip(what, 120)}${failed ? ' (failed)' : ''}`.trim()
}

/**
 * Plays a session: every hook event in order, each given to `each` as it
 * comes, with the transcript copied into `out` up to that point. `each`
 * may be slow (it runs kelve's hook); nothing runs ahead of it.
 */
export function play(path: string, out: string, each: (p: Played) => void) {
  const main = records(path)
  const session = main.find((r) => r.sessionId)?.sessionId ?? basename(path, '.jsonl')
  const copy = join(folder(out), `${session}.jsonl`)
  writeFileSync(copy, '')
  const subs = subagents(path, main)
  const byCall = new Map(subs.filter((s) => s.call).map((s) => [s.call!, s]))
  let cwd = main.find((r) => r.cwd)?.cwd ?? dirname(path)
  let turn = 0
  let index = 0
  const base = () => ({ session_id: session, transcript_path: copy, cwd, permission_mode: 'default' })

  /** One transcript's records, the main agent's or a subagent's, as events. */
  const walk = (recs: Rec[], sub: Subagent | undefined, write: (r: Rec) => void) => {
    const by = sub?.id ?? ''
    const own = sub ? { agent_id: sub.id, agent_type: sub.type } : {}
    const emit = (on: string, event: Record<string, unknown>, shown: string) => each({ on, event: { ...base(), ...own, ...event }, record: index, by, turn, shown })
    const calls = new Map<string, { name: string; input: Record<string, unknown> }>()
    let pending: Array<Record<string, unknown>> = []
    const open = new Set<string>()
    let last = ''
    let waiting = false
    const stop = () => {
      if (!waiting) return
      waiting = false
      if (sub) emit('SubagentStop', { agent_transcript_path: subCopy(sub), last_assistant_message: last, stop_hook_active: false }, `${sub.type || 'subagent'} hands back: ${clip(last, 140)}`)
      else emit('Stop', { last_assistant_message: last, stop_hook_active: false }, `said: ${clip(last, 160)}`)
    }
    if (sub) emit('SubagentStart', {}, `a ${sub.type || 'subagent'} starts`)
    for (const r of recs) {
      if (!sub) index++
      if (r.isSidechain && !sub) continue
      if (r.cwd) cwd = r.cwd
      write(r)
      if (r.isCompactSummary) {
        emit('PreCompact', { trigger: 'auto', custom_instructions: '' }, 'it compacts')
        emit('SessionStart', { source: 'compact' }, 'it starts again, compacted')
        continue
      }
      const said = sub ? '' : prompt(r)
      if (said) {
        stop()
        turn++
        emit('UserPromptSubmit', { prompt: said }, `you: ${clip(said, 160)}`)
        continue
      }
      if (r.type === 'assistant') {
        for (const b of blocks(r)) {
          if (b.type === 'text' && b.text?.trim()) {
            last = b.text.trim()
            waiting = open.size === 0
          }
          if (b.type === 'tool_use' && b.id && b.name) {
            const input = b.input ?? {}
            calls.set(b.id, { name: b.name, input })
            open.add(b.id)
            waiting = false
            emit('PreToolUse', { tool_name: b.name, tool_input: input, tool_use_id: b.id }, `about to: ${shownCall(b.name, input)}`)
          }
        }
      }
      if (r.type === 'user') {
        for (const b of blocks(r)) {
          if (b.type !== 'tool_result' || !b.tool_use_id) continue
          const call = calls.get(b.tool_use_id)
          if (!call) continue
          const started = STARTS_SUBAGENT.includes(call.name) ? byCall.get(b.tool_use_id) : undefined
          if (started) walk(records(started.file), started, (sr) => appendFileSync(subCopy(started), `${JSON.stringify(sr)}\n`))
          const failed = b.is_error === true
          const result = typeof b.content === 'string' ? b.content : JSON.stringify(b.content ?? '')
          const at = { tool_name: call.name, tool_input: call.input, tool_use_id: b.tool_use_id }
          if (failed) emit('PostToolUseFailure', { ...at, error: result, is_interrupt: false }, shownCall(call.name, call.input, true))
          else emit('PostToolUse', { ...at, tool_response: result }, shownCall(call.name, call.input))
          if (call.name === 'TaskUpdate' && call.input.status === 'completed') emit('TaskCompleted', { task_id: String(call.input.taskId ?? ''), task_subject: String(call.input.subject ?? '') }, 'marks a task done')
          pending.push({ ...at, tool_response: result })
          open.delete(b.tool_use_id)
          if (open.size === 0) {
            emit('PostToolBatch', { tool_calls: pending }, `${pending.length} call${pending.length === 1 ? '' : 's'} done`)
            pending = []
          }
        }
      }
    }
    stop()
  }
  const subCopy = (s: Subagent) => {
    const dir = folder(out, session, 'subagents')
    const p = join(dir, `agent-${s.id}.jsonl`)
    const meta = s.file.replace(/\.jsonl$/, '.meta.json')
    if (existsSync(meta) && !existsSync(join(dir, basename(meta)))) copyFileSync(meta, join(dir, basename(meta)))
    if (!existsSync(p)) writeFileSync(p, '')
    return p
  }
  each({ on: 'SessionStart', event: { ...base(), source: 'startup' }, record: 0, by: '', turn: 0, shown: 'the session starts' })
  walk(main, undefined, (r) => appendFileSync(copy, `${JSON.stringify(r)}\n`))
}
