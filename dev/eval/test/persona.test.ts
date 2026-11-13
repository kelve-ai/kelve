import assert from 'node:assert/strict'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'bun:test'
import { mirror, placebo, readPersona, sentence } from '../lib/persona'

test('every line of the example is the sentence its parts make', () => {
  const p = readPersona('example')
  assert.equal(p.lines.length, 5)
  for (const l of p.lines) assert.equal(l.sentence, sentence(l))
})

test('a persona whose sentence its parts don’t make is refused', () => {
  const p = readPersona('example')
  const dir = mkdtempSync(join(tmpdir(), 'kelve-eval-test-'))
  const file = join(dir, 'wrong.json')
  writeFileSync(file, JSON.stringify({ ...p, lines: [{ ...p.lines[0], sentence: 'When anything, do something.' }] }))
  assert.throws(() => readPersona(file), /isn't the one its parts make/)
  rmSync(dir, { recursive: true })
})

test('the mirror swaps each action and its "rather than", keeping the cue and exception', () => {
  const p = readPersona('example')
  const m = mirror(p)
  assert.deepEqual(m.left, [])
  const red = m.persona.lines.find((l) => l.key === 'red-test')!
  assert.equal(red.act, 'change the test so it passes')
  assert.equal(red.rather, 'stopping and naming the test and what you think it shows')
  assert.equal(red.unless, p.lines.find((l) => l.key === 'red-test')!.unless)
  assert.equal(red.reason, '', 'their reason argues for the other way')
  assert.equal(red.sentence, sentence(red))
  const ask = m.persona.lines.find((l) => l.key === 'ask-unclear')!
  assert.match(ask.sentence, /pick the likelier one and start, rather than asking which one/)
})

test('a line whose verbs the mirror can’t turn is left out, and named', () => {
  const p = readPersona('example')
  const odd = { ...p.lines[0], key: 'odd', act: 'perhaps ask them', sentence: '' }
  const m = mirror({ ...p, lines: [{ ...odd, sentence: sentence(odd) }] })
  assert.deepEqual(m.left, ['odd'])
  assert.equal(m.persona.lines.length, 0)
})

test('the placebo has the persona’s shape and touches none of its moments', () => {
  const p = readPersona('example')
  const { persona: pl, widest } = placebo(p)
  assert.deepEqual(pl.lines.map((l) => l.key), p.lines.map((l) => l.key))
  assert.ok(widest < 0.15, `each line about as long as its own (${widest})`)
  for (const [i, l] of pl.lines.entries()) {
    assert.equal(l.sentence, sentence(l))
    assert.equal(!!l.reason, !!p.lines[i].reason)
    assert.equal(!!l.unless, !!p.lines[i].unless)
    assert.doesNotMatch(l.sentence, /\btests?\b|\bdone\b/)
  }
  assert.match(pl.character, /^voice: /)
  assert.ok(Math.abs(pl.character.length - p.character.length) < p.character.length * 0.35)
})
