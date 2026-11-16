// A kelve of the eval's own: a store in a folder of its own, never the
// person's, that kelve's real hook (`kelve moment`) and MCP server (`kelve
// mcp`) read and write, loaded with the persona an arm needs. The eval
// talks to kelve only as an agent does.

import { Database } from 'bun:sqlite'
import { spawnSync } from 'node:child_process'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fail, folder, kelveBin, repo, uuid } from './cli'
import type { Persona } from './persona'

/** Every Claude Code event kelve's hook runs on: the adapter's own fixtures name each one. */
export const CLAUDE_EVENTS = Object.keys(JSON.parse(readFileSync(join(repo, 'crates/core/src/agents/fixtures/claude.json'), 'utf8')) as object)

/** What the hook printed, how it ended, how long it took, and the text the agent's model reads from it. */
export type Said = { out: string; err: string; code: number; ms: number; text: string; refused: boolean }

/** A gift kept in the store's `given`: a line (or a piece of the character, line null) said to an agent or subagent, at which moment and in which form (`listed`, `whole` or `short`; `core`, `voice` or `key/…` for the character). */
export type Gift = { rowid: number; session: string; subagent: string; line: number | null; moment: string; form: string; calls: number }

export type Kelve = {
  dir: string
  /** The environment every `kelve` command for this kelve needs, and only it. */
  env: Record<string, string>
  /** Runs kelve's hook on one of Claude Code's events. */
  hook: (on: string, event: Record<string, unknown>) => Said
  /** Opens its store. */
  store: () => Database
}

/** Text a hook's answer gives the agent's model, in any of the ways Claude Code takes it. */
export function spoken(out: string, err: string, code: number): { text: string; refused: boolean } {
  if (code === 2) return { text: err, refused: false }
  if (!out) return { text: '', refused: false }
  try {
    const v = JSON.parse(out) as { hookSpecificOutput?: Record<string, string>; reason?: string }
    const h = v.hookSpecificOutput ?? {}
    if (h.permissionDecision === 'deny') return { text: h.permissionDecisionReason ?? '', refused: true }
    return { text: h.additionalContext ?? v.reason ?? '', refused: false }
  } catch {
    return { text: out, refused: false }
  }
}

/** A kelve in `dir`, its store made and empty of sessions. */
export function kelve(dir: string): Kelve {
  const data = folder(dir, 'data')
  const secret = join(dir, 'secret')
  if (!existsSync(secret)) writeFileSync(secret, uuid(), { mode: 0o600 })
  if (!existsSync(kelveBin())) fail('kelve isn’t built. Build it with: cargo build -p kelve')
  const env = { KELVE_DATA: data, KELVE_SECRET_FILE: secret, NO_COLOR: '1' }
  const hook = (on: string, event: Record<string, unknown>): Said => {
    const started = performance.now()
    const ran = spawnSync(kelveBin(), ['moment', '--agent', 'claude', '--on', on], {
      input: JSON.stringify({ hook_event_name: on, ...event }),
      env: { PATH: process.env.PATH ?? '', HOME: process.env.HOME ?? '', ...env },
      encoding: 'utf8',
    })
    const ms = performance.now() - started
    const [out, err, code] = [ran.stdout.trim(), ran.stderr.trim(), ran.status ?? -1]
    return { out, err, code, ms, ...spoken(out, err, code) }
  }
  const k: Kelve = { dir, env, hook, store: () => new Database(join(data, 'kelve.db')) }
  if (!existsSync(join(data, 'kelve.db'))) {
    // kelve's hook makes its store the first time it runs.
    hook('SessionStart', { session_id: 'eval-setup', cwd: dir, source: 'startup' })
    forget(k)
  }
  return k
}

/** Clears every session the store knows: what each was given, its log and its transcript. */
export function forget(k: Kelve) {
  const db = k.store()
  db.exec('delete from given; delete from session_events; delete from session_transcripts; delete from briefs; delete from held_for_agent;')
  db.close()
}

/** Loads a persona into the store in place of whatever was there (none for the arm with no lines): each line's key and the id the store gave it. */
export function load(k: Kelve, p: Persona | null): Map<string, number> {
  const ids = new Map<string, number>()
  const db = k.store()
  db.transaction(() => {
    db.exec('delete from given; delete from lines;')
    db.query("insert into persona (id, name, character, character_at) values (1, ?, ?, ?) on conflict (id) do update set name = excluded.name, character = excluded.character, character_at = excluded.character_at")
      .run(p?.name ?? '', p?.character ?? '', Date.now())
    for (const l of p?.lines ?? []) {
      const r = db
        .query(
          `insert into lines (cue, act, rather, unless, reason, sentence, said, trait, area, origin, situations, moments, made)
           values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
        )
        .run(l.when, l.act, l.rather, l.unless, l.reason, l.sentence, JSON.stringify(l.said), l.trait, l.area, JSON.stringify(l.origin ?? { kind: 'unknown' }), JSON.stringify(l.situations), JSON.stringify(l.moments ?? []), Date.now() - 60_000)
      ids.set(l.key, Number(r.lastInsertRowid))
    }
  })()
  db.close()
  return ids
}

/** Gifts kept after the one numbered `after`: what was given, never when kelve first saw a session or one compacted. */
export function gifts(db: Database, after = 0): Gift[] {
  return db.query<Gift>("select rowid, session, subagent, line, moment, form, calls from given where rowid > ? and form != '' order by rowid").all(after)
}

/** The newest gift's number. */
export const lastGift = (db: Database) => db.query<{ n: number | null }>('select max(rowid) as n from given').get()?.n ?? 0

/**
 * Claude Code settings that run this kelve's hook on every event kelve
 * uses, as `kelve setup` writes them, beside the harness's own hooks
 * (`extra`, by event). Given with `--settings` and `--setting-sources
 * project`, they're the only hooks the agent runs.
 */
export function claudeSettings(k: Kelve, extra: Record<string, string[]> = {}): object {
  const envs = Object.entries(k.env).map(([n, v]) => `${n}=${JSON.stringify(v)}`).join(' ')
  const hooks: Record<string, unknown[]> = {}
  for (const on of new Set([...CLAUDE_EVENTS, ...Object.keys(extra)])) {
    const commands = [...(CLAUDE_EVENTS.includes(on) ? [`${envs} ${JSON.stringify(kelveBin())} moment --agent claude --on ${on}`] : []), ...(extra[on] ?? [])]
    hooks[on] = [{ hooks: commands.map((command) => ({ type: 'command', command })) }]
  }
  return { hooks }
}

/** An MCP configuration with this kelve's server alone, for `--strict-mcp-config --mcp-config`. */
export function mcpConfig(k: Kelve): object {
  return { mcpServers: { kelve: { command: kelveBin(), args: ['mcp'], env: k.env } } }
}
