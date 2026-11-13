// kelve, for developing it: one command for all of it. A kelve of its own,
// with a fresh store, beside a stand-in for kelve's own model, and the web
// app with hot reload, on ports of their own, so your own kelve is never
// touched and nothing costs anything. Then be kelve's agent yourself, on the
// example project. See docs/developing.md.
//
//   bun dev/kelve.ts up              build what's stale, then start it all; Ctrl C or `down` stops it
//        --keep                      keep the store from last time
//        --watch                     rebuild and restart kelve when its Rust changes
//   bun dev/kelve.ts status          what's running, and where
//   bun dev/kelve.ts down            stops all of it
//   bun dev/kelve.ts moment <json>   one of Claude Code's hook events, as kelve's hook gets it
//   bun dev/kelve.ts link            opens your browser on the sandbox, signed in
//   bun dev/kelve.ts mcp             the line that gives your own agent the sandbox's kelve
//
// KELVE_DEV_PORT moves kelve (4698); the web app is on the port above, and
// the stand-in model on the port below.

import { type ChildProcess, spawn, spawnSync } from 'node:child_process'
import { createWriteStream, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { connect } from 'node:net'
import { join, resolve } from 'node:path'
import { startModel } from '../web/e2e/model'
import { makeLedger } from './example/make'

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

/** The sandbox kelve's environment: everything a `kelve` command needs to find it, and only it. */
const env = {
  KELVE_URL: `http://localhost:${webPort}`,
  KELVE_BIND: `127.0.0.1:${port}`,
  KELVE_DATA: join(home, 'data'),
  KELVE_SECRET_FILE: join(home, 'secret'),
  // kelve's own model is the stand-in: never a real provider.
  KELVE_MODEL_URL: `http://127.0.0.1:${ports.model}`,
  // The sandbox's own Claude Code settings, so kelve's hook never touches yours.
  KELVE_CLAUDE_DIR: join(home, 'claude'),
  // And a home of its own for other agents' hooks.
  KELVE_AGENTS_HOME: join(home, 'home'),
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
  // As `kelve open` starts it: it opens no browser until it's asked to.
  const kelve = start(kelveBin, ['serve', '--background'], 'kelve.log', { ...env, NO_COLOR: '1' })
  await waitFor(`${kelveUrl}/healthz`, 'kelve')
  return kelve
}

/** Asks kelve to open your browser on the sandbox, signed in, and says whether it did. */
async function openBrowser() {
  const res = await fetch(`${kelveUrl}/api/signin-link`, { method: 'POST', headers: { authorization: `Bearer ${secret()}` } })
  const { opened } = (await res.json()) as { opened: boolean }
  say(opened ? 'kelve opened your browser, signed in.' : 'kelve couldn’t open your browser: see .sandbox/kelve.log')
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
  // Your browser, opened on it, signed in.
  await openBrowser()
  writeFileSync(upFile, JSON.stringify({ pid: process.pid, processes: started.map((s) => ({ what: s.what, pid: s.p.pid ?? 0, port: s.port })) } satisfies Up, null, 1))
  say(
    '',
    'kelve is up. Nothing costs anything: kelve’s model is the stand-in.',
    '',
    `  kelve           ${env.KELVE_URL}  (the web app, with hot reload; kelve itself on ${ports.kelve})`,
    `  kelve’s model   http://127.0.0.1:${ports.model}  (the stand-in, both providers’)`,
    '  the example     .sandbox/ledger: a payments service',
    '',
    'Logs are in .sandbox/: kelve.log, web.log.',
    '',
    'Try first:',
    '  bun dev/kelve.ts link      opens your browser on it again, signed in',
    '  bun dev/kelve.ts status    what’s running;  bun dev/kelve.ts down  stops it all, as Ctrl C does here',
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
  say(up ? 'Stopped the sandbox: kelve, the web app and the stand-in model.' : 'The sandbox wasn’t running.')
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
  case 'link':
    need()
    await openBrowser()
    break
  case 'mcp':
    need()
    say(
      'Give your own agent the sandbox’s kelve, for Claude Code:',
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
