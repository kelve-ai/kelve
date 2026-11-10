// Debriefs for the end-to-end tests, as people get them: the agent hands its
// work over, as its `open` tool does, kelve asks it for the debrief at once,
// and the stand-in agent writes it, then the research and explanations the
// person asks for, through the same calls `kelve mcp` makes.

import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, realpathSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { answer, type Job } from './agent'
import { me, repo, secret, world, type World } from './world'

/** The kelve the agent works with: the tests' own, or one a test started for itself. */
type At = Pick<World, 'base' | 'secretFile'>

const caller = { agent: 'claude-code', model: 'stand-in', plan: 'pro' }

async function call<T>(path: string, body: unknown, w: At = world()): Promise<T> {
  const res = await fetch(`${w.base}${path}`, {
    method: 'POST',
    headers: { authorization: `Bearer ${secret(w)}`, 'content-type': 'application/json' },
    body: JSON.stringify(body),
  })
  if (!res.ok) throw new Error(`kelve said no to ${path}: ${await res.text()}`)
  return (await res.json()) as T
}

/**
 * The stand-in agent does kelve's jobs for what it opened, by its number,
 * until it has handed in one of `kind`, answered with `with`: the rest it
 * answers as it always does. A working session takes only its own debrief
 * by the number; research and explanations are kelve's jobs session's, so
 * the stand-in takes those as it does, by their kind.
 */
async function doUntil(opened: number, kind: string, with_: (job: Job) => unknown, w: At = world()) {
  const asking = kind === 'debrief' ? { for: opened } : { asTheyCome: true, kind }
  for (let i = 0; i < 200; i++) {
    const job = await call<Job | { preparing: true } | null>('/api/agent/next', { ...caller, ...asking }, w)
    if (!job) throw new Error(`kelve had no ${kind} job for what was opened.`)
    if ('preparing' in job) {
      await new Promise((done) => setTimeout(done, 250))
      continue
    }
    const mine = job.kind === kind
    const handed: { taken: string; why?: string } = await call('/api/agent/answer', { ...caller, ...asking, job: job.job, answer: mine ? with_(job) : answer(job), more: false }, w)
    if (handed.taken !== 'yes') throw new Error(`kelve didn't take the answer to ${job.about}: ${handed.why}`)
    if (mine) return
  }
  throw new Error(`kelve never gave a ${kind} job.`)
}

/** The agent writes the debrief kelve asked for of what it opened, as the stand-in writes it. */
export async function writeDebrief(opened: number, w: At = world()) {
  await doUntil(opened, 'debrief', answer, w)
}

/** The same, with the stand-in's debrief changed by `edit` before it's handed in. */
export async function writeDebriefAs(opened: number, edit: (debrief: string) => string, w: At = world()) {
  await doUntil(opened, 'debrief', (job) => ({ debrief: edit((answer(job) as { debrief: string }).debrief) }), w)
}

/** What each debrief's work was opened as, by the debrief's id. */
const openedAs = new Map<number, number>()

/** A debrief of the retry `repo()` adds, `src/retry.rs` lines 1 to 4. */
export function debriefOf(title: string): string {
  return `---
kelve: debrief/1
title: ${title}
---

## What it did

When a request fails, it now [waits before trying again](src/retry.rs:1-4), twice as long each time.

## How it went about it

### Write the waiting by hand, with no retry crate
- lines: src/retry.rs 1-4
- rests on: Exponential backoff
- ask: When is a crate worth it, rather than a few lines by hand?
- draft: Write it by hand while it's under 20 lines and a fixed number of tries, and add a crate once it needs more, because a crate brings its own ideas with it.
- way: a few lines by hand, under a screenful [as here](src/retry.rs:1-4)
- way: a crate whenever one does the job
- way: look in the manifest for one first
- heading: Crates or code by hand
- section: How you like it

**It's [a few lines](src/retry.rs:1-4)**, and it adds no dependency.

It's [[Exponential backoff]], in its simplest form.

### Start from 200 milliseconds
- lines: src/retry.rs 3
- ask: How soon should something try again?
- draft: After a fraction of a second, then longer each time.
- way: a fraction of a second, then longer [as here](src/retry.rs:3)
- way: a whole second from the start
- heading: The first wait before a retry
- section: How you like it

[Short enough](src/retry.rs:3) that a blip is barely noticed, and long enough that a busy server isn't asked again at once.

## What it rests on

- **Exponential backoff:** waiting longer after each failure: 1, 2, 4, 8 seconds.
- **Jitter:** a little randomness added to a wait.
`
}

/** The agent hands over a small change, a typo fixed in a README: no debrief is due for it. */
export async function handOver(title: string): Promise<{ root: string }> {
  const agent = me()
  await agent.hello()
  const root = realpathSync(mkdtempSync(join(tmpdir(), 'kelve-e2e-typo-')))
  const git = (...args: string[]) =>
    execFileSync('git', ['-c', 'user.name=Test', '-c', 'user.email=test@example.com', '-c', 'commit.gpgsign=false', ...args], { cwd: root })
  writeFileSync(join(root, 'README.md'), '# Ledger\n\nA ledgr that never charges twice.\n')
  git('init', '-q', '-b', 'main')
  git('add', '.')
  git('commit', '-q', '-m', 'README')
  writeFileSync(join(root, 'README.md'), '# Ledger\n\nA ledger that never charges twice.\n')
  const opened = await agent.open({ what: 'change', path: root, title, said: 'Fixed a typo.' })
  if (opened.debrief?.due) throw new Error(`A typo was thought worth a debrief: ${opened.debrief.reason}`)
  return { root }
}

/** Words of letters alone, made up afresh, for questions only one test asks. */
export function freshWords(): string {
  return Array.from({ length: 2 }, () => Array.from({ length: 7 }, () => String.fromCharCode(97 + Math.floor(Math.random() * 26))).join('')).join(' ')
}

/**
 * The agent hands over its work and writes the debrief kelve asks for at once:
 * the debrief's id, and where the work is. In the tests' kelve, or `w`. With
 * `fresh`, its questions are its own, so no part an earlier test added covers
 * them, and they add to a pile.
 */
export async function debriefed(title: string, w?: At, fresh?: string): Promise<{ id: number; root: string }> {
  const agent = me(w)
  await agent.hello()
  const root = repo()
  // Its own words in the code, so what's explained of it is its own.
  const retry = join(root, 'src/retry.rs')
  writeFileSync(retry, readFileSync(retry, 'utf8').replace('/// Waits', `/// ${title}: waits`))
  const opened = await agent.open({ what: 'change', path: root, title, said: 'Each retry now waits twice as long as the last, rather than a fixed second.' })
  const id = opened.debrief?.debrief
  if (!opened.debrief?.due || !id) throw new Error(`No debrief was asked for: ${opened.debrief?.reason}`)
  // Words only this test has, so no part an earlier one added covers them,
  // and no question in another piece of work is the same one.
  // The second question's words are the first's backwards, so the two aren't one.
  const other = fresh?.split(' ').map((w) => [...w].reverse().join('')).join(' ')
  const text = fresh
    ? debriefOf(title)
        .replace('- heading: Crates or code by hand', `- heading: Libraries for ${fresh}`)
        .replace('- ask: When is a crate worth it, rather than a few lines by hand?', `- ask: Which libraries for ${fresh}?`)
        .replace('- heading: The first wait before a retry', `- heading: Pauses for ${other}`)
        .replace('- ask: How soon should something try again?', `- ask: What pause for ${other}?`)
    : debriefOf(title)
  await doUntil(opened.id, 'debrief', () => ({ debrief: text }), w)
  openedAs.set(id, opened.id)
  return { id, root }
}

/** The agent's answer to the research asked on a decision of a debrief. */
export async function researched(debrief: number, _n: number, research: string) {
  await doUntil(openedAs.get(debrief) ?? 0, 'research', () => ({ research }))
}

/** The agent's explanation of an idea, asked from a debrief. */
export async function explained(debrief: number, _idea: string, explanation: string) {
  await doUntil(openedAs.get(debrief) ?? 0, 'explain', () => ({ explanation }))
}
