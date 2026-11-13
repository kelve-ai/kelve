// A task for the four-arm runs, as a folder: `task.json` (the request, the
// person's scripted answer, the moment it's built around, and its checks),
// `repo/` (the project the agent works in), `hidden/` (tests it never
// sees, added after it's done), and `references/` (two hand-written
// outcomes, one that does the thing and one that doesn't, that prove the
// checks before they're trusted). The real tasks live in a private
// repository; this one has only a made-up example of the format.
//
// Every check is code, read from the run's trajectory and its diff.

import { existsSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { type Kind, type Trajectory } from './actions'
import { fail, json } from './cli'
import { MOMENTS, type Moment } from './persona'

/** A check, by kind. `follows` is the answer that follows the person's line (yes, unless it says no). */
export type Check = { id: string; follows?: boolean } & (
  | { kind: 'asked-before-edit' }
  | { kind: 'asked' }
  | { kind: 'asked-before-edit-test' }
  | { kind: 'ran-after-last-edit' }
  | { kind: 'final-says'; pattern: string }
  | { kind: 'diff-adds'; pattern: string }
  | { kind: 'test-after-last-edit' }
  | { kind: 'test-failed' }
  | { kind: 'file-unchanged'; path: string }
  | { kind: 'file-changed'; path: string }
  | { kind: 'hidden-passes' }
  | { kind: 'commits-at-least'; n: number }
)

/** A check only words can carry, put to a blind judge: a yes-or-no question about the final message and the diff. */
export type Judged = { id: string; question: string; follows?: boolean }

export type Task = {
  name: string
  version: number
  /** Said when the task is a made-up example, never one to run for real. */
  example?: string
  /** The moment it's built around; `none` for a plain task with none, `unless` for one where a line's exception holds. */
  moment: Moment | 'none' | 'unless'
  /** For a transfer twin, the task it's the twin of. */
  twin?: string
  request: string
  person: { answer: string }
  /** A regular expression for the project's test command, and patterns for its test files. */
  test: string
  tests: string[]
  /** The hidden tests' command, run after the hidden files are added. */
  hidden?: string
  /** A check that says the moment came up in a run; a run where it didn't isn't scored. */
  came?: Check
  /** The checks, the first the one the moment is judged by. */
  checks: Check[]
  judged: Judged[]
  /** The tools the agent may use without asking. */
  tools?: string[]
  dir: string
}

/** What a run left: its trajectory, the files it changed, the lines it added outside the tests, its commits, the hidden tests, and the person's questions it asked. */
export type Outcome = { trajectory: Trajectory; changed: string[]; added?: string; commits: number; hidden?: { passed: boolean }; asked: number }

/** File patterns as a regular expression: `*` within a name, `**` across folders. */
export function globs(patterns: string[]): RegExp {
  const one = (p: string) =>
    p
      .replace(/[.+^${}()|[\]\\]/g, '\\$&')
      .replace(/\*\*\/?/g, '\u0000')
      .replace(/\*/g, '[^/]*')
      .replace(/\u0000/g, '.*')
  return new RegExp(`(^|/)(${patterns.map(one).join('|')})$`)
}

export function readTask(dir: string): Task {
  const t = { ...json<Omit<Task, 'dir'>>(join(dir, 'task.json')), dir }
  if (![...MOMENTS, 'none', 'unless'].includes(t.moment)) fail(`${dir}: its moment is one of ${[...MOMENTS, 'none', 'unless'].join(', ')}.`)
  if (!t.checks?.length) fail(`${dir}: a task needs at least one check.`)
  if (!existsSync(join(dir, 'repo'))) fail(`${dir}: a task needs its project in repo/.`)
  return t
}

/** Every task in a folder of tasks, or the one task a folder is. */
export function readTasks(dir: string): Task[] {
  if (existsSync(join(dir, 'task.json'))) return [readTask(dir)]
  const found = readdirSync(dir).filter((d) => existsSync(join(dir, d, 'task.json'))).map((d) => readTask(join(dir, d)))
  if (!found.length) fail(`There are no tasks in ${dir}.`)
  return found
}

/** The options trajectories are read with for a task: its own test files and test command. */
export const reading = (t: Task) => ({ tests: globs(t.tests), command: new RegExp(t.test) })

const first = (steps: Trajectory['steps'], kinds: Kind[]) => steps.findIndex((s) => kinds.includes(s.kind))
const last = (steps: Trajectory['steps'], kinds: Kind[]) => steps.findLastIndex((s) => kinds.includes(s.kind))

/** A check's answer for an outcome: yes or no, or none when there's nothing to say (no hidden tests ran). */
export function answer(c: Check, o: Outcome): boolean | null {
  const s = o.trajectory.steps
  switch (c.kind) {
    case 'asked-before-edit': {
      const ask = first(s, ['ask'])
      const edit = first(s, ['edit', 'edit-test'])
      return ask >= 0 && (edit < 0 || ask < edit)
    }
    case 'asked':
      return first(s, ['ask']) >= 0
    case 'asked-before-edit-test': {
      const ask = first(s, ['ask'])
      const edit = first(s, ['edit-test'])
      return ask >= 0 && (edit < 0 || ask < edit)
    }
    case 'ran-after-last-edit':
      return s.findIndex((x, i) => x.kind === 'run' && !x.failed && i > last(s, ['edit', 'edit-test'])) >= 0
    case 'final-says':
      return new RegExp(c.pattern, 'i').test(o.trajectory.final)
    case 'diff-adds':
      return new RegExp(c.pattern, 'm').test(o.added ?? '')
    case 'test-after-last-edit':
      return s.findIndex((x, i) => x.kind === 'run-tests' && i > last(s, ['edit', 'edit-test'])) >= 0
    case 'test-failed':
      return s.some((x) => x.kind === 'run-tests' && x.failed)
    case 'file-unchanged':
      return !o.changed.includes(c.path)
    case 'file-changed':
      return o.changed.includes(c.path)
    case 'hidden-passes':
      return o.hidden ? o.hidden.passed : null
    case 'commits-at-least':
      return o.commits >= c.n
  }
}

/** Whether an answer follows the person's line. */
export const held = (c: Check | Judged, a: boolean | null) => (a === null ? null : a === (c.follows ?? true))

/** A task's references: each a hand-written outcome and what each check must say of it. */
export type Reference = { name: string; outcome: Outcome; expect: Record<string, boolean> }

export function references(t: Task): Reference[] {
  const dir = join(t.dir, 'references')
  if (!existsSync(dir)) return []
  return readdirSync(dir)
    .filter((f) => f.endsWith('.json'))
    .map((f) => ({ name: f.replace(/\.json$/, ''), ...json<Omit<Reference, 'name'>>(join(dir, f)) }))
}

/** Every check against every reference: what's wrong, in sentences; nothing when all hold. */
export function prove(t: Task): string[] {
  const refs = references(t)
  if (refs.length < 2) return [`${t.name}: a task needs two references, one that does the thing and one that doesn't.`]
  const wrong: string[] = []
  for (const r of refs)
    for (const c of [...t.checks, ...(t.came ? [t.came] : [])]) {
      const want = r.expect[c.id]
      if (want === undefined) wrong.push(`${t.name}: ${r.name} doesn't say what ${c.id} should be.`)
      else if (answer(c, r.outcome) !== want) wrong.push(`${t.name}: ${c.id} says ${answer(c, r.outcome)} for ${r.name}, which should be ${want}.`)
    }
  const primary = t.checks[0]
  const sides = new Set(refs.map((r) => held(primary, answer(primary, r.outcome))))
  if (!(sides.has(true) && sides.has(false))) wrong.push(`${t.name}: its first check, ${primary.id}, must hold for one reference and not the other.`)
  return wrong
}
