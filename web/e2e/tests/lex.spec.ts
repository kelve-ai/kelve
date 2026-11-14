// The web app's lexer colours every golden flow as kelve's own does
// (content/tests/lex/, which Rust's lexer passes too): the same pieces, of
// the same kinds, in the same places. No browser: the lexer is plain
// TypeScript.

import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, test } from '@playwright/test'
import { lex, type Names, readLine } from '../../src/editor/lex'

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

test('a long session, with hundreds of files, is coloured in moments, as kelve would colour each line alone', () => {
  // A day's session: thousands of lines, and every file it read or edited is a name to colour.
  const files = Array.from({ length: 700 }, (_, i) => `src/part_${i % 40}/file_${i}.rs`)
  const names: Names = { files, people: ['you', 'kelve'], tools: null, keys: false }
  const lines = Array.from({ length: 12_000 }, (_, i) =>
    i % 3 === 0 ? `read ${files[i % files.length]}` : i % 3 === 1 ? `run cargo test -p part_${i % 40} 2>&1 | tail -40` : `say: file_${i % files.length}.rs and ${files[(i * 7) % files.length]} both change`,
  )
  const started = performance.now()
  const read = lines.map((l) => readLine(l, names))
  // Before, each line sorted every name again and tried each at every place: minutes, and a page that froze.
  expect(performance.now() - started).toBeLessThan(10_000)
  // The names worked out once are the ones a line alone gets.
  for (const i of [0, 1, 2, 4_999, 11_999]) expect(read[i]).toEqual(readLine(lines[i], { ...names, files: [...files] }))
})
