// kelve, for developing it: one command for all of it. A kelve of its own,
// with a fresh store, beside a stand-in for kelve's own model, and the web
// app with hot reload, on ports of their own, so your own kelve is never
// touched and nothing costs anything. Then be kelve's agent yourself, or let
// the example's agent be it. See docs/developing.md.
//
//   bun dev/kelve.ts up              build what's stale, then start it all; Ctrl C or `down` stops it
//        --keep                      keep the store from last time
//        --watch                     rebuild and restart kelve when its Rust changes
//   bun dev/kelve.ts status          what's running, and where
//   bun dev/kelve.ts down            stops all of it
//   bun dev/kelve.ts story           the example's agent walks the loop, through the real MCP and
//                                    hook paths, while you play the person: it works, hands the
//                                    work over and writes its account; kelve's model finds the
//                                    decisions; you correct one, and it becomes a rule
//   bun dev/kelve.ts agent           the example's agent hands its change over, and writes its account
//        --live                      print each call as it makes it
//   bun dev/kelve.ts moment <json>   one of Claude Code's hook events, as kelve's hook gets it
//   bun dev/kelve.ts link            a link that signs your browser in
//   bun dev/kelve.ts tools           kelve's MCP tools, as an agent sees them
//   bun dev/kelve.ts call <tool> [json | @file]
//                                    one MCP call, as an agent makes it
//   bun dev/kelve.ts mcp             the line that gives your own agent the sandbox's tools
//
// KELVE_DEV_PORT moves kelve (4698); the web app is on the port above, and
// the stand-in model on the port below.

import { type ChildProcess, spawn, spawnSync } from 'node:child_process'
import { createWriteStream, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { connect } from 'node:net'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { startModel } from '../web/e2e/model'
import { answer, type Job } from './example/agent'
import { changeFiles, exampleChange, git, makeLedger, writeChange } from './example/make'
import { standInShell } from './example/shell'

const repo = resolve(import.meta.dirname, '..')
const home = join(repo, '.sandbox')
const port = Number(process.env.KELVE_DEV_PORT ?? 4698)
/** Every port the sandbox takes, around kelve's. */
const ports = { kelve: port, web: port + 1, model: port - 1 }
const webPort = ports.web
const kelveBin = join(repo, 'target/debug/kelve')
const ledger = join(home, 'ledger')
/** What `up` started, for `status` and `down`. */
const upFile = join(home, 'up.json')
/** The key the sandbox gives kelve's model: the stand-in takes any. */
const SANDBOX_KEY = 'sk-ant-api03-sandbox-stand-in-key-0123456789'

/** The sandbox kelve's environment: everything a `kelve` command needs to find it, and only it. */
const env = {
  KELVE_URL: `http://localhost:${webPort}`,
  KELVE_BIND: `127.0.0.1:${port}`,
  KELVE_DATA: join(home, 'data'),
  KELVE_SECRET_FILE: join(home, 'secret'),
  KELVE_UTC_OFFSET_MINUTES: '0',
  // kelve's own model is the stand-in: never a real provider.
  KELVE_MODEL_URL: `http://127.0.0.1:${ports.model}`,
  // The sandbox's own Claude Code settings, so kelve's hook never touches yours.
  KELVE_CLAUDE_DIR: join(home, 'claude'),
  // And a home of its own for other agents' hooks.
  KELVE_AGENTS_HOME: join(home, 'home'),
  // Where an older kelve's skills would be: never yours.
  KELVE_SKILLS: join(home, 'skills'),
  // A comparison's runs find the example's stand-in for Claude Code first,
  // so the sandbox never starts a real agent, or spends your plan.
  KELVE_RUN_PATH: join(repo, 'dev/example/bin'),
  // Its runs, in the system's temporary folder, where the repo's own
  // AGENTS.md can't reach a run, by this sandbox's port.
  KELVE_RUNS: join(tmpdir(), `kelve-sandbox-runs-${port}`),
}
/** Where kelve itself answers, behind the web app. */
const kelveUrl = `http://127.0.0.1:${port}`

const say = (...lines: string[]) => console.log(lines.join('\n'))
const secret = () => readFileSync(env.KELVE_SECRET_FILE, 'utf8').trim()
const flag = (name: string) => process.argv.includes(name)

function need() {
  if (!existsSync(env.KELVE_SECRET_FILE)) {
    say('The sandbox isn’t running. Start it with: bun dev/kelve.ts up')
    process.exit(1)
  }
}

/** Every sign-in link the sandbox kelve has shown, newest last. */
function links(): string[] {
  try {
    return [...readFileSync(join(home, 'kelve.log'), 'utf8').matchAll(/https?:\/\/\S+\/signin\?token=[\w-]+(?:&opened=\d+)?/g)].map((m) => m[0])
  } catch {
    return []
  }
}

async function waitFor(url: string, what: string) {
  for (let i = 0; i < 480; i++) {
    try {
      if ((await fetch(url)).status < 500) return
    } catch {
      // Not listening yet.
    }
    await new Promise((done) => setTimeout(done, 250))
  }
  throw new Error(`${what} didn’t start: see .sandbox/`)
}

/** Builds kelve; cargo leaves what hasn't changed. */
function build() {
  say('Building kelve…')
  if (spawnSync('cargo', ['build', '-p', 'kelve'], { cwd: repo, stdio: 'inherit' }).status !== 0) process.exit(1)
}

/** The environment every process the sandbox starts gets: this one's, without any model's key. */
function keyless(): Record<string, string | undefined> {
  const out = { ...process.env }
  for (const k of ['ANTHROPIC_API_KEY', 'CLAUDE_CODE_OAUTH_TOKEN', 'OPENAI_API_KEY']) delete out[k]
  delete out.PORT
  return out
}

/** Starts a process, its output to a log in the sandbox. */
function start(bin: string, args: string[], log: string, extra: Record<string, string> = {}, cwd = repo): ChildProcess {
  const p = spawn(bin, args, { cwd, env: { ...keyless(), ...extra }, stdio: ['ignore', 'pipe', 'pipe'] })
  const out = createWriteStream(join(home, log), { flags: 'a' })
  p.stdout?.pipe(out)
  p.stderr?.pipe(out)
  return p
}

/**
 * One of Claude Code's hook events, given to `kelve moment` as kelve's hook
 * gives it, in the example project: what kelve says back to the agent.
 */
function moment(event: Record<string, unknown>, session = 'example-session'): string {
  const input = { ...(event.tool_input as Record<string, unknown> | undefined) }
  if (typeof input.file_path === 'string' && !input.file_path.startsWith('/')) input.file_path = join(ledger, input.file_path)
  const full = { session_id: session, cwd: ledger, ...event, tool_input: input }
  const out = spawnSync(kelveBin, ['moment', '--agent', 'claude', '--on', String(event.hook_event_name)], { input: JSON.stringify(full), env: { ...process.env, ...env, KELVE_URL: kelveUrl }, encoding: 'utf8' })
  const text = out.stdout.trim()
  if (!text) return ''
  try {
    const said = JSON.parse(text) as { hookSpecificOutput?: { additionalContext?: string }; reason?: string }
    return said.hookSpecificOutput?.additionalContext ?? said.reason ?? text
  } catch {
    return text
  }
}

async function startKelve() {
  // The person's yes to kelve starting their agent for comparisons, as
  // setup keeps it: the agent is the example's stand-in.
  mkdirSync(env.KELVE_DATA, { recursive: true })
  writeFileSync(join(env.KELVE_DATA, 'check-runs.json'), '{"agent":"claude"}\n')
  // The login shell kelve asks for the environment a run starts with: the
  // example's stand-in, so the sandbox never runs your profile.
  const forStandIn = Object.fromEntries(Object.entries(process.env).filter((e): e is [string, string] => e[0].startsWith('KELVE_STAND_IN_') && e[1] !== undefined))
  const { shell } = standInShell(join(home, 'shell'), { KELVE_STAND_IN_KELVE: kelveBin, ...forStandIn })
  const kelve = start(kelveBin, ['serve'], 'kelve.log', { ...env, NO_COLOR: '1', SHELL: shell })
  await waitFor(`${kelveUrl}/healthz`, 'kelve')
  return kelve
}

/** The newest Rust source's time: what `--watch` rebuilds on. */
function rustChanged(): number {
  let newest = 0
  const walk = (dir: string) => {
    for (const f of readdirSync(dir, { withFileTypes: true })) {
      const p = join(dir, f.name)
      if (f.isDirectory()) walk(p)
      else if (f.name.endsWith('.rs') || f.name.endsWith('.sql')) newest = Math.max(newest, statSync(p).mtimeMs)
    }
  }
  walk(join(repo, 'crates'))
  return newest
}

/** What `up` started, as `status` and `down` read it. */
type Up = { pid: number; processes: Array<{ what: string; pid: number; port?: number }> }

const alive = (pid: number) => {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

/** What `up` started, if it's still running. */
function running(): Up | null {
  try {
    const up = JSON.parse(readFileSync(upFile, 'utf8')) as Up
    return alive(up.pid) ? up : null
  } catch {
    return null
  }
}

/** Whether something is listening on a port of this computer's, on either loopback. */
async function listening(p: number): Promise<boolean> {
  const on = (host: string) =>
    new Promise<boolean>((done) => {
      const s = connect({ host, port: p })
      s.once('connect', () => (s.destroy(), done(true)))
      s.once('error', () => done(false))
    })
  return (await on('127.0.0.1')) || (await on('::1'))
}

async function up() {
  if (running()) {
    say('The sandbox is up already. Stop it first: bun dev/kelve.ts down')
    process.exit(1)
  }
  for (const [what, p] of [['kelve', ports.kelve], ['the web app', ports.web], ['the stand-in model', ports.model]] as const) {
    if (await listening(p)) {
      say(`Port ${p}, for ${what}, is taken by something else. Stop it, or move the sandbox with KELVE_DEV_PORT=…`)
      process.exit(1)
    }
  }
  build()
  if (!flag('--keep')) rmSync(home, { recursive: true, force: true })
  rmSync(env.KELVE_RUNS, { recursive: true, force: true })
  mkdirSync(home, { recursive: true })
  writeFileSync(join(home, 'env'), Object.entries(env).map(([k, v]) => `export ${k}=${v}`).join('\n') + '\n')
  if (!existsSync(ledger)) makeLedger(ledger)

  const started: Array<{ what: string; p: ChildProcess; port?: number }> = []
  let stopping = false
  let restarting = false
  const model = await startModel(ports.model)
  const stop = (code = 0) => {
    if (stopping) return
    stopping = true
    for (const s of [...started].reverse()) s.p.kill()
    model.stop()
    rmSync(upFile, { force: true })
    process.exit(code)
  }
  process.on('SIGINT', () => stop())
  process.on('SIGTERM', () => stop())
  const failed = (e: unknown) => {
    say(`The sandbox couldn’t start: ${e instanceof Error ? e.message : String(e)}`)
    stop(1)
  }
  process.on('uncaughtException', failed)
  process.on('unhandledRejection', failed)
  const keep = (what: string, p: ChildProcess, port?: number) => {
    started.push({ what, p, port })
    p.on('exit', (code) => {
      if (stopping || restarting) return
      say(`${what} stopped (${code}): see .sandbox/`)
      stop(1)
    })
    return p
  }
  let kelve = keep('kelve', await startKelve(), ports.kelve)
  keep('The web app', start('bun', ['run', 'dev'], 'web.log', { KELVE_SERVER: kelveUrl, KELVE_WEB_PORT: String(webPort) }, join(repo, 'web')), ports.web)
  await waitFor(`${env.KELVE_URL}/healthz`, 'The web app')
  // A key for kelve's model, as you'd give one in Settings: the stand-in takes any.
  await person(await session()).post('/api/settings/model', { provider: 'anthropic', key: SANDBOX_KEY })
  writeFileSync(upFile, JSON.stringify({ pid: process.pid, processes: started.map((s) => ({ what: s.what, pid: s.p.pid ?? 0, port: s.port })) } satisfies Up, null, 1))
  say(
    '',
    'kelve is up. Nothing costs anything: kelve’s model is the stand-in, and the agent is the example’s.',
    '',
    `  kelve           ${env.KELVE_URL}  (the web app, with hot reload; kelve itself on ${ports.kelve})`,
    `  kelve’s model   http://127.0.0.1:${ports.model}  (the stand-in, both providers’)`,
    `  the example     .sandbox/ledger: a payments service, and the change "${exampleChange().commit}"`,
    '',
    'Logs are in .sandbox/: kelve.log, web.log.',
    '',
    'Try first:',
    '  bun dev/kelve.ts story     the example’s agent walks the loop while you watch home, the log and the persona',
    '  bun dev/kelve.ts status    what’s running;  bun dev/kelve.ts down  stops it all, as Ctrl C does here',
    '',
    `Sign your browser in: ${links().pop() ?? 'bun dev/kelve.ts link'}`,
  )
  if (flag('--watch')) {
    let seen = rustChanged()
    say('Watching the Rust: kelve restarts when it changes.')
    setInterval(async () => {
      const now = rustChanged()
      if (now === seen || restarting) return
      seen = now
      restarting = true
      say('The Rust changed: building kelve…')
      if (spawnSync('cargo', ['build', '-p', 'kelve'], { cwd: repo, stdio: 'inherit' }).status === 0) {
        kelve.kill()
        await new Promise((done) => setTimeout(done, 500))
        started.splice(started.findIndex((s) => s.p === kelve), 1)
        kelve = keep('kelve', await startKelve(), ports.kelve)
        say('kelve restarted.')
      }
      restarting = false
    }, 1500)
  }
  await new Promise(() => {})
}

async function status() {
  const up = running()
  if (!up) {
    say('The sandbox isn’t running. Start it with: bun dev/kelve.ts up')
    return
  }
  say(`The sandbox is up (process ${up.pid}).`, '')
  for (const p of up.processes) {
    const ok = alive(p.pid) && (p.port === undefined || (await listening(p.port)))
    say(`  ${ok ? '✓' : '✗'} ${p.what.padEnd(20)}${p.port ? `127.0.0.1:${p.port}` : ''}${ok ? '' : '  not running: see .sandbox/'}`)
  }
  say('', `kelve is at ${env.KELVE_URL}.`)
}

async function down() {
  const up = running()
  if (up) {
    process.kill(up.pid, 'SIGTERM')
    for (let i = 0; i < 100 && alive(up.pid); i++) await new Promise((d) => setTimeout(d, 200))
    for (const p of up.processes) if (alive(p.pid)) process.kill(p.pid, 'SIGTERM')
  }
  rmSync(upFile, { force: true })
  rmSync(env.KELVE_RUNS, { recursive: true, force: true })
  say(up ? 'Stopped the sandbox: kelve, the web app and the stand-in model.' : 'The sandbox wasn’t running.')
}

async function agentCall<T>(path: string, body: unknown): Promise<T> {
  const res = await fetch(`${kelveUrl}${path}`, {
    method: 'POST',
    headers: { authorization: `Bearer ${secret()}`, 'content-type': 'application/json' },
    body: JSON.stringify(body),
  })
  if (!res.ok) throw new Error(`kelve said no to ${path}: ${await res.text()}`)
  return (await res.json()) as T
}

const caller = { agent: 'claude-code', model: 'example', plan: 'pro' }

/** The example's agent writes its account of what it handed over, as kelve asks: whether one came. */
async function account(only: number, live: boolean): Promise<boolean> {
  for (let i = 0; i < 40; i++) {
    const got = await agentCall<Job | { preparing: true } | null>('/api/agent/next', { ...caller, for: only })
    if (!got || 'preparing' in got) {
      await new Promise((d) => setTimeout(d, 250))
      continue
    }
    if (live) say(`  next_job → ${got.about}`)
    const handed: { taken: string; why?: string } = await agentCall('/api/agent/answer', { ...caller, for: only, job: got.job, answer: answer(got), more: false })
    if (handed.taken !== 'yes') throw new Error(`kelve didn’t take the account: ${handed.why}`)
    if (live) say('  hand_in → taken')
    return true
  }
  return false
}

async function agent() {
  need()
  await agentCall('/api/agent/hello', caller)
  const c = exampleChange()
  const opened = await agentCall<{ id: number; title: string }>('/api/agent/open', { ...caller, what: 'change', path: ledger, commit: git(ledger, 'rev-parse', 'HEAD'), said: c.said, title: c.title })
  say(`Handed over ${opened.title}.`)
  say((await account(opened.id, flag('--live'))) ? 'Wrote its account. What it decided shows on home once kelve’s model has read it.' : 'kelve didn’t ask for an account.')
}

/** A browser's session, signed in with a link, for asking kelve what a person would. */
async function session(): Promise<string> {
  const before = links().length
  await fetch(`${kelveUrl}/api/signin-link`, { method: 'POST', headers: { authorization: `Bearer ${secret()}` } })
  for (let i = 0; i < 40 && links().length === before; i++) await new Promise((d) => setTimeout(d, 100))
  const link = new URL(links().pop()!)
  const res = await fetch(`${kelveUrl}${link.pathname}${link.search}`, { redirect: 'manual' })
  return (res.headers.get('set-cookie') ?? '').split(';')[0]
}

/** The person, in their browser: what kelve's app asks, and does, as them. */
function person(cookie: string) {
  const call = async <T>(path: string, body?: unknown): Promise<T> => {
    const res = await fetch(`${kelveUrl}${path}`, {
      method: body === undefined ? 'GET' : 'POST',
      headers: { cookie, ...(body === undefined ? {} : { 'content-type': 'application/json' }) },
      body: body === undefined ? undefined : JSON.stringify(body),
    })
    if (!res.ok) throw new Error(`kelve said no to ${path}: ${await res.text()}`)
    return (await res.json()) as T
  }
  return { get: <T>(path: string) => call<T>(path), post: <T>(path: string, body: unknown = {}) => call<T>(path, body) }
}

type LogView = { handover: number; state: string; title: string; requests: Array<{ steps: Array<{ step: string; id?: number; chose?: string }> }> }

/**
 * The loop, as it goes for someone using kelve: the example's agent, through
 * `kelve mcp` and kelve's hook as Claude Code runs them, makes the ledger's
 * change while they talk to it, and hands it over; kelve asks it for its
 * account, and it writes it. kelve's model, the stand-in, finds what it
 * decided. Then, through the app's own calls, the person corrects a
 * decision, and kelve's model writes it down as a rule in their persona.
 */
async function story() {
  need()
  const live = flag('--live')
  const session_id = `story-${Date.now()}`
  const hook = (event: Record<string, unknown>) => moment(event, session_id)
  const step = (line: string) => say('', line)
  const c = exampleChange()

  // kelve's hook in the sandbox's own Claude Code settings, as setup puts it in yours.
  spawnSync(kelveBin, ['hook', 'install', 'claude'], { env: { ...process.env, ...env, KELVE_URL: kelveUrl }, stdio: 'ignore' })
  step('Your agent starts on the ledger, as it was before the change.')
  makeLedger(ledger, false)
  const mcp = await McpSession.start(ledger)
  const prompt = 'Make calls to the bank safe to retry: back off, stop while the bank is down, and never charge twice.'
  say(`  You: “${prompt}”`)
  hook({ hook_event_name: 'UserPromptSubmit', prompt })
  hook({ hook_event_name: 'PostToolUse', tool_name: 'Read', tool_input: { file_path: 'src/bank/mod.rs' } })
  const files = changeFiles()
  for (const f of files) {
    writeChange(ledger, f)
    hook({ hook_event_name: 'PostToolUse', tool_name: 'Write', tool_input: { file_path: f } })
  }
  say(`  It writes ${files.length} files.`)
  const correction = 'No, open the breaker after five failures in a row, not three, and say so in the error.'
  say(`  You: “${correction}”`)
  hook({ hook_event_name: 'UserPromptSubmit', prompt: correction })
  const held = hook({ hook_event_name: 'Stop' })
  if (held) say(`  kelve’s hook, as the turn ends: ${held.split('\n')[0].slice(0, 160)}`)

  step('It hands the work over in kelve, and writes the account kelve asks for.')
  const opened = await mcp.call('hand_over', { what: 'change', path: '.', title: c.title, said: c.said })
  say(`  hand_over → ${opened.split('. ')[0]}.`)
  const only = Number(/giving for: (\d+)/.exec(opened)?.[1] ?? 0)
  if (!only || !(await account(only, live))) throw new Error('kelve didn’t ask for the account: see .sandbox/kelve.log')
  mcp.stop()

  step('kelve’s model reads what it did, and finds what it decided.')
  const me = person(await session())
  let log: LogView | null = null
  for (let i = 0; i < 120; i++) {
    log = await me.get<LogView | null>('/api/log')
    if (log?.state === 'ready') break
    await new Promise((d) => setTimeout(d, 500))
  }
  if (!log || log.state !== 'ready') throw new Error('The decision log didn’t come: see .sandbox/kelve.log')
  const decisions = log.requests.flatMap((r) => r.steps).filter((s) => s.step === 'decision')
  say(`  ${decisions.length} decision${decisions.length === 1 ? '' : 's'}: ${decisions.map((d) => `“${d.chose}”`).join(', ')}`)

  const first = decisions[0]
  if (first?.id) {
    const words = 'Ask me first. A dependency is a decision of its own.'
    step(`You correct the first: “${words}”`)
    await me.post(`/api/log/decisions/${first.id}/correct`, { words })
    say('  kelve’s model writes it down as a rule in your persona.')
  }

  say(
    '',
    'That’s the loop. Look at it in kelve:',
    `  home         ${env.KELVE_URL}/#/`,
    `  the log      ${env.KELVE_URL}/#/log/${log.handover}`,
    `  the persona  ${env.KELVE_URL}/#/decide`,
  )
}

/** One MCP session with `kelve mcp`, as an agent's, working in `cwd`: kept open for many calls. */
class McpSession {
  private buf = ''
  private id = 0
  private waiting = new Map<number, (v: any) => void>()
  private constructor(private p: ReturnType<typeof spawn>) {
    p.stdout!.on('data', (c) => {
      this.buf += c
      for (let i = this.buf.indexOf('\n'); i >= 0; i = this.buf.indexOf('\n')) {
        const line = this.buf.slice(0, i)
        this.buf = this.buf.slice(i + 1)
        if (line.trim()) {
          const m = JSON.parse(line)
          this.waiting.get(m.id)?.(m)
        }
      }
    })
  }

  static async start(cwd = repo): Promise<McpSession> {
    need()
    const s = new McpSession(spawn(kelveBin, ['mcp'], { cwd, env: { ...process.env, ...env }, stdio: ['pipe', 'pipe', 'inherit'] }))
    await s.rpc('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: process.env.SANDBOX_AGENT ?? 'claude-code', version: 'sandbox' } })
    s.p.stdin!.write(`${JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' })}\n`)
    return s
  }

  rpc(method: string, params: unknown): Promise<any> {
    return new Promise((done) => {
      const n = ++this.id
      this.waiting.set(n, done)
      this.p.stdin!.write(`${JSON.stringify({ jsonrpc: '2.0', id: n, method, params })}\n`)
    })
  }

  /** One of kelve's tools: what it says, as text. */
  async call(tool: string, args: unknown): Promise<string> {
    const out = await this.rpc('tools/call', { name: tool, arguments: args })
    if (out.error) throw new Error(`kelve said no to ${tool}: ${JSON.stringify(out.error)}`)
    return (out.result?.content ?? []).map((c: { text?: string }) => c.text ?? JSON.stringify(c)).join('\n')
  }

  stop() {
    this.p.stdin!.end()
    this.p.kill()
  }
}

/** One MCP session with `kelve mcp`, as an agent's: initialize, then one request. */
async function mcp(method: string, params: unknown): Promise<any> {
  const s = await McpSession.start()
  const out = await s.rpc(method, params)
  s.stop()
  return out
}

async function call(tool: string, raw?: string) {
  const args = raw ? JSON.parse(raw.startsWith('@') ? readFileSync(raw.slice(1), 'utf8') : raw) : {}
  const out = await mcp('tools/call', { name: tool, arguments: args })
  if (out.error) {
    say(`kelve said no: ${JSON.stringify(out.error)}`)
    process.exit(1)
  }
  for (const c of out.result?.content ?? []) say(c.text ?? JSON.stringify(c))
  if (out.result?.isError) process.exit(1)
}

const [command, ...rest] = process.argv.slice(2).filter((a) => !a.startsWith('--'))
switch (command) {
  case 'up':
    await up()
    break
  case 'status':
    await status()
    break
  case 'down':
    await down()
    break
  case 'story':
    await story()
    break
  case 'agent':
    await agent()
    break
  case 'link': {
    need()
    const before = links().length
    await fetch(`${kelveUrl}/api/signin-link`, { method: 'POST', headers: { authorization: `Bearer ${secret()}` } })
    await new Promise((done) => setTimeout(done, 300))
    say(links().length > before ? links().pop()! : 'kelve opened your browser, signed in.')
    break
  }
  case 'tools': {
    const out = await mcp('tools/list', {})
    for (const t of out.result.tools) say(`${t.name}: ${t.description}`, `  takes ${JSON.stringify(t.inputSchema.properties)}`, '')
    break
  }
  case 'call':
    if (!rest[0]) {
      say('bun dev/kelve.ts call <tool> [json | @file]')
      process.exit(1)
    }
    await call(rest[0], rest[1])
    break
  case 'mcp':
    need()
    say(
      'Give your own agent the sandbox’s tools, for Claude Code:',
      '',
      `  claude mcp add kelve-sandbox ${Object.entries(env).map(([k, v]) => `-e ${k}=${v}`).join(' ')} -- ${kelveBin} mcp`,
      '',
      'Any other agent: an MCP server over stdio that runs',
      `  ${kelveBin} mcp`,
      'with this environment:',
      ...Object.entries(env).map(([k, v]) => `  ${k}=${v}`),
    )
    break
  case 'moment': {
    need()
    if (!rest[0]) {
      say('bun dev/kelve.ts moment \'{"hook_event_name":"PostToolUse","tool_name":"Read","tool_input":{"file_path":"src/retry.rs"}}\'')
      process.exit(1)
    }
    say(moment(JSON.parse(rest[0]), process.env.SANDBOX_SESSION ?? 'sandbox-session') || 'kelve had nothing for that.')
    break
  }
  default:
    say(readFileSync(import.meta.filename, 'utf8').split('\n').filter((l) => l.startsWith('//')).map((l) => l.slice(3)).join('\n'))
    process.exit(command ? 1 : 0)
}
