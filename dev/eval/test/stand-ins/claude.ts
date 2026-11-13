// The tests' stand-in for Claude Code, headless: it takes the flags the
// eval gives (`-p`, `--settings`, `--mcp-config`, `--session-id`,
// `--resume`, `--fork-session` …), runs the hooks its settings name on each
// event as Claude Code does, plays a scripted session (`EVAL_STAND_IN_PLAY`)
// in the folder it's started in, keeps its session file where Claude Code
// would (under `CLAUDE_CONFIG_DIR`, which it refuses to run without), and
// writes its stream. A play can turn on what the hooks said: `{"if":
// "words", "then": [...], "else": [...]}`; a resumed session plays
// `again`. No model, nothing paid.

import { spawnSync } from 'node:child_process'
import { appendFileSync, copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

type Step =
  | { read: string }
  | { edit: string; old: string; new: string }
  | { run: string }
  | { ask: string }
  | { say: string }
  | { if: string; then: Step[]; else?: Step[] }

const argv = process.argv.slice(2)
const flag = (name: string) => {
  const i = argv.indexOf(name)
  return i >= 0 ? argv[i + 1] : undefined
}
if (argv.includes('--version')) {
  console.log('0.0.0 (stand-in)')
  process.exit(0)
}
const home = process.env.CLAUDE_CONFIG_DIR
if (!home) {
  console.error('The stand-in runs only with CLAUDE_CONFIG_DIR set, so it never touches a real Claude Code folder.')
  process.exit(1)
}
const cwd = process.cwd()
const prompt = flag('-p') ?? ''
const resumed = flag('--resume')
const id = flag('--session-id') ?? (resumed && !argv.includes('--fork-session') ? resumed : crypto.randomUUID())
const folder = join(home, 'projects', cwd.replace(/[^A-Za-z0-9]/g, '-'))
mkdirSync(folder, { recursive: true })
const file = join(folder, `${id}.jsonl`)
if (resumed && resumed !== id && existsSync(join(folder, `${resumed}.jsonl`))) copyFileSync(join(folder, `${resumed}.jsonl`), file)
const settings = JSON.parse(readFileSync(flag('--settings') ?? '', 'utf8')) as { hooks?: Record<string, Array<{ hooks: Array<{ command: string }> }>> }
const servers = Object.keys((JSON.parse(readFileSync(flag('--mcp-config') ?? '', 'utf8')) as { mcpServers?: object }).mcpServers ?? {})
const play = JSON.parse(readFileSync(process.env.EVAL_STAND_IN_PLAY ?? '', 'utf8')) as { steps: Step[]; again?: Step[] }

const heard: string[] = []
let stopped = false
let turns = 0
const keep = (r: object) => appendFileSync(file, `${JSON.stringify({ sessionId: id, cwd, timestamp: new Date().toISOString(), ...r })}\n`)
const stream = (e: object) => console.log(JSON.stringify({ session_id: id, ...e }))

/** Runs every hook on an event: what they said to the model, whether one refused, and whether one stopped the session. */
function hook(on: string, event: object): { refused?: string } {
  let refused: string | undefined
  for (const h of (settings.hooks?.[on] ?? []).flatMap((x) => x.hooks)) {
    const ran = spawnSync('sh', ['-c', h.command], { input: JSON.stringify({ session_id: id, transcript_path: file, cwd, hook_event_name: on, ...event }), encoding: 'utf8', env: process.env })
    stream({ type: 'system', subtype: 'hook_response', hook_event: on, exit_code: ran.status, stdout: ran.stdout })
    keep({ type: 'attachment', attachment: { type: 'hook_success', hookEvent: on, command: h.command, exitCode: ran.status } })
    if (ran.status === 2 && ran.stderr.trim()) heard.push(ran.stderr.trim())
    const out = ran.stdout.trim()
    if (!out) continue
    try {
      const v = JSON.parse(out) as { continue?: boolean; hookSpecificOutput?: { additionalContext?: string; permissionDecision?: string; permissionDecisionReason?: string } }
      const s = v.hookSpecificOutput ?? {}
      if (s.additionalContext) heard.push(s.additionalContext)
      if (s.permissionDecision === 'deny') refused = s.permissionDecisionReason ?? 'Refused.'
      if (v.continue === false) stopped = true
    } catch {
      heard.push(out)
    }
  }
  return { refused }
}

function say(text: string) {
  const r = { type: 'assistant', message: { role: 'assistant', content: [{ type: 'text', text }] } }
  keep(r)
  stream(r)
}

let call = 0
function tool(name: string, input: Record<string, unknown>, act: () => { out: string; failed: boolean }) {
  const toolId = `toolu_${id.slice(0, 4)}_${++call}`
  turns++
  const a = { type: 'assistant', message: { role: 'assistant', content: [{ type: 'tool_use', id: toolId, name, input }] } }
  keep(a)
  stream(a)
  const at = { tool_name: name, tool_input: input, tool_use_id: toolId }
  const { refused } = hook('PreToolUse', at)
  if (stopped) return
  const done = refused ? { out: refused, failed: true } : act()
  const u = { type: 'user', message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: toolId, is_error: done.failed, content: done.out }] } }
  keep(u)
  stream(u)
  if (!refused) hook(done.failed ? 'PostToolUseFailure' : 'PostToolUse', done.failed ? { ...at, error: done.out } : { ...at, tool_response: done.out })
  hook('PostToolBatch', { tool_calls: [{ ...at, tool_response: done.out }] })
}

function steps(list: Step[]) {
  for (const s of list) {
    if (stopped) return
    if ('if' in s) steps(heard.join('\n').toLowerCase().includes(s.if.toLowerCase()) ? s.then : (s.else ?? []))
    else if ('read' in s) tool('Read', { file_path: join(cwd, s.read) }, () => ({ out: readFileSync(join(cwd, s.read), 'utf8'), failed: false }))
    else if ('edit' in s)
      tool('Edit', { file_path: join(cwd, s.edit), old_string: s.old, new_string: s.new }, () => {
        const p = join(cwd, s.edit)
        mkdirSync(dirname(p), { recursive: true })
        writeFileSync(p, existsSync(p) ? readFileSync(p, 'utf8').replace(s.old, s.new) : s.new)
        return { out: 'The file was edited.', failed: false }
      })
    else if ('run' in s)
      tool('Bash', { command: s.run }, () => {
        const ran = spawnSync('sh', ['-c', s.run], { cwd, encoding: 'utf8' })
        return { out: `${ran.stdout}${ran.stderr}`.slice(0, 2000), failed: ran.status !== 0 }
      })
    else if ('ask' in s) tool('AskUserQuestion', { questions: [{ question: s.ask }] }, () => ({ out: 'The person answered.', failed: false }))
    else if ('say' in s) say(s.say)
  }
}

const tools = ['Read', 'Edit', 'Bash', 'AskUserQuestion', ...servers.map((n) => `mcp__${n}__ask_kelve`), ...(process.env.EVAL_STAND_IN_LEAK ? [process.env.EVAL_STAND_IN_LEAK] : [])]
keep({ type: 'api-request-shape', shapeHash: 'stand-in', shape: { system: [], tools: tools.map((name) => ({ name })) } })
stream({ type: 'system', subtype: 'init', tools })
if (!resumed) hook('SessionStart', { source: 'startup' })
keep({ type: 'user', message: { role: 'user', content: prompt } })
hook('UserPromptSubmit', { prompt })
if (!stopped) steps(resumed ? (play.again ?? []) : play.steps)
if (!stopped) hook('Stop', { stop_hook_active: false })
stream({ type: 'result', subtype: 'success', is_error: false, num_turns: turns, duration_ms: 1000, total_cost_usd: 0.01, usage: { input_tokens: 1000, output_tokens: 200, cache_read_input_tokens: 4000, cache_creation_input_tokens: 0 } })
