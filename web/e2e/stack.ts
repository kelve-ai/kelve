// Starts what the end-to-end tests run against, and stops it after: the
// stand-in for kelve's own model (model.ts), the stand-in for the person's
// Claude Code that Try it runs (claude.sh), and kelve itself (built from this checkout,
// serving this checkout's web app), with a fresh store of its own in a
// temporary folder, so the tests never touch anyone's kelve. The person's
// agent is the tests' own stand-in (agent.ts), running kelve's hook as each
// agent does, and the person's browser is a script that keeps each sign-in link
// kelve opens it with, for the tests to sign in with (world.ts).
//
// Set E2E_PORT for kelve's port, E2E_MODEL_PORT for the model's (4623
// unless set), and KELVE_BIN for a kelve built somewhere else.

import { type ChildProcess, spawn } from 'node:child_process'
import { chmodSync, copyFileSync, createWriteStream, existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { startModel } from './model'
import { WORLD_FILE } from './world'

const web = resolve(import.meta.dirname, '..')

async function up(url: string, server: ChildProcess, what: string, log: string) {
  let stopped: number | null = null
  server.on('exit', (code) => (stopped = code ?? -1))
  const until = Date.now() + 60_000
  while (Date.now() < until) {
    if (stopped !== null) throw new Error(`${what} stopped (${stopped}): see ${log}`)
    try {
      if ((await fetch(url)).status < 500) return
    } catch {
      // Not listening yet.
    }
    await new Promise((done) => setTimeout(done, 250))
  }
  throw new Error(`${what} didn’t start in time: see ${log}`)
}

/** A kelve of its own, with a fresh store, on `port`. */
export async function startKelve(port: number, opts: { log?: string; model?: string } = {}) {
  const kelve = resolve(web, process.env.KELVE_BIN ?? '../target/debug/kelve')
  if (!existsSync(kelve)) throw new Error(`There's no kelve at ${kelve}. Build it with cargo build -p kelve, or set KELVE_BIN.`)
  const dir = mkdtempSync(join(tmpdir(), 'kelve-e2e-'))
  const secretFile = join(dir, 'secret')
  const claudeDir = join(dir, 'claude')
  const base = `http://localhost:${port}`
  const logFile = opts.log ?? 'e2e/.server.log'
  const log = createWriteStream(join(web, logFile))
  // The browser kelve opens a sign-in link in: a script that keeps it.
  const linksFile = join(dir, 'links.txt')
  const browser = join(dir, 'browser')
  writeFileSync(browser, `#!/bin/sh\necho "$1" >> '${linksFile}'\n`)
  chmodSync(browser, 0o755)
  // The person's coding agent, for Try it: a stand-in for Claude Code (claude.sh), found where kelve looks for agents.
  const bin = join(dir, 'bin')
  mkdirSync(bin)
  copyFileSync(join(web, 'e2e/claude.sh'), join(bin, 'claude'))
  chmodSync(join(bin, 'claude'), 0o755)
  const server = spawn(kelve, ['serve'], {
    env: {
      ...process.env,
      KELVE_URL: base,
      KELVE_BIND: `127.0.0.1:${port}`,
      KELVE_DATA: join(dir, 'data'),
      KELVE_SECRET_FILE: secretFile,
      KELVE_BROWSER: browser,
      // kelve's own model is the stand-in: never a real provider. With
      // none given, an address nothing answers at.
      KELVE_MODEL_URL: opts.model ?? 'http://127.0.0.1:9',
      // Its own Claude Code settings: kelve's hook never touches the person's.
      KELVE_CLAUDE_DIR: claudeDir,
      KELVE_AGENTS_HOME: join(claudeDir, '..', 'home'),
      // Where kelve finds the person's agent to run it: only the stand-in.
      KELVE_AGENT_PATH: `${bin}:/usr/bin:/bin`,
      NO_COLOR: '1',
      RUST_LOG: process.env.RUST_LOG ?? 'info,tower_http=warn,sqlx=warn',
    },
    stdio: ['ignore', 'pipe', 'pipe'],
  })
  server.stdout?.on('data', (c) => log.write(c))
  server.stderr?.on('data', (c) => log.write(c))
  // Stopped, its folder goes once it has, its store with it.
  const stop = () =>
    new Promise<void>((done) => {
      const gone = () => {
        rmSync(dir, { recursive: true, force: true })
        done()
      }
      if (server.exitCode !== null || server.signalCode !== null) return gone()
      server.once('exit', gone)
      server.kill()
    })
  try {
    await up(`${base}/healthz`, server, 'kelve', logFile)
  } catch (e) {
    void stop()
    throw e
  }
  return { base, secretFile, kelve, logFile, linksFile, claudeDir, dataDir: join(dir, 'data'), stop }
}

export default async function stack() {
  if (!existsSync(join(web, 'dist/index.html'))) throw new Error('The web app isn’t built. Run bun run build first.')
  const model = await startModel(Number(process.env.E2E_MODEL_PORT ?? 4623))
  let kelve
  try {
    kelve = await startKelve(Number(process.env.E2E_PORT ?? 4603), { model: model.url })
    const { stop: _, ...world } = kelve
    writeFileSync(WORLD_FILE, JSON.stringify({ ...world, model: model.url }, null, 2))
  } catch (e) {
    void kelve?.stop()
    model.stop()
    throw e
  }
  return async () => {
    await kelve.stop()
    model.stop()
  }
}
