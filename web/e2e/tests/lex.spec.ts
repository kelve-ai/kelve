// The web app's lexer colours every golden flow as kelve's own does
// (content/tests/lex/, which Rust's lexer passes too): the same pieces, of
// the same kinds, in the same places. No browser: the lexer is plain
// TypeScript.

import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, test } from '@playwright/test'
import { lex, type Names } from '../../src/editor/lex'

const content = join(import.meta.dirname, '../../../content')

/** A task's names, from its task.json; the character's file has prompts, and no names. */
function namesOf(id: string): Names {
  if (id === 'character') return { files: [], people: [], tools: null, keys: true }
  const find = (dir: string): string | null => {
    for (const e of readdirSync(dir, { withFileTypes: true })) {
      const p = join(dir, e.name)
      if (e.isDirectory()) {
        if (e.name === id && readdirSync(p).includes('task.json')) return join(p, 'task.json')
        const deeper = find(p)
        if (deeper) return deeper
      }
    }
    return null
  }
  const path = find(join(content, 'tasks'))
  if (!path) throw new Error(`no task ${id}`)
  const t = JSON.parse(readFileSync(path, 'utf8'))
  return {
    files: (t.files ?? []).map((f: { name: string }) => f.name),
    people: (t.people ?? []).map((p: { name: string }) => p.name),
    tools: t.tools?.length ? t.tools : null,
    keys: false,
  }
}

const bytes = (s: string) => new TextEncoder().encode(s).length

test('every golden flow is coloured as kelve colours it', () => {
  const dir = join(content, 'tests/lex')
  const goldens = readdirSync(dir).filter((f) => f.endsWith('.json'))
  expect(goldens.length).toBeGreaterThanOrEqual(4)
  for (const g of goldens) {
    const golden = JSON.parse(readFileSync(join(dir, g), 'utf8'))
    const text = readFileSync(join(dir, g.replace(/\.json$/, '.flow')), 'utf8')
    const names: Names = golden.task ? namesOf(golden.task) : { files: [], people: [], tools: null, keys: false }
    const lines = text.split('\n')
    let offset = 0
    const got: unknown[] = []
    lex(text, names).forEach((line, i) => {
      const raw = lines[i]
      for (const t of line.tokens) {
        const { start, end, ...kind } = t
        got.push({ line: i + 1, start: offset + bytes(raw.slice(0, start)), end: offset + bytes(raw.slice(0, end)), ...kind, text: raw.slice(start, end) })
      }
      offset += bytes(raw) + 1
    })
    expect(got, g).toEqual(golden.tokens)
  }
})
