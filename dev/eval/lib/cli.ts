// What every eval command shares: where things are, its flags, and how it
// speaks and stops. Everything the tools write goes under .sandbox/eval/,
// which git ignores.

import { createHash, randomUUID } from 'node:crypto'
import { mkdirSync, readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'

export const repo = resolve(import.meta.dirname, '../../..')
/** Where studies, replays and probes are kept. `KELVE_EVAL_HOME` moves it, for tests. */
export const home = () => process.env.KELVE_EVAL_HOME ?? join(repo, '.sandbox/eval')
/** The kelve the eval drives: this checkout's own, as `cargo build -p kelve` leaves it. */
export const kelveBin = () => process.env.KELVE_BIN ?? join(repo, 'target/debug/kelve')

/** A command's words and flags: `--name value`, or `--name` alone for yes. */
export type Args = { words: string[]; flags: Map<string, string | true> }

export function args(argv = process.argv.slice(2)): Args {
  const words: string[] = []
  const flags = new Map<string, string | true>()
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i]
    if (!a.startsWith('--')) {
      words.push(a)
      continue
    }
    const [name, inline] = a.slice(2).split(/=(.*)/s)
    const next = argv[i + 1]
    if (inline !== undefined) flags.set(name, inline)
    else if (next !== undefined && !next.startsWith('--')) flags.set(name, argv[++i])
    else flags.set(name, true)
  }
  return { words, flags }
}

/** A flag's text, its default, or a stop that says it's needed. */
export function text(a: Args, name: string, fallback?: string): string {
  const v = a.flags.get(name)
  if (typeof v === 'string') return v
  if (fallback !== undefined) return fallback
  return fail(`This needs --${name}.`)
}

export function count(a: Args, name: string, fallback: number): number {
  const v = a.flags.get(name)
  if (v === undefined) return fallback
  const n = Number(v)
  if (!Number.isFinite(n) || n <= 0) fail(`--${name} needs a number above 0.`)
  return n
}

export const yes = (a: Args, name: string) => a.flags.has(name)
export const list = (a: Args, name: string, fallback: string) => text(a, name, fallback).split(',').map((s) => s.trim()).filter(Boolean)

export const say = (...lines: string[]) => console.log(lines.join('\n'))

/** Stops the command with a sentence that says what to do. */
export class Stop extends Error {}
export function fail(message: string): never {
  throw new Stop(message)
}

/** Runs a command's body, saying a stop plainly and anything else with its stack. */
export async function main(body: () => Promise<void> | void) {
  try {
    await body()
  } catch (e) {
    if (e instanceof Stop) {
      console.error(e.message)
      process.exit(1)
    }
    throw e
  }
}

/** Says how to use a command, from the comment at its top, and ends: in error when it was given a command it doesn't know. */
export function help(file: string, command?: string): never {
  const lines = readFileSync(file, 'utf8').split('\n')
  const top = lines.slice(0, lines.findIndex((l) => !l.startsWith('//')))
  say(top.map((l) => l.slice(3)).join('\n'))
  process.exit(command ? 1 : 0)
}

/** A folder made if it isn't there. */
export function folder(...parts: string[]): string {
  const p = join(...parts)
  mkdirSync(p, { recursive: true })
  return p
}

/** Now, for a folder's name: 2026-11-13T19-31-52. */
export const stamp = () => new Date().toISOString().slice(0, 19).replaceAll(':', '-')

export const uuid = () => randomUUID()
export const hash = (text: string) => createHash('sha256').update(text).digest('hex')
export const json = <T>(path: string): T => JSON.parse(readFileSync(path, 'utf8')) as T
export const jsonl = <T>(path: string): T[] =>
  readFileSync(path, 'utf8')
    .split('\n')
    .filter((l) => l.trim())
    .flatMap((l) => {
      try {
        return [JSON.parse(l) as T]
      } catch {
        return []
      }
    })

/** The first words of a text, on one line: for a page or a terminal, never a file's contents in a log. */
export const clip = (t: string, n = 200) => {
  const one = t.replace(/\s+/g, ' ').trim()
  return one.length > n ? `${one.slice(0, n - 1)}…` : one
}
