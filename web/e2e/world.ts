// The world the end-to-end tests run in, as the stack seeded it; signing a
// browser in the way `kelve open` does; the person's agent, standing in;
// and a small repository for it to hand over.

import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { agent, type Agent } from './agent'

export interface World {
  base: string
  /** The secret kelve shares with its command line, and `kelve mcp`. */
  secretFile: string
  kelve: string
  /** Where kelve writes what it says, as its person sees it where `kelve serve` runs. */
  logFile: string
  /** The stand-in for kelve's hosted service. */
  graph: string
  /** The stand-in for kelve's own model, both providers' (model.ts). */
  model: string
  /** The tests' own Claude Code folder, where kelve's hook goes. */
  claudeDir: string
  /** The person's own skills, as this kelve reads them. */
  skillsDir: string
  /** Where this kelve keeps its store. */
  dataDir: string
  /** Where the stand-in for Claude Code is told how to be: a file `signed-out` there, and its command line isn't signed in. */
  standInDir: string
}

export const WORLD_FILE = new URL('./.world.json', import.meta.url)

export function world(): World {
  return JSON.parse(readFileSync(WORLD_FILE, 'utf8')) as World
}

export function secret(w: Pick<World, 'secretFile'> = world()): string {
  return readFileSync(w.secretFile, 'utf8').trim()
}

/** The person's agent, standing in, for the tests' kelve, or another. */
export function me(w: Pick<World, 'base' | 'secretFile'> = world()): Agent {
  return agent(w.base, secret(w))
}

/** Every sign-in link kelve has shown where it runs, oldest first. */
export function shown(logFile: string): string[] {
  try {
    return [...readFileSync(new URL(`../${logFile}`, import.meta.url), 'utf8').matchAll(/https?:\/\/\S+\/signin\?token=[\w-]+(?:&opened=\d+)?/g)].map((m) => m[0])
  } catch {
    return []
  }
}

/** Waits for kelve to show a sign-in link where it runs, newer than `before` of them. */
export async function newLink(logFile: string, before: number): Promise<string> {
  const until = Date.now() + 5_000
  while (Date.now() < until) {
    const links = shown(logFile)
    if (links.length > before) return links[links.length - 1]
    await new Promise((done) => setTimeout(done, 50))
  }
  throw new Error(`kelve didn’t show a sign-in link where it runs: see ${logFile}`)
}

/**
 * A one-time link that signs a browser in, as `kelve open` asks for one.
 * kelve never hands it back: it opens a browser, or, as here, shows it
 * where `kelve serve` runs, which is where the tests read it. They run one
 * at a time, so the newest link is theirs.
 */
export async function link(w: Pick<World, 'base' | 'secretFile' | 'logFile'> = world()): Promise<string> {
  const before = shown(w.logFile).length
  const res = await fetch(`${w.base}/api/signin-link`, { method: 'POST', headers: { authorization: `Bearer ${secret(w)}` } })
  if (!res.ok) throw new Error(`kelve wouldn't do it: ${await res.text()}`)
  const said = (await res.json()) as Record<string, unknown>
  if ('url' in said) throw new Error('kelve told its command line more than whether a browser opened')
  return newLink(w.logFile, before)
}

/** Signs the page's browser in. */
export async function signIn(page: Page, w?: Pick<World, 'base' | 'secretFile' | 'logFile'>) {
  await page.goto(await link(w))
}

const LEDGER = `use sqlx::PgPool;

/// Holds back the most a call could cost, before it's made.
pub async fn reserve(tx: &mut Transaction<'_>, key: i64) -> Result<i64> {
    sqlx::query("select pg_advisory_xact_lock($1)").bind(key).execute(&mut **tx).await?;
    Ok(total(tx).await?)
}
`

const RETRY = `/// Waits before trying again: with backoff, twice as long each time.
pub fn wait(attempt: u32) -> u64 {
    200 * 2u64.pow(attempt)
}
`

const git = (root: string, ...args: string[]) =>
  execFileSync('git', ['-c', 'user.name=Test', '-c', 'user.email=test@example.com', '-c', 'commit.gpgsign=false', ...args], { cwd: root })

/** A small repo with a ledger committed, and a retry added since, not committed. */
export function repo(): string {
  const root = realpathSync(mkdtempSync(join(tmpdir(), 'kelve-e2e-repo-')))
  mkdirSync(join(root, 'src'))
  writeFileSync(join(root, 'src/ledger.rs'), LEDGER)
  git(root, 'init', '-q', '-b', 'main')
  git(root, 'add', '.')
  git(root, 'commit', '-q', '-m', 'ledger')
  writeFileSync(join(root, 'src/retry.rs'), RETRY)
  git(root, 'add', '.')
  return root
}
