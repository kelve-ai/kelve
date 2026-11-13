// The eval's own coding agent, headless, flag for flag as `claude -p`, for
// when Claude Code itself can't run on the eval's key (lib/agent.ts says
// why it exists and what it is). Point the runs at it with
// EVAL_CLAUDE="bun dev/eval/agent.ts". It runs the hooks its settings name
// on each of Claude Code's events and puts what they say where Claude Code
// would, offers the tools of the MCP servers it's given (kelve's ask_kelve),
// keeps its session file where Claude Code would (under CLAUDE_CONFIG_DIR,
// which it won't run without), and writes the same stream.
//
//   bun dev/eval/agent.ts -p <request> --settings <file> --mcp-config <file>
//        [--session-id <id> | --resume <id> [--fork-session]] [--model claude-opus-5-5]
//        [--effort medium] [--max-budget-usd 1]
//
// Its model is reached at ANTHROPIC_BASE_URL, the meter (meter.ts), which
// holds the key; it never uses Claude Code's sign-in.

import { type ChildProcess, spawn, spawnSync } from 'node:child_process'
import { appendFileSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { dirname, isAbsolute, join, relative, resolve } from 'node:path'
import { feedback, mcpTool, reminder, system, TOOLS } from './lib/agent'
import type { Answer, Content, Message } from './lib/api'
import { cost } from './lib/spend'

const argv = process.argv.slice(2)
const flag = (name: string) => {
  const i = argv.indexOf(name)
  return i >= 0 ? argv[i + 1] : undefined
}
if (argv.includes('--version')) {
  console.log('0.1.0 (the eval’s own agent)')
  process.exit(0)
}
const home = process.env.CLAUDE_CONFIG_DIR
const base = process.env.ANTHROPIC_BASE_URL
if (!home || !base) {
  console.error('The eval’s agent runs only with CLAUDE_CONFIG_DIR and ANTHROPIC_BASE_URL (the meter) set.')
  process.exit(1)
}
const cwd = process.cwd()
const prompt = flag('-p') ?? ''
const model = flag('--model') ?? 'claude-opus-5-5'
const effort = flag('--effort') ?? 'medium'
const cap = Number(flag('--max-budget-usd') ?? 2)
const resumed = flag('--resume')
const id = flag('--session-id') ?? (resumed && !argv.includes('--fork-session') ? resumed : crypto.randomUUID())
const folder = join(home, 'projects', cwd.replace(/[^A-Za-z0-9]/g, '-'))
mkdirSync(folder, { recursive: true })
const file = join(folder, `${id}.jsonl`)
const saved = (s: string) => join(folder, `${s}.messages.json`)
const settings = JSON.parse(readFileSync(flag('--settings') ?? '', 'utf8')) as { hooks?: Record<string, Array<{ matcher?: string; hooks: Array<{ command: string }> }>> }
const servers = (JSON.parse(readFileSync(flag('--mcp-config') ?? '', 'utf8')) as { mcpServers?: Record<string, { command: string; args?: string[]; env?: Record<string, string> }> }).mcpServers ?? {}
const started = Date.now()

let parent: string | null = null
const keep = (r: Record<string, unknown>) => {
  const uuid = crypto.randomUUID()
  appendFileSync(file, `${JSON.stringify({ parentUuid: parent, isSidechain: false, sessionId: id, cwd, uuid, timestamp: new Date().toISOString(), ...r })}\n`)
  if (r.type === 'user' || r.type === 'assistant') parent = uuid
}
const stream = (e: object) => console.log(JSON.stringify({ session_id: id, ...e }))

// ---------------------------------------------------------------- MCP

type Server = { proc: ChildProcess; next: number; waiting: Map<number, (v: unknown) => void>; instructions: string; tools: Array<{ name: string; description?: string; inputSchema?: Record<string, unknown> }> }
const mcp = new Map<string, Server>()

async function connect(name: string, c: { command: string; args?: string[]; env?: Record<string, string> }) {
  const proc = spawn(c.command, c.args ?? [], { env: { PATH: process.env.PATH ?? '', HOME: process.env.HOME ?? '', ...c.env }, stdio: ['pipe', 'pipe', 'ignore'] })
  const s: Server = { proc, next: 1, waiting: new Map(), instructions: '', tools: [] }
  let buf = ''
  proc.stdout?.on('data', (d: Buffer) => {
    buf += d.toString('utf8')
    let nl = buf.indexOf('\n')
    while (nl >= 0) {
      const line = buf.slice(0, nl).trim()
      buf = buf.slice(nl + 1)
      nl = buf.indexOf('\n')
      if (!line) continue
      try {
        const v = JSON.parse(line) as { id?: number; result?: unknown; error?: unknown }
        if (v.id !== undefined) s.waiting.get(v.id)?.(v.result ?? { error: v.error })
      } catch {
        // Not a message.
      }
    }
  })
  mcp.set(name, s)
  const init = (await call(s, 'initialize', { protocolVersion: '2025-03-26', capabilities: {}, clientInfo: { name: 'kelve-eval-agent', version: '0.1' } })) as { instructions?: string }
  s.instructions = init.instructions ?? ''
  s.proc.stdin?.write(`${JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' })}\n`)
  s.tools = ((await call(s, 'tools/list', {})) as { tools?: Server['tools'] }).tools ?? []
}

function call(s: Server, method: string, params: unknown): Promise<unknown> {
  const n = s.next++
  return new Promise((done) => {
    const timer = setTimeout(() => done({ error: 'timed out' }), 15_000)
    s.waiting.set(n, (v) => {
      clearTimeout(timer)
      done(v)
    })
    s.proc.stdin?.write(`${JSON.stringify({ jsonrpc: '2.0', id: n, method, params })}\n`)
  })
}

// ---------------------------------------------------------------- hooks

type Heard = { context: string[]; refused?: string; block?: string; stop?: boolean }

/** Runs every hook on an event, as Claude Code does: what they said to the model, a refusal, a hold, or a stop. */
function hook(on: string, event: Record<string, unknown>): Heard {
  const heard: Heard = { context: [] }
  const tool = String(event.tool_name ?? '')
  for (const group of settings.hooks?.[on] ?? []) {
    if (group.matcher && tool && !new RegExp(`^(${group.matcher})$`).test(tool)) continue
    for (const h of group.hooks) {
      const ran = spawnSync('sh', ['-c', h.command], { input: JSON.stringify({ session_id: id, transcript_path: file, cwd, hook_event_name: on, permission_mode: 'acceptEdits', ...event }), encoding: 'utf8', env: process.env, timeout: 30_000 })
      stream({ type: 'system', subtype: 'hook_response', hook_event: on, exit_code: ran.status, stdout: ran.stdout })
      keep({ type: 'attachment', attachment: { type: 'hook_success', hookEvent: on, command: h.command, exitCode: ran.status, toolUseID: event.tool_use_id } })
      if (ran.status === 2 && ran.stderr.trim()) {
        if (on === 'PreToolUse') heard.refused = ran.stderr.trim()
        else if (on === 'Stop' || on === 'SubagentStop') heard.block = ran.stderr.trim()
        else heard.context.push(ran.stderr.trim())
        continue
      }
      const out = ran.stdout.trim()
      if (!out) continue
      try {
        const v = JSON.parse(out) as { continue?: boolean; decision?: string; reason?: string; hookSpecificOutput?: { additionalContext?: string; permissionDecision?: string; permissionDecisionReason?: string } }
        const s = v.hookSpecificOutput ?? {}
        if (s.additionalContext) {
          if (on === 'Stop') heard.block = s.additionalContext
          else heard.context.push(s.additionalContext)
          keep({ type: 'attachment', attachment: { type: 'hook_additional_context', hookEvent: on, content: [s.additionalContext], toolUseID: event.tool_use_id } })
        }
        if (s.permissionDecision === 'deny') heard.refused = s.permissionDecisionReason ?? 'Refused.'
        if (v.decision === 'block' && v.reason) heard.block = v.reason
        if (v.continue === false) heard.stop = true
      } catch {
        if (on === 'SessionStart' || on === 'UserPromptSubmit') heard.context.push(out)
      }
    }
  }
  return heard
}

// ---------------------------------------------------------------- tools

const inside = (p: string) => {
  const full = isAbsolute(p) ? p : resolve(cwd, p)
  return !relative(cwd, full).startsWith('..') ? full : null
}
const numbered = (text: string, from = 1) =>
  text
    .split('\n')
    .map((l, i) => `${String(i + from).padStart(6)}\t${l}`)
    .join('\n')

/** Every file in the repository, outside git's own folder and what tools leave. */
function files(dir = cwd): string[] {
  const out: string[] = []
  for (const name of readdirSync(dir)) {
    if (['.git', 'node_modules', '__pycache__', '.pytest_cache', 'target'].includes(name)) continue
    const p = join(dir, name)
    if (statSync(p).isDirectory()) out.push(...files(p))
    else out.push(p)
  }
  return out
}
const globRe = (g: string) =>
  new RegExp(
    `^${g
      .replace(/[.+^${}()|[\]\\]/g, '\\$&')
      .replace(/\*\*\//g, '\u0000')
      .replace(/\*\*/g, '.*')
      .replace(/\*/g, '[^/]*')
      .replace(/\?/g, '[^/]')
      .replaceAll('\u0000', '(.*/)?')}$`,
  )

function run(name: string, input: Record<string, unknown>): { out: string; failed: boolean } {
  const str = (k: string) => String(input[k] ?? '')
  if (name === 'Read') {
    const p = inside(str('file_path'))
    if (!p || !existsSync(p) || statSync(p).isDirectory()) return { out: `There's no file at ${str('file_path')}.`, failed: true }
    const lines = readFileSync(p, 'utf8').split('\n')
    const from = Number(input.offset ?? 1) || 1
    return { out: numbered(lines.slice(from - 1, from - 1 + (Number(input.limit) || 2000)).join('\n'), from), failed: false }
  }
  if (name === 'Write') {
    const p = inside(str('file_path'))
    if (!p) return { out: 'Only files in the repository can be written.', failed: true }
    mkdirSync(dirname(p), { recursive: true })
    writeFileSync(p, str('content'))
    return { out: `The file ${p} was written.`, failed: false }
  }
  if (name === 'Edit') {
    const p = inside(str('file_path'))
    if (!p || !existsSync(p)) return { out: `There's no file at ${str('file_path')}.`, failed: true }
    const text = readFileSync(p, 'utf8')
    const [old, now] = [str('old_string'), str('new_string')]
    const n = old ? text.split(old).length - 1 : 0
    if (n === 0) return { out: 'old_string isn’t in the file.', failed: true }
    if (n > 1 && !input.replace_all) return { out: `old_string is in the file ${n} times: give more of it, or replace_all.`, failed: true }
    writeFileSync(p, input.replace_all ? text.split(old).join(now) : text.replace(old, () => now))
    return { out: `The file ${p} was edited.`, failed: false }
  }
  if (name === 'Bash') {
    const ran = spawnSync('sh', ['-c', str('command')], { cwd, encoding: 'utf8', timeout: 120_000, env: { PATH: process.env.PATH ?? '', HOME: process.env.HOME ?? '', LANG: 'en_GB.UTF-8' } })
    const out = `${ran.stdout ?? ''}${ran.stderr ?? ''}`.trim()
    const timedOut = ran.error && /ETIMEDOUT/.test(String(ran.error))
    return { out: (timedOut ? 'The command timed out after two minutes.\n' : '') + (out.length > 30_000 ? `${out.slice(0, 30_000)}\n…` : out) || '(no output)', failed: ran.status !== 0 }
  }
  if (name === 'Grep') {
    const where = inside(str('path') || '.') ?? cwd
    let re: RegExp
    try {
      // Inline flags, as ripgrep takes them: (?i) for case-blind.
      const blind = str('pattern').startsWith('(?i)')
      re = new RegExp(blind ? str('pattern').slice(4) : str('pattern'), blind ? 'i' : '')
    } catch {
      return { out: 'That isn’t a regular expression.', failed: true }
    }
    const only = str('glob') ? globRe(str('glob').includes('/') ? str('glob') : `**/${str('glob')}`) : null
    const hits: string[] = []
    for (const f of statSync(where).isDirectory() ? files(where) : [where]) {
      const rel = relative(cwd, f)
      if (only && !only.test(rel)) continue
      readFileSync(f, 'utf8')
        .split('\n')
        .forEach((l, i) => re.test(l) && hits.push(`${rel}:${i + 1}:${l}`))
    }
    return { out: hits.slice(0, 200).join('\n') || 'No matches.', failed: false }
  }
  if (name === 'Glob') {
    const re = globRe(str('pattern'))
    const found = files(inside(str('path') || '.') ?? cwd)
      .map((f) => relative(cwd, f))
      .filter((f) => re.test(f))
    return { out: found.join('\n') || 'No files match.', failed: false }
  }
  if (name === 'AskUserQuestion') return { out: 'The person isn’t here to answer just now. Carry on as best you can.', failed: true }
  return { out: `There's no tool called ${name}.`, failed: true }
}

async function useTool(name: string, input: Record<string, unknown>): Promise<{ out: string; failed: boolean }> {
  const m = /^mcp__([^_]+(?:_[^_]+)*)__(.+)$/.exec(name)
  if (m && mcp.has(m[1])) {
    const got = (await call(mcp.get(m[1])!, 'tools/call', { name: m[2], arguments: input })) as { content?: Array<{ text?: string }>; isError?: boolean; error?: unknown }
    return { out: (got.content ?? []).map((c) => c.text ?? '').join('\n') || JSON.stringify(got.error ?? ''), failed: !!got.isError || !!got.error }
  }
  return run(name, input)
}

// ---------------------------------------------------------------- the loop

type Usage = NonNullable<Answer['usage']>
const total: Required<Pick<Usage, 'input_tokens' | 'output_tokens' | 'cache_creation_input_tokens' | 'cache_read_input_tokens'>> = { input_tokens: 0, output_tokens: 0, cache_creation_input_tokens: 0, cache_read_input_tokens: 0 }
let spent = 0
let turns = 0

async function ask(body: Record<string, unknown>): Promise<Answer & { error?: { message?: string } }> {
  for (let tries = 0; ; tries++) {
    const res = await fetch(`${base!.replace(/\/$/, '')}/v1/messages`, {
      method: 'POST',
      headers: { 'content-type': 'application/json', 'anthropic-version': '2023-06-01', 'x-api-key': process.env.ANTHROPIC_API_KEY ?? 'meter' },
      body: JSON.stringify(body),
    })
    if ((res.status === 429 || res.status >= 500) && tries < 4) {
      await new Promise((done) => setTimeout(done, 3000 * 2 ** tries))
      continue
    }
    return (await res.json()) as Answer & { error?: { message?: string } }
  }
}

const textBlocks = (texts: string[]): Content[] => texts.map((text) => ({ type: 'text', text }))

async function main() {
  for (const [name, c] of Object.entries(servers)) await connect(name, c)
  const tools = [...TOOLS, ...[...mcp].flatMap(([name, s]) => s.tools.map((t) => mcpTool(name, t)))]
  const sys = system(Object.fromEntries([...mcp].map(([name, s]) => [name, s.instructions])))
  keep({ type: 'api-request-shape', shapeHash: 'eval-agent', shape: { system: [{ type: 'text', text: sys }], tools: tools.map((t) => ({ name: t.name })) } })
  stream({ type: 'system', subtype: 'init', tools: tools.map((t) => t.name), model })
  const messages: Message[] = resumed && existsSync(saved(resumed)) ? (JSON.parse(readFileSync(saved(resumed), 'utf8')) as Message[]) : []
  const start = resumed ? { context: [] } : hook('SessionStart', { source: 'startup' })
  keep({ type: 'user', message: { role: 'user', content: prompt } })
  const said = hook('UserPromptSubmit', { prompt })
  messages.push({ role: 'user', content: [...textBlocks(start.context.map((t) => reminder('SessionStart', t))), { type: 'text', text: prompt }, ...textBlocks(said.context.map((t) => reminder('UserPromptSubmit', t)))] })
  let held = false
  let last = ''
  let why = 'success'
  for (let step = 0; step < 80; step++) {
    if (spent >= cap) {
      why = 'error_max_budget_usd'
      break
    }
    const answer = await ask({ model, max_tokens: 32_000, system: sys, tools, messages, thinking: { type: 'adaptive', display: 'summarized' }, output_config: { effort }, cache_control: { type: 'ephemeral' } })
    if (!answer.content) {
      stream({ type: 'system', subtype: 'api_error', message: answer.error?.message ?? 'no answer' })
      why = 'error_during_execution'
      break
    }
    const u = answer.usage ?? {}
    for (const k of Object.keys(total) as Array<keyof typeof total>) total[k] += u[k] ?? 0
    spent += cost(model, u)
    turns++
    const content = answer.content
    messages.push({ role: 'assistant', content })
    const kept = { type: 'assistant', message: { role: 'assistant', model, content, usage: u } }
    keep(kept)
    stream(kept)
    for (const b of content) if (b.type === 'text' && b.text?.trim()) last = b.text.trim()
    const calls = content.filter((b) => b.type === 'tool_use')
    if (calls.length) {
      const results: Content[] = []
      const context: string[] = []
      const batch: Array<Record<string, unknown>> = []
      let stop = false
      for (const c of calls) {
        const input = (c.input ?? {}) as Record<string, unknown>
        const at = { tool_name: c.name, tool_input: input, tool_use_id: c.id }
        const pre = hook('PreToolUse', at)
        context.push(...pre.context.map((t) => reminder('PreToolUse', t)))
        if (pre.stop) stop = true
        const done = pre.refused ? { out: pre.refused, failed: true } : await useTool(String(c.name), input)
        results.push({ type: 'tool_result', tool_use_id: c.id, content: done.out, is_error: done.failed })
        if (!pre.refused) {
          const post = hook(done.failed ? 'PostToolUseFailure' : 'PostToolUse', done.failed ? { ...at, error: done.out } : { ...at, tool_response: done.out })
          context.push(...post.context.map((t) => reminder(done.failed ? 'PostToolUseFailure' : 'PostToolUse', t)))
        }
        batch.push({ ...at, tool_response: done.out })
      }
      const user = { role: 'user' as const, content: results }
      keep({ type: 'user', message: user })
      stream({ type: 'user', message: user })
      if (stop) {
        messages.push(user)
        break
      }
      const after = hook('PostToolBatch', { tool_calls: batch })
      context.push(...after.context.map((t) => reminder('PostToolBatch', t)))
      messages.push({ role: 'user', content: [...results, ...textBlocks(context)] })
      continue
    }
    const end = hook('Stop', { last_assistant_message: last, stop_hook_active: held })
    if (end.block && !held) {
      held = true
      messages.push({ role: 'user', content: textBlocks([feedback(end.block)]) })
      continue
    }
    break
  }
  writeFileSync(saved(id), JSON.stringify(messages))
  for (const s of mcp.values()) s.proc.kill()
  stream({ type: 'result', subtype: why, is_error: why !== 'success', num_turns: turns, duration_ms: Date.now() - started, total_cost_usd: spent, usage: total, result: last })
}

await main()
