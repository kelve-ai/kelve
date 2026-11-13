// Claude Code, run headless so the person's own settings never see it:
// only the settings the eval gives (`--setting-sources project --settings`,
// so their installed kelve hook stays out and their kelve's store never
// sees an eval session), only the MCP servers it gives
// (`--strict-mcp-config`), and never `--bare`, which skips hooks, the very
// thing under test. Every event comes back in its stream, hooks' own too.
// `EVAL_CLAUDE` names another command to run in its place: the tests' stand-in.

import { spawnSync } from 'node:child_process'
import { cpSync, existsSync, rmSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { jsonl } from './cli'

/** The command that runs Claude Code. */
export const claudeCommand = () => (process.env.EVAL_CLAUDE ?? 'claude').split(' ').filter(Boolean)

/** Claude Code's own folder, where it keeps sessions by project. */
export const claudeHome = () => process.env.CLAUDE_CONFIG_DIR ?? join(homedir(), '.claude')

/** The folder Claude Code keeps a project's sessions in: its path, every other character a dash. */
export const projectFolder = (cwd: string) => join(claudeHome(), 'projects', cwd.replace(/[^A-Za-z0-9]/g, '-'))

/** The stream's last word on a session: what it cost, its turns and tokens. */
export type Result = { session_id?: string; total_cost_usd?: number; num_turns?: number; duration_ms?: number; usage?: Record<string, number>; result?: string; is_error?: boolean }

export type Headless = {
  cwd: string
  prompt: string
  /** Files the eval wrote for this run: its settings and its MCP servers. */
  settings: string
  mcp: string
  /** A new session with this id, or a session to go on from. */
  session?: string
  resume?: string
  fork?: boolean
  model?: string
  effort?: string
  capUsd?: number
  permission?: string
  /** Tools it may use without asking: headless, nothing else can say yes. */
  tools?: string[]
  env?: Record<string, string>
  /** Where the stream is written, line by line. */
  stream: string
  timeoutMs?: number
}

/** Runs Claude Code headless and reads its stream back. */
export function headless(o: Headless): { code: number; events: unknown[]; result: Result } {
  const [bin, ...pre] = claudeCommand()
  const args = [
    ...pre,
    '-p',
    o.prompt,
    '--output-format',
    'stream-json',
    '--verbose',
    '--include-hook-events',
    '--setting-sources',
    'project',
    '--settings',
    o.settings,
    '--strict-mcp-config',
    '--mcp-config',
    o.mcp,
    '--permission-mode',
    o.permission ?? 'acceptEdits',
    ...(o.resume ? ['--resume', o.resume, ...(o.fork ? ['--fork-session'] : [])] : o.session ? ['--session-id', o.session] : []),
    ...(o.tools?.length ? ['--allowedTools', o.tools.join(',')] : []),
    ...(o.model ? ['--model', o.model] : []),
    ...(o.effort ? ['--effort', o.effort] : []),
    ...(o.capUsd ? ['--max-budget-usd', String(o.capUsd)] : []),
  ]
  const ran = spawnSync(bin, args, { cwd: o.cwd, env: { ...process.env, ...o.env }, encoding: 'utf8', timeout: o.timeoutMs ?? 30 * 60_000, maxBuffer: 256 * 1024 * 1024 })
  writeFileSync(o.stream, ran.stdout ?? '')
  const events = existsSync(o.stream) ? jsonl<unknown>(o.stream) : []
  const result = (events.findLast((e) => (e as { type?: string }).type === 'result') ?? {}) as Result
  return { code: ran.status ?? -1, events, result }
}

/** Writes a JSON file for Claude Code to read: its settings or its MCP servers. */
export const writeJson = (path: string, value: unknown) => (writeFileSync(path, JSON.stringify(value, null, 1)), path)

/** A session's file and its subagents' folder, where Claude Code keeps them. */
export const sessionFile = (cwd: string, id: string) => join(projectFolder(cwd), `${id}.jsonl`)

/** Takes a session Claude Code kept for the eval out of its folder, copying it (and its subagents) to `to` first when given. */
export function takeSession(cwd: string, id: string, to?: string) {
  const file = sessionFile(cwd, id)
  const subs = file.replace(/\.jsonl$/, '')
  if (to && existsSync(file)) cpSync(file, to)
  if (to && existsSync(subs)) cpSync(subs, to.replace(/\.jsonl$/, ''), { recursive: true })
  rmSync(file, { force: true })
  rmSync(subs, { recursive: true, force: true })
}
