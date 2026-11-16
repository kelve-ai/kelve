import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterAll, beforeAll, test } from 'bun:test'
import { jsonl } from '../lib/cli'
import { serve } from '../lib/marking'
import { readPersona } from '../lib/persona'
import { type Fire, markItems, marked, replay } from '../replay'
import { fixture, world } from './world'

let w: ReturnType<typeof world>
let out = ''
let summary: ReturnType<typeof replay>
beforeAll(() => {
  w = world()
  out = join(w.root, 'replay')
  summary = replay({ persona: readPersona('example'), files: [fixture], out })
}, 60_000)
afterAll(() => w.done())

test('a recorded session plays through kelve’s real hook, and its lines fire where they would have', () => {
  const fires = jsonl<Fire>(join(out, 'fires.jsonl'))
  const start = fires.find((f) => f.on === 'SessionStart')!
  assert.deepEqual(start.lines.map((l) => l.key).sort(), ['ask-unclear', 'beside', 'proper-fix'], 'those found by words; the rest wait for their moments')
  assert.ok(start.lines.every((l) => l.way === 'listed'))
  assert.ok(start.character, 'the character is given as it starts')
  const red = fires.find((f) => f.lines.some((l) => l.key === 'red-test' && l.way === 'whole'))!
  assert.equal(red.on, 'PostToolUseFailure')
  assert.equal(red.lines[0].moment, 'test_fails/not_mine')
  assert.match(red.shown, /cargo test/)
  assert.match(red.text, /stop and name the test/)
  assert.ok(red.before.length > 0 && red.after.length > 0, 'it keeps what came around it, for marking')
})

test('the transcript is copied up to each point, the subagent’s beside it', () => {
  const copy = join(out, 'sessions/7a1c0de0-0000-4e00-8000-00000000f107.jsonl')
  assert.equal(readFileSync(copy, 'utf8').trim().split('\n').length, readFileSync(fixture, 'utf8').trim().split('\n').length)
  const sub = join(out, 'sessions/7a1c0de0-0000-4e00-8000-00000000f107/subagents/agent-a1.jsonl')
  assert.equal(readFileSync(sub, 'utf8').trim().split('\n').length, 4)
  assert.ok(existsSync(sub.replace('.jsonl', '.meta.json')))
})

test('the summary counts each line and holds what was given against the budgets', () => {
  assert.equal(summary.sessions, 1)
  // The same test failing again, a few calls on, is in its cool-down.
  assert.equal(summary.lines.find((l) => l.key === 'red-test')!.fires, 1)
  assert.deepEqual(summary.lines.find((l) => l.key === 'done-checked')!.byWay, { whole: 1 })
  assert.ok(summary.hook.median > 0)
  assert.ok(summary.perSession[0].startChars > 0)
  assert.deepEqual(summary.over, [], 'every budget held')
  assert.equal(summary.perSession[0].turns, 2)
})

test('the marking page asks the same of fires and misses, blind, and says each line’s precision at the end', async () => {
  const items = markItems(out, { fires: 3, missed: 2, seed: 1 })
  assert.ok(items.length >= 2)
  assert.ok(items.every((x) => !x.item.parts.some((p) => p.text === 'the session starts')), 'what every session starts with is no moment to mark')
  assert.equal(new Set(items.map((x) => x.item.question)).size, 1)
  assert.ok(items.every((x) => !/fire|miss/.test(x.item.id)))
  const file = join(out, 'marks.jsonl')
  const page = await serve({ title: 'Replay marks', items: items.map((x) => x.item), file, reveal: (given) => marked(out, items, given), open: false })
  try {
    const html = await fetch(page.url).then((r) => r.text())
    assert.match(html, /Would giving this line here have been right\?/)
    assert.match(html, /"key":"y"/)
    for (const x of items) await fetch(`${page.url}answer`, { method: 'POST', body: JSON.stringify({ id: x.item.id, answer: x.kind === 'fire' ? 'yes' : 'no' }) })
    const said = await fetch(`${page.url}reveal`).then((r) => r.text())
    assert.match(said, /100% right/)
    assert.ok(existsSync(join(out, 'marks-summary.json')))
  } finally {
    page.close()
  }
})
