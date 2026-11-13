// What the eval's tests share: a world of their own (an eval home and a
// Claude Code folder in a temporary folder, never the person's), the
// fixtures, and running a command as a person would.

import { spawn } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

export const evalDir = resolve(import.meta.dirname, '..')
export const sessions = join(evalDir, 'test/fixtures/sessions')
export const fixture = join(sessions, '-w-ledger/7a1c0de0-0000-4e00-8000-00000000f107.jsonl')
export const tasks = join(evalDir, 'tasks')

/** A fresh world: where the eval keeps things, and a Claude Code folder for the stand-in; `done` takes it away. */
export function world() {
  const root = mkdtempSync(join(tmpdir(), 'kelve-eval-test-'))
  const env = { KELVE_EVAL_HOME: join(root, 'eval'), CLAUDE_CONFIG_DIR: join(root, 'claude'), EVAL_CLAUDE: `bun ${join(evalDir, 'test/stand-ins/claude.ts')}` }
  Object.assign(process.env, env)
  return { root, env, done: () => rmSync(root, { recursive: true, force: true }) }
}

/** A play for the stand-in agent, written where it can read it. */
export function playFile(root: string, play: object): string {
  const p = join(root, `play-${Math.random().toString(36).slice(2)}.json`)
  writeFileSync(p, JSON.stringify(play))
  return p
}

/** Runs one of the eval's commands, leaving this process free to answer as a stand-in: how it ended, and what it said. */
export function cli(script: string, a: string[], env: Record<string, string> = {}): Promise<{ code: number; out: string }> {
  return new Promise((done) => {
    const p = spawn('bun', [join(evalDir, script), ...a], { env: { ...process.env, ...env } })
    let out = ''
    p.stdout.on('data', (c) => (out += c))
    p.stderr.on('data', (c) => (out += c))
    p.on('close', (code) => done({ code: code ?? -1, out }))
  })
}
